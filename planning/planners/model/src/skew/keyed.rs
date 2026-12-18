//! Observed work at one *physical* key boundary. `Sequence` prices an
//! anonymous worst case. Here callers provide complete, keyed observations
//! after upstream filters. Only exact equality of scopes permits reuse.
//!
//! This is an offline statistic. A derived final relation is not a substitute
//! for its earlier delta, and work at this level does not include descendants.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::num::NonZeroUsize;

/// Include the dictionary/version in `input`, the full typed key projection
/// in `domain`, and the rule, pivot, physical order and level in `operator`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Scope {
    pub input: String,
    pub domain: String,
    pub query: String,
    pub operator: String,
    pub epoch: u64,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    IncompleteScope,
    Overflow,
    DifferentKeySpace,
}

/// Keep probed parents and matching children distinct. A billion rejected
/// probes might still be expensive. An empty range has no children to tile.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Work {
    pub probes: u128,
    pub children: u128,
}

#[derive(Debug)]
pub struct Profile<K> {
    scope: Scope,
    by_key: BTreeMap<K, Work>,
    total: Work,
}

/// Diagnostic concentration, under indivisible ownership of each key.
/// A high value does not establish that a particular GPU kernel is slow.
#[derive(Debug, Eq, PartialEq)]
pub struct Pressure {
    pub fair: u128,
    pub peak: u128,
    pub above_fair: usize,
    pub excess: u128,
}

/// Target child work covered by the source's top-k keys.
/// Bounds include all ways of resolving ties in the source's top k.
/// The target ideal is for the same number of selected keys.
#[derive(Debug, Eq, PartialEq)]
pub struct TopKCoverage {
    pub k: usize,
    pub min: u128,
    pub max: u128,
    pub ideal: u128,
}

impl<K: Ord> Profile<K> {
    /// One record is (key, number of visits, matching range length).
    /// Multiple records for one key contribute a *sum* of products. The
    /// length can depend on other bindings. Missing keys in this complete
    /// stream contribute zero. Never pass a truncated column histogram.
    pub fn observe(
        scope: Scope,
        observations: impl IntoIterator<Item = (K, u64, u64)>,
    ) -> Result<Self, Error> {
        if [&scope.input, &scope.domain, &scope.query, &scope.operator]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(Error::IncompleteScope);
        }
        let mut by_key = BTreeMap::<K, Work>::new();
        let mut total = Work::default();
        for (key, visits, length) in observations {
            let visits = u128::from(visits);
            let children = visits * u128::from(length);
            total.probes = total.probes.checked_add(visits).ok_or(Error::Overflow)?;
            total.children = total
                .children
                .checked_add(children)
                .ok_or(Error::Overflow)?;
            // Each partial sum is bounded by the checked nonnegative total.
            let w = by_key.entry(key).or_default();
            w.probes += visits;
            w.children += children;
        }
        Ok(Self {
            scope,
            by_key,
            total,
        })
    }

    pub fn total(&self) -> Work {
        self.total
    }

    /// Fail closed if the input, phase, query, owner or key definition changed.
    pub fn at(&self, scope: &Scope, key: &K) -> Option<Work> {
        (&self.scope == scope).then(|| self.by_key.get(key).copied().unwrap_or_default())
    }

    pub fn pressure(&self, workers: NonZeroUsize) -> Pressure {
        let fair = self.total.children.div_ceil(workers.get() as u128);
        let mut result = Pressure {
            fair,
            peak: 0,
            above_fair: 0,
            excess: 0,
        };
        for w in self.by_key.values() {
            result.peak = result.peak.max(w.children);
            result.above_fair += usize::from(w.children > fair);
            result.excess += w.children.saturating_sub(fair);
        }
        result
    }

    /// The limit is a shortlist budget. Only return it for its own scope.
    /// Prefer smaller keys at a tied cutoff for deterministic diagnostics.
    pub fn top(&self, scope: &Scope, k: usize) -> Option<Vec<(&K, Work)>> {
        if &self.scope != scope {
            return None;
        }
        let mut heap = BinaryHeap::new();
        for (key, w) in &self.by_key {
            if w.children == 0 {
                continue;
            }
            heap.push(Reverse((w.children, Reverse(key))));
            if heap.len() > k {
                heap.pop();
            }
        }
        Some(
            heap.into_sorted_vec()
                .into_iter()
                .map(|Reverse((_, Reverse(k)))| (k, self.by_key[k]))
                .collect(),
        )
    }

    /// Explicit cross-query diagnostic. Values are comparable only within
    /// one input dictionary and domain. Cap the common comparison budget by
    /// the smaller number of active keys. Coverage is not a dispatch plan.
    pub fn top_k_coverage(&self, target: &Self, budget: usize) -> Result<TopKCoverage, Error> {
        if self.scope.input != target.scope.input || self.scope.domain != target.scope.domain {
            return Err(Error::DifferentKeySpace);
        }
        let active = |p: &Self| p.by_key.values().filter(|w| w.children > 0).count();
        let k = budget.min(active(self)).min(active(target));
        let mut result = TopKCoverage {
            k,
            min: 0,
            max: 0,
            ideal: 0,
        };
        if k == 0 {
            return Ok(result);
        }
        let cutoff = self.top(&self.scope, k).unwrap()[k - 1].1.children;
        result.ideal = target
            .top(&target.scope, k)
            .unwrap()
            .iter()
            .map(|(_, w)| w.children)
            .sum();
        let left = k - self.by_key.values().filter(|w| w.children > cutoff).count();
        // A cutoff tier can contain millions of keys. Bound temporary
        // storage by the selection budget even when every degree is tied.
        let mut smallest = BinaryHeap::new();
        let mut largest = BinaryHeap::new();
        for (key, w) in &self.by_key {
            if w.children < cutoff {
                continue;
            }
            let mass = target.by_key.get(key).map_or(0, |v| v.children);
            if w.children == cutoff {
                smallest.push(mass);
                largest.push(Reverse(mass));
                if smallest.len() > left {
                    smallest.pop();
                    largest.pop();
                }
            } else {
                result.min += mass;
            }
        }
        result.max = result.min + largest.into_iter().map(|Reverse(n)| n).sum::<u128>();
        result.min += smallest.into_iter().sum::<u128>();
        Ok(result)
    }
}
