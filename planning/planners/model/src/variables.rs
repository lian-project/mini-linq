//! Variable-order planning (PLANNING-REDESIGN, Variable-order planning and
//! Planner statistics path): the plan of a rule variant is an order of its
//! variables, as in worst-case optimal joins, chosen from the degree facts of
//! the dataset evidence and lowered to a valuation.
#[cfg(test)]
mod lowering_tests;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::ControlFlow;

use cq_evidence::{DatasetEvidence, DegreeRequest, Reach, Scalar, Selection, SequenceRequest};
use cq_lang_cq as cq;

use super::{Candidate, IndexDemand, IndexVersion, Space};
use super::{enumerate, rank, skew};
use crate::record::{self, Origin, PlannerInput, Version};

/// Which full reads to consider for a fixed variable order. This is a
/// planning policy; the compiler receives an ordinary occurrence order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadOrders {
    /// The least-degree proposer, preferring the smallest seed scan.
    #[default]
    Preferred,
    /// Every introducing read, preferred first. Delta pins still apply.
    All,
}

/// A planned variable order with its valuation.
#[derive(Clone, Debug)]
pub struct Planned {
    pub order: Vec<String>,
    /// VP-Cost: the bindings of every prefix of the order, summed, in units
    /// of the delta for a steady variant.
    pub estimate: f64,
    pub candidate: Candidate,
    /// The search for this order skipped an unpruned branch at its limit.
    /// False for a supplied order and independent of later target scoring.
    pub truncated: bool,
    /// Every statistic read to reach this valuation: by the search for a
    /// planned order, by the one order for a lowered one.
    pub read: Vec<DegreeRequest>,
    /// VP-Place: the occurrences read before the changing one.
    pub before: usize,
    /// THEORY-PARTITION: its expansion levels below its root, where the
    /// evidence holds their degree sequences.
    pub cascade: Option<Cascade>,
    /// THEORY-PARTITION Thm 5: the same order factored at the changing
    /// occurrence's key, where its rows and the rest of the body share
    /// nothing else.
    pub factored: Option<Factored>,
}

/// THEORY-PARTITION: what the span of a lowering is bounded from: its
/// expansion levels below the root clause, how many root rows share a key
/// of the first level, the root rows each round and the rounds.
#[derive(Clone, Debug)]
pub struct Cascade {
    pub levels: Vec<skew::Level>,
    pub multiplicity: f64,
    pub frames: f64,
    pub rounds: f64,
}

/// THEORY-PARTITION Thm 5: an order run once per distinct key of the
/// changing rows, its output the product of each key's changing rows and
/// what the rest of the body binds under it, written divisibly.
#[derive(Clone, Debug)]
pub struct Factored {
    /// The key's variables.
    pub key: Vec<String>,
    /// VP-Cost per changing row: the levels below the root once per key,
    /// the output once per row.
    pub estimate: f64,
    /// The cascade rooted at the distinct keys.
    pub cascade: Option<Cascade>,
}

/// VP-Index: the order decided for a hole.
#[derive(Clone, Debug)]
pub struct Decided {
    pub order: Planned,
    /// Its bindings over the run, where the changing relation's rows are known.
    pub work: Option<f64>,
    /// The charge of the full indexes it reads by and no earlier decision built.
    pub added: f64,
    /// The orders weighed.
    pub weighed: usize,
    /// At least one variable-order search was cut short, even if it lost.
    pub truncated: bool,
    /// THEORY-PARTITION Thm 4: where its levels are cut, on a target that
    /// divides work over workers and where its cascade is known.
    pub cuts: Option<skew::Cuts>,
    /// THEORY-PARTITION Thm 5: the key it is factored at, where it is.
    pub factor: Option<Vec<String>>,
}

impl crate::OrderProjection for Decided {
    fn matches(&self, candidate: &Candidate) -> bool {
        // `current` marks the incumbent in a listing, not a different plan.
        let plan = &self.order.candidate;
        plan.order == candidate.order
            && plan.steps == candidate.steps
            && plan.demands == candidate.demands
            && plan.unbounded == candidate.unbounded
    }
}

struct Measured {
    decided: Decided,
    recorded: Option<f64>,
    carried: bool,
}

impl crate::OrderDecision for Measured {
    fn order(&self) -> &[usize] {
        &self.decided.order.candidate.order
    }
    fn provide<'a>(&'a self, request: &mut crate::ProjectionRequest<'a>) {
        request.offer(&self.decided);
    }
    fn truncated(&self) -> bool {
        self.decided.truncated
    }
    fn basis(&self) -> crate::Basis {
        if self.carried {
            crate::Basis::Predicted
        } else {
            crate::Basis::Measured
        }
    }
    fn reason(&self) -> String {
        let decided = &self.decided;
        let order = &decided.order;
        let facts = if self.carried {
            "degree facts carried from the profile's examples"
        } else {
            "measured degree facts"
        };
        let mut reason = format!(
            "variable order [{}] planned from {facts}, VP-Cost {:.4}{}",
            order.order.join(", "),
            order.estimate,
            self.recorded.map_or(String::new(), |recorded| format!(
                " against {recorded:.4} for the recorded order"
            ))
        );
        if let Some(work) = decided.work {
            reason = format!(
                "{reason}; {work:.0} bindings and {:.0} for new indexes, selected from {} alternatives",
                decided.added, decided.weighed
            );
        }
        if decided.truncated {
            reason.push_str("; variable-order budget exhausted");
        }
        if order.before > 0 {
            reason = format!(
                "{reason}; reads the changing occurrence after {} others, once a round",
                order.before
            );
        }
        reason
    }
}

/// Stock order analysis. Missing degree facts leave a hole undecided.
pub fn measured(orders: &mut crate::Orders<'_>) -> record::Result<()> {
    if orders.statistics().degrees.is_empty() {
        return Ok(());
    }
    let carried = orders.evidence().degrees.is_empty();
    let planner = Planner::new(orders.input(), orders.statistics())?;
    for (hole, result) in planner.decide(orders.target())?.into_iter().enumerate() {
        if let Some(decided) = result {
            orders.recommend(
                hole,
                Measured {
                    recorded: planner.recorded(hole)?,
                    decided,
                    carried,
                },
            )?;
        }
    }
    Ok(())
}

impl crate::Proposals<'_> {
    /// Partition and factoring advice from any analysis offering a
    /// [`Decided`] for the checked, selected valuation.
    pub fn realization(&self, hole: &crate::HoleAdvice) -> Option<&Decided> {
        self.projection(hole)
    }
}

/// Which occurrences a model holds, and whether one of them changes.
enum Scope<'s> {
    /// The hole as it runs: a steady variant's delta occurrence changes.
    Planned,
    /// Every occurrence in full.
    Full,
    /// The occurrences of these normalized clauses, in full.
    Only(&'s BTreeSet<usize>),
}

struct Occurrence {
    clause: usize,
    /// The rows it reads.
    rows: Selection,
    changing: bool,
    /// Its relation is of the changing relation's recursive component: a
    /// round sees part of it.
    member: bool,
    /// Variable index and source column, one per distinct variable.
    columns: Vec<(usize, usize)>,
}

/// An occurrence, its binder, the binder's key, a variable, and the
/// binder's variables the changing occurrence bound.
type Probe = (usize, usize, u64, usize, u64);

struct Model<'a> {
    occurrences: Vec<Occurrence>,
    /// The changing occurrence of a steady variant.
    changing: Option<usize>,
    /// Variable names, sorted: a plan depends on no written order.
    names: Vec<String>,
    holders: Vec<Vec<usize>>,
    /// The rows of each occurrence's relation, where the evidence holds them.
    sizes: Vec<Option<f64>>,
    facts: &'a HashMap<DegreeRequest, f64>,
    sequences: &'a HashMap<SequenceRequest, skew::Sequence>,
    expected: RefCell<HashMap<Probe, Option<f64>>>,
    read: RefCell<BTreeSet<DegreeRequest>>,
}

/// One binding step: the values expected per earlier binding, and the
/// occurrence proposing them.
#[derive(Clone, Copy)]
struct Step {
    expected: f64,
    proposer: usize,
}

/// No occurrence has bound the variable yet.
const UNBOUND: usize = usize::MAX;

impl Model<'_> {
    fn variables(&self, at: usize) -> u64 {
        self.occurrences[at]
            .columns
            .iter()
            .fold(0, |mask, (held, _)| mask | 1 << held)
    }
    fn column(&self, at: usize, variable: usize) -> usize {
        self.occurrences[at]
            .columns
            .iter()
            .find(|(held, _)| *held == variable)
            .expect("a variable of the occurrence")
            .1
    }
    /// The source columns of the variables in `mask` that two occurrences
    /// share, pairwise, ascending by the first's column.
    fn pairs(&self, first: usize, second: usize, mask: u64) -> (Vec<usize>, Vec<usize>) {
        let mut pairs: Vec<(usize, usize)> = self.occurrences[first]
            .columns
            .iter()
            .filter(|(held, _)| mask & (1 << held) != 0)
            .map(|&(held, column)| (column, self.column(second, held)))
            .collect();
        pairs.sort_unstable();
        pairs.into_iter().unzip()
    }
    /// PS-Request: the distinct values an occurrence's rows hold on its
    /// variables in `mask`.
    fn distinct(&self, at: usize, mask: u64) -> DegreeRequest {
        DegreeRequest::Distinct {
            rows: self.occurrences[at].rows.clone(),
            columns: self.pairs(at, at, mask).0,
        }
    }
    /// PS-Request: the values of `variable` an occurrence holds at the keys
    /// `binder` bound (its variables in `mask`); `reach` are the binder's
    /// variables the changing occurrence bound.
    fn joined(
        &self,
        at: usize,
        binder: usize,
        mask: u64,
        variable: usize,
        reach: u64,
    ) -> DegreeRequest {
        let (bound, from) = self.pairs(at, binder, mask);
        let reached = (reach != 0).then(|| {
            let changing = self.changing.expect("a reach has a changing occurrence");
            let (columns, binder_columns) = self.pairs(changing, binder, reach);
            Reach {
                changing: self.occurrences[changing].rows.clone(),
                columns,
                binder: binder_columns,
            }
        });
        DegreeRequest::Joined {
            // A round sees the rows no younger than the changing row.
            staged: self.occurrences[at].member
                && (reach != 0 || self.occurrences[binder].changing),
            reach: reached,
            binder: self.occurrences[binder].rows.clone(),
            from,
            read: self.occurrences[at].rows.clone(),
            bound,
            column: self.column(at, variable),
        }
    }
    /// PS-Request: the share of an occurrence's rows a round sees, asked
    /// for a relation of the changing relation's component.
    fn visible(&self, at: usize) -> Option<DegreeRequest> {
        let changing = self
            .changing
            .filter(|changing| *changing != at && self.occurrences[at].member)?;
        Some(DegreeRequest::Visible {
            changing: self.occurrences[changing].rows.relation.clone(),
            relation: self.occurrences[at].rows.relation.clone(),
        })
    }
    /// PS-Derive: every statistic `step` can ask for.
    fn requests(&self, into: &mut BTreeSet<DegreeRequest>) {
        let pinned = self.changing.map_or(0, |changing| self.variables(changing));
        let subsets = |of: u64| {
            let mut next = Some(of);
            std::iter::from_fn(move || {
                let mask = next?;
                next = (mask != 0).then(|| (mask - 1) & of);
                Some(mask)
            })
        };
        for at in (0..self.occurrences.len()).filter(|at| Some(*at) != self.changing) {
            into.extend(self.visible(at));
            let free = self.variables(at) & !pinned;
            // Its own keys: every set of the variables it can propose.
            for mask in subsets(free) {
                into.insert(self.distinct(at, mask));
            }
            // VP-Index: the groups of every index an order can read it by.
            for mask in subsets(self.variables(at)).filter(|mask| *mask != 0) {
                into.insert(groups(
                    &self.occurrences[at].rows.relation,
                    self.pairs(at, at, mask).0,
                ));
            }
            for variable in (0..self.names.len()).filter(|variable| free & (1 << variable) != 0) {
                // The changing occurrence binds all of its variables at once.
                if let Some(changing) = self.changing.filter(|_| self.variables(at) & pinned != 0) {
                    into.insert(self.joined(
                        at,
                        changing,
                        self.variables(at) & pinned,
                        variable,
                        0,
                    ));
                }
                for binder in (0..self.occurrences.len())
                    .filter(|binder| *binder != at && Some(*binder) != self.changing)
                {
                    let reach = self.variables(binder) & pinned;
                    for mask in subsets(self.variables(binder) & free & !(1 << variable))
                        .filter(|mask| *mask != 0)
                    {
                        into.insert(self.joined(at, binder, mask, variable, 0));
                        if reach != 0 {
                            into.insert(self.joined(at, binder, mask, variable, reach));
                        }
                    }
                }
            }
        }
    }
    /// The values of `variable` an occurrence is expected to hold for a
    /// binding whose variables in `mask` the occurrence `binder` bound.
    /// Its own keys it meets once each: the average degree. Another
    /// occurrence's keys it meets as that occurrence's rows hold them;
    /// `reach` are the binder's variables the changing occurrence bound.
    fn expected(
        &self,
        at: usize,
        binder: usize,
        mask: u64,
        variable: usize,
        reach: u64,
    ) -> Option<f64> {
        if let Some(known) = self
            .expected
            .borrow()
            .get(&(at, binder, mask, variable, reach))
        {
            return *known;
        }
        let fact = |request: DegreeRequest| {
            let value = self.facts.get(&request).copied();
            self.read.borrow_mut().insert(request);
            value
        };
        let result = if binder == at || mask == 0 {
            fact(self.distinct(at, mask))
                .zip(fact(self.distinct(at, mask | 1 << variable)))
                .map(|(groups, values)| if groups > 0.0 { values / groups } else { 0.0 })
        } else {
            fact(self.joined(at, binder, mask, variable, reach))
        };
        self.expected
            .borrow_mut()
            .insert((at, binder, mask, variable, reach), result);
        result
    }
    /// The variables of a binder that the changing occurrence bound, where
    /// it bound every variable the binder did not bind itself: the binder's
    /// rows are then met as the changing rows reach them. 0 otherwise.
    fn reach(&self, binder: usize, bound: u64, owners: &[usize]) -> u64 {
        let mut reach = 0u64;
        for (held, _) in &self.occurrences[binder].columns {
            if bound & (1 << held) == 0 || owners[*held] == binder {
                continue;
            }
            if Some(owners[*held]) != self.changing {
                return 0;
            }
            reach |= 1 << held;
        }
        reach
    }
    /// VP-Bind: every occurrence holding the variable restricts it; the
    /// least expected degree proposes. An occurrence's degree is the least
    /// over the binders of its bound variables, each taken with the
    /// variables it bound. VP-Delta: the changing occurrence is taken as
    /// far smaller than any relation, so it proposes each of its variables,
    /// one value per binding. VP-Connected (production's VO-Order I3): an
    /// occurrence not yet read that shares no variable with those read
    /// proposes only when no other unread occurrence shares one and has a
    /// variable left; the inner `None` is a variable nothing may propose yet.
    fn step(&self, bound: u64, owners: &[usize], variable: usize) -> Option<Option<Step>> {
        if let Some(changing) = self
            .changing
            .filter(|changing| self.holders[variable].contains(changing))
        {
            return Some(Some(Step {
                expected: 1.0,
                proposer: changing,
            }));
        }
        let read = |at: usize| owners.contains(&at);
        let seen = (0..self.occurrences.len())
            .filter(|at| read(*at))
            .fold(0u64, |seen, at| seen | self.variables(at));
        let waiting = (0..self.occurrences.len()).any(|at| {
            !read(at) && self.variables(at) & seen != 0 && self.variables(at) & !seen != 0
        });
        let mut step: Option<Step> = None;
        for &at in &self.holders[variable] {
            if waiting && !read(at) && self.variables(at) & seen == 0 {
                continue;
            }
            let occurrence = &self.occurrences[at];
            let mask = self.variables(at) & bound;
            let mut binders: Vec<usize> = occurrence
                .columns
                .iter()
                .filter(|(held, _)| mask & (1 << held) != 0)
                .map(|(held, _)| owners[*held])
                .collect();
            binders.sort_unstable();
            binders.dedup();
            let visible = match self.visible(at) {
                Some(request) => {
                    let value = self.facts.get(&request).copied();
                    self.read.borrow_mut().insert(request);
                    value?
                }
                None => 1.0,
            };
            let mut expected = f64::INFINITY;
            if binders.is_empty() {
                expected = self.expected(at, at, 0, variable, 0)? * visible;
            }
            for binder in binders {
                let part = occurrence
                    .columns
                    .iter()
                    .filter(|(held, _)| mask & (1 << held) != 0 && owners[*held] == binder)
                    .fold(0u64, |part, (held, _)| part | 1 << held);
                let through = Some(binder) == self.changing;
                let reach = if binder == at || through {
                    0
                } else {
                    self.reach(binder, bound, owners)
                };
                // Through the changing occurrence the degree already counts what its rows see.
                let share = if through || reach != 0 { 1.0 } else { visible };
                expected = expected.min(self.expected(at, binder, part, variable, reach)? * share);
            }
            step = Some(match step {
                Some(known) if known.expected <= expected => known,
                _ => Step {
                    expected,
                    proposer: at,
                },
            });
        }
        Some(step)
    }
    /// Reconstruct the logical binding sequence for manual orders, late
    /// placement and replay. A proposer's identity affects subsequent
    /// degree estimates, independently of which full read is emitted.
    fn evaluate(&self, order: &[usize]) -> Option<(Prefix, Vec<usize>)> {
        let mut owners = vec![UNBOUND; self.names.len()];
        let mut bound = 0u64;
        let mut prefix = Prefix {
            bindings: 1.0,
            total: 0.0,
        };
        for &variable in order {
            let step = self.step(bound, &owners, variable)??;
            prefix = prefix.extend(step.expected)?;
            owners[variable] = step.proposer;
            bound |= 1 << variable;
        }
        Some((prefix, owners))
    }
    /// THEORY-PARTITION Thm 5: the changing occurrence's variables the
    /// others also hold, where it holds some they do not: once those are
    /// bound its rows and the rest of the body share nothing, and the
    /// version's output is, per key, the product of the two.
    fn factor(&self) -> Option<u64> {
        let changing = self.changing?;
        let others = (0..self.occurrences.len())
            .filter(|at| *at != changing)
            .fold(0u64, |mask, at| mask | self.variables(at));
        let held = self.variables(changing);
        let key = held & others;
        (key != 0 && held & !others != 0).then_some(key)
    }
    /// The names of the variables in `mask`, ascending.
    fn named(&self, mask: u64) -> Vec<String> {
        (0..self.names.len())
            .filter(|variable| mask & (1 << variable) != 0)
            .map(|variable| self.names[variable].clone())
            .collect()
    }
    /// VP-Delta: the variables of the changing occurrence, bound before any other.
    fn root(&self) -> Vec<usize> {
        let mut root: Vec<usize> = self.changing.map_or(Vec::new(), |at| {
            self.occurrences[at]
                .columns
                .iter()
                .map(|(variable, _)| *variable)
                .collect()
        });
        root.sort_unstable();
        root
    }
    // Lowering.lowers: skip supplied variables, otherwise read any holder
    // of the next fresh variable. Its entire row becomes available, so
    // this occurrence cannot introduce again. `owners` orders siblings;
    // it does not restrict membership. Restore the prefix even on a cut.
    fn lowerings(
        &self,
        order: &[usize],
        owners: &[usize],
        initial: u64,
        prefix: &mut Vec<usize>,
        visit: &mut impl FnMut(&[usize]) -> bool,
    ) -> bool {
        let Some(pos) = order.iter().position(|v| initial & (1 << v) == 0) else {
            return visit(prefix);
        };
        let variable = order[pos];
        let holders = &self.holders[variable];
        let mut first = owners[variable];
        if first != UNBOUND && prefix.is_empty() && self.changing.is_none() {
            let rows = |at: usize| self.sizes[at].unwrap_or(f64::INFINITY);
            for &at in holders {
                if rows(at) < rows(first) {
                    first = at;
                }
            }
        }
        let preferred = (first != UNBOUND).then_some(first);
        for at in preferred
            .into_iter()
            .chain(holders.iter().copied().filter(|&at| at != first))
        {
            prefix.push(self.occurrences[at].clause);
            let more = self.lowerings(
                &order[pos + 1..],
                owners,
                initial | self.variables(at),
                prefix,
                visit,
            );
            prefix.pop();
            if !more {
                return false;
            }
        }
        true
    }

    /// The changing read is fixed outside the relation. A zero-variable
    /// occurrence is drained as a check, never an introducing read.
    fn implementations(
        &self,
        order: &[usize],
        owners: &[usize],
        policy: ReadOrders,
        mut visit: impl FnMut(&[usize]) -> bool,
    ) {
        let mut prefix = Vec::with_capacity(order.len().min(self.occurrences.len()));
        let initial = self.changing.map_or(0, |at| {
            let mask = self.variables(at);
            if mask != 0 {
                prefix.push(self.occurrences[at].clause);
            }
            mask
        });
        self.lowerings(order, owners, initial, &mut prefix, &mut |reads| {
            visit(reads) && policy == ReadOrders::All
        });
    }
    /// PS-Sequence: the degree sequence of an occurrence's rows on its variables in `mask`.
    fn sequence(&self, at: usize, mask: u64) -> SequenceRequest {
        let mut columns = self.pairs(at, at, mask).0;
        columns.sort_unstable();
        SequenceRequest {
            rows: self.occurrences[at].rows.clone(),
            columns,
        }
    }
    /// PS-Sequence: every sequence `levels` can ask for: each occurrence on
    /// every set of its variables.
    fn sequences(&self, into: &mut BTreeSet<SequenceRequest>) {
        for at in 0..self.occurrences.len() {
            let of = self.variables(at);
            let mut mask = of;
            loop {
                into.insert(self.sequence(at, mask));
                if mask == 0 {
                    break;
                }
                mask = (mask - 1) & of;
            }
        }
    }
    /// THEORY-PARTITION §1: the expansion levels of a lowering below its
    /// first clause, each with the degree sequence of its rows on the
    /// variables already bound and the multiplicity of the next level's
    /// key under one node; and the multiplicity of the root's rows on the
    /// first level's key. A clause that binds nothing new is a check and
    /// produces no rows. `None` where a sequence is missing.
    fn levels(&self, clauses: &[usize]) -> Option<(Vec<skew::Level>, f64, usize)> {
        let at = |clause: usize| {
            self.occurrences
                .iter()
                .position(|occurrence| occurrence.clause == clause)
        };
        let (&first, rest) = clauses.split_first()?;
        let root = at(first)?;
        let mut bound = self.variables(root);
        // Occurrence, the variables it is read by, the variables it introduces.
        let mut steps: Vec<(usize, u64, u64)> = Vec::new();
        for &clause in rest {
            let occurrence = at(clause)?;
            let variables = self.variables(occurrence);
            if variables & !bound == 0 {
                continue;
            }
            steps.push((occurrence, variables & bound, variables & !bound));
            bound |= variables;
        }
        let known = |request: SequenceRequest| self.sequences.get(&request);
        let mut levels = Vec::with_capacity(steps.len());
        for (place, &(occurrence, key, introduced)) in steps.iter().enumerate() {
            let degrees = known(self.sequence(occurrence, key))?.clone();
            let multiplicity = match steps.get(place + 1) {
                Some(&(_, next, _)) if next & introduced != 0 => {
                    known(self.sequence(occurrence, key | (next & introduced)))?.top()
                }
                _ => f64::INFINITY,
            };
            levels.push(skew::Level {
                degrees,
                multiplicity,
            });
        }
        let shared = steps
            .first()
            .map_or(0, |step| step.1 & self.variables(root));
        let multiplicity = if shared == 0 {
            f64::INFINITY
        } else {
            known(self.sequence(root, shared))?.top()
        };
        Some((levels, multiplicity, root))
    }
}

/// Complete (variable order, introducing reads) pairs examined per search.
const BUDGET: usize = 200_000;
/// Diagnostic limit for `Planner::plans`, never a physical search bound.
const ALTERNATIVES: usize = 16;

/// PS-Request: the groups of a relation on `columns`, its distinct values there.
fn groups(relation: &str, columns: Vec<usize>) -> DegreeRequest {
    DegreeRequest::Distinct {
        rows: Selection {
            relation: relation.to_owned(),
            fixed: Vec::new(),
        },
        columns,
    }
}

/// PS-Request: the rows of a relation, its distinct whole rows.
fn whole(relation: &str, arity: usize) -> DegreeRequest {
    groups(relation, (0..arity).collect())
}

#[derive(Clone, Copy)]
struct Prefix {
    bindings: f64,
    total: f64,
}
impl Prefix {
    // VariableOrder.lower_bound: bindings may shrink, accumulated work may
    // not. In particular 0 * infinity must not admit a NaN into the ranking.
    fn extend(self, degree: f64) -> Option<Self> {
        let bindings = self.bindings * enumerate::estimate(degree)?;
        Some(Self {
            bindings,
            total: enumerate::estimate(self.total + bindings)?,
        })
    }
}

struct Ranked<T> {
    total: f64,
    order: Vec<usize>,
    lowering: Vec<usize>,
    witness: T,
}

// VariableEnumeration.coverage concerns this traversal before pruning:
// `root` is fixed, `rest` contains each remaining variable exactly once,
// and sorting enabled steps by degree only permutes siblings.
/// The traversal knows the variable-binding rules, not the cost function.
/// A bound must apply to *every* implementation of every continuation.
trait Ranking {
    fn prune(&self, total: f64) -> bool;
    fn offer(&mut self, order: &[usize], lowering: &[usize], prefix: Prefix);
}

struct Shortlist<T, F> {
    best: Vec<Ranked<T>>,
    keep: usize,
    admit: F,
}
impl<T, F: Fn(&[usize]) -> Option<T>> Ranking for Shortlist<T, F> {
    fn prune(&self, total: f64) -> bool {
        // VariableOrder.skip_branch: equal prices retain the earlier witness.
        self.best.len() == self.keep && self.best.last().is_some_and(|worst| total >= worst.total)
    }
    fn offer(&mut self, order: &[usize], lowering: &[usize], prefix: Prefix) {
        let total = prefix.total;
        let duplicate = self.best.iter().position(|held| held.lowering == lowering);
        if duplicate.is_some_and(|at| self.best[at].total <= total) {
            return;
        }
        // VariableOrder.offer: rejection cannot change a pruning bound.
        let Some(witness) = (self.admit)(lowering) else {
            return;
        };
        if let Some(at) = duplicate {
            self.best.remove(at);
        }
        let at = self.best.partition_point(|held| held.total <= total);
        self.best.insert(
            at,
            Ranked {
                total,
                order: order.to_vec(),
                lowering: lowering.to_vec(),
                witness,
            },
        );
        self.best.truncate(self.keep);
    }
}

struct Search<'a, 'b> {
    model: &'a Model<'b>,
    rest: &'a [usize],
    reads: ReadOrders,
    remaining: usize,
    truncated: bool,
}
impl Search<'_, '_> {
    fn run(
        model: &Model<'_>,
        root: &[usize],
        rest: &[usize],
        total: f64,
        reads: ReadOrders,
        budget: usize,
        rank: &mut impl Ranking,
    ) -> Option<bool> {
        let (prefix, mut owners) = model.evaluate(root)?;
        let bound = root.iter().fold(0u64, |mask, v| mask | 1 << v);
        let mut search = Search {
            model,
            rest,
            reads,
            remaining: budget,
            truncated: false,
        };
        let mut order = Vec::with_capacity(root.len() + rest.len());
        order.extend_from_slice(root);
        search.extend(
            &mut order,
            &mut owners,
            bound,
            rest.len(),
            Prefix { total, ..prefix },
            rank,
        )?;
        Some(search.truncated)
    }
    fn whole(model: &Model<'_>, reads: ReadOrders, rank: &mut impl Ranking) -> Option<bool> {
        let root = model.root();
        let rest: Vec<usize> = (0..model.names.len())
            .filter(|variable| !root.contains(variable))
            .collect();
        Self::run(model, &root, &rest, root.len() as f64, reads, BUDGET, rank)
    }
    fn extend(
        &mut self,
        order: &mut Vec<usize>,
        owners: &mut [usize],
        bound: u64,
        left: usize,
        prefix: Prefix,
        rank: &mut impl Ranking,
    ) -> Option<()> {
        if rank.prune(prefix.total) {
            return Some(());
        }
        if self.remaining == 0 {
            self.truncated = true;
            return Some(());
        }
        if left == 0 {
            self.model
                .implementations(order, owners, self.reads, |lowering| {
                    if self.remaining == 0 {
                        self.truncated = true;
                        return false;
                    }
                    self.remaining -= 1;
                    rank.offer(order, lowering, prefix);
                    // All implementations here share the same logical prefix.
                    // A newly admitted witness can make its siblings redundant.
                    !rank.prune(prefix.total)
                });
            return Some(());
        }
        // Candidates in the order of their step, so good orders come first.
        let mut next: Vec<(usize, Step)> = Vec::new();
        for &variable in self.rest {
            if bound & (1 << variable) != 0 {
                continue;
            }
            if let Some(step) = self.model.step(bound, owners, variable)? {
                next.push((variable, step));
            }
        }
        next.sort_by(|left, right| {
            left.1
                .expected
                .total_cmp(&right.1.expected)
                .then(left.0.cmp(&right.0))
        });
        for (variable, step) in next {
            let Some(next) = prefix.extend(step.expected) else {
                continue;
            };
            order.push(variable);
            owners[variable] = step.proposer;
            self.extend(order, owners, bound | 1 << variable, left - 1, next, rank)?;
            owners[variable] = UNBOUND;
            order.pop();
            if self.truncated {
                break;
            }
        }
        Some(())
    }
}

// A lowering fixes index demands and expansion levels, not prefix work or
// output cardinality. Cache only the former, never the winning order.
struct Price {
    added: Option<f64>,
    rounds: f64,
    cuts: Option<skew::Cuts>,
    factored: Option<skew::Cuts>,
}

fn cuts(
    machine: skew::Machine,
    root_only: bool,
    cascade: &Cascade,
    ratio: Option<f64>,
) -> skew::Cuts {
    let frames = cascade.frames * ratio.unwrap_or(1.0);
    let multiplicity = if ratio.is_some() {
        1.0
    } else {
        cascade.multiplicity
    };
    let root = skew::Root {
        frames,
        per_unit: (frames / machine.workers).max(1.0),
        multiplicity,
    };
    // Rayon divides only the physical root scan.
    if root_only {
        skew::Cuts {
            at: vec![],
            span: skew::cascade(&cascade.levels, root.per_unit, multiplicity),
            overhead: 0.0,
        }
    } else {
        skew::cut(&cascade.levels, root, machine)
    }
}

enum Source {
    First {
        order: Vec<usize>,
        lowering: Vec<usize>,
    },
    Later(Box<Planned>),
}

struct Winner {
    total: f64,
    prefix: f64,
    work: f64,
    added: f64,
    source: Source,
    factored: bool,
    cuts: Option<skew::Cuts>,
}

// Compare all plans under one cost function. If any expansion statistics
// are absent, use the serial comparison for *all* alternatives.
struct Comparison {
    workers: Option<f64>,
    serial: Option<Winner>,
    parallel: Option<Winner>,
    weighed: usize,
    missing_charge: bool,
}
impl Comparison {
    fn new(workers: Option<f64>) -> Self {
        Self {
            workers,
            serial: None,
            parallel: None,
            weighed: 0,
            missing_charge: false,
        }
    }

    fn offer(
        &mut self,
        price: &Price,
        work: f64,
        prefix: f64,
        factored: bool,
        source: impl Fn() -> Source,
    ) {
        let Some(added) = price.added else {
            self.missing_charge = true;
            return;
        };
        let Some(base) = enumerate::estimate(work + added) else {
            return;
        };
        self.weighed += 1;
        let consider = |best: &mut Option<Winner>, total, cuts: Option<&skew::Cuts>| {
            // PhysicalCost.choose: compare physical prices first. Equal
            // prices prefer ordinary execution, then cheaper prefix work.
            if best.as_ref().is_none_or(|b| {
                total < b.total || (total == b.total && (factored, prefix) < (b.factored, b.prefix))
            }) {
                *best = Some(Winner {
                    total,
                    prefix,
                    work,
                    added,
                    source: source(),
                    factored,
                    cuts: cuts.cloned(),
                });
            }
        };
        consider(&mut self.serial, base, None);
        if let Some(workers) = self.workers {
            let cut = if factored {
                &price.factored
            } else {
                &price.cuts
            };
            if let Some((cut, total)) = cut.as_ref().and_then(|cut| {
                Some((
                    cut,
                    enumerate::estimate(base / workers + price.rounds * cut.cost())?,
                ))
            }) {
                consider(&mut self.parallel, total, Some(cut));
            } else {
                self.workers = None;
                self.parallel = None;
            }
        }
    }
    fn winner(self) -> Option<Winner> {
        if self.missing_charge {
            None
        } else {
            self.parallel.or(self.serial)
        }
    }
}

fn factored_work(total: f64, outputs: f64, ratio: f64) -> f64 {
    ratio * (total - outputs).max(0.0) + outputs
}

struct Physical<F> {
    price: F,
    cache: HashMap<Vec<usize>, Option<Price>>,
    weight: f64,
    ratio: Option<f64>,
    known_charges: bool,
    comparison: Comparison,
}
impl<F: Fn(&[usize]) -> Option<Price>> Ranking for Physical<F> {
    fn prune(&self, total: f64) -> bool {
        // PhysicalCost.serial_bound: strict inequality preserves ties.
        // A factored implementation can pay for a prefix once per key,
        // not per row. Do not use this bound for that or a parallel price.
        self.known_charges
            && self.ratio.is_none()
            && self.comparison.workers.is_none()
            && self
                .comparison
                .serial
                .as_ref()
                .is_some_and(|b| self.weight * total > b.total)
    }
    fn offer(&mut self, order: &[usize], lowering: &[usize], prefix: Prefix) {
        let price = match self.cache.get(lowering) {
            Some(cached) => cached,
            None => self
                .cache
                .entry(lowering.to_vec())
                .or_insert_with(|| (self.price)(lowering)),
        };
        let Some(price) = price else { return };
        let source = || Source::First {
            order: order.to_vec(),
            lowering: lowering.to_vec(),
        };
        self.comparison.offer(
            price,
            self.weight * prefix.total,
            prefix.total,
            false,
            source,
        );
        if let Some(ratio) = self.ratio {
            let work = factored_work(prefix.total, prefix.bindings, ratio);
            self.comparison
                .offer(price, self.weight * work, prefix.total, true, source);
        }
    }
}

/// The variable-order planner of one program over one dataset's evidence
/// (PS-Read): it reads degree facts and closed constants, never rows.
pub struct Planner<'a> {
    input: &'a PlannerInput,
    read_orders: ReadOrders,
    /// The search problem of every rule hole, by hole.
    prepared: Vec<Option<enumerate::Prepared>>,
    /// The relations that change in each recursive component, by stratum.
    members: BTreeMap<usize, BTreeSet<String>>,
    /// The columns of every relation a rule hole reads.
    arity: BTreeMap<String, usize>,
    facts: HashMap<DegreeRequest, f64>,
    /// PS-Sequence: the degree sequences the evidence holds.
    sequences: HashMap<SequenceRequest, skew::Sequence>,
    /// THEORY-PARTITION: how each target divides a launch's work, where declared.
    partition: BTreeMap<String, skew::Machine>,
    /// VP-Index: what a group of a grouped full index costs, by target;
    /// VP-Place: what a row read once a round costs, by target.
    group: BTreeMap<String, f64>,
    scan: BTreeMap<String, f64>,
    constants: BTreeMap<String, i64>,
}

impl<'a> Planner<'a> {
    pub fn new(input: &'a PlannerInput, evidence: &DatasetEvidence) -> record::Result<Self> {
        let mut members: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        let mut arity = BTreeMap::new();
        let mut prepared = Vec::with_capacity(input.holes.len());
        for hole in &input.holes {
            let Origin::Rule { stratum, seed, .. } = &hole.origin else {
                prepared.push(None);
                continue;
            };
            let problem = enumerate::prepare(input, hole, Space::default())?;
            if !seed {
                members.entry(*stratum).or_default().extend(
                    problem
                        .reads()
                        .filter(|read| read.version == Version::Delta)
                        .map(|read| read.logical_relation.clone()),
                );
            }
            arity.extend(
                problem
                    .reads()
                    .map(|read| (read.logical_relation.clone(), read.columns.len())),
            );
            prepared.push(Some(problem));
        }
        let rational = |fact: &cq_evidence::RationalFact| -> Option<f64> {
            let value = fact.value.as_ref()?;
            let n = enumerate::estimate(value.numerator.parse().ok()?)?;
            let d = enumerate::estimate(value.denominator.parse().ok()?)?;
            enumerate::estimate(n / d)
        };
        let facts = evidence
            .degrees
            .iter()
            .filter_map(|degree| Some((degree.request.clone(), rational(&degree.value)?)))
            .collect();
        let constants = evidence
            .constants
            .iter()
            .filter_map(|(name, fact)| match fact.value.as_ref()? {
                Scalar::SignedInteger { value } => Some((name.clone(), *value)),
                _ => None,
            })
            .collect();
        let price = |of: fn(&cq_evidence::TargetEvidence) -> Option<&cq_evidence::RationalFact>| -> BTreeMap<String, f64> {
            evidence.targets.iter().filter_map(|(target, costs)| {
                Some((target.clone(), rational(of(costs)?)?))
            }).collect()
        };
        let (group, scan) = (
            price(|costs| costs.index_per_group_g.as_ref()),
            price(|costs| costs.scan_per_row_s.as_ref()),
        );
        let sequences = evidence
            .sequences
            .iter()
            .filter_map(|sequence| {
                let value = sequence.value.value.as_ref()?;
                let light = skew::Light {
                    count: value.light as f64,
                    max: value.light_max as f64,
                    mass: value.light_rows as f64,
                };
                Some((
                    sequence.request.clone(),
                    skew::Sequence {
                        heavy: value.heavy.iter().map(|degree| *degree as f64).collect(),
                        light,
                    },
                ))
            })
            .collect();
        let partition = evidence
            .targets
            .iter()
            .filter_map(|(target, costs)| {
                let costs = costs.partition.as_ref()?;
                Some((
                    target.clone(),
                    skew::Machine {
                        workers: rational(&costs.workers)?,
                        phase: rational(&costs.phase)?,
                        per_frame: rational(&costs.frontier_row)?,
                        capacity: rational(&costs.capacity)?,
                    },
                ))
            })
            .collect();
        Ok(Self {
            input,
            read_orders: ReadOrders::Preferred,
            prepared,
            members,
            arity,
            facts,
            sequences,
            partition,
            group,
            scan,
            constants,
        })
    }

    /// Opt in to alternative full reads without changing the cost model,
    /// the schedule format, or how an already selected plan is compiled.
    pub fn with_read_orders(mut self, policy: ReadOrders) -> Self {
        self.read_orders = policy;
        self
    }

    /// The model of a rule hole. `None` for another hole, or one with an
    /// introducing occurrence outside its reorderable prefix.
    fn model(&self, hole: usize) -> record::Result<Option<(Model<'_>, &enumerate::Prepared)>> {
        self.scoped(hole, Scope::Planned)
    }

    fn scoped(
        &self,
        hole: usize,
        scope: Scope<'_>,
    ) -> record::Result<Option<(Model<'_>, &enumerate::Prepared)>> {
        let (Origin::Rule { stratum, seed, .. }, Some(prepared)) =
            (&self.input.holes[hole].origin, self.prepared[hole].as_ref())
        else {
            return Ok(None);
        };
        let Some(mut reads) = prepared.occurrences() else {
            return Ok(None);
        };
        let names: Vec<String> = reads
            .iter()
            .flat_map(|(_, read)| {
                read.columns
                    .iter()
                    .filter_map(|column| column.variable.clone())
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if names.len() > 60 {
            return Ok(None);
        }
        let normal: cq::Program = syn::parse_str(&self.input.holes[hole].normalized_cq)?;
        let constants =
            rank::constant_columns(&normal, reads.iter().map(|(_, read)| *read), &|name| {
                self.constants.get(name).copied()
            });
        if let Scope::Only(clauses) = scope {
            reads.retain(|(_, read)| clauses.contains(&read.normalized_clause));
        }
        // Only a steady variant as it runs has a changing occurrence.
        let steady = matches!(scope, Scope::Planned) && !seed;
        let members = self.members.get(stratum).filter(|_| steady);
        let mut occurrences: Vec<Occurrence> = reads
            .iter()
            .map(|&(clause, read)| {
                let mut columns: Vec<(usize, usize)> = Vec::new();
                let mut fixed = Vec::new();
                for column in &read.columns {
                    let Some(name) = &column.variable else {
                        fixed.extend(
                            constants
                                .get(&(read.normalized_clause, column.source_column))
                                .map(|value| (column.source_column, *value)),
                        );
                        continue;
                    };
                    let variable = names.binary_search(name).expect("a collected name");
                    if !columns.iter().any(|(held, _)| *held == variable) {
                        columns.push((variable, column.source_column));
                    }
                }
                fixed.sort_unstable();
                Occurrence {
                    clause,
                    rows: Selection {
                        relation: read.logical_relation.clone(),
                        fixed,
                    },
                    changing: steady && read.version == Version::Delta,
                    member: members.is_some_and(|members| members.contains(&read.logical_relation)),
                    columns,
                }
            })
            .collect();
        // Ties between occurrences break by what they read, not where they are written.
        occurrences.sort_by(|left, right| {
            (
                &left.rows.relation,
                left.changing,
                &left.columns,
                &left.rows.fixed,
            )
                .cmp(&(
                    &right.rows.relation,
                    right.changing,
                    &right.columns,
                    &right.rows.fixed,
                ))
        });
        let holders = (0..names.len())
            .map(|variable| {
                (0..occurrences.len())
                    .filter(|&at| {
                        occurrences[at]
                            .columns
                            .iter()
                            .any(|(held, _)| *held == variable)
                    })
                    .collect()
            })
            .collect();
        let changing = occurrences
            .iter()
            .position(|occurrence| occurrence.changing);
        let sizes = occurrences
            .iter()
            .map(|occurrence| self.rows(&occurrence.rows.relation))
            .collect();
        Ok(Some((
            Model {
                occurrences,
                changing,
                names,
                holders,
                sizes,
                facts: &self.facts,
                sequences: &self.sequences,
                expected: RefCell::new(HashMap::new()),
                read: RefCell::new(BTreeSet::new()),
            },
            prepared,
        )))
    }

    fn cascade(&self, model: &Model<'_>, lowering: &[usize]) -> Option<Cascade> {
        let (levels, multiplicity, root) = model.levels(lowering)?;
        let rows = model.sizes[root]?;
        let rounds = match model.changing {
            Some(changing) => *self.facts.get(&DegreeRequest::Rounds {
                relation: model.occurrences[changing].rows.relation.clone(),
            })?,
            None => 1.0,
        };
        Some(Cascade {
            levels,
            multiplicity,
            frames: rows / rounds.max(1.0),
            rounds,
        })
    }

    fn factor_ratio(&self, model: &Model<'_>) -> Option<(u64, f64)> {
        let key = model.factor()?;
        let changing = model.changing?;
        let columns = model.pairs(changing, changing, key).0;
        let keys = *self
            .facts
            .get(&groups(&model.occurrences[changing].rows.relation, columns))?;
        let rows = model.sizes[changing]?;
        Some((
            key,
            if rows > 0.0 {
                (keys / rows).min(1.0)
            } else {
                1.0
            },
        ))
    }

    fn planned(&self, model: &Model<'_>, ranked: Ranked<Candidate>, truncated: bool) -> Planned {
        let Ranked {
            total: estimate,
            order,
            lowering,
            witness: candidate,
        } = ranked;
        let read = model.read.borrow().iter().cloned().collect();
        let cascade = self.cascade(model, &lowering);
        let factored = self.factor_ratio(model).and_then(|(key, ratio)| {
            let outputs = model.evaluate(&order)?.0.bindings;
            Some(Factored {
                key: model.named(key),
                estimate: factored_work(estimate, outputs, ratio),
                cascade: cascade.as_ref().map(|cascade| Cascade {
                    frames: cascade.frames * ratio,
                    multiplicity: 1.0,
                    ..cascade.clone()
                }),
            })
        });
        Planned {
            order: order
                .iter()
                .map(|&variable| model.names[variable].clone())
                .collect(),
            estimate,
            candidate,
            truncated,
            read,
            before: 0,
            cascade,
            factored,
        }
    }

    /// THEORY-PARTITION Thm 5: the variables a steady hole's changing rows
    /// are factored at, from the body alone. `None` where no key leaves
    /// those rows a variable of their own, and for a seed.
    pub fn factor_key(&self, hole: usize) -> record::Result<Option<Vec<String>>> {
        let Some((model, _)) = self.model(hole)? else {
            return Ok(None);
        };
        Ok(model.factor().map(|key| model.named(key)))
    }

    /// PS-Derive: every degree statistic planning this program can ask
    /// for, at the evidence's closed constants; the rows of every relation
    /// a rule reads (VP-Index weighs holes and indexes by them); and for a
    /// steady hole every occurrence in full and the changing relation's
    /// rounds (VP-Place).
    pub fn requests(&self) -> record::Result<Vec<DegreeRequest>> {
        let mut requests: BTreeSet<DegreeRequest> = self
            .arity
            .iter()
            .map(|(relation, arity)| whole(relation, *arity))
            .collect();
        for hole in 0..self.input.holes.len() {
            let Some((model, _)) = self.model(hole)? else {
                continue;
            };
            model.requests(&mut requests);
            let Some(changing) = model.changing else {
                continue;
            };
            requests.insert(DegreeRequest::Rounds {
                relation: model.occurrences[changing].rows.relation.clone(),
            });
            if let Some((full, _)) = self.scoped(hole, Scope::Full)? {
                full.requests(&mut requests);
            }
        }
        Ok(requests.into_iter().collect())
    }

    /// PS-Sequence: every degree sequence planning this program can ask
    /// for: each occurrence of a rule hole, as it runs and in full, on every
    /// set of its variables.
    pub fn sequences(&self) -> record::Result<Vec<SequenceRequest>> {
        let mut requests = BTreeSet::new();
        for hole in 0..self.input.holes.len() {
            if let Some((model, _)) = self.model(hole)? {
                model.sequences(&mut requests);
            }
            if let Some((full, _)) = self.scoped(hole, Scope::Full)? {
                full.sequences(&mut requests);
            }
        }
        Ok(requests.into_iter().collect())
    }

    /// VP-Place subproblem: only the bindings after `prefix` contribute.
    /// This order is a component, not a standalone executable lowering.
    fn least(
        model: &Model<'_>,
        prefix: &[usize],
        rest: &[usize],
        truncated: &mut bool,
    ) -> Option<(f64, Vec<usize>)> {
        let mut rank = Shortlist {
            best: vec![],
            keep: 1,
            admit: |_: &[usize]| Some(()),
        };
        // Only choose a variable order here. Enumerate its physical
        // implementations after joining the two placement subproblems.
        *truncated |= Search::run(
            model,
            prefix,
            rest,
            0.0,
            ReadOrders::Preferred,
            BUDGET,
            &mut rank,
        )?;
        rank.best
            .into_iter()
            .next()
            .map(|best| (best.total, best.order))
    }

    /// VP-Place: visit late placements without materializing the product
    /// of the implementations before and after the changing occurrence.
    fn later(
        &self,
        hole: usize,
        scan: f64,
        truncated: &mut bool,
        mut offer: impl FnMut(&Planned, f64),
    ) -> record::Result<()> {
        let (Origin::Rule { seed: false, .. }, Some(prepared)) =
            (&self.input.holes[hole].origin, self.prepared[hole].as_ref())
        else {
            return Ok(());
        };
        let Some(reads) = prepared.occurrences() else {
            return Ok(());
        };
        let variables = |read: &super::Read| -> BTreeSet<String> {
            read.columns
                .iter()
                .filter_map(|column| column.variable.clone())
                .collect()
        };
        let Some(&(changing, delta)) = reads
            .iter()
            .find(|(_, read)| read.version == Version::Delta)
        else {
            return Ok(());
        };
        let held = variables(delta);
        let (Some(&rounds), Some(rows)) = (
            self.facts.get(&DegreeRequest::Rounds {
                relation: delta.logical_relation.clone(),
            }),
            self.rows(&delta.logical_relation),
        ) else {
            return Ok(());
        };
        let Some((whole, _)) = self.scoped(hole, Scope::Full)? else {
            return Ok(());
        };
        let others: Vec<&super::Read> = reads
            .iter()
            .filter(|(clause, _)| *clause != changing)
            .map(|(_, read)| *read)
            .collect();
        let mut remaining = BUDGET;
        for chosen in 1u32..1 << others.len() {
            let earlier: Vec<&super::Read> = others
                .iter()
                .enumerate()
                .filter(|(at, _)| chosen & (1 << at) != 0)
                .map(|(_, read)| *read)
                .collect();
            // The changing occurrence is read by a variable those before it bound.
            if !earlier
                .iter()
                .any(|read| variables(read).intersection(&held).next().is_some())
            {
                continue;
            }
            let clauses: BTreeSet<usize> =
                earlier.iter().map(|read| read.normalized_clause).collect();
            let Some((before, _)) = self.scoped(hole, Scope::Only(&clauses))? else {
                continue;
            };
            let first: Vec<usize> = (0..before.names.len())
                .filter(|variable| !before.holders[*variable].is_empty())
                .collect();
            let mut limited = false;
            let first = Self::least(&before, &[], &first, &mut limited);
            *truncated |= limited;
            let Some((once, first)) = first else { continue };
            // An occurrence outside the set whose variables those bound is
            // checked once a round for every binding they reach: a probe each.
            let bound: BTreeSet<&String> = first
                .iter()
                .map(|&variable| &before.names[variable])
                .collect();
            let checks = others
                .iter()
                .filter(|read| !earlier.iter().any(|held| std::ptr::eq(*held, **read)))
                .filter(|read| {
                    read.columns
                        .iter()
                        .filter_map(|column| column.variable.as_ref())
                        .all(|name| bound.contains(name))
                })
                .count();
            let Some((prefix, owners)) = before.evaluate(&first) else {
                continue;
            };
            let reached = prefix.bindings;
            let rest: Vec<usize> = (0..whole.names.len())
                .filter(|variable| !first.contains(variable))
                .collect();
            let after = Self::least(&whole, &first, &rest, &mut limited);
            *truncated |= limited;
            let Some((after, order)) = after else {
                continue;
            };
            let Some((_, after_owners)) = whole.evaluate(&order) else {
                continue;
            };
            let work =
                rounds * (once * scan + checks as f64 * reached) + after + rows * held.len() as f64;
            let Some(work) = enumerate::estimate(work) else {
                continue;
            };
            // Preferred placement merges the original whole-order sequence
            // after the pin. For the full relation, start the second descent
            // with the variables actually supplied before and at the pin.
            let supplied = match self.read_orders {
                ReadOrders::Preferred => 0,
                ReadOrders::All => whole
                    .names
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| bound.contains(name) || held.contains(*name))
                    .fold(0u64, |mask, (v, _)| mask | 1 << v),
            };
            let mut exhausted = false;
            let mut lowered = Vec::with_capacity(reads.len());
            let mut tail = Vec::new();
            before.implementations(&first, &owners, self.read_orders, |earlier_reads| {
                lowered.clear();
                lowered.extend_from_slice(earlier_reads);
                lowered.push(changing);
                let at_pin = lowered.len();
                whole.lowerings(
                    &order,
                    &after_owners,
                    supplied,
                    &mut tail,
                    &mut |later_reads| {
                        if self.read_orders == ReadOrders::All {
                            if remaining == 0 {
                                exhausted = true;
                                return false;
                            }
                            remaining -= 1;
                        }
                        lowered.truncate(at_pin);
                        for &clause in later_reads {
                            if !lowered.contains(&clause) {
                                lowered.push(clause);
                            }
                        }
                        if let Some(candidate) = prepared.ordered(&lowered) {
                            let read = before
                                .read
                                .borrow()
                                .iter()
                                .chain(whole.read.borrow().iter())
                                .cloned()
                                .collect::<BTreeSet<_>>()
                                .into_iter()
                                .collect();
                            let cascade =
                                whole
                                    .levels(&lowered)
                                    .and_then(|(levels, multiplicity, root)| {
                                        Some(Cascade {
                                            levels,
                                            multiplicity,
                                            frames: whole.sizes[root]?,
                                            rounds,
                                        })
                                    });
                            offer(
                                &Planned {
                                    order: order
                                        .iter()
                                        .map(|&variable| whole.names[variable].clone())
                                        .collect(),
                                    estimate: if rows > 0.0 { work / rows } else { work },
                                    candidate,
                                    truncated: limited,
                                    read,
                                    before: earlier.len(),
                                    cascade,
                                    factored: None,
                                },
                                work,
                            );
                        }
                        self.read_orders == ReadOrders::All
                    },
                )
            });
            if exhausted {
                *truncated = true;
                break;
            }
        }
        Ok(())
    }

    /// Plan the variable order of one rule hole: VP-Delta and VP-Cost,
    /// lowered by VP-Lower. `None` where a fact is missing, or the hole is
    /// no rule hole or has an introducing occurrence outside its prefix.
    pub fn plan(&self, hole: usize) -> record::Result<Option<Planned>> {
        Ok(self.search(hole, 1)?.into_iter().next())
    }

    /// VP-Index: the cheapest distinct feasible lowerings found within the
    /// order budget, by prefix work, before target-specific charges.
    pub fn plans(&self, hole: usize) -> record::Result<Vec<Planned>> {
        self.search(hole, ALTERNATIVES)
    }

    fn search(&self, hole: usize, keep: usize) -> record::Result<Vec<Planned>> {
        let Some((model, prepared)) = self.model(hole)? else {
            return Ok(Vec::new());
        };
        let mut rank = Shortlist {
            best: vec![],
            keep,
            admit: |clauses: &[usize]| prepared.ordered(clauses),
        };
        let Some(truncated) = Search::whole(&model, self.read_orders, &mut rank) else {
            return Ok(Vec::new());
        };
        Ok(rank
            .best
            .into_iter()
            .map(|entry| self.planned(&model, entry, truncated))
            .collect())
    }

    /// The rows of a relation a rule hole reads, where the evidence holds them.
    fn rows(&self, relation: &str) -> Option<f64> {
        self.facts
            .get(&whole(relation, *self.arity.get(relation)?))
            .copied()
    }

    /// VP-Index: the groups of an index of a relation on `key`, its
    /// distinct keys; the relation's rows where the evidence lacks them.
    fn groups(&self, relation: &str, key: &[usize]) -> Option<f64> {
        self.facts
            .get(&groups(relation, key.to_vec()))
            .copied()
            .or_else(|| self.rows(relation))
    }

    /// VP-Index: what a hole's VP-Cost is per: the rows of its changing
    /// relation over the run, each consumed once; one for a seed.
    fn weight(&self, hole: usize) -> record::Result<Option<f64>> {
        let Some((model, _)) = self.model(hole)? else {
            return Ok(None);
        };
        Ok(match model.changing {
            Some(changing) => self.rows(&model.occurrences[changing].rows.relation),
            None => Some(1.0),
        })
    }

    /// The valuation of a given variable order under the same lowering,
    /// with its VP-Cost: a hand order, for comparison. The changing
    /// occurrence's variables still come first; variables the order does
    /// not name follow.
    pub fn lower(&self, hole: usize, order: &[String]) -> record::Result<Option<Planned>> {
        Ok(self
            .lowerings(hole, order, ControlFlow::Break)?
            .break_value())
    }

    /// Visit admissible implementations of one supplied order, preferred
    /// first. `ReadOrders::All` may produce exponentially many; return
    /// `ControlFlow::Break` when the desired occurrence order is found.
    /// Unlike automatic planning this explicit traversal has no cutoff.
    pub fn lowerings<B>(
        &self,
        hole: usize,
        order: &[String],
        mut visit: impl FnMut(Planned) -> ControlFlow<B>,
    ) -> record::Result<ControlFlow<B>> {
        let Some((model, prepared)) = self.model(hole)? else {
            return Ok(ControlFlow::Continue(()));
        };
        let mut complete = model.root();
        for name in order {
            if let Ok(variable) = model.names.binary_search(name) {
                if !complete.contains(&variable) {
                    complete.push(variable);
                }
            }
        }
        complete.extend(
            (0..model.names.len())
                .filter(|variable| !complete.contains(variable))
                .collect::<Vec<_>>(),
        );
        let Some((prefix, owners)) = model.evaluate(&complete) else {
            return Ok(ControlFlow::Continue(()));
        };
        let mut result = ControlFlow::Continue(());
        model.implementations(&complete, &owners, self.read_orders, |reads| {
            let Some(witness) = prepared.ordered(reads) else {
                return true;
            };
            let ranked = Ranked {
                total: prefix.total,
                order: complete.clone(),
                lowering: reads.to_vec(),
                witness,
            };
            result = visit(self.planned(&model, ranked, false));
            result.is_continue()
        });
        Ok(result)
    }

    /// VP-Cost of the hole's recorded order: its variables in the order
    /// its reads introduce them, under the same lowering.
    pub fn recorded(&self, hole: usize) -> record::Result<Option<f64>> {
        let Some(prepared) = self.prepared[hole].as_ref() else {
            return Ok(None);
        };
        let order: Vec<String> = prepared
            .incumbent
            .steps
            .iter()
            .filter_map(|step| step.read.as_ref())
            .flat_map(|read| {
                read.columns
                    .iter()
                    .filter_map(|column| column.variable.clone())
            })
            .collect();
        Ok(self.lower(hole, &order)?.map(|planned| planned.estimate))
    }

    /// VP-Index and VP-Place: decide every rule hole for a target,
    /// heaviest first within a stratum, each charged for the grouped
    /// indexes the holes before it did not build at the target's declared
    /// charge.
    pub fn decide(&self, target: &str) -> record::Result<Vec<Option<Decided>>> {
        let group = self.group.get(target).copied();
        // VP-Place needs the target's price of a row read once a round. It
        // is a fact of the target: undeclared, there is none, and no order
        // that reads the changing occurrence late is weighed. Priced as one
        // binding it chose such orders for six DOOP rule versions, which
        // cost 1.1 s outside every rule on batik (0.51 s fixpoint tuned).
        let scan = self.scan.get(target).copied();
        let machine = self.partition.get(target).copied();
        let mut holes = Vec::new();
        for (hole, declared) in self.input.holes.iter().enumerate() {
            let Origin::Rule { stratum, .. } = &declared.origin else {
                continue;
            };
            // This minimum sets only the order in which holes are planned.
            let Some(cheapest) = self.plan(hole)? else {
                continue;
            };
            let weight = self.weight(hole)?;
            holes.push((
                *stratum,
                weight.map_or(0.0, |weight| weight * cheapest.estimate),
                hole,
                weight,
                cheapest,
            ));
        }
        holes.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then(right.1.total_cmp(&left.1))
                .then(left.2.cmp(&right.2))
        });
        let mut built: BTreeSet<IndexDemand> = BTreeSet::new();
        let mut decided = vec![None; self.input.holes.len()];
        for (_, _, hole, weight, cheapest) in holes {
            // A grouped index: keyed, and by less than the whole row.
            let grouped = |demand: &IndexDemand| {
                demand.version == IndexVersion::Full
                    && !demand.key.is_empty()
                    && self
                        .arity
                        .get(&demand.logical_relation)
                        .is_none_or(|arity| demand.key.len() < *arity)
            };
            let charge = |candidate: &Candidate| match group {
                Some(group) => candidate
                    .demands
                    .iter()
                    .filter(|demand| grouped(demand) && !built.contains(*demand))
                    .map(|demand| Some(group * self.groups(&demand.logical_relation, &demand.key)?))
                    .sum::<Option<f64>>(),
                None => Some(0.0),
            };
            let mut truncated = cheapest.truncated;
            let mut result = Decided {
                work: weight.and_then(|w| enumerate::estimate(w * cheapest.estimate)),
                order: cheapest,
                added: 0.0,
                weighed: 1,
                truncated,
                cuts: None,
                factor: None,
            };
            if let Some(weight) =
                weight.filter(|_| group.is_some() || machine.is_some() || scan.is_some())
            {
                let (model, prepared) = self.model(hole)?.expect("a planned rule");
                let root_only = target == "cpu-par";
                let ratio = machine
                    .filter(|_| !root_only)
                    .and_then(|_| self.factor_ratio(&model))
                    .map(|(_, r)| r);
                let price =
                    |candidate: &Candidate, cascade: Option<&Cascade>, ratio: Option<f64>| {
                        let parallel = machine.zip(cascade);
                        Price {
                            added: charge(candidate),
                            rounds: cascade.map_or(1.0, |c| c.rounds),
                            cuts: parallel.map(|(m, c)| cuts(m, root_only, c, None)),
                            factored: parallel
                                .filter(|_| ratio.is_some())
                                .map(|(m, c)| cuts(m, root_only, c, ratio)),
                        }
                    };
                let mut rank = Physical {
                    price: |lowering: &[usize]| {
                        let candidate = prepared.ordered(lowering)?;
                        let cascade = machine.and_then(|_| self.cascade(&model, lowering));
                        Some(price(&candidate, cascade.as_ref(), ratio))
                    },
                    cache: HashMap::new(),
                    weight,
                    ratio,
                    known_charges: group.is_none() || model.sizes.iter().all(Option::is_some),
                    comparison: Comparison::new(machine.map(|m| m.workers)),
                };
                // Without all required degrees or charges, retain the unpriced
                // prefix-work winner rather than mixing incomparable prices.
                result.work = None;
                if let Some(limited) = Search::whole(&model, self.read_orders, &mut rank) {
                    truncated |= limited;
                    if let Some(scan) = scan {
                        self.later(hole, scan, &mut truncated, |planned, work| {
                            let p = price(&planned.candidate, planned.cascade.as_ref(), None);
                            rank.comparison
                                .offer(&p, work, planned.estimate, false, || {
                                    Source::Later(Box::new(planned.clone()))
                                });
                        })?;
                    }
                    let weighed = rank.comparison.weighed;
                    if let Some(best) = rank.comparison.winner() {
                        let mut order = match best.source {
                            Source::Later(order) => *order,
                            Source::First { order, lowering } => {
                                let witness =
                                    prepared.ordered(&lowering).expect("validated lowering");
                                self.planned(
                                    &model,
                                    Ranked {
                                        order,
                                        lowering,
                                        total: best.prefix,
                                        witness,
                                    },
                                    limited,
                                )
                            }
                        };
                        let factor = if best.factored {
                            let f = order.factored.as_ref().expect("priced factor");
                            order.estimate = f.estimate;
                            order.cascade = f.cascade.clone();
                            Some(f.key.clone())
                        } else {
                            None
                        };
                        result = Decided {
                            order,
                            work: Some(best.work),
                            added: best.added,
                            weighed,
                            truncated,
                            cuts: best.cuts,
                            factor,
                        };
                    }
                }
            }
            result.truncated = truncated;
            built.extend(result.order.candidate.demands.iter().cloned());
            decided[hole] = Some(result);
        }
        Ok(decided)
    }

    /// The checked record these valuations address.
    pub fn input(&self) -> &'a PlannerInput {
        self.input
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // R(x,y) has one x, four y and four pairs. S(z) and T(w) are
    // independent. Multiple variable orders lower to the same clause order.
    #[test]
    fn shortlist_matches_feasible_permutations() {
        let mut facts = HashMap::new();
        let occurrences = ["R", "S", "T"]
            .into_iter()
            .enumerate()
            .map(|(clause, relation)| {
                facts.insert(groups(relation, vec![]), 1.0);
                facts.insert(groups(relation, vec![0]), (clause + 1) as f64);
                Occurrence {
                    clause,
                    rows: Selection {
                        relation: relation.into(),
                        fixed: vec![],
                    },
                    changing: false,
                    member: false,
                    columns: if clause == 0 {
                        vec![(0, 0), (1, 1)]
                    } else {
                        vec![(clause + 1, 0)]
                    },
                }
            })
            .collect();
        facts.insert(groups("R", vec![1]), 4.0);
        facts.insert(groups("R", vec![0, 1]), 4.0);
        let model = Model {
            occurrences,
            changing: None,
            names: ["x", "y", "z", "w"].map(String::from).to_vec(),
            holders: vec![vec![0], vec![0], vec![1], vec![2]],
            sizes: vec![Some(4.0), Some(2.0), Some(3.0)],
            facts: &facts,
            sequences: &HashMap::new(),
            expected: RefCell::default(),
            read: RefCell::default(),
        };
        // The cheapest lowering starts with R. Require z before either
        // other clause: that cheap but unusable order must not set a bound.
        let run = |keep, budget, require_z: bool| {
            let mut rank = Shortlist {
                best: vec![],
                keep,
                admit: |clauses: &[usize]| (!require_z || clauses[0] == 1).then_some(()),
            };
            let truncated = Search::run(
                &model,
                &[],
                &[0, 1, 2, 3],
                0.0,
                ReadOrders::Preferred,
                budget,
                &mut rank,
            )
            .unwrap();
            (rank.best, truncated)
        };
        // Independent oracle: enumerate all 24 permutations, multiply
        // degrees directly, then group by first occurrence and take minima.
        let mut permutations = Vec::new();
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if a == b || a == c || a == d || b == c || b == d || c == d {
                            continue;
                        }
                        let mut lowering = Vec::new();
                        let (mut bindings, mut total) = (1usize, 0usize);
                        for variable in order {
                            bindings *= [1, 4, 2, 3][variable];
                            total += bindings;
                            let clause = [0, 0, 1, 2][variable];
                            if !lowering.contains(&clause) {
                                lowering.push(clause);
                            }
                        }
                        permutations.push((order, lowering, total));
                    }
                }
            }
        }
        // The fixture's degrees are independent, so lexicographic degree
        // order reproduces DFS tie order without calling the optimizer.
        permutations.sort_by_key(|(order, _, _)| order.map(|i| [1, 4, 2, 3][i]));
        let mut proof = std::env::var_os("CQ_ROCQ_VARIABLES").map(|path| (path, String::from(
            "From Stdlib Require Import List.\nFrom Calculus Require Import VariableOrder.\nImport ListNotations.\n")));
        for require_z in [false, true] {
            let mut all = permutations
                .iter()
                .filter(|(_, clauses, _)| !require_z || clauses[0] == 1)
                .collect::<Vec<_>>();
            all.sort_by_key(|(_, _, total)| *total);
            let mut seen = BTreeSet::new();
            all.retain(|(_, clauses, _)| seen.insert(clauses));
            for keep in [1, 2, 3, ALTERNATIVES] {
                let (best, limited) = run(keep, BUDGET, require_z);
                assert!(!limited);
                assert_eq!(best.len(), all.len().min(keep));
                for (entry, (order, clauses, total)) in best.iter().zip(&all) {
                    assert_eq!(entry.order, *order);
                    assert_eq!(&entry.lowering, clauses);
                    assert_eq!(entry.total, *total as f64);
                    assert_eq!(model.evaluate(order).unwrap().0.total, entry.total);
                }
                if let Some((_, text)) = &mut proof {
                    let id = |xs: &[usize]| xs.iter().fold(0, |n, x| n * 3 + x);
                    let stream = permutations
                        .iter()
                        .map(|(_, xs, total)| {
                            if require_z && xs[0] != 1 {
                                "None".into()
                            } else {
                                format!("Some ({},{total})", id(xs))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(";");
                    let rows = best
                        .iter()
                        .map(|e| format!("({},{})", id(&e.lowering), e.total))
                        .collect::<Vec<_>>()
                        .join(";");
                    text.push_str(&format!("Example orders_{require_z}_{keep} : collect {keep} [] [{stream}] = [{rows}].\nProof. vm_compute. reflexivity. Qed.\n"));
                }
            }
        }
        if let Some((path, text)) = proof {
            std::fs::write(path, text).unwrap();
        }
        let (none, limited) = run(1, 1, true);
        assert!(none.is_empty() && limited);
        let (first, limited) = run(2, 1, false);
        assert!(limited);
        assert_eq!(first[0].order, [0, 2, 3, 1]);
        assert_eq!(first[0].total, 33.0);
        let (all, limited) = run(ALTERNATIVES, 24, false);
        assert!(!limited);
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn variable_coverage_respects_the_delta_and_connected_component() {
        // R(x) is the delta; S(x,y), T(y,w), U(z), V(x,a). Unit degrees
        // make the first holder the proposer. The component can be finished
        // in three ways; crossing to U before then is forbidden.
        let mut facts = HashMap::new();
        let columns: &[&[usize]] = &[&[0], &[0, 1], &[1, 2], &[3], &[0, 4]];
        let mut model = Model {
            occurrences: columns
                .iter()
                .enumerate()
                .map(|(clause, vars)| Occurrence {
                    clause,
                    rows: Selection {
                        relation: format!("R{clause}"),
                        fixed: vec![],
                    },
                    changing: clause == 0,
                    member: false,
                    columns: vars.iter().enumerate().map(|(i, &v)| (v, i)).collect(),
                })
                .collect(),
            changing: Some(0),
            names: ["x", "y", "w", "z", "a"].map(String::from).to_vec(),
            holders: vec![vec![0, 1], vec![1, 2], vec![2], vec![3], vec![4]],
            sizes: vec![Some(1.0); 5],
            facts: &HashMap::new(),
            sequences: &HashMap::new(),
            expected: RefCell::default(),
            read: RefCell::default(),
        };
        let mut requests = BTreeSet::new();
        model.requests(&mut requests);
        facts.extend(requests.into_iter().map(|request| (request, 1.0)));
        model.facts = &facts;
        struct Traces(Vec<Vec<usize>>);
        impl Ranking for Traces {
            fn prune(&self, _: f64) -> bool {
                false
            }
            fn offer(&mut self, order: &[usize], lowering: &[usize], _: Prefix) {
                assert_eq!(order, lowering);
                self.0.push(order.to_vec());
            }
        }
        let mut traces = Traces(vec![]);
        assert_eq!(
            Search::whole(&model, ReadOrders::Preferred, &mut traces),
            Some(false)
        );
        assert_eq!(
            traces.0,
            [[0, 1, 2, 4, 3], [0, 1, 4, 2, 3], [0, 4, 1, 2, 3]]
        );
        if let Some(path) = std::env::var_os("CQ_ROCQ_ENUMERATION") {
            let orders = format!("{:?}", traces.0).replace(',', ";");
            std::fs::write(path, format!("From Stdlib Require Import List.\nFrom Calculus Require VariableEnumeration.\nImport ListNotations.\nExample covered : VariableEnumeration.Examples.pinned = {orders}.\nProof. vm_compute. reflexivity. Qed.\n")).unwrap();
        }
        // A budget cutoff is not an exhaustion certificate.
        let mut limited = Traces(vec![]);
        assert_eq!(
            Search::run(
                &model,
                &[0],
                &[1, 2, 3, 4],
                1.0,
                ReadOrders::Preferred,
                2,
                &mut limited
            ),
            Some(true)
        );
        assert_eq!(limited.0, traces.0[..2]);
    }

    #[test]
    fn alternative_probes_share_the_delta_pin_and_consume_the_budget() {
        // R(x) is fixed; either S(x,y) or T(x,y) may introduce y.
        // Only T's index is already built. Equal logical degrees prefer S.
        let mut facts = HashMap::new();
        let mut model = Model {
            occurrences: (0..3)
                .map(|clause| Occurrence {
                    clause,
                    rows: Selection {
                        relation: format!("R{clause}"),
                        fixed: vec![],
                    },
                    changing: clause == 0,
                    member: false,
                    columns: if clause == 0 {
                        vec![(0, 0)]
                    } else {
                        vec![(0, 0), (1, 1)]
                    },
                })
                .collect(),
            changing: Some(0),
            names: vec!["x".into(), "y".into()],
            holders: vec![vec![0, 1, 2], vec![1, 2]],
            sizes: vec![Some(1.0); 3],
            facts: &HashMap::new(),
            sequences: &HashMap::new(),
            expected: RefCell::default(),
            read: RefCell::default(),
        };
        let mut requests = BTreeSet::new();
        model.requests(&mut requests);
        facts.extend(requests.into_iter().map(|r| (r, 1.0)));
        model.facts = &facts;
        for (mode, budget, truncated, expected) in [
            (ReadOrders::Preferred, 1, false, [0, 1]),
            (ReadOrders::All, 1, true, [0, 1]),
            (ReadOrders::All, 2, false, [0, 2]),
        ] {
            let mut rank = Physical {
                price: |reads: &[usize]| {
                    Some(Price {
                        added: Some(if reads[1] == 1 { 10.0 } else { 0.0 }),
                        rounds: 1.0,
                        cuts: None,
                        factored: None,
                    })
                },
                cache: HashMap::new(),
                weight: 1.0,
                ratio: None,
                known_charges: true,
                comparison: Comparison::new(None),
            };
            assert_eq!(
                Search::run(&model, &[0], &[1], 1.0, mode, budget, &mut rank),
                Some(truncated)
            );
            let best = rank.comparison.winner().unwrap();
            let Source::First { order, lowering } = best.source else {
                panic!("delta must be first")
            };
            assert_eq!(order, [0, 1]);
            assert_eq!(lowering, expected);
        }
        // An infeasible preferred occurrence cannot suppress a legal sibling.
        let mut rank = Shortlist {
            best: vec![],
            keep: 1,
            admit: |reads: &[usize]| (reads[1] == 2).then_some(()),
        };
        assert_eq!(
            Search::whole(&model, ReadOrders::All, &mut rank),
            Some(false)
        );
        assert_eq!(rank.best[0].lowering, [0, 2]);
    }

    #[test]
    fn physical_search_prices_orders_outside_the_prefix_shortlist() {
        // Four independent degrees. An ascending adjacent pair incurs one
        // new build; the descending order uses only already-built indexes.
        let mut facts = HashMap::new();
        let occurrences = (0..4)
            .map(|clause| {
                let relation = format!("R{clause}");
                facts.insert(groups(&relation, vec![]), 1.0);
                facts.insert(groups(&relation, vec![0]), (clause + 1) as f64);
                Occurrence {
                    clause,
                    rows: Selection {
                        relation,
                        fixed: vec![],
                    },
                    changing: false,
                    member: false,
                    columns: vec![(clause, 0)],
                }
            })
            .collect();
        let model = Model {
            occurrences,
            changing: None,
            names: ["a", "b", "c", "d"].map(String::from).to_vec(),
            holders: (0..4).map(|i| vec![i]).collect(),
            sizes: vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)],
            facts: &facts,
            sequences: &HashMap::new(),
            expected: RefCell::default(),
            read: RefCell::default(),
        };
        let mut shortlist = Shortlist {
            best: vec![],
            keep: ALTERNATIVES,
            admit: |_: &[usize]| Some(()),
        };
        assert_eq!(
            Search::whole(&model, ReadOrders::Preferred, &mut shortlist),
            Some(false)
        );
        assert!(
            shortlist
                .best
                .iter()
                .all(|entry| entry.order != [3, 2, 1, 0])
        );
        let mut proof = String::from(
            "From Stdlib Require Import List.\nFrom Calculus Require PhysicalCost.\nImport ListNotations.\n",
        );
        for fee in [0, 1, 10, 100] {
            let mut rank = Physical {
                price: |xs: &[usize]| {
                    Some(Price {
                        added: Some((xs.windows(2).filter(|w| w[0] < w[1]).count() * fee) as f64),
                        rounds: 1.0,
                        cuts: None,
                        factored: None,
                    })
                },
                cache: HashMap::new(),
                weight: 1.0,
                ratio: None,
                known_charges: true,
                comparison: Comparison::new(None),
            };
            assert_eq!(
                Search::whole(&model, ReadOrders::All, &mut rank),
                Some(false)
            );
            let best = rank.comparison.winner().unwrap();
            let Source::First { order, .. } = best.source else {
                panic!("no late reads")
            };
            // Exhaustive oracle in DFS order, including the secondary cost.
            let mut all = vec![];
            for a in 1..=4 {
                for b in 1..=4 {
                    for c in 1..=4 {
                        for d in 1..=4 {
                            if a == b || a == c || a == d || b == c || b == d || c == d {
                                continue;
                            }
                            let work = a + a * b + a * b * c + a * b * c * d;
                            let builds =
                                usize::from(a < b) + usize::from(b < c) + usize::from(c < d);
                            all.push((work + fee * builds, work, [a - 1, b - 1, c - 1, d - 1]));
                        }
                    }
                }
            }
            let expected = all.iter().min().unwrap();
            assert_eq!(
                (best.total, best.prefix, order.as_slice()),
                (expected.0 as f64, expected.1 as f64, expected.2.as_slice())
            );
            if fee == 100 {
                assert_eq!(order, [3, 2, 1, 0]);
            }
            if std::env::var_os("CQ_ROCQ_PHYSICAL").is_some() {
                let branches = all
                    .iter()
                    .map(|(total, work, xs)| format!("(Some {}, [({total},{work})])", xs[0] + 1))
                    .collect::<Vec<_>>()
                    .join(";");
                proof.push_str(&format!("Example prices_{fee} : fold_left (PhysicalCost.visit (@fst nat nat) (fun x y => Nat.ltb (snd x) (snd y))) [{branches}] None = Some ({},{}).\nProof. vm_compute. reflexivity. Qed.\n", best.total, best.prefix));
            }
        }
        if let Some(path) = std::env::var_os("CQ_ROCQ_PHYSICAL") {
            std::fs::write(path, proof).unwrap();
        }
    }

    #[test]
    fn physical_costs_must_be_comparable() {
        let price = |penalty: Option<f64>| Price {
            added: Some(0.0),
            rounds: 1.0,
            cuts: penalty.map(|span| skew::Cuts {
                at: vec![],
                span,
                overhead: 0.0,
            }),
            factored: None,
        };
        let mut rank = Comparison::new(Some(2.0));
        let source = |id| Source::First {
            order: vec![0],
            lowering: vec![id],
        };
        rank.offer(&price(Some(20.0)), 2.0, 2.0, false, || source(0));
        rank.offer(&price(Some(1.0)), 4.0, 4.0, false, || source(1));
        assert_eq!(rank.parallel.as_ref().unwrap().total, 3.0);
        rank.offer(&price(None), 10.0, 10.0, false, || source(2));
        let best = rank.winner().unwrap();
        assert_eq!(best.total, 2.0);
        assert!(matches!(best.source, Source::First { lowering, .. } if lowering == [0]));
        assert!(best.cuts.is_none());

        // Same lowering, different output cardinalities. The larger prefix
        // wins after factoring; caching a single order per lowering is wrong.
        let mut rank = Physical {
            price: |_: &[usize]| Some(price(None)),
            cache: HashMap::new(),
            weight: 1.0,
            ratio: Some(0.1),
            known_charges: true,
            comparison: Comparison::new(None),
        };
        rank.offer(
            &[0, 1],
            &[0],
            Prefix {
                total: 10.0,
                bindings: 9.0,
            },
        );
        assert!(!rank.prune(20.0));
        rank.offer(
            &[1, 0],
            &[0],
            Prefix {
                total: 20.0,
                bindings: 0.0,
            },
        );
        let best = rank.comparison.winner().unwrap();
        assert!(best.factored);
        assert_eq!((best.total, best.prefix), (2.0, 20.0));
    }

    #[test]
    fn shrinking_bindings_cannot_decrease_price() {
        let prefix = Prefix {
            bindings: 8.0,
            total: 10.0,
        };
        let reduced = prefix.extend(0.25).unwrap();
        assert_eq!((reduced.bindings, reduced.total), (2.0, 12.0));
        let zero = reduced.extend(0.0).unwrap();
        assert_eq!((zero.bindings, zero.total), (0.0, 12.0));
        for invalid in [-1.0, f64::INFINITY, f64::NAN] {
            assert!(zero.extend(invalid).is_none());
        }
        assert!(prefix.extend(f64::MAX).is_none());
        assert!(
            Prefix {
                bindings: f64::MAX,
                total: f64::MAX
            }
            .extend(1.0)
            .is_none()
        );
    }
}
