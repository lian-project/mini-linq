//! Exact valuation choices over the occurrences an order may name (every
//! positive atom of a rule, DL-OrderCrossing; the first positive prefix of a
//! plain query): each occurrence is expanded at once, looked up and expanded later, or bound one
//! variable at a time and expanded later. An atom order is the valuation
//! whose occurrences are all expanded at once.
//! Binding semantics come from the checked proof reference, never Rust syntax.
//!
//! [`Strategy`] searches the space without listing it. [`Dynamic`] uses
//! dynamic programming over states (PLANNING-REDESIGN, Search); custom
//! strategies can steer the same legal moves through [`Traversal`].
use std::collections::{BTreeMap, BTreeSet, HashMap};

use cq_lang_cq as cq;
use cq_lang_vo as vo;
use cq_syntax::symbol_name;

use super::{
    Candidate, CostStep, IndexDemand, IndexVersion, PartialReads, Read, ReadColumn, Search, Space,
};
use crate::record::{self, ClauseKind, ExportError, Hole, Origin, PlannerInput, Version, ViewScan};

mod strategy;
pub use strategy::{Choice, Dynamic, Prefix, Strategy, Traversal, Visitor};

/// Enumerate the complete source-prefix problem in an already checked compiler record
/// over the default [`Space`]. Production VO-Order remains the final check
/// when the caller adopts advice.
pub fn enumerate(input: &PlannerInput, hole: &Hole) -> record::Result<Vec<Candidate>> {
    enumerate_under(input, hole, Space::default())
}

/// [`enumerate`] over a declared space of valuations.
pub fn enumerate_under(
    input: &PlannerInput,
    hole: &Hole,
    space: Space,
) -> record::Result<Vec<Candidate>> {
    if !input.holes.iter().any(|record| record == hole) {
        return Err(ExportError(
            "enumeration hole is not part of the checked input".into(),
        ));
    }
    Ok(prepare(input, hole, space)?.all())
}

/// A hole's search problem and its checked incumbent.
pub(crate) struct Prepared {
    problem: Problem,
    /// The checked schedule as recorded, marked current.
    pub(crate) incumbent: Candidate,
    /// Whether some generated valuation is the incumbent.
    generated: bool,
    /// A negative-key helper's recorded canonical demands, which every
    /// valuation of it keeps.
    recorded: Option<BTreeSet<IndexDemand>>,
}

/// The cost entry point has already checked the complete input once.
pub(crate) fn prepare(input: &PlannerInput, hole: &Hole, space: Space) -> record::Result<Prepared> {
    let normal: cq::Program = syn::parse_str(&hole.normalized_cq)?;
    if hole.candidate_reference.steps.len() != normal.query.body.len()
        || hole.candidate_reference.clauses.len() != normal.query.body.len()
    {
        return Err(ExportError(
            "candidate reference must cover every normalized clause".into(),
        ));
    }
    let current = syn::parse::Parser::parse_str(
        |input: syn::parse::ParseStream| vo::Program::parse(input, &normal),
        &hole.checked_vo,
    )?;
    // Datalog order selectors can name any kept atom; only plain queries
    // restrict selectors to the first consecutive prefix of positive atoms.
    let prefix = if matches!(hole.origin, Origin::Rule { .. }) {
        None
    } else {
        let source: cq::Program = syn::parse_str(&hole.source_cq)?;
        Some(
            source
                .query
                .body
                .iter()
                .enumerate()
                .skip_while(|(_, item)| !matches!(item, cq::BodyItem::Positive { .. }))
                .take_while(|(_, item)| matches!(item, cq::BodyItem::Positive { .. }))
                .map(|(index, _)| index)
                .collect::<BTreeSet<_>>(),
        )
    };
    let fixed = fixed_columns(&normal.query.body);
    let mut specs = Vec::with_capacity(hole.candidate_reference.steps.len());
    for (clause, facts) in hole.candidate_reference.steps.iter().enumerate() {
        let item = &normal.query.body[clause];
        let read = if let cq::BodyItem::Positive { atom } = item {
            let occurrence = hole
                .occurrences
                .iter()
                .find(|record| record.normalized_path == [clause])
                .ok_or_else(|| ExportError(format!("clause {clause} has no source occurrence")))?;
            let declaration = normal
                .inputs()
                .find(|decl| symbol_name(&decl.name) == occurrence.input_relation)
                .ok_or_else(|| ExportError(format!("clause {clause} has no input declaration")))?;
            Some(Read {
                source_occurrence: *occurrence
                    .source_path
                    .first()
                    .ok_or_else(|| ExportError("missing source occurrence position".into()))?,
                normalized_clause: clause,
                logical_relation: occurrence.logical_relation.clone(),
                input_relation: occurrence.input_relation.clone(),
                version: occurrence.version,
                columns: atom
                    .args
                    .iter()
                    .zip(&declaration.columns)
                    .zip(&occurrence.columns)
                    .map(|((argument, column), &source_column)| ReadColumn {
                        source_column,
                        input_column: symbol_name(&column.name),
                        variable: cq_syntax::rust::variable(argument)
                            .map(symbol_name)
                            .filter(|name| !fixed.contains(name)),
                    })
                    .collect(),
                partial: false,
            })
        } else {
            None
        };
        // Read order, unlike the sorted provides set, determines bound-before order.
        let binding_order = match item {
            cq::BodyItem::Positive { atom } => atom.variables().map(symbol_name).collect(),
            cq::BodyItem::Block(_) => {
                let step: vo::Step = syn::parse_str(&facts.ir)?;
                let vo::Step::Block(block, _) = step else {
                    return Err(ExportError(
                        "block reference has no checked interface".into(),
                    ));
                };
                block
                    .source
                    .variables()
                    .map(|(_, name)| symbol_name(name))
                    .collect()
            }
            _ => facts
                .introduces
                .iter()
                .chain(&facts.provides)
                .cloned()
                .collect(),
        };
        let mut required = facts.required.clone();
        for name in &facts.domain_requires {
            if !required.contains(name) {
                required.push(name.clone());
            }
        }
        specs.push(Spec {
            kind: hole.candidate_reference.clauses[clause].kind.clone(),
            required,
            provides: facts.provides.clone(),
            binding_order,
            atom: facts.atom,
            structural_atom: facts.atom && facts.block_placement.as_deref() != Some("correlated"),
            prefix: read.as_ref().is_some_and(|read| {
                prefix
                    .as_ref()
                    .is_none_or(|prefix| prefix.contains(&read.source_occurrence))
            }),
            read,
        });
    }
    let mut unbounded = Vec::new();
    if hole
        .candidate_reference
        .steps
        .iter()
        .any(|step| !step.branches.is_empty())
    {
        unbounded.push("nested scope work is not finitely costed; retain the checked nested interfaces and incumbent".into());
    }
    // A single-read key comprehension has no lookup or bind to place, nor
    // has a view hole's fixed scan of its base (DL-ViewHole).
    let space = (!matches!(
        hole.origin,
        Origin::NegativeKey { .. } | Origin::View { .. }
    ))
    .then_some(space);
    // A variable of one clause only joins nothing: binding it ahead of its
    // expansion adds frames and enables no other read.
    let mut occurrences = BTreeMap::<&String, usize>::new();
    for spec in &specs {
        for name in spec
            .binding_order
            .iter()
            .chain(&spec.required)
            .collect::<BTreeSet<_>>()
        {
            *occurrences.entry(name).or_default() += 1;
        }
    }
    let joins = occurrences
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name.clone())
        .collect();
    let problem = Problem {
        hole: hole.id,
        specs,
        datalog: !matches!(hole.origin, Origin::Cq {}),
        unbounded,
        space,
        joins,
    };

    let mut incumbent = incumbent(&normal, hole, &current, &problem)?;
    // The incumbent is a generated valuation when its reads and
    // introductions are those of one; that valuation then stands for it.
    // Search only the moves that agree with it so far.
    let twin = {
        let agrees = |steps: &[CostStep]| {
            prefix_of(&introductions(steps), &introductions(&incumbent.steps))
                && prefix_of(&reads(steps), &reads(&incumbent.steps))
        };
        let mut found = Vec::new();
        problem.search(
            &mut State::new(problem.specs.len()),
            Context::ROOT,
            &agrees,
            &mut found,
        );
        found.into_iter().find(|candidate| {
            introductions(&candidate.steps) == introductions(&incumbent.steps)
                && reads(&candidate.steps) == reads(&incumbent.steps)
        })
    };
    let generated = twin.is_some();
    // A checked valuation the moves do not generate is still costed by the
    // same read certificates, step by step as recorded: one that orders its
    // ready checks otherwise, crosses two occurrences while a connected one
    // is pending, or reads in phases outside the declared space. Such a
    // schedule is what a body written in another order compiles to, and the
    // one a planned order most needs to be compared with.
    if let Some(twin) = twin {
        incumbent = Candidate {
            current: true,
            ..twin
        };
    }
    let recorded = match &hole.origin {
        Origin::NegativeKey { .. } => {
            // Auxiliary projections scan their recorded canonical provider and
            // apply filters afterwards. They cannot demand a new constant-key
            // index merely because a logical output bound fixes that column.
            let mut recorded = BTreeSet::new();
            for occurrence in &hole.occurrences {
                let layout = input
                    .layouts
                    .iter()
                    .find(|layout| layout.input_relation == occurrence.input_relation)
                    .ok_or_else(|| {
                        ExportError(
                            "negative-key source lacks its recorded canonical layout".into(),
                        )
                    })?;
                recorded.insert(layout_demand(occurrence.logical_relation.clone(), layout));
            }
            Some(recorded)
        }
        // DL-ViewHole: a view hole scans its base's delta, which needs no
        // index; a view load the base's canonical full layout. Neither
        // demands a key its slots or predicates fix.
        Origin::View { scan, .. } => Some(match scan {
            ViewScan::Delta { .. } => BTreeSet::new(),
            ViewScan::Load { layout } => {
                let scanned = input
                    .layouts
                    .iter()
                    .find(|recorded| recorded.version == Version::Full && recorded.index == *layout)
                    .ok_or_else(|| {
                        ExportError("view load lacks its recorded canonical layout".into())
                    })?;
                BTreeSet::from([layout_demand(scanned.logical_relation.clone(), scanned)])
            }
        }),
        Origin::Cq {} | Origin::Rule { .. } => None,
    };
    if let Some(recorded) = &recorded {
        incumbent.demands = recorded.clone();
    }
    Ok(Prepared {
        problem,
        incumbent,
        generated,
        recorded,
    })
}

/// The index of a recorded layout: its leading key columns, sorted.
fn layout_demand(logical_relation: String, layout: &record::Layout) -> IndexDemand {
    let mut key = layout.columns[..layout.key].to_vec();
    key.sort_unstable();
    IndexDemand {
        logical_relation,
        version: if layout.version == Version::Full {
            IndexVersion::Full
        } else {
            IndexVersion::Delta
        },
        key,
    }
}

/// The clauses of a valuation's introducing steps, in order.
fn introductions(steps: &[CostStep]) -> Vec<usize> {
    steps
        .iter()
        .filter(|step| step.introduces)
        .map(|step| step.clause)
        .collect()
}
/// The reads of a valuation: occurrence, retained columns, and whether the
/// read introduces.
fn reads(steps: &[CostStep]) -> Vec<(usize, Vec<usize>, bool)> {
    steps
        .iter()
        .filter_map(|step| {
            step.read.as_ref().map(|read| {
                (
                    step.clause,
                    read.columns
                        .iter()
                        .map(|column| column.source_column)
                        .collect::<Vec<_>>(),
                    step.introduces,
                )
            })
        })
        .collect()
}
fn prefix_of<T: PartialEq>(prefix: &[T], whole: &[T]) -> bool {
    prefix.len() <= whole.len() && whole[..prefix.len()] == *prefix
}

/// The index a read demands after earlier reads (`read_before`): none for a
/// delta root, which scans the supplied frontier, nor for an unkeyed CQ read.
pub(crate) fn demand(datalog: bool, read_before: bool, step: &CostStep) -> Option<IndexDemand> {
    let read = step.read.as_ref()?;
    let key: BTreeSet<_> = read
        .columns
        .iter()
        .filter(|column| {
            column
                .variable
                .as_ref()
                .is_none_or(|variable| step.bound_before.contains(variable))
        })
        .map(|column| column.source_column)
        .collect();
    let delta_root = !read_before && step.bound_before.is_empty() && read.version == Version::Delta;
    (!delta_root && (datalog || !key.is_empty())).then(|| IndexDemand {
        logical_relation: read.logical_relation.clone(),
        version: if read.version == Version::Full {
            IndexVersion::Full
        } else {
            IndexVersion::Delta
        },
        key: key.into_iter().collect(),
    })
}

/// The first source of a variable, including bindings by a projected read.
/// Later full reads must not overwrite the estimator's choice of column.
pub(crate) fn first_source(prefix: &[CostStep], variable: &str) -> Option<(usize, usize)> {
    prefix
        .iter()
        .filter_map(|step| step.read.as_ref())
        .find_map(|read| {
            read.columns
                .iter()
                .find(|column| column.variable.as_deref() == Some(variable))
                .map(|column| (read.normalized_clause, column.source_column))
        })
}

/// Memoized search requires equal keys to price every legal continuation
/// alike. First sources are listed in a fixed variable order.
pub(crate) trait MemoWork: Work {
    fn origins(&self, prefix: &[CostStep]) -> Vec<Option<(usize, usize)>>;
    /// Use the full ordered path instead of the shared state key.
    fn history_sensitive(&self) -> bool {
        false
    }
    /// A failed price must not reach a strategy as an unavailable one.
    fn take_failure(&mut self) -> record::Result<()> {
        Ok(())
    }
}

/// The work a search minimizes.
pub(crate) trait Work {
    /// Charge the last step of this nonempty prefix, recording first-use
    /// indexes. Missing estimates and excluded indexes have no price.
    fn charge(&mut self, steps: &[CostStep], demanded: &mut u64) -> Option<f64>;
    /// The estimated frames after `steps`, where the work has an estimate of
    /// them: what orders the ready checks of a state (RK-Checks).
    fn frames_after(&mut self, _steps: &[CostStep]) -> Option<f64> {
        None
    }
}

/// RK-Least: pairwise tolerances are not transitive. The incumbent's
/// adoption margin belongs after ranking, never in the order itself.
pub(crate) fn compare(left: f64, right: f64) -> std::cmp::Ordering {
    left.total_cmp(&right)
}

pub(crate) fn estimate(value: f64) -> Option<f64> {
    (value.is_finite() && value >= 0.0).then_some(if value == 0.0 { 0.0 } else { value })
}

/// Match the suffix recurrence exactly, including the parenthesization
/// of floating point additions. Charges are produced in forward order.
pub(crate) fn prepend(charges: &[f64], suffix: f64) -> Option<f64> {
    estimate(charges.iter().rfold(suffix, |rest, cost| cost + rest))
}

pub(crate) fn collect_charges(
    work: &mut (impl Work + ?Sized),
    steps: &[CostStep],
    from: usize,
    demanded: &mut u64,
    charges: &mut Vec<f64>,
) -> Option<()> {
    for at in from..steps.len() {
        charges.push(work.charge(&steps[..=at], demanded)?);
    }
    Some(())
}

/// What a move is, whatever the written order of the body and the names of
/// its variables: its kind, the relation and version it reads, which columns
/// of the read are bound, and the variable a bind takes. The clause comes
/// last: it decides only between moves alike in all of these.
type Shape<'a> = (u8, &'a str, bool, Vec<bool>, usize, usize);

/// The least-work valuation a search found.
pub(crate) struct Searched {
    pub(crate) candidate: Candidate,
    pub(crate) work: f64,
}

/// Above this many states the search turns greedy, as DuckDB leaves DPhyp
/// after 10,000 pairs (PLANNING-REDESIGN, Search).
const BUDGET: usize = 10_000;

impl Prepared {
    /// Every valuation of the declared space, with the incumbent marked or
    /// appended: the test oracle of [`Prepared::best`].
    pub(crate) fn all(&self) -> Vec<Candidate> {
        let mut candidates = Vec::new();
        self.problem.search(
            &mut State::new(self.problem.specs.len()),
            Context::ROOT,
            &|_| true,
            &mut candidates,
        );
        let matching = self
            .generated
            .then(|| {
                candidates.iter().position(|candidate| {
                    introductions(&candidate.steps) == introductions(&self.incumbent.steps)
                        && reads(&candidate.steps) == reads(&self.incumbent.steps)
                })
            })
            .flatten();
        match matching {
            Some(index) => candidates[index].current = true,
            None => candidates.push(self.incumbent.clone()),
        }
        if let Some(recorded) = &self.recorded {
            for candidate in &mut candidates {
                candidate.demands = recorded.clone();
            }
        }
        candidates
    }
    /// Every read of the hole as a full read: the occurrences an estimate
    /// needs facts of.
    pub(crate) fn reads(&self) -> impl Iterator<Item = &Read> {
        self.problem
            .specs
            .iter()
            .filter_map(|spec| spec.read.as_ref())
    }
    /// The valuation of least work found in the declared space, or among
    /// the atom orders alone.
    pub(crate) fn best(
        &self,
        work: &mut dyn MemoWork,
        atom_orders: bool,
        strategy: &dyn Strategy,
    ) -> record::Result<(Search, Option<Searched>)> {
        let narrowed;
        let problem = if atom_orders {
            narrowed = Problem {
                space: self.problem.space.map(|space| Space { phased: 0, ..space }),
                ..self.problem.clone()
            };
            &narrowed
        } else {
            &self.problem
        };
        let (search, found) = strategy::run(problem, work, strategy)?;
        Ok((
            search,
            found.map(|(steps, total)| {
                let mut candidate = problem.candidate(steps, false);
                if let Some(recorded) = &self.recorded {
                    candidate.demands = recorded.clone();
                }
                Searched {
                    candidate,
                    work: total,
                }
            }),
        ))
    }
    /// The least-work valuation among the greedy completions of each first
    /// move: one per root, for a work that is not a function of the reads
    /// placed alone, which the memoized search cannot minimize.
    pub(crate) fn rooted(&self, work: &mut dyn Work) -> Option<Searched> {
        let problem = Problem {
            space: self.problem.space.map(|space| Space { phased: 0, ..space }),
            ..self.problem.clone()
        };
        let roots = {
            let mut state = State::new(problem.specs.len());
            problem.drain::<dyn Work>(&mut state, None);
            problem.moves(&state, Context::ROOT).len()
        };
        let mut least: Option<(Vec<CostStep>, f64)> = None;
        for root in 0..roots {
            let Some(found) = problem.greedy(work, Some(root)) else {
                continue;
            };
            if least
                .as_ref()
                .is_none_or(|held| compare(found.1, held.1).is_lt())
            {
                least = Some(found);
            }
        }
        least.map(|(steps, total)| {
            let mut candidate = problem.candidate(steps, false);
            if let Some(recorded) = &self.recorded {
                candidate.demands = recorded.clone();
            }
            Searched {
                candidate,
                work: total,
            }
        })
    }
    /// The reorderable occurrences, each with its clause and full read: what
    /// a variable order plans. `None` where an occurrence no order names
    /// still introduces, which no variable order of the others reaches.
    pub(crate) fn occurrences(&self) -> Option<Vec<(usize, &Read)>> {
        let planned: BTreeSet<&String> = self
            .problem
            .specs
            .iter()
            .filter(|spec| spec.prefix)
            .flat_map(|spec| spec.binding_order.iter())
            .collect();
        let outside = self
            .problem
            .specs
            .iter()
            .filter(|spec| !spec.prefix && spec.read.is_some())
            .any(|spec| {
                spec.binding_order
                    .iter()
                    .any(|name| !planned.contains(name))
            });
        (!outside).then(|| {
            self.problem
                .specs
                .iter()
                .enumerate()
                .filter_map(|(clause, spec)| {
                    spec.read
                        .as_ref()
                        .filter(|_| spec.prefix)
                        .map(|read| (clause, read))
                })
                .collect()
        })
    }
    /// Source IDs are not normalized clause offsets. Reject unknown,
    /// repeated, missing or reordered occurrences, including ready checks.
    pub(crate) fn replay_order(&self, order: &[usize]) -> Option<Candidate> {
        let reads = self.occurrences()?;
        if order.len() != reads.len() {
            return None;
        }
        let clauses = order
            .iter()
            .map(|id| {
                reads
                    .iter()
                    .find(|(_, read)| read.source_occurrence == *id)
                    .map(|&(clause, _)| clause)
            })
            .collect::<Option<Vec<_>>>()?;
        self.ordered(&clauses)
            .filter(|candidate| candidate.order == order)
    }

    /// VP-Lower: the valuation that reads the given occurrences in full, in
    /// order; ready checks and completed occurrences drain after every
    /// read. Recheck readiness and equality connectivity on the actual
    /// full reads: the first scan can differ from the degree proposer.
    pub(crate) fn ordered(&self, clauses: &[usize]) -> Option<Candidate> {
        let mut candidate = self.problem.full_order(clauses)?;
        if let Some(recorded) = &self.recorded {
            candidate.demands = recorded.clone();
        }
        Some(candidate)
    }
}

/// Whether two valuations take the same reads and introductions.
pub(crate) fn same(left: &Candidate, right: &Candidate) -> bool {
    introductions(&left.steps) == introductions(&right.steps)
        && reads(&left.steps) == reads(&right.steps)
}

/// Only the relational IR supplies fixed-column facts. Disjunctions do not
/// imply either disjunct, and a nested scope cannot fix an outer variable.
fn fixed_columns(body: &cq::CommaList<cq::BodyItem>) -> BTreeSet<String> {
    use cq_syntax::constraint::{Comparison, Constraint, Term};
    use cq_syntax::equality::EqualityValue;
    fn constraint(value: &Constraint, fixed: &mut BTreeSet<String>) {
        match value {
            Constraint::Compare {
                left: Term::Variable(name),
                comparison: Comparison::Eq(_),
                right: Term::Closed(_) | Term::Literal(_),
            }
            | Constraint::Compare {
                right: Term::Variable(name),
                comparison: Comparison::Eq(_),
                left: Term::Closed(_) | Term::Literal(_),
            } => {
                fixed.insert(symbol_name(name));
            }
            Constraint::Or(branches) if branches.len() == 1 => {
                for value in &branches[0] {
                    constraint(value, fixed);
                }
            }
            _ => {}
        }
    }
    let mut fixed = BTreeSet::new();
    for item in body {
        match item {
            cq::BodyItem::Equality(value) if matches!(value.right, EqualityValue::Literal(_)) => {
                fixed.insert(symbol_name(&value.left));
            }
            cq::BodyItem::Constraint(value) => constraint(value, &mut fixed),
            _ => {}
        }
    }
    fixed
}

#[derive(Clone)]
struct Spec {
    kind: ClauseKind,
    required: Vec<String>,
    provides: Vec<String>,
    binding_order: Vec<String>,
    atom: bool,
    structural_atom: bool,
    prefix: bool,
    read: Option<Read>,
}
impl Spec {
    fn ready(&self, bound: &BTreeSet<String>) -> bool {
        self.required.iter().all(|name| bound.contains(name))
    }
    fn introduces(&self, bound: &BTreeSet<String>) -> bool {
        self.provides.iter().any(|name| !bound.contains(name))
    }
    fn connected(&self, bound: &BTreeSet<String>) -> bool {
        self.atom && self.provides.iter().any(|name| bound.contains(name))
    }
    // Replay.eligible: only a ready connected alternative blocks a cross
    // product. Enumeration shares one scan; replay needs it only on a miss.
    fn eligible(&self, bound: &BTreeSet<String>, has_connected: impl FnOnce() -> bool) -> bool {
        self.ready(bound) && (self.connected(bound) || !has_connected())
    }
    fn rank(&self, clause: usize) -> (bool, bool, usize) {
        (
            self.structural_atom,
            !matches!(self.kind, ClauseKind::Constraint | ClauseKind::Negation),
            self.read
                .as_ref()
                .map_or(clause, |read| read.source_occurrence),
        )
    }
    /// The occurrence's variables not yet bound, in read order.
    fn unbound<'a>(&'a self, bound: &BTreeSet<String>) -> Vec<&'a String> {
        let mut seen = BTreeSet::new();
        self.binding_order
            .iter()
            .filter(|name| !bound.contains(*name) && seen.insert(*name))
            .collect()
    }
}
/// What has been read of an occurrence that is not yet expanded.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Phase {
    Untouched,
    Looked,
    Binding,
}
/// One move from a state: expand, look up, or bind the `at`th variable of
/// the occurrence's binding order.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Move {
    Place(usize),
    Lookup(usize),
    Bind(usize, usize),
}
impl Move {
    fn clause(self) -> usize {
        match self {
            Self::Place(i) | Self::Lookup(i) | Self::Bind(i, _) => i,
        }
    }
}
/// What the move rules look back on. `last` is the occurrence the
/// immediately preceding move read in part: reading it again at once is
/// dominated by its expansion alone. `fresh` is the binding count before the
/// last introducing move, and `floor` the last occurrence looked up since,
/// which orders the lookups of one choice point.
#[derive(Clone, Copy)]
struct Context {
    last: Option<usize>,
    fresh: usize,
    floor: Option<usize>,
}
impl Context {
    const ROOT: Self = Self {
        last: None,
        fresh: 0,
        floor: None,
    };
}
/// Everything that decides a state's estimate and the moves it allows.
#[derive(PartialEq, Eq, Hash)]
enum Key {
    History {
        sequence: Vec<(Move, Phase)>,
        demanded: u64,
    },
    Shared {
        pending: Vec<bool>,
        phase: Vec<Phase>,
        bound: Vec<String>,
        /// Retained columns of each occurrence read in part and not yet expanded.
        retained: Vec<(usize, Vec<usize>)>,
        origins: Vec<Option<(usize, usize)>>,
        last: Option<usize>,
        floor: Option<usize>,
        fresh: Vec<String>,
        demanded: u64,
    },
}
/// The search left its budget.
struct Exceeded;
struct Memo {
    entries: HashMap<Key, Option<(f64, Option<usize>)>>,
    /// Reserve each miss before descending. Counting only finished entries
    /// misses the entire active stack; hits consume no additional budget.
    remaining: usize,
    /// Forced steps from active ancestors, in forward order.
    forced: Vec<f64>,
}
impl Memo {
    fn new(remaining: usize) -> Self {
        Self {
            entries: HashMap::new(),
            remaining,
            forced: Vec::new(),
        }
    }
}
#[derive(Clone)]
struct Problem {
    hole: usize,
    specs: Vec<Spec>,
    datalog: bool,
    unbounded: Vec<String>,
    /// The declared space; `None` generates expansions only.
    space: Option<Space>,
    /// Variables of more than one clause.
    joins: BTreeSet<String>,
}
struct State {
    /// Occurrences and other clauses not yet placed in full.
    pending: Vec<bool>,
    phase: Vec<Phase>,
    bound: BTreeSet<String>,
    binding_order: Vec<String>,
    /// Include the variable of a bind: two projections of the same clause
    /// need not leave the same history, even after both are expanded.
    sequence: Vec<(Move, Phase)>,
    /// Occurrences read in phases so far.
    phased: usize,
    steps: Vec<CostStep>,
}
impl State {
    fn new(count: usize) -> Self {
        Self {
            pending: vec![true; count],
            phase: vec![Phase::Untouched; count],
            bound: BTreeSet::new(),
            binding_order: Vec::new(),
            sequence: Vec::with_capacity(count),
            phased: 0,
            steps: Vec::with_capacity(count),
        }
    }
}
impl Problem {
    /// Read or evaluate the clause in full.
    fn place(&self, state: &mut State, clause: usize) {
        self.apply(state, Move::Place(clause));
    }
    /// The exact successor read, before any checks it makes ready.
    fn step(&self, state: &State, choice: Move) -> CostStep {
        let clause = choice.clause();
        let spec = &self.specs[clause];
        let variable = match choice {
            Move::Place(_) => {
                return CostStep {
                    clause,
                    kind: spec.kind.clone(),
                    read: spec.read.clone(),
                    required: spec.required.clone(),
                    provides: spec.provides.clone(),
                    bound_before: state.binding_order.clone(),
                    introduces: spec.introduces(&state.bound),
                };
            }
            Move::Lookup(_) => None,
            Move::Bind(_, at) => Some(spec.binding_order[at].as_str()),
        };
        // A partial read retains bound variables and, for a bind, `variable`.
        let full = spec.read.as_ref().expect("positive occurrence");
        let columns: Vec<_> = full
            .columns
            .iter()
            .filter(|column| {
                column.variable.as_ref().is_none_or(|name| {
                    state.bound.contains(name) || Some(name.as_str()) == variable
                })
            })
            .cloned()
            .collect();
        let provides: BTreeSet<_> = columns
            .iter()
            .filter_map(|column| column.variable.clone())
            .collect();
        let read = Read {
            source_occurrence: full.source_occurrence,
            normalized_clause: clause,
            logical_relation: full.logical_relation.clone(),
            input_relation: full.input_relation.clone(),
            version: full.version,
            columns,
            partial: true,
        };
        CostStep {
            clause,
            kind: spec.kind.clone(),
            read: Some(read),
            required: spec.required.clone(),
            provides: provides.into_iter().collect(),
            bound_before: state.binding_order.clone(),
            introduces: variable.is_some(),
        }
    }
    fn advance(&self, state: &mut State, choice: Move, step: CostStep) {
        let clause = choice.clause();
        let variables = &self.specs[clause].binding_order;
        state.steps.push(step);
        state.sequence.push((choice, state.phase[clause]));
        let introduced = match choice {
            Move::Place(_) => {
                state.pending[clause] = false;
                variables.as_slice()
            }
            Move::Lookup(_) | Move::Bind(_, _) => {
                if state.phase[clause] == Phase::Untouched {
                    state.phased += 1;
                }
                if let Move::Bind(_, at) = choice {
                    state.phase[clause] = Phase::Binding;
                    &variables[at..=at]
                } else {
                    state.phase[clause] = Phase::Looked;
                    return;
                }
            }
        };
        for name in introduced {
            if state.bound.insert(name.clone()) {
                state.binding_order.push(name.clone());
            }
        }
    }
    fn restore(&self, state: &mut State, length: usize, bindings: usize) {
        for (choice, phase) in state.sequence.drain(length..).rev() {
            let clause = choice.clause();
            if matches!(choice, Move::Place(_)) {
                state.pending[clause] = true;
            } else if phase == Phase::Untouched {
                state.phased -= 1;
            }
            state.phase[clause] = phase;
        }
        for name in state.binding_order.drain(bindings..) {
            state.bound.remove(&name);
        }
        state.steps.truncate(length);
    }
    fn shape(&self, state: &State, step: Move) -> Shape<'_> {
        self.shape_with(step, |name| state.bound.contains(name))
    }
    fn shape_with(&self, step: Move, bound: impl Fn(&String) -> bool) -> Shape<'_> {
        let (kind, clause, taken) = match step {
            Move::Place(clause) => (0, clause, 0),
            Move::Lookup(clause) => (1, clause, 0),
            Move::Bind(clause, at) => (2, clause, at),
        };
        let (relation, delta, bound) =
            self.specs[clause]
                .read
                .as_ref()
                .map_or(("", false, Vec::new()), |read| {
                    (
                        read.logical_relation.as_str(),
                        read.version == Version::Delta,
                        read.columns
                            .iter()
                            .map(|column| column.variable.as_ref().is_none_or(&bound))
                            .collect(),
                    )
                });
        (kind, relation, delta, bound, taken, clause)
    }
    /// RK-Least: whether the move `left` of estimate `left.0` is chosen over
    /// `right` in `state`: the lesser estimate, then the lesser shape.
    fn precedes(&self, state: &State, left: (f64, Move), right: (f64, Move)) -> bool {
        compare(left.0, right.0)
            .then_with(|| self.shape(state, left.1).cmp(&self.shape(state, right.1)))
            .is_lt()
    }
    /// Place ready checks before every introduction (I2), and structural
    /// non-atoms in order. Whether anything was placed.
    /// RK-Checks: among the ready checks of one class, the next is the one
    /// that leaves the fewest estimated frames, so that the checks after it
    /// see fewer; the written position decides only among equals and where
    /// `work` estimates no frames.
    fn drain<W: Work + ?Sized>(&self, state: &mut State, mut work: Option<&mut W>) -> bool {
        let mut placed = false;
        loop {
            // I2 is global, including nonintroducing atoms beyond a barrier.
            // This deterministic eager predicate placement removes factorial filter equivalents.
            let ready: Vec<usize> = self
                .specs
                .iter()
                .enumerate()
                .filter(|(clause, spec)| {
                    state.pending[*clause]
                        && spec.ready(&state.bound)
                        && !spec.introduces(&state.bound)
                })
                .map(|(clause, _)| clause)
                .collect();
            let mut filter: Option<((bool, bool), f64, Shape<'_>)> = None;
            for &clause in &ready {
                let (structural, kind, _) = self.specs[clause].rank(clause);
                let shape = self.shape(state, Move::Place(clause));
                let frames = match work.as_deref_mut() {
                    Some(work) if ready.len() > 1 => {
                        let (length, bindings) = (state.sequence.len(), state.binding_order.len());
                        self.place(state, clause);
                        let frames = work.frames_after(&state.steps);
                        self.restore(state, length, bindings);
                        frames.unwrap_or(f64::INFINITY)
                    }
                    _ => f64::INFINITY,
                };
                let better = filter.as_ref().is_none_or(|(class, least, held)| {
                    (structural, kind)
                        .cmp(class)
                        .then(compare(frames, *least))
                        .then_with(|| shape.cmp(held))
                        .is_lt()
                });
                if better {
                    filter = Some(((structural, kind), frames, shape));
                }
            }
            let filter = filter.map(|(_, _, shape)| shape.5);
            // A check between a bind and its expansion prunes bound values
            // first, so the expansion no longer follows the bind at once.
            if let Some(clause) = filter {
                self.place(state, clause);
                placed = true;
                continue;
            }
            // Preserve structural priority of introducing Rust bindings/blocks.
            let opaque = self
                .specs
                .iter()
                .enumerate()
                .filter(|(clause, spec)| {
                    state.pending[*clause] && !spec.structural_atom && spec.ready(&state.bound)
                })
                .min_by_key(|(clause, spec)| spec.rank(*clause))
                .map(|(clause, _)| clause);
            if let Some(clause) = opaque {
                self.place(state, clause);
                placed = true;
                continue;
            }
            return placed;
        }
    }
    fn complete(&self, state: &State) -> bool {
        state.pending.iter().all(|pending| !pending)
    }
    // VO-Order I3 for the equality-key fragment. After eager predicate placement every
    // remaining ready atom introduces at least one variable.
    fn has_connected(&self, state: &State) -> bool {
        self.specs.iter().enumerate().any(|(clause, spec)| {
            state.pending[clause] && spec.ready(&state.bound) && spec.connected(&state.bound)
        })
    }
    // Replay.exact_replay for positive full reads. The hints are normalized
    // clause IDs from this problem, not source positions. In that fragment
    // drain(None) takes ready checks in shape order: relation, version,
    // arity (every column bound), then clause. It never consumes a hint.
    fn full_order(&self, hints: &[usize]) -> Option<Candidate> {
        let mut state = State::new(self.specs.len());
        self.drain::<dyn Work>(&mut state, None);
        for &clause in hints {
            // Replay.pull ignores checks already drained or reads already placed.
            if !state.pending[clause] {
                continue;
            }
            if !self.specs[clause].eligible(&state.bound, || self.has_connected(&state)) {
                return None;
            }
            self.place(&mut state, clause);
            self.drain::<dyn Work>(&mut state, None);
        }
        if !self.complete(&state) {
            return None;
        }
        Some(self.candidate(state.steps, false))
    }
    /// The moves of a drained, incomplete state, each with the context it
    /// leaves.
    fn moves(&self, state: &State, context: Context) -> Vec<(Move, Context)> {
        let mut moves = Vec::new();
        let prefix_pending = self
            .specs
            .iter()
            .enumerate()
            .any(|(clause, spec)| state.pending[clause] && spec.prefix);
        let connected = self.has_connected(state);
        let eligible = |clause: usize, spec: &Spec| {
            state.pending[clause]
                && (!prefix_pending || spec.prefix)
                && spec.eligible(&state.bound, || connected)
        };
        let choices: Vec<_> = self
            .specs
            .iter()
            .enumerate()
            .filter(|(clause, spec)| eligible(*clause, spec))
            .map(|(clause, _)| clause)
            .collect();
        let bound = state.binding_order.len();
        // Only the occurrences an order names are choices. The others keep
        // the structural choice.
        for clause in choices
            .into_iter()
            .take(if prefix_pending { usize::MAX } else { 1 })
        {
            if context.last == Some(clause) {
                continue;
            }
            moves.push((
                Move::Place(clause),
                Context {
                    last: None,
                    fresh: bound,
                    floor: None,
                },
            ));
        }
        if let (true, Some(space)) = (prefix_pending, self.space) {
            for (clause, spec) in self.specs.iter().enumerate() {
                if !spec.prefix
                    || spec.read.is_none()
                    || !state.pending[clause]
                    || !spec.ready(&state.bound)
                {
                    continue;
                }
                // An occurrence enters its phases only within the bound.
                if state.phase[clause] == Phase::Untouched && state.phased >= space.phased {
                    continue;
                }
                let unbound = spec.unbound(&state.bound);
                // lookup(o): pushed down to the choice point where its key
                // first holds a variable of the last introduction.
                let keyed = spec.binding_order.iter().any(|name| {
                    state
                        .binding_order
                        .iter()
                        .position(|placed| placed == name)
                        .is_some_and(|at| at >= context.fresh)
                });
                if state.phase[clause] == Phase::Untouched
                    && !unbound.is_empty()
                    && keyed
                    && context.floor.is_none_or(|floor| clause > floor)
                {
                    moves.push((
                        Move::Lookup(clause),
                        Context {
                            last: Some(clause),
                            fresh: context.fresh,
                            floor: Some(clause),
                        },
                    ));
                }
                // bind(o, x): under `rows` it visits the rows expand(o)
                // visits and adds a read, so only `distinct` generates it.
                if space.partial_reads == PartialReads::Distinct
                    && state.phase[clause] != Phase::Looked
                    && unbound.len() >= 2
                    && context.last != Some(clause)
                    && (!connected || spec.connected(&state.bound))
                {
                    for name in unbound.iter().filter(|name| self.joins.contains(**name)) {
                        let at = spec
                            .binding_order
                            .iter()
                            .position(|variable| variable == *name)
                            .expect("an unbound variable of the occurrence");
                        moves.push((
                            Move::Bind(clause, at),
                            Context {
                                last: Some(clause),
                                fresh: bound,
                                floor: None,
                            },
                        ));
                    }
                }
            }
        }
        moves
    }
    fn apply(&self, state: &mut State, choice: Move) {
        let step = self.step(state, choice);
        self.advance(state, choice, step);
    }
    /// Every valuation whose every prefix `keep` accepts.
    fn search(
        &self,
        state: &mut State,
        mut context: Context,
        keep: &dyn Fn(&[CostStep]) -> bool,
        result: &mut Vec<Candidate>,
    ) {
        let start = state.sequence.len();
        let bindings = state.binding_order.len();
        if self.drain::<dyn Work>(state, None) {
            context.last = None;
        }
        if keep(&state.steps) {
            if self.complete(state) {
                result.push(self.candidate(state.steps.clone(), false));
            } else {
                for (step, next) in self.moves(state, context) {
                    let length = state.sequence.len();
                    let bound = state.binding_order.len();
                    self.apply(state, step);
                    if keep(&state.steps) {
                        self.search(state, next, keep, result);
                    }
                    self.restore(state, length, bound);
                }
            }
        }
        self.restore(state, start, bindings);
    }
    fn key(&self, state: &State, context: Context, demanded: u64, work: &dyn MemoWork) -> Key {
        if work.history_sensitive() {
            return Key::History {
                sequence: state.sequence.clone(),
                demanded,
            };
        }
        let retained = (0..self.specs.len())
            .filter(|&clause| state.pending[clause] && state.phase[clause] != Phase::Untouched)
            .map(|clause| {
                (
                    clause,
                    state
                        .steps
                        .iter()
                        .rev()
                        .find_map(|step| {
                            step.read
                                .as_ref()
                                .filter(|read| read.normalized_clause == clause)
                        })
                        .map(|read| {
                            read.columns
                                .iter()
                                .map(|column| column.source_column)
                                .collect()
                        })
                        .unwrap_or_default(),
                )
            })
            .collect();
        let mut bound: Vec<String> = state.bound.iter().cloned().collect();
        bound.sort_unstable();
        let mut fresh =
            state.binding_order[context.fresh.min(state.binding_order.len())..].to_vec();
        fresh.sort_unstable();
        Key::Shared {
            pending: state.pending.clone(),
            phase: state.phase.clone(),
            bound,
            retained,
            origins: work.origins(&state.steps),
            last: context.last,
            floor: context.floor,
            fresh,
            demanded,
        }
    }
    fn optimize(
        &self,
        work: &mut dyn MemoWork,
        budget: usize,
    ) -> (Search, Option<(Vec<CostStep>, f64)>) {
        let mut memo = Memo::new(budget);
        match self.memoized(
            &mut State::new(self.specs.len()),
            Context::ROOT,
            0,
            work,
            &mut memo,
        ) {
            Ok(Some(total)) => (
                Search::Exact,
                self.replay(work, &memo).map(|steps| (steps, total)),
            ),
            Ok(None) => (Search::Exact, None),
            Err(Exceeded) => (Search::Greedy, self.greedy(work, None)),
        }
    }
    /// The least work from `state` to a complete valuation, memoized per
    /// state: Selinger's recursion over left-deep move sequences.
    fn memoized(
        &self,
        state: &mut State,
        mut context: Context,
        demanded: u64,
        work: &mut dyn MemoWork,
        memo: &mut Memo,
    ) -> Result<Option<f64>, Exceeded> {
        let key = self.key(state, context, demanded, work);
        if let Some(known) = memo.entries.get(&key) {
            return Ok(known.map(|(total, _)| total));
        }
        memo.remaining = memo.remaining.checked_sub(1).ok_or(Exceeded)?;
        let start = state.sequence.len();
        let bindings = state.binding_order.len();
        let before = state.steps.len();
        if self.drain(state, Some(&mut *work)) {
            context.last = None;
        }
        let mut demanded = demanded;
        let mark = memo.forced.len();
        let result =
            match collect_charges(work, &state.steps, before, &mut demanded, &mut memo.forced) {
                None => Ok(None),
                Some(()) if self.complete(state) => Ok(Some((0.0, None))),
                Some(()) => {
                    let mut best: Option<(f64, usize, Move)> = None;
                    let mut outcome = Ok(());
                    for (at, (step, next)) in self.moves(state, context).into_iter().enumerate() {
                        let length = state.sequence.len();
                        let bound = state.binding_order.len();
                        self.apply(state, step);
                        let mut after = demanded;
                        let mut found = None;
                        if let Some(cost) = work.charge(&state.steps, &mut after) {
                            match self.memoized(state, next, after, work, memo) {
                                Ok(rest) => found = rest.and_then(|rest| estimate(cost + rest)),
                                Err(exceeded) => outcome = Err(exceeded),
                            }
                        }
                        self.restore(state, length, bound);
                        if outcome.is_err() {
                            break;
                        }
                        let Some(total) = found else {
                            continue;
                        };
                        if best.is_none_or(|(least, _, held)| {
                            self.precedes(state, (total, step), (least, held))
                        }) {
                            best = Some((total, at, step));
                        }
                    }
                    outcome.map(|()| best.map(|(total, at, _)| (total, Some(at))))
                }
            };
        self.restore(state, start, bindings);
        let result = result.map(|answer| {
            answer
                .and_then(|(rest, at)| prepend(&memo.forced[mark..], rest).map(|total| (total, at)))
        });
        memo.forced.truncate(mark);
        let result = result?;
        memo.entries.insert(key, result);
        Ok(result.map(|(total, _)| total))
    }
    /// Reconstruct steps and demand bits. The root already holds the price.
    fn replay(&self, work: &mut dyn MemoWork, memo: &Memo) -> Option<Vec<CostStep>> {
        let mut state = State::new(self.specs.len());
        let mut context = Context::ROOT;
        let mut demanded = 0;
        loop {
            let key = self.key(&state, context, demanded, work);
            let (_, choice) = (*memo.entries.get(&key)?)?;
            let before = state.steps.len();
            if self.drain(&mut state, Some(&mut *work)) {
                context.last = None;
            }
            let Some(at) = choice else {
                return Some(state.steps);
            };
            let (step, next) = self.moves(&state, context).into_iter().nth(at)?;
            self.apply(&mut state, step);
            for at in before..state.steps.len() {
                work.charge(&state.steps[..=at], &mut demanded)?;
            }
            context = next;
        }
    }
    /// Past the budget: the move of least work from each state (GOO). With
    /// `first`, the first move is that one of the root state's moves.
    fn greedy(
        &self,
        work: &mut (impl Work + ?Sized),
        mut first: Option<usize>,
    ) -> Option<(Vec<CostStep>, f64)> {
        let mut state = State::new(self.specs.len());
        let mut context = Context::ROOT;
        let mut demanded = 0;
        let mut charges = Vec::new();
        loop {
            let before = state.steps.len();
            if self.drain(&mut state, Some(&mut *work)) {
                context.last = None;
            }
            collect_charges(work, &state.steps, before, &mut demanded, &mut charges)?;
            if self.complete(&state) {
                return Some((state.steps, prepend(&charges, 0.0)?));
            }
            let mut best: Option<(f64, Move, Context)> = None;
            if let Some(first) = first.take() {
                let (step, next) = self.moves(&state, context).into_iter().nth(first)?;
                best = Some((0.0, step, next));
            }
            for (step, next) in if best.is_some() {
                Vec::new()
            } else {
                self.moves(&state, context)
            } {
                let length = state.sequence.len();
                let bound = state.binding_order.len();
                self.apply(&mut state, step);
                let mut after = demanded;
                let cost = work.charge(&state.steps, &mut after);
                self.restore(&mut state, length, bound);
                let Some(cost) = cost else {
                    continue;
                };
                if best.as_ref().is_none_or(|(least, held, _)| {
                    self.precedes(&state, (cost, step), (*least, *held))
                }) {
                    best = Some((cost, step, next));
                }
            }
            let (_, step, next) = best?;
            self.apply(&mut state, step);
            charges.push(work.charge(&state.steps, &mut demanded)?);
            context = next;
        }
    }
    fn candidate(&self, steps: Vec<CostStep>, current: bool) -> Candidate {
        let mut order = Vec::new();
        let mut demands = BTreeSet::new();
        let mut read_before = false;
        for step in &steps {
            if let Some(read) = &step.read {
                if self.specs[step.clause].prefix && !order.contains(&read.source_occurrence) {
                    order.push(read.source_occurrence);
                }
                demands.extend(demand(self.datalog, read_before, step));
                read_before = true;
            }
        }
        Candidate {
            order,
            steps,
            demands,
            current,
            unbounded: self.unbounded.clone(),
        }
    }
}

/// The actual checked schedule, with its lookup and bind reads as recorded.
fn incumbent(
    cq: &cq::Program,
    hole: &Hole,
    plan: &vo::Program,
    problem: &Problem,
) -> record::Result<Candidate> {
    let mut steps = Vec::new();
    let clauses = recorded_clause_indices(hole, plan)?;
    for ((physical, facts), clause) in plan
        .valuation
        .steps
        .iter()
        .zip(&hole.candidate.steps)
        .zip(clauses)
    {
        // Restrictions and reductions are preprocessing, certified apart.
        if facts.preprocessing {
            continue;
        }
        let clause = clause
            .ok_or_else(|| ExportError("stream step lacks its checked source clause".into()))?;
        let spec = &problem.specs[clause];
        let mut read = spec.read.clone();
        if let vo::Step::Atom(atom, _) = physical {
            if atom
                .columns
                .iter()
                .any(|column| matches!(column, vo::Column::Dropped(_)))
            {
                // Literals are fixed; a dropped variable is not a fixed column.
                // Keep just the actual projected variable columns plus literals.
                let source = match &cq.query.body[clause] {
                    cq::BodyItem::Positive { atom } => atom,
                    _ => return Err(ExportError("partial read is not an atom".into())),
                };
                let mut columns = atom.columns.iter();
                if let Some(read) = &mut read {
                    read.columns = read
                        .columns
                        .iter()
                        .zip(&source.args)
                        .filter_map(|(column, argument)| {
                            let keep = cq_syntax::rust::variable(argument).is_none()
                                || matches!(columns.next(), Some(vo::Column::Variable(_)));
                            keep.then(|| column.clone())
                        })
                        .collect();
                    read.partial = true;
                }
            }
        }
        steps.push(CostStep {
            clause,
            kind: spec.kind.clone(),
            read,
            required: facts.required.clone(),
            provides: facts.provides.clone(),
            bound_before: facts.bound_before.clone(),
            introduces: facts
                .provides
                .iter()
                .any(|name| !facts.provided_before.contains(name)),
        });
    }
    // Restrict may have absorbed predicates. Keep their reference meaning in
    // atom-at-a-time candidates; the actual physical record is still owned by Hole.
    Ok(problem.candidate(steps, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A source-dependent per-read tariff. The final occurrence costs one
    // unit per surviving frame, determined by the first binding of x.
    struct FrameCost;
    impl Work for FrameCost {
        fn charge(&mut self, steps: &[CostStep], _: &mut u64) -> Option<f64> {
            first_source(steps, "x").map(|(clause, _)| (clause + 1) as f64)
        }
    }
    impl MemoWork for FrameCost {
        fn origins(&self, steps: &[CostStep]) -> Vec<Option<(usize, usize)>> {
            vec![first_source(steps, "x")]
        }
    }

    fn star(count: usize) -> Problem {
        let specs = (0..count)
            .map(|i| {
                let names = vec!["x".to_owned(), format!("y{i}")];
                let read = Read {
                    source_occurrence: i,
                    normalized_clause: i,
                    logical_relation: format!("R{i}"),
                    input_relation: format!("R{i}"),
                    version: Version::Full,
                    partial: false,
                    columns: names
                        .iter()
                        .enumerate()
                        .map(|(j, name)| ReadColumn {
                            source_column: j,
                            input_column: format!("c{j}"),
                            variable: Some(name.clone()),
                        })
                        .collect(),
                };
                Spec {
                    kind: ClauseKind::Atom,
                    required: vec![],
                    provides: names.clone(),
                    binding_order: names,
                    atom: true,
                    structural_atom: true,
                    prefix: true,
                    read: Some(read),
                }
            })
            .collect();
        Problem {
            hole: 0,
            specs,
            datalog: false,
            unbounded: vec![],
            space: None,
            joins: BTreeSet::new(),
        }
    }

    #[test]
    fn lowered_reads_obey_the_same_connectivity_as_full_order_enumeration() {
        // R0(x,y0), R1(x,y1), R2(z,y2). After R0, R1 is connected,
        // but only if its required bindings are ready.
        for needs_z in [false, true] {
            let mut problem = star(3);
            let last = &mut problem.specs[2];
            last.provides[0] = "z".into();
            last.binding_order[0] = "z".into();
            last.read.as_mut().unwrap().columns[0].variable = Some("z".into());
            if needs_z {
                problem.specs[1].required.push("z".into());
            }
            let mut candidates = Vec::new();
            problem.search(
                &mut State::new(3),
                Context::ROOT,
                &|_| true,
                &mut candidates,
            );
            let prepared = Prepared {
                problem,
                incumbent: candidates[0].clone(),
                generated: true,
                recorded: None,
            };
            for order in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ] {
                assert_eq!(
                    prepared.ordered(&order).is_some(),
                    candidates.iter().any(|c| c.order == order),
                    "order {order:?}, needs_z={needs_z}"
                );
            }
            assert_eq!(prepared.ordered(&[0, 2, 1]).is_some(), needs_z);
            assert_eq!(prepared.ordered(&[0, 1, 2]).is_some(), !needs_z);
        }
    }

    #[test]
    fn full_read_replay_matches_legal_orders() {
        // Check the entire graph of the replay function on small problems,
        // including every rejected partial permutation, not just the winners.
        let mut proof = std::env::var_os("CQ_ROCQ_REPLAY").map(|path| (path, String::from(
            "From Stdlib Require Import List.\nFrom Calculus Require Replay OrderExample.\nImport ListNotations.\n")));
        // Columns, prerequisites, relation and version. Priority is an
        // independent prediction of the order of simultaneous ready checks.
        type Atom = (&'static [usize], &'static [usize], &'static str, Version);
        use Version::{Delta, Full};
        let cases: &[(&[Atom], &[usize])] = &[
            (&[], &[]),
            (&[(&[0], &[], "R", Full), (&[0], &[], "R", Full)], &[0, 1]),
            (
                &[
                    (&[0, 1], &[], "Z", Full),
                    (&[0], &[], "B", Full),
                    (&[1], &[], "A", Delta),
                    (&[0], &[], "A", Full),
                ],
                &[3, 2, 1, 0],
            ),
            (
                &[
                    (&[0, 1], &[], "R", Full),
                    (&[1, 2], &[], "S", Full),
                    (&[3], &[], "T", Full),
                    (&[2, 3], &[], "U", Full),
                ],
                &[0, 1, 2, 3],
            ),
            // The connected second read cannot block the third before z.
            // A check waiting for z becomes ready even if all its columns
            // were supplied earlier. The nullary check drains at the root.
            (
                &[
                    (&[0], &[], "R", Full),
                    (&[0, 1], &[2], "S", Full),
                    (&[2], &[], "T", Full),
                    (&[0], &[2], "U", Full),
                    (&[], &[], "V", Full),
                ],
                &[0, 1, 2, 3, 4],
            ),
            (&[(&[0], &[1], "R", Full), (&[1], &[0], "S", Full)], &[0, 1]),
            (
                &[
                    (&[0, 0], &[], "Z", Full),
                    (&[0, 0], &[], "Z", Full),
                    (&[0, 1], &[], "A", Full),
                ],
                &[2, 0, 1],
            ),
        ];
        for (case, &(atoms, priority)) in cases.iter().enumerate() {
            let mut problem = star(atoms.len());
            let names = |vs: &[usize]| vs.iter().map(|v| format!("v{v}")).collect::<Vec<_>>();
            for (spec, &(vs, required, relation, version)) in problem.specs.iter_mut().zip(atoms) {
                spec.required = names(required);
                spec.binding_order = names(vs);
                spec.provides = spec.binding_order.clone();
                spec.provides.sort();
                spec.provides.dedup();
                let read = spec.read.as_mut().unwrap();
                read.logical_relation = relation.into();
                read.input_relation = relation.into();
                read.version = version;
                read.columns = spec
                    .binding_order
                    .iter()
                    .enumerate()
                    .map(|(i, name)| ReadColumn {
                        source_column: i,
                        input_column: format!("c{i}"),
                        variable: Some(name.clone()),
                    })
                    .collect();
            }
            let mut candidates = Vec::new();
            problem.search(
                &mut State::new(atoms.len()),
                Context::ROOT,
                &|_| true,
                &mut candidates,
            );
            let mut recovered = BTreeSet::new();
            let mut pending = vec![Vec::new()];
            let mut inputs = Vec::new();
            let mut outputs = Vec::new();
            while let Some(hints) = pending.pop() {
                for i in 0..atoms.len() {
                    if hints.contains(&i) {
                        continue;
                    }
                    let mut next = hints.clone();
                    next.push(i);
                    pending.push(next);
                }
                let outcome = problem.full_order(&hints);
                // Consumed hints cannot discharge a pending introduction.
                let doubled: Vec<_> = hints.iter().flat_map(|&i| [i, i]).collect();
                assert_eq!(
                    problem.full_order(&doubled).as_ref().map(|c| &c.order),
                    outcome.as_ref().map(|c| &c.order)
                );
                if let Some(c) = &outcome {
                    recovered.insert(c.order.clone());
                }
                if proof.is_some() {
                    inputs.push(hints);
                    outputs.push(match outcome {
                        None => "None".to_string(),
                        Some(c) => {
                            let obs: Vec<_> = std::iter::once(c.order)
                                .chain(c.steps.iter().map(|s| {
                                    s.read
                                        .as_ref()
                                        .unwrap()
                                        .columns
                                        .iter()
                                        .filter(|col| {
                                            s.bound_before.contains(col.variable.as_ref().unwrap())
                                        })
                                        .map(|col| col.source_column)
                                        .collect()
                                }))
                                .collect();
                            format!("Some {obs:?}")
                        }
                    });
                }
            }
            assert_eq!(
                recovered,
                candidates.into_iter().map(|c| c.order).collect(),
                "case {case}"
            );
            if let Some((_, text)) = &mut proof {
                let q: Vec<_> = atoms.iter().map(|a| a.0).collect();
                let req: Vec<_> = atoms.iter().map(|a| a.1).collect();
                let args = format!("{q:?} {req:?} {priority:?}").replace(',', ";");
                let obs = outputs.join("; ").replace(',', ";");
                let q = format!("{q:?}").replace(',', ";");
                let inputs = format!("{inputs:?}").replace(',', ";");
                text.push_str(&format!("Example replay_{case} : map (fun h => option_map (OrderExample.observation {q}) (Replay.admit {args} h)) {inputs} = [{obs}].\nProof. vm_compute. reflexivity. Qed.\n"));
            }
        }
        if let Some((path, text)) = proof {
            std::fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn order_policy_validates_complete_source_orders() {
        let mut problem = star(3);
        for (i, (spec, id)) in problem.specs.iter_mut().zip([7, 2, 9]).enumerate() {
            let read = spec.read.as_mut().unwrap();
            read.source_occurrence = id;
            if i == 1 {
                spec.provides[1] = "y0".into();
                spec.binding_order[1] = "y0".into();
                read.columns[1].variable = Some("y0".into());
            }
        }
        let incumbent = problem.full_order(&[0, 2]).unwrap();
        let prepared = Prepared {
            problem,
            incumbent,
            generated: true,
            recorded: None,
        };
        let mut proof = String::from(
            "From Stdlib Require Import List.\nFrom Calculus Require OrderPolicy.\nImport ListNotations.\n",
        );
        for (case, (ids, expected)) in [
            (&[7, 2, 9][..], Some([0, 1, 2])),
            (&[2, 7, 9], Some([1, 0, 2])),
            (&[9, 7, 2], Some([2, 0, 1])),
            (&[9, 2, 7], Some([2, 1, 0])),
            (&[7, 9, 2], None),
            (&[2, 9, 7], None), // forced check out of order
            (&[7, 9], None),
            (&[7, 7, 9], None),
            (&[7, 2, 10], None),
            (&[0, 1, 2], None),
        ]
        .into_iter()
        .enumerate()
        {
            let actual = prepared
                .replay_order(ids)
                .map(|c| c.steps.iter().map(|s| s.clause).collect::<Vec<_>>());
            assert_eq!(actual.as_deref(), expected.as_ref().map(|a| a.as_slice()));
            let result = actual.map_or("None".to_string(), |xs| format!("Some {xs:?}"));
            proof.push_str(&format!("Example order_{case} : OrderPolicy.fixture {ids:?} = {result}. Proof. reflexivity. Qed.\n").replace(',', ";"));
        }
        if let Some(path) = std::env::var_os("CQ_ROCQ_ORDER_POLICY") {
            std::fs::write(path, proof).unwrap();
        }
    }

    #[test]
    fn ranking_does_not_chain_approximate_ties() {
        // With a pairwise 1e-9 tolerance the first two pairs tied, but
        // the endpoints did not. Shape tie-breaking could reverse either pair.
        let [a, b, c] = [1.0, 1.00000000075, 1.0000000015];
        assert!(compare(a, b).is_lt() && compare(b, c).is_lt() && compare(a, c).is_lt());
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            assert_eq!(estimate(value), None);
        }
        assert_eq!(estimate(-0.0).unwrap().to_bits(), 0);
        assert_eq!(prepend(&[f64::MAX], f64::MAX), None);
    }

    struct Charges(&'static [f64]);
    impl Work for Charges {
        fn charge(&mut self, steps: &[CostStep], _: &mut u64) -> Option<f64> {
            self.0.get(steps.last()?.clause).copied().and_then(estimate)
        }
    }
    impl MemoWork for Charges {
        fn origins(&self, _: &[CostStep]) -> Vec<Option<(usize, usize)>> {
            Vec::new()
        }
    }

    #[test]
    fn all_strategies_fold_forced_charges_from_the_right() {
        let mut problem = star(3);
        // After the first introduction the other reads are ready checks.
        for spec in &mut problem.specs {
            spec.provides.truncate(1);
            spec.binding_order.truncate(1);
            spec.read.as_mut().unwrap().columns.truncate(1);
        }
        // Force R0 to introduce x. Adding the units separately to 2^53
        // rounds both away, whereas adding their suffix preserves them.
        for spec in &mut problem.specs[1..] {
            spec.required.push("x".into());
        }
        let mut charges = Charges(&[9007199254740992.0, 1.0, 1.0]);
        for (budget, expected) in [(0, Search::Greedy), (1, Search::Greedy), (2, Search::Exact)] {
            let (strategy, found) = problem.optimize(&mut charges, budget);
            assert_eq!(strategy, expected);
            let (steps, total) = found.unwrap();
            assert_eq!(
                steps.iter().map(|step| step.clause).collect::<Vec<_>>(),
                [0, 1, 2]
            );
            assert_eq!(total, 9007199254740994.0);
        }
    }

    #[test]
    fn active_calls_reserve_budget_and_cache_hits_are_free() {
        let problem = star(1);
        let mut memo = Memo::new(2);
        let mut state = State::new(1);
        for _ in 0..2 {
            let answer = problem.memoized(&mut state, Context::ROOT, 0, &mut FrameCost, &mut memo);
            assert!(matches!(answer, Ok(Some(1.0))));
            assert_eq!(memo.remaining, 0);
        }
        let mut unavailable = Charges(&[f64::NAN]);
        assert!(matches!(
            problem.optimize(&mut unavailable, 0),
            (Search::Greedy, None)
        ));
        assert!(matches!(
            problem.optimize(&mut unavailable, 1),
            (Search::Exact, None)
        ));
    }

    #[test]
    fn ordered_history_prevents_suffix_reuse_after_a_permutation() {
        struct History;
        impl Work for History {
            fn charge(&mut self, steps: &[CostStep], _: &mut u64) -> Option<f64> {
                // [0,1,2] reaches the same shared state before [1,0,2].
                Some(if steps.len() < 4 {
                    0.0
                } else if steps.iter().map(|s| s.clause).eq([1, 0, 2, 3]) {
                    1.0
                } else {
                    9.0
                })
            }
        }
        impl MemoWork for History {
            fn origins(&self, _: &[CostStep]) -> Vec<Option<(usize, usize)>> {
                Vec::new()
            }
            fn history_sensitive(&self) -> bool {
                true
            }
        }
        let problem = star(4);
        let (search, found) =
            strategy::run(&problem, &mut History, &Dynamic { budget: 65 }).unwrap();
        let (steps, total) = found.unwrap();
        assert_eq!(search, Search::Exact);
        assert_eq!(total, 1.0);
        assert!(steps.iter().map(|s| s.clause).eq([1, 0, 2, 3]));
    }

    #[test]
    fn visitor_reaches_exactly_the_legal_partial_read_paths() {
        let mut problem = star(3);
        problem.space = Some(Space {
            phased: 1,
            partial_reads: PartialReads::Distinct,
        });
        problem.joins.insert("x".into());
        let mut all = Vec::new();
        problem.search(&mut State::new(3), Context::ROOT, &|_| true, &mut all);
        struct Paths(Vec<Vec<CostStep>>);
        impl Visitor for Paths {
            fn complete(&mut self, prefix: Prefix<'_>) -> record::Result<bool> {
                self.0.push(prefix.steps.to_vec());
                Ok(true)
            }
        }
        struct WalkPaths<'a>(&'a [Candidate]);
        impl Strategy for WalkPaths<'_> {
            fn search(&self, search: Traversal<'_>) -> record::Result<()> {
                let mut paths = Paths(Vec::new());
                search.depth_first(usize::MAX, false, &mut paths)?;
                assert!(paths.0.iter().eq(self.0.iter().map(|c| &c.steps)));
                for bind in [false, true] {
                    assert!(
                        paths
                            .0
                            .iter()
                            .flatten()
                            .any(|s| s.introduces == bind && s.read.as_ref().unwrap().partial)
                    );
                }
                Ok(())
            }
        }
        let (coverage, found) = strategy::run(&problem, &mut FrameCost, &WalkPaths(&all)).unwrap();
        assert_eq!(coverage, Search::Exact);
        assert_eq!(found.unwrap().1, 3.0);
    }

    struct Visit {
        budget: usize,
        prune: bool,
    }
    impl Strategy for Visit {
        fn search(&self, search: Traversal<'_>) -> record::Result<()> {
            struct All;
            impl Visitor for All {}
            search.depth_first(self.budget, self.prune, &mut All)
        }
    }

    #[test]
    fn strict_bound_saves_budget_without_pruning_equal_prices() {
        let problem = star(3);
        for (prune, expected) in [(false, Search::Truncated), (true, Search::Exact)] {
            let (coverage, found) =
                strategy::run(&problem, &mut FrameCost, &Visit { budget: 8, prune }).unwrap();
            assert_eq!(coverage, expected);
            let (steps, total) = found.unwrap();
            assert_eq!(total, 3.0);
            assert!(steps.iter().map(|s| s.clause).eq([0, 1, 2]));
        }
        // The second root ties the best with its first charge alone. Its
        // zero-cost suffix and lower shape must still win.
        let mut tied = star(2);
        tied.specs[1].read.as_mut().unwrap().logical_relation = "A".into();
        let (coverage, found) = strategy::run(
            &tied,
            &mut Charges(&[0.0, 1.0]),
            &Visit {
                budget: 5,
                prune: true,
            },
        )
        .unwrap();
        assert_eq!(coverage, Search::Exact);
        assert_eq!(found.unwrap().0[0].clause, 1);
    }

    #[test]
    fn rounding_at_the_root_does_not_override_a_cheaper_suffix() {
        let mut problem = star(3);
        for spec in &mut problem.specs[1..] {
            spec.required.push("y0".into());
        }
        struct Rounded;
        impl Work for Rounded {
            fn charge(&mut self, steps: &[CostStep], _: &mut u64) -> Option<f64> {
                Some(match steps.len() {
                    1 => 9007199254740992.0,
                    2 if steps[1].clause == 1 => 1.0,
                    _ => 0.0,
                })
            }
        }
        impl MemoWork for Rounded {
            fn origins(&self, _: &[CostStep]) -> Vec<Option<(usize, usize)>> {
                Vec::new()
            }
        }
        let (coverage, found) = strategy::run(
            &problem,
            &mut Rounded,
            &Visit {
                budget: 6,
                prune: true,
            },
        )
        .unwrap();
        assert_eq!(coverage, Search::Exact);
        assert_eq!(found, problem.optimize(&mut Rounded, 6).1);
        assert_eq!(found.unwrap().0[1].clause, 2);
    }

    #[test]
    fn branch_cuts_and_invalid_choice_lists_cannot_claim_a_minimum() {
        struct Roots(&'static [usize]);
        impl Strategy for Roots {
            fn search(&self, search: Traversal<'_>) -> record::Result<()> {
                search.depth_first(10, false, &mut Roots(self.0))
            }
        }
        impl Visitor for Roots {
            fn branches(
                &mut self,
                prefix: Prefix<'_>,
                choices: &[Choice],
            ) -> record::Result<Vec<usize>> {
                Ok(if prefix.steps.is_empty() {
                    self.0.to_vec()
                } else {
                    (0..choices.len()).collect()
                })
            }
        }
        let problem = star(2);
        let (coverage, found) = strategy::run(&problem, &mut FrameCost, &Roots(&[1])).unwrap();
        assert_eq!(coverage, Search::Truncated);
        assert_eq!(found.unwrap().1, 4.0);
        for bad in [Roots(&[1, 1]), Roots(&[2])] {
            assert!(strategy::run(&problem, &mut FrameCost, &bad).is_err());
        }
        struct Ignore;
        impl Strategy for Ignore {
            fn search(&self, search: Traversal<'_>) -> record::Result<()> {
                let _ = Roots(&[2]).search(search);
                Ok(())
            }
        }
        assert!(strategy::run(&problem, &mut FrameCost, &Ignore).is_err());
    }

    #[test]
    fn suffix_price_depends_on_first_binding() {
        let problem = star(4);
        let mut memo = Memo::new(BUDGET);
        // Both prefixes leave y2 fresh and only R3 pending. Sharing the
        // cheaper suffix would underprice the second prefix.
        for order in [[0, 1, 2], [1, 0, 2]] {
            let mut state = State::new(4);
            let mut context = Context::ROOT;
            for i in order {
                let (step, next) = problem
                    .moves(&state, context)
                    .into_iter()
                    .find(|(step, _)| matches!(*step, Move::Place(j) if j == i))
                    .unwrap();
                problem.apply(&mut state, step);
                context = next;
            }
            let found = problem
                .memoized(&mut state, context, 0, &mut FrameCost, &mut memo)
                .ok()
                .flatten();
            assert_eq!(found, Some((order[0] + 1) as f64));
        }
    }
}

/// Positional correspondence for the actual recorded VO, shared by incumbent
/// costing and physical calibration. This compares typed VO obligations, never
/// classifies an opaque Rust expression.
pub(crate) fn recorded_clause_indices(
    hole: &Hole,
    plan: &vo::Program,
) -> record::Result<Vec<Option<usize>>> {
    let reference: Vec<vo::Step> = hole
        .candidate_reference
        .steps
        .iter()
        .map(|step| syn::parse_str(&step.ir))
        .collect::<syn::Result<_>>()?;
    let mut used = BTreeSet::new();
    plan.valuation
        .steps
        .iter()
        .zip(&hole.candidate.steps)
        .map(|(physical, facts)| {
            if facts.preprocessing {
                return Ok(None);
            }
            if let Some(path) = &facts.occurrence {
                return path
                    .first()
                    .copied()
                    .map(Some)
                    .ok_or_else(|| ExportError("empty checked occurrence path".into()));
            }
            let clause = reference
                .iter()
                .enumerate()
                .find(|(clause, step)| !used.contains(clause) && *step == physical)
                .map(|(clause, _)| clause)
                .ok_or_else(|| {
                    ExportError("checked incumbent step has no reference clause".into())
                })?;
            used.insert(clause);
            Ok(Some(clause))
        })
        .collect()
}
