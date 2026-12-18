//! A search minimizes its own prices. Whether to replace a recorded plan is
//! a separate decision; neither operation constructs a cost certificate.
use crate::{
    Candidate, Decision, MARGIN, ROBUST, Search,
    enumerate::{self, Dynamic, Prepared, Strategy},
    error,
    rank::{Estimator, Pricing, Worst},
    record::{Hole, Result},
};
use std::cmp::Ordering;

/// A hole's score before sharing any newly requested indexes. A policy may
/// order holes within a stratum; the order of strata belongs to the program.
#[derive(Clone, Copy)]
pub struct Priority<'a> {
    pub hole: &'a Hole,
    pub work: Option<f64>,
}

/// Most expensive first. Missing prices sort last, then source order.
pub fn expensive_first(left: Priority<'_>, right: Priority<'_>) -> Ordering {
    match (left.work, right.work) {
        (Some(a), Some(b)) => b.total_cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

type PriorityOrder = dyn Fn(Priority<'_>, Priority<'_>) -> Ordering;

/// Explicit composition of estimates, strategy, adoption and sharing order.
/// Default is the production policy. `new` adopts only strict improvements;
/// it never searches a second space behind a custom strategy's back.
#[derive(Default)]
pub struct Optimizer {
    pub(super) pricing: Pricing,
    strategy: Option<Box<dyn Strategy>>,
    adoption: Option<Box<dyn Adoption>>,
    priority: Option<Box<PriorityOrder>>,
}

impl Optimizer {
    pub fn new(pricing: Pricing, strategy: impl Strategy + 'static) -> Self {
        Self {
            pricing,
            strategy: Some(Box::new(strategy)),
            adoption: Some(Box::new(Minimum)),
            priority: None,
        }
    }

    pub fn with_adoption(mut self, adoption: impl Adoption + 'static) -> Self {
        self.adoption = Some(Box::new(adoption));
        self
    }

    /// Must define a stable total preorder within a stratum. Ties are
    /// resolved by original hole position, not by a hash iteration order.
    pub fn with_priority(
        mut self,
        order: impl Fn(Priority<'_>, Priority<'_>) -> Ordering + 'static,
    ) -> Self {
        self.priority = Some(Box::new(order));
        self
    }

    pub(super) fn compare(&self, a: Priority<'_>, b: Priority<'_>) -> Ordering {
        self.priority.as_deref().unwrap_or(&expensive_first)(a, b)
    }

    pub(super) fn search(
        &self,
        prepared: &Prepared,
        estimator: &mut Estimator<'_>,
        atom_orders: bool,
    ) -> Result<(Search, Option<enumerate::Searched>)> {
        let result = prepared.best(
            estimator,
            atom_orders,
            self.strategy.as_deref().unwrap_or(&Dynamic::default()),
        )?;
        estimator.take_failure()?;
        Ok(result)
    }

    pub(super) fn decide(&self, offers: &mut Offers<'_, '_>) -> Result<String> {
        let reason = self.adoption.as_deref().unwrap_or(&Robust).choose(offers)?;
        offers.estimator.take_failure()?;
        Ok(reason)
    }
}

/// Decide between the compiler's incumbent and the checked winner. Returning
/// without accepting a proposal keeps the incumbent. The string explains the
/// decision in the advice report; it has no effect on admissibility.
pub trait Adoption {
    fn choose(&self, offers: &mut Offers<'_, '_>) -> Result<String>;
}

/// Bind the adoption decision to the candidates of *this* solve. No provider
/// can manufacture a candidate, set an estimate or select a missing price.
pub struct Offers<'a, 'm> {
    pub(super) hole: &'a Hole,
    pub(super) prepared: &'a Prepared,
    pub(super) estimator: &'a mut Estimator<'m>,
    pub(super) kept: &'a mut Vec<(Candidate, Option<f64>)>,
    pub(super) winner: Option<usize>,
    pub(super) search: Search,
    pub(super) selected: usize,
}

impl Offers<'_, '_> {
    pub fn hole(&self) -> &Hole {
        self.hole
    }
    pub fn search(&self) -> Search {
        self.search
    }
    pub fn per_row(&self) -> bool {
        self.estimator.relative()
    }
    pub fn incumbent(&self) -> (&Candidate, Option<f64>) {
        (&self.kept[0].0, self.kept[0].1)
    }
    pub fn winner(&self) -> Option<(&Candidate, f64)> {
        let (plan, work) = &self.kept[self.winner?];
        Some((plan, (*work)?))
    }
    pub fn accept(&mut self) -> Result<()> {
        self.selected = self
            .winner
            .filter(|&i| self.kept[i].1.is_some())
            .ok_or_else(|| error("cannot adopt an unpriced valuation"))?;
        Ok(())
    }
    pub(super) fn decision(&self) -> Decision {
        if self.selected != 0 {
            Decision::Changed
        } else if self.winner().is_some() {
            Decision::Retained
        } else {
            Decision::Unknown
        }
    }

    /// Optionally compare a second, full-read proposal: minimize the largest
    /// fanout by greedy completion from each legal root. This is an explicit
    /// alternative to the main search, not a proof about its minimum. Recheck
    /// the winning order under the same pricing and exclusions before adoption.
    pub fn compare_fanout(&mut self, accept: impl FnOnce(f64, f64, f64) -> bool) -> Result<()> {
        let Some(current) = self.estimator.unit(&self.incumbent().0.steps) else {
            return Ok(());
        };
        let Some(found) = self.prepared.rooted(&mut Worst(self.estimator)) else {
            return Ok(());
        };
        if enumerate::same(&found.candidate, self.incumbent().0) {
            return Ok(());
        }
        let Some(unit) = self.estimator.unit(&found.candidate.steps) else {
            return Ok(());
        };
        let Some(price) = self.estimator.total(&found.candidate.steps)? else {
            return Ok(());
        };
        if accept(current, unit, price) {
            self.selected = self
                .kept
                .iter()
                .position(|(plan, _)| enumerate::same(plan, &found.candidate))
                .unwrap_or_else(|| {
                    self.kept.push((found.candidate, Some(price)));
                    self.kept.len() - 1
                });
        }
        Ok(())
    }
}

/// Do not displace the incumbent on ties or for an unknown price.
pub struct Minimum;
impl Adoption for Minimum {
    fn choose(&self, offers: &mut Offers<'_, '_>) -> Result<String> {
        let Some((_, best)) = offers.winner() else {
            return Ok("no priced completion; retain recorded order".into());
        };
        if offers.incumbent().1.is_none_or(|work| best < work) {
            offers.accept()?;
            Ok(
                "search found a lower estimate or priced an alternative to an unpriced order"
                    .into(),
            )
        } else {
            Ok("no improvement over the recorded estimate".into())
        }
    }
}

/// The production admission policy: RK-Margin and the optional RK-Robust
/// comparison. The two calibrated thresholds are not properties of search.
pub struct Robust;
impl Adoption for Robust {
    fn choose(&self, offers: &mut Offers<'_, '_>) -> Result<String> {
        let search = offers.search();
        let Some((plan, least)) = offers.winner() else {
            return Ok(if search == Search::Greedy {
                "the greedy search found no estimated completion; retain recorded structural order"
            } else { "no estimate for the incumbent or for every valuation; retain recorded structural order" }.into());
        };
        let (recorded, current) = offers.incumbent();
        let different = !enumerate::same(plan, recorded);
        if different && current.is_none_or(|work| least * MARGIN <= work) {
            offers.accept()?;
            return Ok(if search == Search::Greedy && current.is_none() {
                "greedy valuation has an estimate; the incumbent does not"
            } else if search == Search::Greedy {
                "greedy valuation clears the estimated improvement margin"
            } else if search == Search::Truncated {
                "visited valuation clears the estimated improvement margin"
            } else if offers.per_row() {
                "least estimated work per changing row; its extent or round count is unknown"
            } else {
                "least estimated whole-run work"
            }
            .into());
        }
        let Some(current) = current else {
            return Ok("no estimate for the incumbent or for every valuation; retain recorded structural order".into());
        };
        let mut reason = if different && enumerate::compare(least, current).is_lt() {
            format!(
                "an estimated gain of {:.2}x is below the declared margin of {MARGIN}x; the compiler's schedule stands",
                current / least.max(f64::MIN_POSITIVE)
            )
        } else if search == Search::Greedy {
            "the greedy valuation does not improve on the incumbent".into()
        } else if search == Search::Truncated {
            "no visited estimate improves on the incumbent".into()
        } else {
            "the incumbent has the least estimate".into()
        };
        offers.compare_fanout(|owned, unit, price| {
            if unit * ROBUST > owned || price > current * MARGIN {
                return false;
            }
            reason = format!(
                "one root expands to {:.0}x fewer frames at most, on an estimate within the margin",
                owned / unit.max(1.0)
            );
            true
        })?;
        Ok(reason)
    }
}
