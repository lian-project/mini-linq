//! Versioned, deterministic input for an external planner.
//!
//! The stored codec is lossless, not a compiler validator. The producer
//! must check these projections against the canonical language text.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

pub const SCHEMA: &str = "mini-linq.planner-input.v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportError(pub String);
impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ExportError {}
impl From<syn::Error> for ExportError {
    fn from(error: syn::Error) -> Self {
        Self(error.to_string())
    }
}
impl From<serde_json::Error> for ExportError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}
pub type Result<T, E = ExportError> = std::result::Result<T, E>;

fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(ExportError(message.into()))
    }
}
pub fn sha256(bytes: impl AsRef<[u8]>) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes.as_ref()))
}
pub fn check_hash(value: &str) -> Result<()> {
    require(
        value.len() == 71
            && value.starts_with("sha256:")
            && value.as_bytes()[7..]
                .iter()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)),
        "expected sha256:<64 lowercase hex digits>",
    )
}

/// Caller-supplied compiler build identity and the actual invocation description.
/// The compiler digest is an identity, not a claim that export rebuilt a compiler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    pub compiler_hash: String,
    pub target: Target,
    pub invocation: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Cpu,
    CpuPar,
    Gpu,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DatasetIdentity {
    /// No evidence supplied: unknown, not the identity of an empty dataset.
    Unbound {},
    Bound {
        dataset_hash: String,
        schema_hash: String,
        evidence_hash: String,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub source_hash: String,
    /// Canonical semantic source with only declared_evidence erased; numeric
    /// run evidence may cite this digest without creating a self-reference.
    pub program_hash: String,
    pub compiler_hash: String,
    pub configuration_hash: String,
    /// Binds every consumed plan and candidate projection, not merely its source.
    pub checked_records_hash: String,
    pub dataset: DatasetIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "language", rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckedIr {
    Cq {},
    /// Complete Round includes Source, Strata, Seminaive and Storage records.
    Datalog {
        round: String,
        source_form: SourceForm,
    },
}
/// Which spelling of a Round's source program a Datalog record was given.
/// Both name one program: identity hashes the authored program either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceForm {
    /// The program the production pipeline starts from: the Round's recorded
    /// source with its DL-Specialize views and hoisted invariants erased.
    Authored,
    /// The Round's recorded source exactly: a re-entered checked Round, e.g.
    /// one whose evidence binds its views.
    Recorded,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlannerInput {
    pub schema: String,
    pub identity: Identity,
    pub configuration: Configuration,
    /// Exact UTF-8 input bytes, not a pathname or generated Rust translation.
    pub source: String,
    pub checked_ir: CheckedIr,
    /// All holes, including negative-key construction holes, in compiler order.
    pub holes: Vec<Hole>,
    pub layouts: Vec<Layout>,
    /// Digest of this entire record with this field replaced by the empty string.
    pub input_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// Checked independently with cq_evidence, never legacy PlanOptions.
    pub canonical_json: String,
    /// The complete declared_evidence attachment, including explicit aliases.
    pub attachment_ir: String,
    pub bindings: Vec<EvidenceBinding>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceBinding {
    pub input_relation: String,
    pub dataset_relation: String,
    pub view: EvidenceView,
    pub columns: Vec<EvidenceColumn>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceView {
    Full,
    Delta,
    Subset,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceColumn {
    pub input_column: String,
    pub dataset_column: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Origin {
    Cq {},
    Rule {
        stratum: usize,
        seed: bool,
        variant: usize,
        source_rule: usize,
        source_label: Option<String>,
        /// Source's single-head rule index plus head relation is the split-head
        /// identity. Export does not invent a pre-elaboration multihead label.
        head_relation: usize,
        original_delta: Option<usize>,
        driver: String,
        permutation: Vec<usize>,
        authored: bool,
        admission: String,
        fanout: Vec<String>,
    },
    NegativeKey {
        stratum: usize,
        key: usize,
        relation: usize,
    },
    /// DL-ViewHole: the compiled hole maintaining filtered view `view` from
    /// its base `base` (Round relation indices) by one fixed scan. It owns no
    /// admission, wave or planning invocation, so it has no order advice.
    View {
        view: usize,
        base: usize,
        scan: ViewScan,
    },
}
/// What a view hole scans (DL-ViewHole, CK-DL-ViewHole).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ViewScan {
    /// `Stratum.view_holes`: the base member's delta, in each publication
    /// transaction of the base in stratum `stratum`.
    Delta { stratum: usize },
    /// `RoundContext.view_loads`: the base's canonical full layout `layout`,
    /// once, where the base's full state is loaded.
    Load { layout: usize },
}
impl Origin {
    /// Whether the hole runs in every round on the delta of its changing
    /// occurrence: a steady rule variant, or a view hole on its base's delta
    /// (DL-FilterView: |δR_t| rows per step, |R_T| in total).
    pub fn changing(&self) -> bool {
        matches!(
            self,
            Self::Rule { seed: false, .. }
                | Self::View {
                    scan: ViewScan::Delta { .. },
                    ..
                }
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hole {
    pub id: usize,
    pub origin: Origin,
    pub source_cq: String,
    pub normalized_cq: String,
    pub checked_vo: String,
    pub vo_hash: String,
    pub captures_ir: String,
    pub ordering_ir: Option<String>,
    pub evidence: Option<Evidence>,
    pub candidate: Scope,
    /// Source-written proof reference, NOT another recorded executable plan.
    /// Contains every predicate even when the incumbent uses Restrict instead.
    /// Its coverage/binding analysis deliberately imposes no VO-Order schedule.
    pub candidate_reference: Scope,
    pub occurrences: Vec<Occurrence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Occurrence {
    /// CQ scope path alternates enclosing body-clause and branch ordinals.
    pub source_path: Vec<usize>,
    pub normalized_path: Vec<usize>,
    pub logical_relation: String,
    pub input_relation: String,
    /// Input-column ordinal -> logical source-column ordinal.
    pub columns: Vec<usize>,
    pub version: Version,
    pub demand: Option<Demand>,
    /// VO step paths alternate enclosing step and branch ordinals.
    pub vo_steps: Vec<Vec<usize>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Version {
    Full,
    Delta,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demand {
    pub kind: String,
    pub index: usize,
    pub columns: Vec<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub version: Version,
    pub index: usize,
    pub logical_relation: String,
    pub input_relation: String,
    pub columns: Vec<usize>,
    pub key: usize,
    pub provider_ir: String,
    pub hasher_ir: String,
    pub maintenance: String,
    pub protocol_ir: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    /// Complete normalized candidate body, not just the introducing atoms.
    pub clauses: Vec<Clause>,
    /// All positive occurrences in this scope; nested scopes are separate.
    pub positive_clauses: Vec<usize>,
    pub steps: Vec<Step>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClauseKind {
    Atom,
    Block,
    Equality,
    Constraint,
    OpaqueGuard,
    OpaqueLet,
    OpaqueFor,
    Negation,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub index: usize,
    pub kind: ClauseKind,
    pub ir: String,
    pub opaque: Option<OpaqueBindings>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueBindings {
    /// Supplied lexical analysis, not a Rust-expression classifier in this tool.
    pub observed_free_names: Vec<String>,
    pub conservative_environment: bool,
    pub bindings: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub index: usize,
    pub ir: String,
    pub required: Vec<String>,
    pub provides: Vec<String>,
    pub bound_before: Vec<String>,
    pub provided_before: Vec<String>,
    pub introduces: Vec<String>,
    pub atom: bool,
    pub preprocessing: bool,
    pub occurrence: Option<Vec<usize>>,
    /// Block kind/placement are semantic scope boundaries, not guessed barriers.
    pub block_kind: Option<String>,
    pub block_placement: Option<String>,
    pub domain_requires: Vec<String>,
    pub branches: Vec<Scope>,
}

pub const STORED_SCHEMA: &str = "mini-linq.planner-input.stored.v1";
/// Delimits a reference `MARK index MARK` into the shared texts of a stored
/// record. Token text never holds it: a literal prints it escaped.
const MARK: char = '\u{1}';
/// A shared text shorter than this is stored in place.
const SHARED: usize = 256;

/// A record as stored. The source, every hole's CQ texts and evidence, and
/// the Round embed the dataset evidence in full (one rule hole is a complete
/// CQ program): `shared` holds each such text once and `record` a reference
/// at every use. Decoding restores the record exactly; its hashes are over the
/// restored record.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    schema: String,
    shared: Vec<String>,
    record: PlannerInput,
}

/// The string literal that follows the `declared_evidence` keyword of an attachment.
fn literal(attachment: &str) -> Option<&str> {
    let start = attachment.find('"')?;
    let mut escaped = false;
    for (at, byte) in attachment.bytes().enumerate().skip(start + 1) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return Some(&attachment[start..=at]),
            _ => {}
        }
    }
    None
}

impl PlannerInput {
    /// The record's stored text: [`from_stored`] restores this record.
    pub fn to_stored(&self) -> Result<String> {
        let mut shared: Vec<String> = Vec::new();
        for evidence in self.holes.iter().filter_map(|hole| hole.evidence.as_ref()) {
            for text in [
                Some(evidence.canonical_json.as_str()),
                literal(&evidence.attachment_ir),
            ]
            .into_iter()
            .flatten()
            {
                if text.len() >= SHARED && !shared.iter().any(|held| held == text) {
                    shared.push(text.to_owned());
                }
            }
        }
        // The longest first: a text that holds another is replaced whole.
        shared.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        let marked = self.source.contains(MARK)
            || match &self.checked_ir {
                CheckedIr::Datalog { round, .. } => round.contains(MARK),
                CheckedIr::Cq {} => false,
            }
            || self.holes.iter().any(|hole| {
                hole.source_cq.contains(MARK)
                    || hole.normalized_cq.contains(MARK)
                    || hole.evidence.as_ref().is_some_and(|evidence| {
                        evidence.canonical_json.contains(MARK)
                            || evidence.attachment_ir.contains(MARK)
                    })
            });
        if marked {
            shared.clear();
        }
        let refer = |text: &str| -> String {
            let mut text = text.to_owned();
            for (at, held) in shared.iter().enumerate() {
                if text.contains(held.as_str()) {
                    text = text.replace(held.as_str(), &format!("{MARK}{at}{MARK}"));
                }
            }
            text
        };
        let mut record = PlannerInput {
            schema: self.schema.clone(),
            identity: self.identity.clone(),
            configuration: self.configuration.clone(),
            source: refer(&self.source),
            checked_ir: match &self.checked_ir {
                CheckedIr::Datalog { round, source_form } => CheckedIr::Datalog {
                    round: refer(round),
                    source_form: source_form.clone(),
                },
                CheckedIr::Cq {} => CheckedIr::Cq {},
            },
            holes: Vec::with_capacity(self.holes.len()),
            layouts: self.layouts.clone(),
            input_hash: self.input_hash.clone(),
        };
        for hole in &self.holes {
            record.holes.push(Hole {
                id: hole.id,
                origin: hole.origin.clone(),
                source_cq: refer(&hole.source_cq),
                normalized_cq: refer(&hole.normalized_cq),
                checked_vo: hole.checked_vo.clone(),
                vo_hash: hole.vo_hash.clone(),
                captures_ir: hole.captures_ir.clone(),
                ordering_ir: hole.ordering_ir.clone(),
                evidence: hole.evidence.as_ref().map(|evidence| Evidence {
                    canonical_json: refer(&evidence.canonical_json),
                    attachment_ir: refer(&evidence.attachment_ir),
                    bindings: evidence.bindings.clone(),
                }),
                candidate: hole.candidate.clone(),
                candidate_reference: hole.candidate_reference.clone(),
                occurrences: hole.occurrences.clone(),
            });
        }
        Ok(serde_json::to_string(&Stored {
            schema: STORED_SCHEMA.into(),
            shared,
            record,
        })?)
    }
}

/// A record from its stored text, or from its plain JSON.
pub fn from_stored(text: &str) -> Result<PlannerInput> {
    let Ok(Stored {
        schema,
        shared,
        mut record,
    }) = serde_json::from_str::<Stored>(text)
    else {
        return Ok(serde_json::from_str(text)?);
    };
    require(
        schema == STORED_SCHEMA,
        "unsupported stored planner-input version",
    )?;
    let restore = |text: &mut String| -> Result<()> {
        if !text.contains(MARK) {
            return Ok(());
        }
        let mut restored = String::new();
        for (at, part) in text.split(MARK).enumerate() {
            if at % 2 == 0 {
                restored.push_str(part);
                continue;
            }
            let held = part
                .parse::<usize>()
                .ok()
                .and_then(|index| shared.get(index))
                .ok_or_else(|| {
                    ExportError("stored planner input refers to no shared text".into())
                })?;
            restored.push_str(held);
        }
        require(
            text.matches(MARK).count() % 2 == 0,
            "stored planner input has an unclosed reference",
        )?;
        *text = restored;
        Ok(())
    };
    restore(&mut record.source)?;
    if let CheckedIr::Datalog { round, .. } = &mut record.checked_ir {
        restore(round)?;
    }
    for hole in &mut record.holes {
        restore(&mut hole.source_cq)?;
        restore(&mut hole.normalized_cq)?;
        if let Some(evidence) = &mut hole.evidence {
            restore(&mut evidence.canonical_json)?;
            restore(&mut evidence.attachment_ir)?;
        }
    }
    Ok(record)
}
