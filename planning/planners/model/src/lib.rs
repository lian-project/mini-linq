//! Offline static advice from recorded candidate facts and declared safe bounds.
//! Runtime guards and compiler-default selection are deliberately outside this stage.
#![forbid(unsafe_code)]
use crate::record::{ClauseKind, Version};
use cq_evidence::Rational;
use serde::{Deserialize, Serialize};
use std::{
    any::{Any, TypeId},
    collections::{BTreeMap, BTreeSet},
};

pub mod bounds;
pub mod enumerate;
pub mod estimate;
pub mod inferred;
pub mod optimizer;
pub use optimizer::Optimizer;
pub mod factorized_storage;
pub mod rank;
pub mod record;
pub mod skew;
pub mod variables;

/// How a target executes a partial read that introduces a variable: a
/// declared realization policy, never inferred from a target name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartialReads {
    /// Every matching row is visited: a retained value repeats once per row.
    /// Sound for every realization.
    #[default]
    Rows,
    /// Each distinct retained value is enumerated once.
    Distinct,
}
/// The declared space of candidate valuations. Spaces nest in `phased`, so a
/// larger bound adds candidates and never loses one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    /// Realization of variable-introducing partial reads.
    pub partial_reads: PartialReads,
    /// The most occurrences one valuation reads in phases, a lookup or
    /// binds before the expansion. Zero is the atom orders.
    pub phased: usize,
}
impl Default for Space {
    fn default() -> Self {
        Self {
            partial_reads: PartialReads::Rows,
            phased: 1,
        }
    }
}
impl Space {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
impl std::str::FromStr for PartialReads {
    type Err = crate::record::ExportError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "rows" => Ok(Self::Rows),
            "distinct" => Ok(Self::Distinct),
            _ => Err(error("partial reads are realized as `rows` or `distinct`")),
        }
    }
}

/// A source relation read, with explicit original column correspondence.
/// `columns` are the columns this read retains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub source_occurrence: usize,
    pub normalized_clause: usize,
    pub logical_relation: String,
    pub input_relation: String,
    pub version: Version,
    pub columns: Vec<ReadColumn>,
    /// A sub-atom read: the occurrence has variable columns this read drops.
    /// A partial read that introduces nothing is a lookup, otherwise a bind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadColumn {
    pub source_column: usize,
    pub input_column: String,
    /// None is a normalized closed/literal column, already fixed at entry.
    pub variable: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostStep {
    pub clause: usize,
    pub kind: ClauseKind,
    pub read: Option<Read>,
    pub required: Vec<String>,
    pub provides: Vec<String>,
    pub bound_before: Vec<String>,
    pub introduces: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndexVersion {
    Full,
    Delta,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexDemand {
    pub logical_relation: String,
    pub version: IndexVersion,
    /// Original source-column ordinals, in canonical sorted key order.
    pub key: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    /// Reorderable positive-prefix occurrences in original source IDs, in
    /// the order of their first read.
    pub order: Vec<usize>,
    /// The valuation: every step, with each read's retained columns.
    pub steps: Vec<CostStep>,
    pub demands: BTreeSet<IndexDemand>,
    pub current: bool,
    /// An explicit reason this candidate lacks a finite model, never a guessed cost.
    pub unbounded: Vec<String>,
}
impl Candidate {
    /// Whether every occurrence is read once and fully: an atom order.
    pub fn is_atom_order(&self) -> bool {
        self.steps
            .iter()
            .filter_map(|step| step.read.as_ref())
            .all(|read| !read.partial)
    }
}

/// An affine upper certificate in this variant's current delta cardinality,
/// plus a whole-run part that bounds the sum over all rounds and is charged
/// once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeltaCost {
    pub coefficient: Rational,
    pub constant: Rational,
    #[serde(default = "zero", skip_serializing_if = "is_zero")]
    pub once: Rational,
}
fn zero() -> Rational {
    Rational {
        numerator: "0".into(),
        denominator: "1".into(),
    }
}
fn is_zero(value: &Rational) -> bool {
    value.numerator == "0"
}
/// Whole-run upper certificate: constant plus sourced F/N variables.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinearCost {
    pub constant: Rational,
    pub terms: BTreeMap<String, Rational>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepBound {
    pub clause: usize,
    pub output: Option<DeltaCost>,
    pub work: Option<DeltaCost>,
    pub inequality: String,
    pub citations: BTreeSet<String>,
    pub unknown: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedStepBound {
    pub vo_step: usize,
    pub bound: StepBound,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateCost {
    pub per_round: Option<DeltaCost>,
    pub whole_run: Option<LinearCost>,
    pub steps: Vec<StepBound>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preprocessing: Vec<RecordedStepBound>,
    pub citations: BTreeSet<String>,
    pub unknown: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equal,
    LeftDominates,
    RightDominates,
    Crossing,
    Unknown,
}

pub const REPORT_SCHEMA: &str = "mini-linq.static-advice.v1";
/// RK-Margin: a declared policy, not a fact. A valuation replaces the
/// compiler's schedule where its estimate is at least this many times
/// less. Measured on DDisasm (two inputs, authored and shuffled bodies):
/// adopting every lesser estimate was slower than 1.5x in all three cases,
/// and 1.5x within noise of 2x.
pub const MARGIN: f64 = 1.5;
/// RK-Robust: a declared policy, not a fact. Where no estimate clears the
/// margin, a valuation replaces the compiler's schedule if one root of it
/// can expand to this many times fewer frames. Measured on DDisasm, on the
/// changes of estimated gain under 1.5x whose rule time moved (38, two
/// inputs): the four at 54x or more ran faster (53 to 0.7 ms at 383x), the
/// one at 9.9x ran 23x slower, and below that the sign does not follow.
pub const ROBUST: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Changed,
    Retained,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionOwner {
    Admit,
    InPlan,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AdmissionHint {
    Admit {},
    At { level: usize },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedAdmission {
    pub held_fixed: bool,
    pub owner: AdmissionOwner,
    pub hint: AdmissionHint,
    pub source_variant: usize,
    /// Other owners may be cheaper; this static-order comparison does not
    /// re-cost or select one. No numeric advantage is asserted without facts.
    pub alternative_owner: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateRecord {
    pub plan: Candidate,
    pub cost: CandidateCost,
    /// Predicted work in frames. `cost` certifies the physical valuation,
    /// not the accuracy of the prediction or the choice of valuation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<u64>,
    /// RK-Unit: the frames one frame of the first read expands to at most,
    /// from the largest group of each read's bound columns. Recorded; it
    /// decides nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<u64>,
}

/// How a hole's space was searched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Search {
    /// Complete search of the priced space, possibly by safe pruning.
    #[default]
    Exact,
    /// Past the state budget: the move of least work from each state.
    Greedy,
    /// An order selected by a physical planning policy, not a proof of optimality.
    Physical,
    /// The policy stopped with an unpruned branch remaining.
    Truncated,
}
impl Search {
    fn is_exact(&self) -> bool {
        *self == Self::Exact
    }
}

/// What a hole's decision rests on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Certificates over the declared domain of the evidence.
    #[default]
    Certified,
    /// A synthesized fact or external pricing analysis contributed an
    /// estimate. The decision predicts, it does not prove.
    Predicted,
    /// The estimate substituted a structural upper bound for a missing row count.
    Bounded,
    /// PS-Decide: the degree facts of one run chose the hole's variable
    /// order. They observe that run and bound nothing.
    Measured,
    /// VP-Structural: no fact decided the hole; its clause order is
    /// SRDatalog's default.
    Structural,
    /// RK-PerRow: the changing relation's extent or round count is unknown;
    /// the valuations that read it first are ranked by estimated work per
    /// changing row, without index maintenance.
    PerRow,
}
impl Basis {
    fn is_certified(&self) -> bool {
        *self == Self::Certified
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoleAdvice {
    pub hole: usize,
    pub origin: crate::record::Origin,
    pub planning_rank: usize,
    /// Work found by the strategy before accounting for shared indexes.
    pub standalone_estimate: Option<u64>,
    pub shared_before: BTreeSet<IndexDemand>,
    /// The incumbent and, unless it is the incumbent, the search's winner:
    /// the valuations the decision weighed.
    pub candidates: Vec<CandidateRecord>,
    pub selected: usize,
    pub decision: Decision,
    pub reason: String,
    pub citations: BTreeSet<String>,
    pub admission: Option<FixedAdmission>,
    #[serde(default, skip_serializing_if = "Basis::is_certified")]
    pub basis: Basis,
    /// Unavailable ranking inputs, by normalized clause.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub missing_reads: BTreeMap<usize, String>,
    #[serde(default, skip_serializing_if = "Search::is_exact")]
    pub search: Search,
}

/// The profile an analysis synthesized derived-relation facts from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileUse {
    pub hash: String,
    /// The example datasets of the profile.
    pub examples: Vec<String>,
    /// Every synthesized fact by citation id: `estimate:` facts are
    /// predictions, `structural:` facts are certified bounds.
    pub facts: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdviceReport {
    pub schema: String,
    pub input_hash: String,
    pub identity: crate::record::Identity,
    pub evidence_hash: String,
    pub dataset_hash: String,
    pub target: String,
    pub target_constants: cq_evidence::TargetEvidence,
    /// The declared candidate space and partial-read realization.
    #[serde(default, skip_serializing_if = "Space::is_default")]
    pub space: Space,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileUse>,
    pub holes: Vec<HoleAdvice>,
    /// Deduplicated relation/version and missing measures across the run.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub missing_relations: BTreeSet<String>,
    /// Structural row ceilings available to ranking, not measured extents.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inferred_rows: BTreeMap<String, String>,
    pub index_union: BTreeMap<usize, BTreeSet<IndexDemand>>,
    pub whole_run: Option<LinearCost>,
    /// Complete authored directive replacement, including retained old advice.
    pub advice: String,
    /// Source-level production checking is not a target execution/benchmark.
    pub validation: String,
}

fn error(message: impl Into<String>) -> crate::record::ExportError {
    crate::record::ExportError(message.into())
}
fn rational(value: &Rational) -> crate::record::Result<num_rational::BigRational> {
    let numerator = value
        .numerator
        .parse::<num_bigint::BigInt>()
        .map_err(|_| error("invalid rational numerator"))?;
    let denominator = value
        .denominator
        .parse::<num_bigint::BigInt>()
        .map_err(|_| error("invalid rational denominator"))?;
    if denominator <= num_bigint::BigInt::from(0) || numerator < num_bigint::BigInt::from(0) {
        return Err(error(
            "cost rational must be nonnegative with positive denominator",
        ));
    }
    Ok(num_rational::BigRational::new(numerator, denominator))
}
fn encoded(value: num_rational::BigRational) -> Rational {
    Rational {
        numerator: value.numer().to_string(),
        denominator: value.denom().to_string(),
    }
}
fn stratum(hole: &crate::record::Hole) -> usize {
    use crate::record::{Origin, ViewScan};
    match hole.origin {
        Origin::Rule { stratum, .. }
        | Origin::NegativeKey { stratum, .. }
        | Origin::View {
            scan: ViewScan::Delta { stratum },
            ..
        } => stratum,
        // A view load runs once the inputs are loaded, before every stratum:
        // what it demands is owed from the first stratum on.
        Origin::View {
            scan: ViewScan::Load { .. },
            ..
        }
        | Origin::Cq {} => 0,
    }
}
/// Every valuation of one hole beside its estimate, and the valuation the
/// search finds with its estimate, the hole planned alone: the listing the
/// search must agree with, and the space an oracle judges.
pub struct Listing {
    pub valuations: Vec<Valued>,
    pub searched: Option<(Candidate, f64)>,
    /// Which strategy ran, even if it did not find an estimated valuation.
    pub search: Option<Search>,
}
/// A valuation with its whole-run estimate and the estimate of each step.
pub struct Valued {
    pub plan: Candidate,
    pub estimate: Option<f64>,
    pub steps: Vec<Option<f64>>,
}
/// A reusable search over an already checked record and validated evidence.
/// The adapter can supply a synthesized profile and/or structural bounds;
/// neither requires parsing a source language in the cost engine.
pub struct Model<'a> {
    dataset: bounds::Dataset<'a>,
    target: &'a str,
    space: Space,
    model: bounds::BoundModel<'a>,
    prepared: Vec<enumerate::Prepared>,
    profile: Option<(&'a estimate::Profile, &'a estimate::Synthesized)>,
}

impl<'a> Model<'a> {
    pub fn new(
        dataset: bounds::Dataset<'a>,
        target: &'a str,
        space: Space,
        profile: Option<(&'a estimate::Profile, &'a estimate::Synthesized)>,
    ) -> record::Result<Self> {
        let model =
            bounds::BoundModel::for_dataset(dataset, target, profile.map(|(_, facts)| facts))?
                .with_partial_reads(space.partial_reads);
        let input = dataset.input;
        let prepared = input
            .holes
            .iter()
            .map(|hole| enumerate::prepare(input, hole, space))
            .collect::<record::Result<Vec<_>>>()?;
        Ok(Self {
            dataset,
            target,
            space,
            model,
            prepared,
            profile,
        })
    }

    /// Resolve structural row ceilings only if ranking needs them. The
    /// predicate identifies relations changing during fixpoint iteration.
    pub fn infer_rows(
        &mut self,
        graph: impl FnOnce() -> record::Result<(inferred::Inferred, inferred::InputFacts)>,
        changing: impl Fn(usize) -> bool,
    ) -> record::Result<()> {
        self.model.fill_rows(&self.prepared, graph, changing)
    }

    /// The [`Listing`] of every hole, in hole order.
    pub fn listed(&self) -> record::Result<Vec<Listing>> {
        self.listed_with(&Optimizer::default())
    }

    /// Diagnostic enumeration alongside the optimizer's proposal. A partial
    /// strategy is not required to return the minimum of the entire listing.
    pub fn listed_with(&self, optimizer: &Optimizer) -> record::Result<Vec<Listing>> {
        let input = self.dataset.input;
        let none = BTreeSet::new();
        input
            .holes
            .iter()
            .zip(&self.prepared)
            .map(|(hole, prepared)| {
                let Ok(mut estimator) = rank::Estimator::new(
                    &self.model,
                    hole,
                    prepared.reads(),
                    &none,
                    &none,
                    &optimizer.pricing,
                )?
                else {
                    return Ok(Listing {
                        valuations: prepared
                            .all()
                            .into_iter()
                            .map(|plan| Valued {
                                plan,
                                estimate: None,
                                steps: Vec::new(),
                            })
                            .collect(),
                        searched: None,
                        search: None,
                    });
                };
                let mut valuations = Vec::new();
                for plan in prepared.all() {
                    let estimable = plan.unbounded.is_empty();
                    let steps = if estimable {
                        estimator.steps(&plan.steps)?
                    } else {
                        Vec::new()
                    };
                    let estimate = if estimable {
                        steps
                            .iter()
                            .try_rfold(0.0, |rest, step| enumerate::estimate((*step)? + rest))
                    } else {
                        None
                    };
                    valuations.push(Valued {
                        plan,
                        estimate,
                        steps,
                    });
                }
                let (search, searched) = optimizer.search(prepared, &mut estimator, false)?;
                Ok(Listing {
                    valuations,
                    searched: searched.map(|found| (found.candidate, found.work)),
                    search: Some(search),
                })
            })
            .collect()
    }

    /// Default composition. The measured policy has no privileged path
    /// through admission, cost certification or compiler feedback.
    pub fn proposals(&self) -> record::Result<Proposals<'_>> {
        self.proposals_with(variables::measured)
    }

    /// Analyze once per model, then reprice under the compiler's exclusions.
    /// Unassigned holes use the ordinary valuation search. The analysis may
    /// propose orders, but never supplies a checked candidate or certificate.
    pub fn proposals_with(
        &self,
        analyze: impl FnOnce(&mut Orders<'_>) -> record::Result<()>,
    ) -> record::Result<Proposals<'_>> {
        self.optimize(Optimizer::default(), analyze)
    }

    /// Use one optimizer for standalone scores, search under index sharing,
    /// retries with production exclusions, and downstream execution prices.
    /// Pass `|_| Ok(())` to search every hole without order recommendations.
    pub fn optimize(
        &self,
        optimizer: Optimizer,
        analyze: impl FnOnce(&mut Orders<'_>) -> record::Result<()>,
    ) -> record::Result<Proposals<'_>> {
        let bounds::Dataset { input, evidence } = self.dataset;
        let target = self.target;
        let synthesized = self.profile.map(|(_, facts)| facts);
        // The declared relations with a predicted fact.
        let estimated: BTreeSet<&str> = synthesized
            .into_iter()
            .flat_map(|extended| extended.facts.keys())
            .filter_map(|id| id.strip_prefix(estimate::ESTIMATE))
            .filter_map(|rest| rest.split(':').next())
            .collect();
        let statistics = synthesized.map_or(evidence, |extended| &extended.evidence);
        let mut planned = Vec::with_capacity(input.holes.len());
        planned.resize_with(input.holes.len(), || None);
        analyze(&mut Orders {
            input,
            evidence,
            statistics,
            target,
            prepared: &self.prepared,
            planned: &mut planned,
        })?;
        let profile = match self.profile {
            Some((profile, extended)) => Some(ProfileUse {
                hash: crate::record::sha256(
                    serde_json::to_string(profile).map_err(|e| error(e.to_string()))?,
                ),
                examples: profile
                    .examples
                    .iter()
                    .map(|example| example.dataset_hash.clone())
                    .collect(),
                facts: extended.facts.clone(),
            }),
            _ => None,
        };
        let evidence_hash = crate::record::sha256(
            evidence
                .canonical_json()
                .map_err(|e| error(e.to_string()))?,
        );
        Ok(Proposals {
            source: self,
            optimizer,
            planned,
            estimated,
            profile,
            evidence_hash,
            excluded: vec![Excluded::default(); input.holes.len()],
        })
    }
}

/// An analysis owns its explanation and private witness. Only source
/// occurrence IDs cross the boundary into valuation construction.
pub trait OrderDecision: 'static {
    fn order(&self) -> &[usize];
    fn reason(&self) -> String;
    fn truncated(&self) -> bool {
        false
    }
    fn basis(&self) -> Basis {
        Basis::Predicted
    }

    /// Offer borrowed views for consumers that do not know the decision's
    /// concrete type. Only called for a matching, selected recommendation.
    fn provide<'a>(&'a self, _request: &mut ProjectionRequest<'a>) {}
}

/// A shared view of a private order decision. The view's owner defines how
/// to check it against the model's replay, never the other way around.
pub trait OrderProjection: 'static {
    fn matches(&self, candidate: &Candidate) -> bool;
}

/// A request for one projection type. Offer each public view by reference;
/// the first of the requested type is checked by [`Proposals::projection`].
pub struct ProjectionRequest<'a> {
    requested: TypeId,
    value: Option<&'a dyn Any>,
}
impl<'a> ProjectionRequest<'a> {
    pub fn offer<P: OrderProjection>(&mut self, view: &'a P) {
        if self.value.is_none() && self.requested == TypeId::of::<P>() {
            self.value = Some(view);
        }
    }
}

// Keep concrete witness identity independent of the views a decision offers.
trait ErasedDecision: OrderDecision {
    fn concrete(&self) -> &dyn Any;
}
impl<D: OrderDecision> ErasedDecision for D {
    fn concrete(&self) -> &dyn Any {
        self
    }
}

struct Recommendation {
    candidate: Candidate,
    witness: Box<dyn ErasedDecision>,
    reason: String,
    basis: Basis,
    search: Search,
}

/// One invocation, scoped to the current checked record (including any
/// revaluation). Several analyses can contribute disjoint coordinates.
pub struct Orders<'a> {
    input: &'a record::PlannerInput,
    evidence: &'a cq_evidence::DatasetEvidence,
    statistics: &'a cq_evidence::DatasetEvidence,
    target: &'a str,
    prepared: &'a [enumerate::Prepared],
    planned: &'a mut [Option<Recommendation>],
}

impl<'a> Orders<'a> {
    pub fn input(&self) -> &'a record::PlannerInput {
        self.input
    }
    pub fn evidence(&self) -> &'a cq_evidence::DatasetEvidence {
        self.evidence
    }
    /// Includes estimates carried from the selected profile, if any.
    pub fn statistics(&self) -> &'a cq_evidence::DatasetEvidence {
        self.statistics
    }
    pub fn target(&self) -> &'a str {
        self.target
    }

    /// Reconstruct a complete full-read schedule, including forced checks.
    /// Never silently normalize a different order into the supplied witness.
    pub fn recommend(&mut self, hole: usize, decision: impl OrderDecision) -> record::Result<()> {
        let slot = self
            .planned
            .get_mut(hole)
            .ok_or_else(|| error(format!("unknown hole {hole}")))?;
        if slot.is_some() {
            return Err(error(format!("multiple order decisions for hole {hole}")));
        }
        let basis = decision.basis();
        if basis == Basis::Certified {
            return Err(error("an order analysis cannot certify its own choice"));
        }
        let candidate = self.prepared[hole]
            .replay_order(decision.order())
            .ok_or_else(|| {
                error(format!(
                    "hole {hole}: infeasible or incomplete source occurrence order"
                ))
            })?;
        *slot = Some(Recommendation {
            candidate,
            reason: decision.reason(),
            basis,
            search: if decision.truncated() {
                Search::Truncated
            } else {
                Search::Physical
            },
            witness: Box::new(decision),
        });
        Ok(())
    }
}

/// The decisions and layout constraints shared by successive proposals.
pub struct Proposals<'a> {
    source: &'a Model<'a>,
    optimizer: Optimizer,
    planned: Vec<Option<Recommendation>>,
    estimated: BTreeSet<&'a str>,
    profile: Option<ProfileUse>,
    evidence_hash: String,
    pub excluded: Vec<Excluded>,
}

impl Proposals<'_> {
    // A decision belongs only to its checked valuation. The planner can
    // retain the recorded incumbent when it reads and introduces identically.
    fn selected_order(&self, hole: &HoleAdvice) -> Option<&Recommendation> {
        let choice = self.planned.get(hole.hole)?.as_ref()?;
        if hole.origin != self.source.dataset.input.holes[hole.hole].origin {
            return None;
        }
        let selected = &hole.candidates.get(hole.selected)?.plan;
        if selected == &choice.candidate
            || (selected == &self.source.prepared[hole.hole].incumbent
                && enumerate::same(&choice.candidate, selected))
        {
            Some(choice)
        } else {
            None
        }
    }

    /// The original decision, never a projection offered in its place.
    pub fn witness<W: OrderDecision>(&self, hole: &HoleAdvice) -> Option<&W> {
        self.selected_order(hole)?.witness.concrete().downcast_ref()
    }

    /// Borrow an analysis-independent view of the selected decision. A
    /// missing or mismatched view cannot change the valuation or its cost.
    pub fn projection<P: OrderProjection>(&self, hole: &HoleAdvice) -> Option<&P> {
        let choice = self.selected_order(hole)?;
        let mut request = ProjectionRequest {
            requested: TypeId::of::<P>(),
            value: None,
        };
        choice.witness.provide(&mut request);
        let view = request.value?.downcast_ref::<P>()?;
        view.matches(&choice.candidate).then_some(view)
    }

    /// Price execution only. Index creation is paid once by Storage, not
    /// once per scan, and cannot be divided over that scan's workers.
    pub fn evaluation_work(&self, hole: &HoleAdvice) -> record::Result<Option<f64>> {
        let plan = &hole.candidates[hole.selected].plan;
        if !plan.unbounded.is_empty() {
            return Ok(None);
        }
        let none = BTreeSet::new();
        let Ok(mut estimator) = rank::Estimator::new(
            &self.source.model,
            &self.source.dataset.input.holes[hole.hole],
            self.source.prepared[hole.hole].reads(),
            &plan.demands,
            &none,
            &self.optimizer.pricing,
        )?
        else {
            return Ok(None);
        };
        if estimator.relative() {
            return Ok(None);
        }
        let work = estimator.total(&plan.steps)?;
        estimator.take_failure()?;
        Ok(work)
    }

    /// Same CE environment as the search, including carried degree facts.
    pub fn statistics(&self) -> &cq_evidence::DatasetEvidence {
        self.source
            .profile
            .map_or(self.source.dataset.evidence, |(_, facts)| &facts.evidence)
    }

    /// Rank each hole, certify the valuations weighed and account for shared
    /// indexes. Authored directives and their validation belong to the adapter.
    pub fn propose(&self) -> record::Result<AdviceReport> {
        let bounds::Dataset { input, evidence } = self.source.dataset;
        let target = self.source.target;
        let model = &self.source.model;
        let (holes, shared) = plan_holes(self)?;
        Ok(AdviceReport {
            schema: REPORT_SCHEMA.into(),
            input_hash: input.input_hash.clone(),
            identity: input.identity.clone(),
            evidence_hash: self.evidence_hash.clone(),
            dataset_hash: evidence.dataset.hash.clone(),
            target: target.into(),
            target_constants: evidence.targets[target].clone(),
            space: self.source.space,
            profile: self.profile.clone(),
            inferred_rows: model
                .inferred_rows
                .iter()
                .map(|(name, bound)| (name.clone(), bound.rows.value.to_string()))
                .collect(),
            missing_relations: holes
                .iter()
                .flat_map(|hole| hole.missing_reads.values().cloned())
                .collect(),
            whole_run: sum_selected(&holes)?,
            holes,
            index_union: shared,
            advice: String::new(),
            validation: String::new(),
        })
    }
}

/// What production showed a hole's advice cannot be: indexes Storage does
/// not provision for an atom order; an index it does not provision under
/// step advice, which rules out valuations with partial reads; a rejection.
#[derive(Clone, Default)]
pub struct Excluded {
    pub indexes: BTreeSet<IndexDemand>,
    pub partial: Option<IndexDemand>,
    pub rejected: Option<String>,
    /// Restrict the domain before accounting for this hole's shared indexes.
    pub keep_order: bool,
}

/// The indexes the planned holes demand, per stratum.
type IndexUnion = BTreeMap<usize, BTreeSet<IndexDemand>>;

/// Priority orders holes within each stratum. Index ownership follows that
/// order; the policy never supplies its own demands or cost certificate.
fn plan_holes(proposals: &Proposals<'_>) -> crate::record::Result<(Vec<HoleAdvice>, IndexUnion)> {
    let Proposals {
        source,
        optimizer,
        planned,
        excluded,
        ..
    } = proposals;
    let bounds::Dataset { input, evidence } = source.dataset;
    let (model, prepared) = (&source.model, &source.prepared);
    let none = BTreeSet::new();
    let mut rank = Vec::with_capacity(input.holes.len());
    for (index, hole) in input.holes.iter().enumerate() {
        let standalone = match rank::Estimator::new(
            model,
            hole,
            prepared[index].reads(),
            &none,
            &excluded[index].indexes,
            &optimizer.pricing,
        )? {
            Ok(mut estimator) => optimizer
                .search(
                    &prepared[index],
                    &mut estimator,
                    excluded[index].partial.is_some(),
                )?
                .1
                .map(|found| found.work),
            Err(_) => None,
        };
        rank.push((index, stratum(hole), standalone));
    }
    let priority = |index: usize, work| optimizer::Priority {
        hole: &input.holes[index],
        work,
    };
    rank.sort_by(|a, b| {
        a.1.cmp(&b.1)
            .then_with(|| optimizer.compare(priority(a.0, a.2), priority(b.0, b.2)))
            .then(a.0.cmp(&b.0))
    });
    let mut shared: BTreeMap<usize, BTreeSet<IndexDemand>> = BTreeMap::new();
    // Recorded full indexes survive component boundaries. Charge each demand
    // once for the program, while retaining per-stratum union ownership below.
    let mut known = BTreeSet::new();
    for hole in &input.holes {
        if let Some(ordering) = &hole.ordering_ir {
            let facts: cq_lang_vo::ordering::OrderingFacts = syn::parse_str(ordering)?;
            for demand in facts.shared_demand.into_iter().flatten() {
                let mut key = demand.columns;
                key.sort_unstable();
                let demand = IndexDemand {
                    logical_relation: cq_syntax::symbol_name(&demand.relation),
                    version: IndexVersion::Full,
                    key,
                };
                known.insert(demand.clone());
                shared.entry(stratum(hole)).or_default().insert(demand);
            }
        }
    }
    let mut reports = vec![None; input.holes.len()];
    for (planning_rank, (index, component, standalone)) in rank.into_iter().enumerate() {
        let hole = &input.holes[index];
        let mut advice = plan_hole(
            proposals,
            hole,
            &prepared[index],
            planned[index].as_ref(),
            &known,
            &excluded[index],
        )?;
        for fact in &evidence.relative {
            advice.citations.insert(fact.id.clone());
            advice.citations.insert(fact.factor.id.clone());
        }
        let demands = &advice.candidates[advice.selected].plan.demands;
        advice.planning_rank = planning_rank;
        advice.standalone_estimate = standalone.map(|work| work.ceil() as u64);
        advice.shared_before = known.clone();
        known.extend(demands.iter().cloned());
        shared
            .entry(component)
            .or_default()
            .extend(demands.iter().cloned());
        reports[index] = Some(advice);
    }
    let holes = reports
        .into_iter()
        .map(|r| r.ok_or_else(|| error("missing planned hole")))
        .collect::<crate::record::Result<Vec<_>>>()?;
    Ok((holes, shared))
}

/// A checked order takes precedence over the fallback estimate search.
/// Both paths share the same admission constraints and cost certification.
fn plan_hole(
    proposals: &Proposals<'_>,
    hole: &crate::record::Hole,
    prepared: &enumerate::Prepared,
    planned: Option<&Recommendation>,
    known: &BTreeSet<IndexDemand>,
    excluded: &Excluded,
) -> crate::record::Result<HoleAdvice> {
    let Proposals {
        source,
        optimizer,
        estimated,
        ..
    } = proposals;
    let model = &source.model;
    let incumbent = &prepared.incumbent;
    let predicted = !optimizer.pricing.is_stock()
        || incumbent
            .steps
            .iter()
            .filter_map(|step| step.read.as_ref())
            .any(|read| estimated.contains(read.logical_relation.as_str()));
    let mut kept: Vec<(Candidate, Option<f64>)> = vec![(incumbent.clone(), None)];
    let mut units: Vec<Option<f64>> = Vec::new();
    let mut selected = 0;
    let mut decision = Decision::Unknown;
    let mut search = Search::Exact;
    let mut reason;
    let (mut estimator, missing_reads) = match rank::Estimator::new(
        model,
        hole,
        prepared.reads(),
        known,
        &excluded.indexes,
        &optimizer.pricing,
    )? {
        Ok(estimator) => {
            let unknown = estimator.unknown().clone();
            (Some(estimator), unknown)
        }
        Err(missing) => (None, missing),
    };
    let bounded = estimator.as_ref().is_some_and(rank::Estimator::bounded);
    let per_row = estimator.as_ref().is_some_and(rank::Estimator::relative);
    if let Some(order) = planned {
        search = order.search;
        if let Some(estimator) = &mut estimator {
            kept[0].1 = estimator.total(&incumbent.steps)?;
        }
        reason = order.reason.clone();
        if !excluded.indexes.is_empty() || excluded.partial.is_some() {
            decision = Decision::Retained;
            reason = format!("{reason}; retain the recorded order");
        } else if enumerate::same(&order.candidate, incumbent) {
            decision = Decision::Retained;
            reason = format!("{reason}; the recorded order reads the same");
        } else {
            let work = match &mut estimator {
                Some(estimator) => estimator.total(&order.candidate.steps)?,
                None => None,
            };
            kept.push((order.candidate.clone(), work));
            (selected, decision) = (1, Decision::Changed);
        }
        if let Some(estimator) = &mut estimator {
            estimator.take_failure()?;
        }
    } else if !incumbent.unbounded.is_empty() {
        reason = format!(
            "the incumbent has no finite model ({}); retain recorded structural order",
            incumbent.unbounded.join("; ")
        );
    } else if let Some(mut estimator) = estimator {
        kept[0].1 = estimator.total(&incumbent.steps)?;
        let (strategy, winner) =
            optimizer.search(prepared, &mut estimator, excluded.partial.is_some())?;
        search = strategy;
        // The winner, kept beside the incumbent unless it is the incumbent.
        let winner = winner.map(|found| {
            if enumerate::same(&found.candidate, incumbent) {
                return 0;
            }
            kept.push((found.candidate, Some(found.work)));
            kept.len() - 1
        });
        let mut offers = optimizer::Offers {
            hole,
            prepared,
            estimator: &mut estimator,
            kept: &mut kept,
            winner,
            search,
            selected: 0,
        };
        reason = optimizer.decide(&mut offers)?;
        (selected, decision) = (offers.selected, offers.decision());
        units = kept
            .iter()
            .map(|(plan, _)| estimator.unit(&plan.steps))
            .collect();
    } else {
        reason = if missing_reads.is_empty() {
            "no changing occurrence in the steady hole".into()
        } else {
            String::new()
        };
    }
    if !missing_reads.is_empty() {
        if !reason.is_empty() {
            reason.push_str("; ");
        }
        reason.push_str("missing estimate inputs: ");
        reason.push_str(
            &missing_reads
                .iter()
                .map(|(at, missing)| format!("clause {at} {missing}"))
                .collect::<Vec<_>>()
                .join("; "),
        );
    }
    // VP-Structural: no fact decides the hole, so the planner advises
    // nothing and the compiler's own schedule stands. A clause order
    // chosen without an estimate replaced it before: on a shuffled DDisasm
    // body that turned one rule version from 23 ms into 9.5 s.
    let mut structural = false;
    if let (Decision::Unknown, crate::record::Origin::Rule { .. }) = (decision, &hole.origin) {
        if !excluded.indexes.is_empty() || excluded.partial.is_some() {
            reason = format!("{reason}; retain the recorded order");
        } else {
            structural = true;
            decision = Decision::Retained;
            reason = format!("{reason}; no estimate: the compiler's schedule stands");
        }
    }
    if excluded.keep_order {
        (selected, decision) = (0, Decision::Retained);
        reason = format!("explicitly pinned recorded order; unconstrained comparison: {reason}");
    }
    if let (Some(rejection), Decision::Changed) = (&excluded.rejected, decision) {
        (selected, decision) = (0, Decision::Retained);
        reason = format!("{reason}; production rejects the change: {rejection}");
    }
    if let Some(gap) = &excluded.partial {
        reason = format!(
            "{reason}; valuations with partial reads are not advised: under step advice production provisions no index on {} {:?} {:?}",
            gap.logical_relation, gap.version, gap.key
        );
    }
    if let Some(gap) = excluded.indexes.first() {
        reason = format!(
            "{reason}; {} index(es) production does not provision are excluded, e.g. {} {:?} {:?}",
            excluded.indexes.len(),
            gap.logical_relation,
            gap.version,
            gap.key
        );
    }
    let candidates = kept
        .into_iter()
        .enumerate()
        .map(|(at, (plan, estimate))| {
            Ok(CandidateRecord {
                cost: model.cost(hole, &plan, known)?,
                plan,
                estimate: estimate.map(|work| work.ceil() as u64),
                unit: units
                    .get(at)
                    .copied()
                    .flatten()
                    .map(|frames| frames.ceil() as u64),
            })
        })
        .collect::<crate::record::Result<Vec<_>>>()?;
    let mut citations = candidates[selected].cost.citations.clone();
    if bounded && planned.is_none() && !structural {
        for read in prepared.reads() {
            if let Some(bound) = model.inferred_rows.get(&read.logical_relation) {
                citations.extend(bound.rows.citations.iter().cloned());
            }
        }
    }
    Ok(HoleAdvice {
        hole: hole.id,
        origin: hole.origin.clone(),
        planning_rank: 0,
        standalone_estimate: None,
        shared_before: BTreeSet::new(),
        citations,
        candidates,
        selected,
        decision,
        reason,
        admission: None,
        search,
        missing_reads,
        basis: if let Some(order) = planned {
            order.basis
        } else if structural {
            Basis::Structural
        } else if per_row {
            Basis::PerRow
        } else if predicted {
            Basis::Predicted
        } else if bounded {
            Basis::Bounded
        } else {
            Basis::Certified
        },
    })
}

fn sum_selected(holes: &[HoleAdvice]) -> crate::record::Result<Option<LinearCost>> {
    let mut constant = num_rational::BigRational::from_integer(0.into());
    let mut terms: BTreeMap<String, num_rational::BigRational> = BTreeMap::new();
    for hole in holes {
        let Some(cost) = &hole.candidates[hole.selected].cost.whole_run else {
            return Ok(None);
        };
        constant += rational(&cost.constant)?;
        for (variable, coefficient) in &cost.terms {
            *terms
                .entry(variable.clone())
                .or_insert_with(|| num_rational::BigRational::from_integer(0.into())) +=
                rational(coefficient)?;
        }
    }
    Ok(Some(LinearCost {
        constant: encoded(constant),
        terms: terms.into_iter().map(|(k, v)| (k, encoded(v))).collect(),
    }))
}
