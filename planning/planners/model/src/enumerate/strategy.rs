use super::{
    BUDGET, Context, CostStep, ExportError, MemoWork, Move, Phase, Problem, Search, State, compare,
    estimate, prepend, record,
};

/// Choose how to explore one valuation problem. The traversal owns the legal
/// moves, their prices, the winning path and the coverage reported to callers.
/// A strategy can delegate to [`Dynamic`] or supply its own [`Visitor`].
pub trait Strategy {
    fn search(&self, search: Traversal<'_>) -> record::Result<()>;
}

/// Memoize the least suffix at each state, falling back to a greedy search
/// from the root if the state budget is exceeded.
#[derive(Clone, Copy, Debug)]
pub struct Dynamic {
    /// Counts distinct states, including the active stack. Zero means greedy.
    pub budget: usize,
}
impl Default for Dynamic {
    fn default() -> Self {
        Self { budget: BUDGET }
    }
}
impl Strategy for Dynamic {
    fn search(&self, search: Traversal<'_>) -> record::Result<()> {
        let answer = search.problem.optimize(search.work, self.budget);
        search.work.take_failure()?;
        *search.result = Some(answer);
        Ok(())
    }
}

/// A checked prefix including all newly ready checks and structural steps.
#[derive(Clone, Copy, Debug)]
pub struct Prefix<'a> {
    pub steps: &'a [CostStep],
    /// Right-associated total of this prefix's nonnegative charges.
    pub work: f64,
    /// Least total among complete valuations accepted so far, not the
    /// compiler's recorded incumbent.
    pub best: Option<f64>,
}

/// One legal next step. `read.partial` distinguishes projections; a partial
/// step with `introduces` is a bind, one without it is a lookup.
pub struct Choice {
    pub step: CostStep,
    /// Marginal work, before newly ready checks. An excluded or unpriced
    /// step cannot yield a priced completion and is never followed.
    pub work: Option<f64>,
    action: Move,
    next: Context,
    demanded: u64,
    position: Option<usize>,
}

/// Steer a depth-first search, with private state local to this traversal.
pub trait Visitor {
    /// Return distinct indices into `choices`, in visit order. Omitting a
    /// priced choice cuts its whole subtree and makes the search truncated.
    fn branches(&mut self, _prefix: Prefix<'_>, choices: &[Choice]) -> record::Result<Vec<usize>> {
        Ok((0..choices.len()).collect())
    }
    /// Whether to consider this priced completion. Rejecting even one makes
    /// the search truncated. The engine ranks accepted paths by checked work
    /// and breaks ties just as [`Dynamic`] does, independent of visit order.
    fn complete(&mut self, _prefix: Prefix<'_>) -> record::Result<bool> {
        Ok(true)
    }
}

type Outcome = (Search, Option<(Vec<CostStep>, f64)>);

/// A single-use search capability. No strategy can supply a schedule, price,
/// initial incumbent or assertion that the search was exhaustive.
pub struct Traversal<'a> {
    problem: &'a Problem,
    work: &'a mut dyn MemoWork,
    result: &'a mut Option<Outcome>,
}

pub(super) fn run(
    problem: &Problem,
    work: &mut dyn MemoWork,
    strategy: &dyn Strategy,
) -> record::Result<Outcome> {
    let mut result = None;
    strategy.search(Traversal {
        problem,
        work,
        result: &mut result,
    })?;
    // A discarded traversal (including a swallowed visitor error) is not a
    // successful search with no priced completion.
    result.ok_or_else(|| ExportError("strategy did not finish a valuation search".into()))
}

impl Traversal<'_> {
    /// The checked input's hole ID, available before choosing a strategy.
    pub fn hole(&self) -> usize {
        self.problem.hole
    }

    /// Visit at most `budget` states (including root and completions). With
    /// `prune`, skip a branch only when its prefix strictly exceeds the best
    /// accepted total. This cut preserves the minimum: adding a nonnegative
    /// suffix cannot decrease any rounded addition in the same right fold.
    /// Budget exhaustion with outstanding branches, or any visitor cut,
    /// yields [`Search::Truncated`], never a claim of optimality.
    pub fn depth_first(
        self,
        budget: usize,
        prune: bool,
        visitor: &mut dyn Visitor,
    ) -> record::Result<()> {
        let mut state = State::new(self.problem.specs.len());
        let mut walk = Walk {
            problem: self.problem,
            work: self.work,
            visitor,
            remaining: budget,
            prune,
            coverage: Search::Exact,
            charges: Vec::new(),
            best: None,
        };
        walk.visit(&mut state, Context::ROOT, 0, 0.0)?;
        let found = walk.best.map(|best| {
            self.problem.restore(&mut state, 0, 0);
            for (action, _) in best.sequence {
                self.problem.apply(&mut state, action);
            }
            (state.steps, best.work)
        });
        *self.result = Some((walk.coverage, found));
        Ok(())
    }
}

struct Walk<'a> {
    problem: &'a Problem,
    work: &'a mut dyn MemoWork,
    visitor: &'a mut dyn Visitor,
    remaining: usize,
    prune: bool,
    coverage: Search,
    charges: Vec<f64>,
    best: Option<Winner>,
}

struct Winner {
    work: f64,
    charges: Vec<f64>,
    sequence: Vec<(Move, Phase)>,
}

impl Winner {
    fn better(&self, problem: &Problem, state: &State, charges: &[f64], total: f64) -> bool {
        if total != self.work {
            return total < self.work;
        }
        // Prefix rounding can conceal a difference in suffix work. Compare
        // at the first divergent move, exactly where DP makes its choice.
        let Some(at) = state
            .sequence
            .iter()
            .zip(&self.sequence)
            .position(|(a, b)| a != b)
        else {
            return false;
        };
        let suffix = |costs: &[f64]| prepend(&costs[at..], 0.0).expect("finite nonnegative total");
        let shape =
            |step| problem.shape_with(step, |name| state.steps[at].bound_before.contains(name));
        compare(suffix(charges), suffix(&self.charges))
            .then_with(|| shape(state.sequence[at].0).cmp(&shape(self.sequence[at].0)))
            .is_lt()
    }
}

impl Walk<'_> {
    fn price(&mut self, steps: &[CostStep], demanded: &mut u64) -> record::Result<Option<f64>> {
        let charge = self.work.charge(steps, demanded);
        self.work.take_failure()?;
        charge
            .map(|value| {
                estimate(value).ok_or_else(|| ExportError("invalid valuation step price".into()))
            })
            .transpose()
    }

    fn total(&self, suffix: f64) -> record::Result<f64> {
        prepend(&self.charges, suffix).ok_or_else(|| ExportError("valuation price overflow".into()))
    }

    fn dominated(&self, work: f64) -> bool {
        self.prune && self.best.as_ref().is_some_and(|best| work > best.work)
    }

    fn visit(
        &mut self,
        state: &mut State,
        mut context: Context,
        mut demanded: u64,
        mut total: f64,
    ) -> record::Result<()> {
        if self.remaining == 0 {
            self.coverage = Search::Truncated;
            return Ok(());
        }
        self.remaining -= 1;
        let before = state.steps.len();
        if self.problem.drain(state, Some(&mut *self.work)) {
            self.work.take_failure()?;
            context.last = None;
            for at in before..state.steps.len() {
                let Some(cost) = self.price(&state.steps[..=at], &mut demanded)? else {
                    return Ok(());
                };
                self.charges.push(cost);
            }
            total = self.total(0.0)?;
            if self.dominated(total) {
                return Ok(());
            }
        }
        if self.problem.complete(state) {
            let prefix = Prefix {
                steps: &state.steps,
                work: total,
                best: self.best.as_ref().map(|best| best.work),
            };
            if !self.visitor.complete(prefix)? {
                self.coverage = Search::Truncated;
            } else if self
                .best
                .as_ref()
                .is_none_or(|held| held.better(self.problem, state, &self.charges, total))
            {
                let best = self.best.get_or_insert_with(|| Winner {
                    work: total,
                    charges: Vec::new(),
                    sequence: Vec::new(),
                });
                best.work = total;
                best.charges.clone_from(&self.charges);
                best.sequence.clone_from(&state.sequence);
            }
            return Ok(());
        }

        let moves = self.problem.moves(state, context);
        let mut choices = Vec::with_capacity(moves.len());
        for (action, next) in moves {
            let mut after = demanded;
            state.steps.push(self.problem.step(state, action));
            let work = self.price(&state.steps, &mut after)?;
            let step = state.steps.pop().expect("just pushed the successor");
            choices.push(Choice {
                step,
                work,
                action,
                next,
                demanded: after,
                position: None,
            });
        }
        let prefix = Prefix {
            steps: &state.steps,
            work: total,
            best: self.best.as_ref().map(|best| best.work),
        };
        for (position, at) in self
            .visitor
            .branches(prefix, &choices)?
            .into_iter()
            .enumerate()
        {
            let choice = choices
                .get_mut(at)
                .ok_or_else(|| ExportError(format!("unknown valuation choice {at}")))?;
            if choice.position.replace(position).is_some() {
                return Err(ExportError(format!("repeated valuation choice {at}")));
            }
        }
        choices.retain(|choice| {
            if choice.work.is_none() {
                return false;
            }
            if choice.position.is_some() {
                return true;
            }
            self.coverage = Search::Truncated;
            false
        });
        choices.sort_unstable_by_key(|choice| choice.position);
        let length = state.steps.len();
        let bindings = state.binding_order.len();
        for choice in choices {
            let charge = choice.work.expect("only priced choices retained");
            let total = self.total(charge)?;
            if self.dominated(total) {
                continue;
            }
            if self.remaining == 0 {
                self.coverage = Search::Truncated;
                break;
            }
            self.charges.push(charge);
            self.problem.advance(state, choice.action, choice.step);
            self.visit(state, choice.next, choice.demanded, total)?;
            self.problem.restore(state, length, bindings);
            self.charges.truncate(length);
        }
        Ok(())
    }
}
