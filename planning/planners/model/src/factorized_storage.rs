//! Offline analysis for a **stored** product `L(k,a) × R(k,b)` at each k.
//! Factorizing a key stores its two factors, or a membership representation,
//! and leaves all other keys in the original layout. The product must be
//! independent after binding k. Count at the actual storage boundary, after
//! selections and any projection/deduplication of the components. If projecting
//! away k merges different products, their sizes are not additive.
//!
//! This is a storage candidate, never a rule rewrite. It neither removes
//! required outputs nor predicts descendant work, probe frequency or GPU time.
//! In particular a row tile just redistributes an unchanged product. Runtime
//! evidence must include the residual, routing, any repeated prefixes, setup,
//! launches, maintenance and admission through completion of the whole query.

use crate::record::{ExportError, Result, check_hash, sha256};
use cq_evidence::{DatasetEvidence, RelationScope, ScalarDomain, Source};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// None means absent from that side's statistics. A top-k miss is not a zero.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    pub left: Option<u64>,
    pub right: Option<u64>,
    /// Observed conditional consumer probes, including failed probes.
    pub probes: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// Bind this to the input, query, variant, configuration and device.
    pub scope: String,
    /// Exact product rows over *all* keys when known. A shortlist is variable-at-a-time.
    pub total_pairs: Option<u128>,
    /// Opaque, unique key IDs in one common domain.
    #[serde(deserialize_with = "unique_keys")]
    pub keys: BTreeMap<String, Counts>,
}

// BTreeMap's default JSON decoder silently overwrites an earlier key.
fn unique_keys<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<String, Counts>, D::Error> {
    struct Keys;
    impl<'de> serde::de::Visitor<'de> for Keys {
        type Value = BTreeMap<String, Counts>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("one count record per key")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut a: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut counts = BTreeMap::new();
            while let Some((k, v)) = a.next_entry()? {
                if counts.insert(k, v).is_some() {
                    return Err(serde::de::Error::custom("duplicate product key"));
                }
            }
            Ok(counts)
        }
    }
    d.deserialize_map(Keys)
}

fn error(text: impl Into<String>) -> ExportError {
    ExportError(text.into())
}

/// Align exact, typed heavy values from checked full columns. Only use this
/// shortcut when both columns already represent the required components.
/// Anonymous sequences of degrees cannot be aligned by rank.
pub fn from_evidence(
    evidence: &DatasetEvidence,
    left: (&str, &str),
    right: (&str, &str),
) -> Result<Profile> {
    evidence.check().map_err(|e| error(e.0))?;
    let column = |(rel, col): (&str, &str)| {
        let relation = evidence
            .relations
            .get(rel)
            .ok_or_else(|| error(format!("unknown relation {rel}")))?;
        if relation.scope == RelationScope::RecursiveFinal {
            return Err(error(
                "a recursive final histogram cannot price a frozen product",
            ));
        }
        relation
            .columns
            .get(col)
            .ok_or_else(|| error(format!("unknown column {rel}.{col}")))
    };
    let (a, b) = (column(left)?, column(right)?);
    if a.domain != b.domain || matches!(a.domain, ScalarDomain::Unordered { .. }) {
        return Err(error("the two columns need one comparable key domain"));
    }
    let mut keys = BTreeMap::<String, Counts>::new();
    let mut run = None;
    for (is_left, col) in [(true, a), (false, b)] {
        let Some(fact) = col
            .heavy
            .as_ref()
            .filter(|f| matches!(f.source, Source::Exact | Source::Calibrated))
        else {
            continue;
        };
        if let Some(current) = fact.provenance.run.as_ref() {
            if run.is_some_and(|old| old != current) {
                return Err(error("heavy facts came from different runs"));
            }
            run = Some(current);
        }
        for entry in fact.value.iter().flatten() {
            let counts = keys
                .entry(serde_json::to_string(&entry.value)?)
                .or_default();
            if is_left {
                counts.left = Some(entry.rows);
            } else {
                counts.right = Some(entry.rows);
            }
        }
    }
    Ok(Profile {
        scope: serde_json::to_string(&(&evidence.dataset.hash, left, right, run))?,
        total_pairs: None,
        keys,
    })
}

/// Incremental bytes for these layouts only. Charge all physical orders.
/// Shared data resident in all alternatives cancels. For a fixed
/// bitmap row, put its width in `key_bytes` and charge any new maps in
/// `setup_bytes`. Payload excludes transient workspace and allocator overhead.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub pair_bytes: u64,
    /// Bytes shared by the flat and partially factorized representations.
    #[serde(default)]
    pub index_bytes: u64,
    /// Optional *total* payload of a feasible uniform alternative, including
    /// its own maps and offsets. For example, one mask per component type.
    pub uniform_bytes: Option<u128>,
    pub left_bytes: u64,
    pub right_bytes: u64,
    pub key_bytes: u64,
    pub setup_bytes: u64,
    pub max_keys: usize,
    /// Optional inclusive limit of the residual's offset encoding.
    pub max_residual_pairs: Option<u128>,
}

#[derive(Debug, Serialize)]
pub struct Selected {
    pub key: String,
    pub pairs: u128,
    pub stored_bytes: u128,
    pub probes: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Representation {
    Flat,
    #[serde(rename = "separated")]
    Factorized,
    Uniform,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub scope: String,
    pub fingerprint: String,
    /// Shortlist keys needing a second pass on the other side.
    pub unresolved: Vec<String>,
    pub aligned_pairs: u128,
    /// Rows on keys outside the aligned shortlist, including unknown keys.
    pub unpriced_pairs: Option<u128>,
    pub residual_pairs: Option<u128>,
    /// None if the total or the physical limit is unknown.
    pub residual_fits: Option<bool>,
    pub selected: Vec<Selected>,
    pub saved_bytes: u128,
    pub flat_bytes: Option<u128>,
    #[serde(rename = "separated_bytes")]
    pub factorized_bytes: Option<u128>,
    pub uniform_bytes: Option<u128>,
    /// Smallest of the supplied alternatives, conditional on these widths
    /// and this shortlist. Unknown if we cannot price the entire relation.
    pub least_payload: Option<Representation>,
    /// Wall observations refer to the selected key subset versus flat only.
    pub wall: Wall,
}

/// A matched pair of complete, same-input evaluations. Compare canonical
/// decoded result digests including multiplicity, never cardinality alone.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub id: String,
    pub before_ns: u64,
    pub after_ns: u64,
    pub before_digest: String,
    pub after_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measurements {
    pub fingerprint: String,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Wall {
    Unknown,
    OutputMismatch,
    NotDominant,
    /// Every measured pair won on this profile. No transfer to other inputs.
    FasterInAllPairs,
}

fn wall(fingerprint: &str, observations: Option<&Measurements>) -> Result<Wall> {
    let Some(sample) = observations else {
        return Ok(Wall::Unknown);
    };
    if sample.fingerprint != fingerprint {
        return Err(error("measurements belong to another profile or layout"));
    }
    let mut seen = BTreeSet::new();
    for p in &sample.pairs {
        if p.id.trim().is_empty() || !seen.insert(&p.id) {
            return Err(error("each observation needs a distinct pair id"));
        }
        check_hash(&p.before_digest)?;
        check_hash(&p.after_digest)?;
        if p.before_ns == 0 || p.after_ns == 0 {
            return Err(error("expected positive whole-evaluation wall times"));
        }
        if p.before_digest != p.after_digest || p.before_digest != sample.pairs[0].before_digest {
            return Ok(Wall::OutputMismatch);
        }
    }
    Ok(if sample.pairs.len() < 2 {
        Wall::Unknown
    } else if sample.pairs.iter().all(|p| p.after_ns < p.before_ns) {
        Wall::FasterInAllPairs
    } else {
        Wall::NotDominant
    })
}

/// Maximize additive bytes saved among the known keys, subject to the key
/// cap. For a fixed number of keys the largest marginal savings are optimal.
/// Pay setup once, prefer the incumbent on a tie. This does not search for
/// the fastest subset. The whole-profile timings are a separate observation.
pub fn analyze(
    profile: &Profile,
    layout: Layout,
    observations: Option<&Measurements>,
) -> Result<Plan> {
    if profile.scope.trim().is_empty() || layout.pair_bytes == 0 {
        return Err(error("expected a scope and a nonzero flat row width"));
    }
    let overflow = || error("product or payload exceeds u128");
    let flat = |n: u128| {
        n.checked_mul(u128::from(layout.pair_bytes))
            .ok_or_else(overflow)
    };
    let mut aligned_pairs = 0u128;
    let mut unresolved = Vec::new();
    let mut choices = Vec::new();
    for (key, counts) in &profile.keys {
        let (Some(l), Some(r)) = (counts.left, counts.right) else {
            unresolved.push(key.clone());
            continue;
        };
        let (l, r) = (u128::from(l), u128::from(r));
        let pairs = l * r;
        aligned_pairs = aligned_pairs.checked_add(pairs).ok_or_else(overflow)?;
        let bytes = (l * u128::from(layout.left_bytes))
            .checked_add(r * u128::from(layout.right_bytes))
            .and_then(|n| n.checked_add(u128::from(layout.key_bytes)))
            .ok_or_else(overflow)?;
        let original = flat(pairs)?;
        if original > bytes {
            choices.push((
                original - bytes,
                Selected {
                    key: key.clone(),
                    pairs,
                    stored_bytes: bytes,
                    probes: counts.probes,
                },
            ));
        }
    }
    if profile.total_pairs.is_some_and(|n| n < aligned_pairs) {
        return Err(error("aligned products exceed the supplied total"));
    }
    // Stable tie break by key from the ordered map.
    choices.sort_by_key(|c| std::cmp::Reverse(c.0));
    choices.truncate(layout.max_keys);
    let gross = choices
        .iter()
        .try_fold(0u128, |sum, c| sum.checked_add(c.0))
        .ok_or_else(overflow)?;
    let saved_bytes = gross.saturating_sub(layout.setup_bytes.into());
    if saved_bytes == 0 {
        choices.clear();
    }
    let flat_bytes = profile
        .total_pairs
        .map(|n| {
            flat(n)?
                .checked_add(layout.index_bytes.into())
                .ok_or_else(overflow)
        })
        .transpose()?;
    let factorized_bytes = flat_bytes.map(|n| n - saved_bytes);
    let selected: Vec<_> = choices.into_iter().map(|(_, c)| c).collect();
    let residual_pairs = profile
        .total_pairs
        .map(|n| n - selected.iter().map(|c| c.pairs).sum::<u128>());
    let residual_fits = residual_pairs
        .zip(layout.max_residual_pairs)
        .map(|(n, cap)| n <= cap);
    if observations.is_some() && layout.max_residual_pairs.is_some() && residual_fits != Some(true)
    {
        return Err(error("cannot validate the residual offset capacity"));
    }
    let least_payload = flat_bytes.map(|flat| {
        let mut best = (flat, Representation::Flat);
        if residual_fits != Some(false) && saved_bytes > 0 {
            best = (flat - saved_bytes, Representation::Factorized);
        }
        if layout.uniform_bytes.is_some_and(|n| n < best.0) {
            return Representation::Uniform;
        }
        best.1
    });
    let fingerprint = sha256(serde_json::to_vec(&(profile, layout, &selected))?);
    if selected.is_empty() && observations.is_some() {
        return Err(error("there is no factorized layout to compare"));
    }
    Ok(Plan {
        scope: profile.scope.clone(),
        wall: wall(&fingerprint, observations)?,
        fingerprint,
        aligned_pairs,
        unpriced_pairs: profile.total_pairs.map(|n| n - aligned_pairs),
        residual_pairs,
        residual_fits,
        unresolved,
        selected,
        saved_bytes,
        flat_bytes,
        factorized_bytes,
        uniform_bytes: layout.uniform_bytes,
        least_payload,
    })
}

/// Price one request as accepted by the offline CLI. A missing observation
/// never supplies evidence to choose a faster plan.
pub fn analyze_line(line: &str) -> Result<Plan> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        profile: Profile,
        layout: Layout,
        measurements: Option<Measurements>,
    }
    let request: Request = serde_json::from_str(line)?;
    analyze(
        &request.profile,
        request.layout,
        request.measurements.as_ref(),
    )
}
