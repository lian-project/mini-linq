//! Prefix cardinality and step cost rank valuations (PLANNING-REDESIGN,
//! Ranking). [`Pricing`] defaults to the containment estimate of System R
//! and DuckDB, charged per step as certificates charge it. Replacing either
//! prediction does not replace the certificates beside it.
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use cq_lang_cq as cq;
use cq_syntax::constraint::{Comparison, Constraint, Term};
use cq_syntax::symbol_name;

use super::bounds::{BoundModel, OccurrenceFacts};
use super::enumerate::{self, Work};
use super::{CostStep, IndexDemand, Read};
use crate::record::{self, ClauseKind, Hole, Origin, Version};

/// A finite nonnegative prediction, unknown, or an analysis error.
pub type Prediction = record::Result<Option<f64>>;

/// Two independent predictions. Cardinality estimates a prefix's frame
/// count. Given that count, cost prices the current step, including any
/// index work. Both must be deterministic for a given context; the search
/// can revisit a prefix. Custom analyses may depend on the entire history.
///
/// `Ok(None)` means unknown (an unknown cardinality has no price). Errors
/// and negative or non-finite predictions fail planning. A custom analysis
/// can delegate to `stock()` on its argument, computed only on request.
#[derive(Default, Clone)]
pub struct Pricing {
    cardinality: Option<Rc<dyn Fn(Cardinality<'_>) -> Prediction>>,
    cost: Option<Rc<dyn Fn(Cost<'_>) -> Prediction>>,
    independent: bool,
}

impl Pricing {
    /// Replace the frame estimate, including the estimate used to order
    /// ready checks. By default this still requires the stock occurrence
    /// facts, including the per-changing-row fallback.
    pub fn with_cardinality(
        mut self,
        predict: impl Fn(Cardinality<'_>) -> Prediction + 'static,
    ) -> Self {
        self.cardinality = Some(Rc::new(predict));
        self
    }

    /// Replace the step tariff, retaining the configured cardinality.
    pub fn with_cost(mut self, predict: impl Fn(Cost<'_>) -> Prediction + 'static) -> Self {
        self.cost = Some(Rc::new(predict));
        self
    }

    /// Supply both analyses and their own data, even where occurrence
    /// measures are unavailable. Bypasses stock facts, estimates (including
    /// worst-unit work) and maintenance. Stock delegates return `Ok(None)`.
    /// Cost must return whole-run work, even for changing holes.
    pub fn independent(
        cardinality: impl Fn(Cardinality<'_>) -> Prediction + 'static,
        cost: impl Fn(Cost<'_>) -> Prediction + 'static,
    ) -> Self {
        Self {
            cardinality: Some(Rc::new(cardinality)),
            cost: Some(Rc::new(cost)),
            independent: true,
        }
    }

    pub fn is_stock(&self) -> bool {
        self.cardinality.is_none() && self.cost.is_none()
    }
}

/// The valuation through the current step and the point at which its
/// frames are counted. `steps` always includes `step`, even for a lookup
/// charged on its input. Projected reads retain their actual columns.
#[derive(Clone, Copy)]
pub struct Prefix<'a> {
    pub hole: &'a Hole,
    pub steps: &'a [CostStep],
    pub step: &'a CostStep,
    /// Output for introducing reads and for ordering ready checks; input
    /// for other charges. A predicate's input excludes its own selectivity.
    pub after: bool,
    /// The counted prefix includes the changing occurrence. Its cardinality
    /// is a coefficient per delta row rather than a count per invocation.
    pub per_delta: bool,
    /// RK-PerRow: the stock model lacks the changing extent or round count.
    pub relative: bool,
    stock: Option<&'a Stock<'a>>,
}

impl<'a> Prefix<'a> {
    /// Steps whose output frames are being estimated.
    pub fn counted(&self) -> &'a [CostStep] {
        if self.after {
            self.steps
        } else {
            &self.steps[..self.steps.len() - 1]
        }
    }

    /// The stock scale for a frame charge: once for a seed or CQ, final
    /// rows after a changing read, calls before it. In per-row mode, one
    /// substitutes for unknown final rows and pre-delta work is unpriced.
    pub fn multiplier(&self) -> Option<f64> {
        let stock = self.stock?;
        if self.per_delta {
            Some(stock.f)
        } else if self.relative {
            None
        } else {
            Some(stock.n)
        }
    }

    /// Stock measures of a full occurrence, by normalized clause. For
    /// projections use the current read to select the retained columns.
    pub fn facts(&self, clause: usize) -> Option<Facts<'a>> {
        let (read, facts) = self.stock?.facts.get(&clause)?;
        Some(Facts {
            read,
            rows: facts.rows,
            bounded: facts.bounded,
            distinct: &facts.distinct,
            largest: &facts.largest,
            sets: &facts.sets,
            facts,
        })
    }

    /// Value of a column fixed by a literal, closed argument or equality.
    pub fn constant(&self, clause: usize, column: usize) -> Option<i64> {
        self.stock?.constants.get(&(clause, column)).copied()
    }
}

/// Inputs to the stock estimate, indexed by source-column ordinal. These
/// are ranking inputs, not proofs. In per-row mode the changing occurrence
/// stands for one row if its extent is unknown.
pub struct Facts<'a> {
    pub read: &'a Read,
    pub rows: f64,
    pub bounded: bool,
    pub distinct: &'a BTreeMap<usize, f64>,
    pub largest: &'a BTreeMap<usize, f64>,
    pub sets: &'a [(BTreeSet<usize>, f64)],
    facts: &'a OccurrenceFacts,
}
impl Facts<'_> {
    /// Heavy integer values and their row counts.
    pub fn heavy(&self, column: usize) -> &[(i64, f64)] {
        self.facts
            .values
            .get(&column)
            .map_or(&[], |values| &values.heavy)
    }
    /// Inclusive integer ranges and their row counts.
    pub fn ranges(&self, column: usize) -> &[(i64, i64, f64)] {
        self.facts
            .values
            .get(&column)
            .map_or(&[], |values| &values.ranges)
    }
}

/// Estimate the frames at the indicated point in the valuation.
pub struct Cardinality<'a> {
    pub prefix: Prefix<'a>,
}
impl Cardinality<'_> {
    pub fn stock(&self) -> Prediction {
        let Some(stock) = self.prefix.stock else {
            return Ok(None);
        };
        let skip = (!self.prefix.after && self.prefix.step.read.is_none())
            .then_some(self.prefix.step.clause);
        Ok(enumerate::estimate(
            stock.frames(self.prefix.counted(), skip).0,
        ))
    }
}

/// Price one step in whole-run units (or per changing row if `relative`).
/// A replacement owns the entire charge, with no implicit scaling or
/// maintenance added to its result.
pub struct Cost<'a> {
    pub prefix: Prefix<'a>,
    pub frames: f64,
    /// The first introducing read of a CQ, free under the stock tariff.
    pub leaf: bool,
    pub demand: Option<&'a IndexDemand>,
    /// First use of this demand in the valuation, even if already shared.
    pub first_use: bool,
    /// An earlier hole already demands this index.
    pub shared: bool,
    maintenance: &'a mut BTreeMap<IndexDemand, Option<f64>>,
}

impl Cost<'_> {
    /// Stock marginal maintenance only: zero for a repeated or shared
    /// demand, for no demand, and in per-row mode.
    pub fn maintenance(self) -> Prediction {
        let Some(stock) = self.prefix.stock else {
            return Ok(None);
        };
        if !self.first_use || self.shared || self.prefix.relative {
            return Ok(Some(0.0));
        }
        let demand = self.demand.expect("first use of a demand");
        let read = self
            .prefix
            .step
            .read
            .as_ref()
            .expect("a demand comes from a read");
        if let Some(known) = self.maintenance.get(demand) {
            return Ok(*known);
        }
        let facts = &stock.facts[&read.normalized_clause].1;
        let value = stock.model.maintenance_estimate(
            self.prefix.hole,
            read,
            stock.delta,
            demand,
            facts.rows,
            facts.bounded,
            stock.n,
        )?;
        self.maintenance.insert(demand.clone(), value);
        Ok(value)
    }

    /// The stock step tariff applied to the configured cardinality.
    pub fn stock(self) -> Prediction {
        let Some(scale) = self.prefix.multiplier() else {
            return Ok(None);
        };
        let frames = if self.leaf { 0.0 } else { self.frames };
        let mut total = frames * scale;
        if self.first_use && !self.shared && !self.prefix.relative {
            let Some(maintenance) = self.maintenance()? else {
                return Ok(None);
            };
            total += maintenance;
        }
        Ok(enumerate::estimate(total))
    }
}

fn checked(analysis: &str, hole: &Hole, step: &CostStep, result: Prediction) -> Prediction {
    let Some(value) = result? else {
        return Ok(None);
    };
    enumerate::estimate(value).map(Some).ok_or_else(|| record::ExportError(format!(
        "hole {}, clause {}: {analysis} returned {value}, expected a finite nonnegative estimate", hole.id, step.clause)))
}

/// A source predicate as the estimate reads it: a variable against a known
/// value, a conjunction, a disjunction, or something it cannot judge.
enum Filter {
    Compare {
        variable: String,
        op: Op,
        value: i64,
    },
    All(Vec<Filter>),
    Any(Vec<Filter>),
    Opaque,
}
#[derive(Clone, Copy)]
enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Filter {
    fn new(constraint: &Constraint, closed: Closed<'_>) -> Self {
        let side = |term: &Term| match term {
            Term::Variable(name) => Err(symbol_name(name)),
            Term::Closed(expression) => Ok(value(expression, closed)),
            Term::Literal(expression) => Ok(value(expression, closed)),
        };
        let compare = |variable: String, op: Op, value: Option<i64>| {
            value.map_or(Self::Opaque, |value| Self::Compare {
                variable,
                op,
                value,
            })
        };
        match constraint {
            Constraint::Compare {
                left,
                comparison,
                right,
            } => {
                let op = match comparison {
                    Comparison::Eq(_) => Op::Eq,
                    Comparison::Ne(_) => Op::Ne,
                    Comparison::Lt(_) => Op::Lt,
                    Comparison::Le(_) => Op::Le,
                    Comparison::Gt(_) => Op::Gt,
                    Comparison::Ge(_) => Op::Ge,
                };
                let flipped = match op {
                    Op::Lt => Op::Gt,
                    Op::Le => Op::Ge,
                    Op::Gt => Op::Lt,
                    Op::Ge => Op::Le,
                    other => other,
                };
                match (side(left), side(right)) {
                    (Err(variable), Ok(value)) => compare(variable, op, value),
                    (Ok(value), Err(variable)) => compare(variable, flipped, value),
                    _ => Self::Opaque,
                }
            }
            Constraint::Between { term, low, high } => match (side(term), side(low), side(high)) {
                (Err(variable), Ok(low), Ok(high)) => Self::All(vec![
                    compare(variable.clone(), Op::Ge, low),
                    compare(variable, Op::Le, high),
                ]),
                _ => Self::Opaque,
            },
            Constraint::In { term, literals } => match side(term) {
                Err(variable) => Self::Any(
                    literals
                        .iter()
                        .map(|literal| compare(variable.clone(), Op::Eq, value(literal, closed)))
                        .collect(),
                ),
                Ok(_) => Self::Opaque,
            },
            Constraint::Or(branches) => Self::Any(
                branches
                    .iter()
                    .map(|branch| {
                        Self::All(branch.iter().map(|part| Self::new(part, closed)).collect())
                    })
                    .collect(),
            ),
        }
    }
    fn variables<'s>(&'s self, into: &mut BTreeSet<&'s str>) {
        match self {
            Self::Compare { variable, .. } => {
                into.insert(variable);
            }
            Self::All(parts) | Self::Any(parts) => {
                for part in parts {
                    part.variables(into);
                }
            }
            Self::Opaque => {}
        }
    }
}

/// The value of a closed constant by field name, where the evidence binds it.
pub(crate) type Closed<'a> = &'a dyn Fn(&str) -> Option<i64>;

/// An integer literal, or a closed constant the evidence binds by field name.
fn value(expression: &syn::Expr, closed: Closed<'_>) -> Option<i64> {
    match expression {
        syn::Expr::Paren(inner) => value(&inner.expr, closed),
        syn::Expr::Group(inner) => value(&inner.expr, closed),
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(int),
            ..
        }) => int.base10_parse().ok(),
        syn::Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Neg(_),
            expr,
            ..
        }) => value(expr, closed).map(|value| -value),
        syn::Expr::Field(field) => match &field.member {
            syn::Member::Named(name) => closed(&name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

/// The source predicates by clause, with their variables.
type Predicates = Vec<(usize, BTreeSet<String>, Filter)>;

/// The variables an equality fixes to a value, and the source predicates.
fn fixed(normal: &cq::Program, closed: Closed<'_>) -> (BTreeMap<String, i64>, Predicates) {
    let mut fixed: BTreeMap<String, i64> = BTreeMap::new();
    let mut filters = Vec::new();
    for (clause, item) in normal.query.body.iter().enumerate() {
        match item {
            cq::BodyItem::Constraint(constraint) => {
                let filter = Filter::new(constraint, closed);
                if let Filter::Compare {
                    variable,
                    op: Op::Eq,
                    value,
                } = &filter
                {
                    fixed.insert(variable.clone(), *value);
                }
                let mut variables = BTreeSet::new();
                filter.variables(&mut variables);
                let variables = variables.into_iter().map(str::to_string).collect();
                filters.push((clause, variables, filter));
            }
            cq::BodyItem::Equality(equality) => {
                if let cq_syntax::equality::EqualityValue::Literal(literal) = &equality.right {
                    if let Some(value) = value(literal, closed) {
                        fixed.insert(symbol_name(&equality.left), value);
                    }
                }
            }
            _ => {}
        }
    }
    (fixed, filters)
}

/// The value of each constant column of `reads`, by clause and source
/// column: a literal or closed argument, or a variable an equality fixes.
fn columns<'r>(
    normal: &cq::Program,
    reads: impl Iterator<Item = &'r Read>,
    fixed: &BTreeMap<String, i64>,
    closed: Closed<'_>,
) -> BTreeMap<(usize, usize), i64> {
    let mut constants = BTreeMap::new();
    for read in reads {
        let clause = read.normalized_clause;
        let Some(cq::BodyItem::Positive { atom }) = normal.query.body.iter().nth(clause) else {
            continue;
        };
        for (column, argument) in read.columns.iter().zip(atom.args.iter()) {
            if column.variable.is_some() {
                continue;
            }
            let known = match cq_syntax::rust::variable(argument) {
                Some(name) => fixed.get(&symbol_name(name)).copied(),
                None => value(argument, closed),
            };
            if let Some(known) = known {
                constants.insert((clause, column.source_column), known);
            }
        }
    }
    constants
}

/// `columns` of a hole's reads, for a caller that reads no predicate.
pub(crate) fn constant_columns<'r>(
    normal: &cq::Program,
    reads: impl Iterator<Item = &'r Read>,
    closed: Closed<'_>,
) -> BTreeMap<(usize, usize), i64> {
    columns(normal, reads, &fixed(normal, closed).0, closed)
}

/// The share of an occurrence's rows whose `column` satisfies `op value`:
/// a heavy value's own rows, else the average of the other values; a
/// comparison from the ranges, a straddling range in proportion to its
/// width; 1 without the facts. At least one row's share.
fn share(facts: &OccurrenceFacts, column: usize, op: Op, value: i64) -> f64 {
    let rows = facts.rows.max(1.0);
    let values = facts.values.get(&column);
    let heavy = values.map_or(&[][..], |values| &values.heavy[..]);
    let equal = || match heavy.iter().find(|(heavy, _)| *heavy == value) {
        Some((_, count)) => count / rows,
        None => {
            let rest = (facts.rows - heavy.iter().map(|(_, count)| count).sum::<f64>()).max(0.0);
            rest / (facts.distinct[&column] - heavy.len() as f64).max(1.0) / rows
        }
    };
    // The share below `limit` (exclusive).
    let below = |limit: i128| -> Option<f64> {
        let ranges = &values?.ranges;
        if ranges.is_empty() {
            return None;
        }
        let held: f64 = ranges
            .iter()
            .map(|&(lo, hi, count)| {
                let (lo, hi) = (i128::from(lo), i128::from(hi));
                if hi < limit {
                    count
                } else if lo < limit {
                    count * (limit - lo) as f64 / (hi - lo + 1) as f64
                } else {
                    0.0
                }
            })
            .sum();
        Some(held / rows)
    };
    let value_at = i128::from(value);
    let share = match op {
        Op::Eq => equal(),
        Op::Ne => 1.0 - equal(),
        Op::Lt => below(value_at).unwrap_or(1.0),
        Op::Le => below(value_at + 1).unwrap_or(1.0),
        Op::Gt => below(value_at + 1).map_or(1.0, |below| 1.0 - below),
        Op::Ge => below(value_at).map_or(1.0, |below| 1.0 - below),
    };
    share.clamp(1.0 / rows, 1.0)
}

/// The estimate of one hole's valuations, with the indexes earlier holes
/// already demand (`shared`) and those production does not provision
/// (`forbidden`).
pub(crate) struct Estimator<'a> {
    hole: &'a Hole,
    pricing: &'a Pricing,
    stock: Option<Stock<'a>>,
    /// RK-PerRow: the measures the changing occurrence lacks, by clause.
    unknown: BTreeMap<usize, String>,
    shared: &'a BTreeSet<IndexDemand>,
    forbidden: &'a BTreeSet<IndexDemand>,
    /// Demands by bit, for the search's state.
    interned: Vec<IndexDemand>,
    maintenance: BTreeMap<IndexDemand, Option<f64>>,
    failure: Option<record::ExportError>,
}

/// Only a stock-backed analysis needs the occurrence and predicate model.
struct Stock<'a> {
    model: &'a BoundModel<'a>,
    /// Per clause, its full read and its relation's facts.
    facts: BTreeMap<usize, (&'a Read, OccurrenceFacts)>,
    /// The value of each constant column, by clause and source column.
    constants: BTreeMap<(usize, usize), i64>,
    /// The source predicates by clause, with their variables.
    filters: Predicates,
    /// The full changing read of a steady variant.
    delta: Option<&'a Read>,
    /// Final rows and rounds of the changing relation.
    f: f64,
    n: f64,
}

impl<'a> Estimator<'a> {
    /// Collect every unavailable occurrence, not just the first failure.
    /// Where only the changing occurrence lacks its extent or rounds, the
    /// estimate is per changing row (RK-PerRow) instead of unavailable.
    pub(crate) fn new(
        model: &'a BoundModel<'a>,
        hole: &'a Hole,
        reads: impl Iterator<Item = &'a Read>,
        shared: &'a BTreeSet<IndexDemand>,
        forbidden: &'a BTreeSet<IndexDemand>,
        pricing: &'a Pricing,
    ) -> record::Result<Result<Self, BTreeMap<usize, String>>> {
        let mut estimator = Self {
            hole,
            pricing,
            stock: None,
            unknown: BTreeMap::new(),
            shared,
            forbidden,
            interned: Vec::new(),
            maintenance: BTreeMap::new(),
            failure: None,
        };
        if pricing.independent {
            return Ok(Ok(estimator));
        }
        let steady = hole.origin.changing();
        let reads: Vec<&Read> = reads.collect();
        let mut relative = false;
        let (facts, delta, f, n) = loop {
            let mut facts = BTreeMap::new();
            let mut delta = None;
            let (mut f, mut n) = (1.0, 1.0);
            let mut missing = BTreeMap::new();
            // Whether every missing measure is the changing occurrence's extent or rounds.
            let mut extent_only = steady && !relative;
            for &read in &reads {
                let occurrence = match model.occurrence_facts(hole, read, relative)? {
                    Ok(facts) => facts,
                    Err(needs) => {
                        extent_only &= read.version == Version::Delta
                            && needs.iter().all(|need| {
                                matches!(*need, "usable rows" | "recursive final rows" | "rounds")
                            });
                        let version = match read.version {
                            Version::Full => "full",
                            Version::Delta => "delta",
                        };
                        missing.insert(
                            read.normalized_clause,
                            format!("{} {version}: {}", read.logical_relation, needs.join(", ")),
                        );
                        continue;
                    }
                };
                if steady && read.version == Version::Delta {
                    let (rows, rounds) = occurrence.recursive.expect("checked changing occurrence");
                    // DL-FilterView: a view hole runs in N + 2 publications of its base.
                    let calls = if matches!(hole.origin, Origin::View { .. }) {
                        rounds + 2.0
                    } else {
                        rounds
                    };
                    (f, n) = (rows, calls);
                    delta = Some(read);
                }
                facts.insert(read.normalized_clause, (read, occurrence));
            }
            if missing.is_empty() {
                break (facts, delta, f, n);
            }
            if !extent_only {
                return Ok(Err(missing));
            }
            relative = true;
            estimator.unknown = missing;
        };
        if steady && delta.is_none() {
            return Ok(Err(BTreeMap::new()));
        }
        let normal: cq::Program = syn::parse_str(&hole.normalized_cq)?;
        let closed = |name: &str| model.constant(name);
        let (fixed, filters) = fixed(&normal, &closed);
        let constants = columns(
            &normal,
            facts.values().map(|(read, _)| *read),
            &fixed,
            &closed,
        );
        estimator.stock = Some(Stock {
            model,
            facts,
            constants,
            filters,
            delta,
            f,
            n,
        });
        Ok(Ok(estimator))
    }

    pub(crate) fn bounded(&self) -> bool {
        self.stock
            .as_ref()
            .is_some_and(|stock| stock.facts.values().any(|(_, facts)| facts.bounded))
    }

    /// Whether the estimates are per changing row (RK-PerRow).
    pub(crate) fn relative(&self) -> bool {
        !self.unknown.is_empty()
    }

    /// The measures a per-row estimate did without (RK-PerRow), by clause.
    pub(crate) fn unknown(&self) -> &BTreeMap<usize, String> {
        &self.unknown
    }

    /// The whole-run estimate of a complete valuation.
    pub(crate) fn total(&mut self, steps: &[CostStep]) -> record::Result<Option<f64>> {
        let mut charges = Vec::with_capacity(steps.len());
        let complete = enumerate::collect_charges(self, steps, 0, &mut 0, &mut charges);
        self.take_failure()?;
        Ok(complete.and_then(|()| enumerate::prepend(&charges, 0.0)))
    }

    /// RK-Unit: the frames one frame of the first read expands to at most:
    /// the work one worker owns undivided. Every later introducing read
    /// multiplies by the largest group of its bound columns (the least of
    /// their largest groups; its rows where none is bound; a partial read
    /// at most the values it retains); each step is charged as `work`
    /// charges it. Recorded beside the estimate; it decides nothing.
    pub(crate) fn unit(&self, steps: &[CostStep]) -> Option<f64> {
        let stock = self.stock.as_ref()?;
        let (mut frames, mut total, mut rooted) = (1.0, 0.0, false);
        for step in steps {
            if matches!(step.kind, ClauseKind::OpaqueFor | ClauseKind::Block) {
                return None;
            }
            if let Some(read) = step.read.as_ref().filter(|_| step.introduces) {
                if rooted {
                    let facts = &stock.facts.get(&read.normalized_clause)?.1;
                    let held = |column: &&super::ReadColumn| {
                        column
                            .variable
                            .as_ref()
                            .is_none_or(|name| step.bound_before.contains(name))
                    };
                    let mut fan = read
                        .columns
                        .iter()
                        .filter(held)
                        .map(|column| facts.largest[&column.source_column])
                        .fold(facts.rows, f64::min);
                    if read.partial {
                        fan = fan.min(
                            read.columns
                                .iter()
                                .filter(|column| !held(column))
                                .map(|column| facts.distinct[&column.source_column])
                                .product(),
                        );
                    }
                    frames *= fan;
                }
                rooted = true;
            }
            total += frames;
        }
        enumerate::estimate(total)
    }

    /// The stock listing diagnoses every step. External analyses, like
    /// `total`, only evaluate prefixes reachable through known charges.
    pub(crate) fn steps(&mut self, steps: &[CostStep]) -> record::Result<Vec<Option<f64>>> {
        let mut demanded = 0;
        let mut estimates = Vec::with_capacity(steps.len());
        for at in 0..steps.len() {
            let charge = self.charge(&steps[..=at], &mut demanded);
            estimates.push(charge);
            if charge.is_none() && !self.pricing.is_stock() {
                break;
            }
        }
        self.take_failure()?;
        estimates.resize(steps.len(), None);
        Ok(estimates)
    }

    /// An error met while estimating, which the search could only report as
    /// a missing estimate.
    pub(crate) fn take_failure(&mut self) -> record::Result<()> {
        self.failure.take().map_or(Ok(()), Err)
    }
}

impl Stock<'_> {
    /// Distinct values of a set of columns: a key-set fact naming exactly
    /// them, else the product of the column counts, at most the rows.
    fn support(facts: &OccurrenceFacts, kept: &BTreeSet<usize>) -> f64 {
        if kept.is_empty() {
            return 1.0;
        }
        facts
            .sets
            .iter()
            .find(|(columns, _)| columns == kept)
            .map(|(_, distinct)| *distinct)
            .unwrap_or_else(|| {
                kept.iter()
                    .map(|column| facts.distinct[column])
                    .product::<f64>()
            })
            .min(facts.rows)
    }

    /// The estimated frames after `prefix`: `(k, true)` is `k * delta`,
    /// `(k, false)` is `k`. Each occurrence contributes `R` once expanded,
    /// else its projection on the columns its partial reads retained. The
    /// estimate is the product of their rows divided, per variable, by the
    /// distinct counts of every contribution holding it but the one holding
    /// fewest values. Where one contribution meets the same partner on
    /// several variables, their composite count lies between the largest
    /// single count and the product; the estimate takes the largest, the end
    /// that predicts more frames, since correlated columns (a method's name
    /// and descriptor) make the product far too selective. Different
    /// partners still multiply. Then every source predicate whose variables
    /// the prefix binds, but `skip`, keeps its share of the frames.
    fn frames(&self, prefix: &[CostStep], skip: Option<usize>) -> (f64, bool) {
        let mut parts: BTreeMap<usize, Option<BTreeSet<usize>>> = BTreeMap::new();
        for read in prefix.iter().filter_map(|step| step.read.as_ref()) {
            let part = parts
                .entry(read.normalized_clause)
                .or_insert_with(|| Some(BTreeSet::new()));
            match part {
                Some(kept) if read.partial => {
                    kept.extend(read.columns.iter().map(|column| column.source_column))
                }
                _ => *part = None,
            }
        }
        let mut rows = 1.0;
        let mut delta = false;
        let mut distinct: BTreeMap<&str, Vec<(usize, f64)>> = BTreeMap::new();
        for (clause, part) in &parts {
            let (read, facts) = &self.facts[clause];
            let changing = self
                .delta
                .is_some_and(|delta| delta.normalized_clause == *clause);
            // A constant column keeps its value's share of the rows.
            let narrowed: f64 = read
                .columns
                .iter()
                .filter(|column| column.variable.is_none())
                .map(
                    |column| match self.constants.get(&(*clause, column.source_column)) {
                        Some(&value) => share(facts, column.source_column, Op::Eq, value),
                        None => 1.0 / facts.distinct[&column.source_column].max(1.0),
                    },
                )
                .product();
            let selected = facts.rows * narrowed;
            let selected = if facts.rows >= 1.0 {
                selected.max(1.0)
            } else {
                selected
            };
            let columns: Vec<_> = read
                .columns
                .iter()
                .filter(|column| {
                    column.variable.is_some()
                        && part
                            .as_ref()
                            .is_none_or(|kept| kept.contains(&column.source_column))
                })
                .collect();
            let size = match part {
                None if changing => narrowed,
                None => selected,
                Some(_) => {
                    let kept: BTreeSet<usize> =
                        columns.iter().map(|column| column.source_column).collect();
                    let support = Self::support(facts, &kept);
                    if changing {
                        support / self.f.max(1.0)
                    } else {
                        support.min(selected)
                    }
                }
            };
            rows *= size;
            delta |= changing;
            // The changing occurrence's values range over the final relation's.
            let cap = if changing { f64::INFINITY } else { size };
            let mut own: BTreeMap<&str, f64> = BTreeMap::new();
            for column in columns {
                let count = facts.distinct[&column.source_column].min(cap);
                let held = own
                    .entry(column.variable.as_deref().unwrap())
                    .or_insert(count);
                *held = held.min(count);
            }
            for (variable, count) in own {
                distinct
                    .entry(variable)
                    .or_default()
                    .push((*clause, count.max(1.0)));
            }
        }
        // Per contribution and the partner holding fewest values of a shared
        // variable: the largest count that contribution divides by.
        let mut divisors: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for holders in distinct.values().filter(|holders| holders.len() > 1) {
            let least = holders
                .iter()
                .copied()
                .min_by(|left, right| left.1.total_cmp(&right.1).then(left.0.cmp(&right.0)))
                .unwrap();
            for &(clause, count) in holders.iter().filter(|holder| **holder != least) {
                let divisor = divisors.entry((clause, least.0)).or_insert(1.0);
                *divisor = divisor.max(count);
            }
        }
        for divisor in divisors.values() {
            rows /= divisor;
        }
        // Observe exactly the same first sources as the suffix cache. No
        // binding map is needed for the common predicate-free query.
        let binding: BTreeMap<_, _> = self
            .predicate_sources(prefix)
            .filter_map(|(name, source)| source.map(|s| (name, s)))
            .collect();
        for (clause, variables, filter) in &self.filters {
            if Some(*clause) == skip
                || !variables
                    .iter()
                    .all(|variable| binding.contains_key(variable.as_str()))
            {
                continue;
            }
            rows *= self.selectivity(filter, &binding);
        }
        (rows, delta)
    }

    fn predicate_sources<'s>(
        &'s self,
        prefix: &'s [CostStep],
    ) -> impl Iterator<Item = (&'s str, Option<(usize, usize)>)> + 's {
        self.filters
            .iter()
            .flat_map(|(_, variables, _)| variables)
            .map(move |name| (name.as_str(), enumerate::first_source(prefix, name)))
    }

    fn selectivity(&self, filter: &Filter, binding: &BTreeMap<&str, (usize, usize)>) -> f64 {
        match filter {
            Filter::Compare {
                variable,
                op,
                value,
            } => {
                let (clause, column) = binding[variable.as_str()];
                share(&self.facts[&clause].1, column, *op, *value)
            }
            Filter::All(parts) => parts
                .iter()
                .map(|part| self.selectivity(part, binding))
                .product(),
            Filter::Any(parts) => parts
                .iter()
                .map(|part| self.selectivity(part, binding))
                .sum::<f64>()
                .min(1.0),
            Filter::Opaque => 1.0,
        }
    }
}

impl Estimator<'_> {
    fn first_use(
        &mut self,
        demand: &IndexDemand,
        before: &[CostStep],
        demanded: &mut u64,
        datalog: bool,
    ) -> Option<bool> {
        // A custom analysis already distinguishes the entire ordered prefix.
        // Do not let the stock memo's finite bit set limit its demands.
        if !self.pricing.is_stock() {
            let mut read_before = false;
            return Some(!before.iter().any(|step| {
                let Some(read) = &step.read else { return false };
                let repeated = read.logical_relation == demand.logical_relation
                    && enumerate::demand(datalog, read_before, step).as_ref() == Some(demand);
                read_before = true;
                repeated
            }));
        }
        let at = match self.interned.iter().position(|known| known == demand) {
            Some(at) => at,
            None => {
                self.interned.push(demand.clone());
                self.interned.len() - 1
            }
        };
        let bit = (at < 64).then(|| 1u64 << at)?;
        let first = *demanded & bit == 0;
        *demanded |= bit;
        Some(first)
    }

    /// Resolve the requested cardinality before pricing it. The stock path
    /// gets delta membership from the containment pass it already performs.
    fn cardinality(
        &self,
        steps: &[CostStep],
        step: &CostStep,
        after: bool,
    ) -> record::Result<Option<(f64, bool)>> {
        let counted = if after {
            steps
        } else {
            &steps[..steps.len() - 1]
        };
        if let Some(predict) = &self.pricing.cardinality {
            let per_delta = self.hole.origin.changing()
                && counted.iter().any(|step| {
                    step.read
                        .as_ref()
                        .is_some_and(|read| read.version == Version::Delta)
                });
            let prefix = Prefix {
                hole: self.hole,
                steps,
                step,
                after,
                per_delta,
                relative: self.relative(),
                stock: self.stock.as_ref(),
            };
            let prediction = predict(Cardinality { prefix });
            return Ok(checked("cardinality", self.hole, step, prediction)?
                .map(|frames| (frames, per_delta)));
        }
        let stock = self
            .stock
            .as_ref()
            .expect("stock cardinality requires stock facts");
        let skip = (!after && step.read.is_none()).then_some(step.clause);
        Ok(Some(stock.frames(counted, skip)))
    }

    fn price(&mut self, steps: &[CostStep], demanded: &mut u64) -> Prediction {
        let Some((step, before)) = steps.split_last() else {
            return Ok(None);
        };
        if matches!(step.kind, ClauseKind::OpaqueFor | ClauseKind::Block) {
            return Ok(None);
        }
        let cq = matches!(self.hole.origin, Origin::Cq {});
        let introducing = step.read.is_some() && step.introduces;
        let read_before = before.iter().any(|prior| prior.read.is_some());
        let demand = enumerate::demand(!cq, read_before, step);
        if demand
            .as_ref()
            .is_some_and(|index| self.forbidden.contains(index))
        {
            return Ok(None);
        }
        let Some((frames, per_delta)) = self.cardinality(steps, step, introducing)? else {
            return Ok(None);
        };
        let relative = self.relative();
        if relative && !per_delta && self.pricing.cost.is_none() {
            return Ok(None);
        }
        let first_use = match &demand {
            Some(index) => match self.first_use(index, before, demanded, !cq) {
                Some(first) => first,
                None => return Ok(None),
            },
            None => false,
        };
        let shared = demand.as_ref().is_some_and(|index| {
            (first_use || self.pricing.cost.is_some()) && self.shared.contains(index)
        });
        let leaf = cq
            && introducing
            && !before
                .iter()
                .any(|prior| prior.read.is_some() && prior.introduces);
        let prefix = Prefix {
            hole: self.hole,
            steps,
            step,
            after: introducing,
            per_delta,
            relative,
            stock: self.stock.as_ref(),
        };
        let cost = Cost {
            prefix,
            frames,
            leaf,
            demand: demand.as_ref(),
            first_use,
            shared,
            maintenance: &mut self.maintenance,
        };
        match &self.pricing.cost {
            Some(predict) if enumerate::estimate(frames).is_some() => {
                checked("cost", self.hole, step, predict(cost))
            }
            Some(_) => Ok(None),
            None => cost.stock(),
        }
    }

    /// Work uses `None` to stop a branch. Keep the first error until the
    /// enclosing traversal can return it, including errors ordering checks.
    fn record(&mut self, result: Prediction) -> Option<f64> {
        match result {
            Ok(value) => value,
            Err(error) => {
                self.failure = Some(error);
                None
            }
        }
    }
}

impl enumerate::MemoWork for Estimator<'_> {
    fn history_sensitive(&self) -> bool {
        !self.pricing.is_stock()
    }
    fn take_failure(&mut self) -> record::Result<()> {
        Estimator::take_failure(self)
    }

    fn origins(&self, prefix: &[CostStep]) -> Vec<Option<(usize, usize)>> {
        self.stock
            .iter()
            .flat_map(|stock| stock.predicate_sources(prefix).map(|(_, source)| source))
            .collect()
    }
}

impl Work for Estimator<'_> {
    fn charge(&mut self, steps: &[CostStep], demanded: &mut u64) -> Option<f64> {
        if self.failure.is_some() {
            return None;
        }
        let result = self.price(steps, demanded);
        self.record(result)
    }

    fn frames_after(&mut self, steps: &[CostStep]) -> Option<f64> {
        if self.failure.is_some() {
            return None;
        }
        let result = self
            .cardinality(steps, steps.last()?, true)
            .map(|prediction| prediction.and_then(|(frames, _)| enumerate::estimate(frames)));
        self.record(result)
    }
}

/// RK-Unit as the work a search minimizes: the valuation in which one frame
/// of the first read expands to the fewest frames at most.
pub(crate) struct Worst<'a, 'b>(pub(crate) &'a Estimator<'b>);
impl Work for Worst<'_, '_> {
    fn charge(&mut self, steps: &[CostStep], _demanded: &mut u64) -> Option<f64> {
        enumerate::estimate(self.0.unit(steps)? - self.0.unit(steps.split_last()?.1)?)
    }
}
