use cq_cost_model::factorized_storage::{
    Counts, Layout, Measurements, Pair, Profile, Wall, analyze, from_evidence,
};
use cq_evidence::{Fact, HeavyValue, Scalar, Unit};

fn layout() -> Layout {
    Layout {
        pair_bytes: 8,
        index_bytes: 0,
        uniform_bytes: None,
        left_bytes: 4,
        right_bytes: 4,
        key_bytes: 16,
        setup_bytes: 64,
        max_keys: 2,
        max_residual_pairs: None,
    }
}
fn profile(pairs: &[(u64, u64)]) -> Profile {
    Profile {
        scope: "test:static:host".into(),
        total_pairs: Some(
            pairs
                .iter()
                .map(|&(a, b)| u128::from(a) * u128::from(b))
                .sum(),
        ),
        keys: pairs
            .iter()
            .enumerate()
            .map(|(n, &(a, b))| {
                (
                    n.to_string(),
                    Counts {
                        left: Some(a),
                        right: Some(b),
                        probes: None,
                    },
                )
            })
            .collect(),
    }
}

#[test]
fn exact_keys_are_aligned_by_value_and_missing_degrees_remain_unknown() {
    let mut evidence =
        cq_evidence::parse_json(include_str!("fixtures/planner-evidence.json")).unwrap();
    let relation = evidence.relations.get_mut("R").unwrap();
    let template = relation.rows.clone().unwrap();
    for (col, counts) in [("a", [(1, 2), (2, 1)]), ("b", [(3, 1), (1, 1)])] {
        relation.columns.get_mut(col).unwrap().heavy = Some(Fact {
            id: format!("R.{col}.heavy"),
            unit: Unit::Rows,
            source: template.source,
            claim: template.claim,
            dataset_hash: template.dataset_hash.clone(),
            provenance: template.provenance.clone(),
            lower: None,
            upper: None,
            value: Some(
                counts
                    .map(|(value, rows)| HeavyValue {
                        value: Scalar::SignedInteger { value },
                        rows,
                    })
                    .to_vec(),
            ),
        });
    }
    let p = from_evidence(&evidence, ("R", "a"), ("R", "b")).unwrap();
    let a = analyze(&p, layout(), None).unwrap();
    assert_eq!(a.aligned_pairs, 2);
    assert_eq!(a.unresolved.len(), 2);
    assert_eq!(a.flat_bytes, None);
    assert_eq!(a.factorized_bytes, None);
    assert_eq!(a.wall, Wall::Unknown);
    assert!(from_evidence(&evidence, ("R", "a"), ("S", "b")).is_err());
    let mut run = cq_evidence::RunIdentity {
        program_hash: cq_cost_model::record::sha256("program"),
        configuration_hash: cq_cost_model::record::sha256("configuration"),
        admission: cq_evidence::Admission::Bag,
        run_id: "first".into(),
        completed: true,
    };
    for col in ["a", "b"] {
        let fact = evidence
            .relations
            .get_mut("R")
            .unwrap()
            .columns
            .get_mut(col)
            .unwrap()
            .heavy
            .as_mut()
            .unwrap();
        fact.source = cq_evidence::Source::Calibrated;
        fact.provenance.run = Some(run.clone());
    }
    let p = from_evidence(&evidence, ("R", "a"), ("R", "b")).unwrap();
    assert_eq!(analyze(&p, layout(), None).unwrap().aligned_pairs, 2);
    run.run_id = "second".into();
    evidence
        .relations
        .get_mut("R")
        .unwrap()
        .columns
        .get_mut("b")
        .unwrap()
        .heavy
        .as_mut()
        .unwrap()
        .provenance
        .run = Some(run);
    assert!(from_evidence(&evidence, ("R", "a"), ("R", "b")).is_err());
}

#[test]
fn chosen_keys_match_exhaustive_storage_cost_even_when_marginal_order_differs_from_rows() {
    // 1×111 exceeds 10×10 in rows, yet saves fewer bytes.
    let groups = [(1, 111), (10, 10), (12, 9), (1, 1), (0, 110), (10, 10)];
    let mut p = profile(&groups);
    p.keys.get_mut("1").unwrap().probes = Some(0);
    for max_keys in 0..=groups.len() {
        for setup_bytes in [0, 64, 1600, 5000] {
            let l = Layout {
                max_keys,
                setup_bytes,
                ..layout()
            };
            let a = analyze(&p, l, None).unwrap();
            let best = (0u32..(1 << groups.len()))
                .filter(|mask| mask.count_ones() as usize <= max_keys)
                .map(|mask| {
                    let mut cost = if mask == 0 { 0 } else { setup_bytes };
                    for (i, &(left, right)) in groups.iter().enumerate() {
                        cost += if mask & (1 << i) != 0 {
                            4 * (left + right) + 16
                        } else {
                            left * right * 8
                        };
                    }
                    u128::from(cost)
                })
                .min()
                .unwrap();
            assert_eq!(a.factorized_bytes, Some(best));
            assert_eq!(a.saved_bytes, p.total_pairs.unwrap() * 8 - best);
            assert_eq!(a.wall, Wall::Unknown);
            if max_keys == 2 && setup_bytes == 0 {
                assert_eq!(a.selected[0].key, "2");
                assert_eq!(a.selected[1].key, "1");
                assert_eq!(a.selected[1].probes, Some(0));
            }
        }
    }
}

#[test]
fn reject_inconsistent_or_overflowing_products() {
    let mut p = profile(&[(2, 2)]);
    p.total_pairs = Some(3);
    assert!(analyze(&p, layout(), None).is_err());
    let p = profile(&[(u64::MAX, u64::MAX)]);
    assert!(analyze(&p, layout(), None).is_err());
    let p = profile(&[(1 << 41, 1 << 29)]);
    let a = analyze(&p, layout(), None).unwrap();
    assert_eq!(a.flat_bytes, Some(1u128 << 73));
}

#[test]
fn runtime_needs_matching_complete_pairs_with_exact_outputs() {
    let p = profile(&[(40, 1000)]);
    let digest = cq_cost_model::record::sha256(b"canonical tuples");
    let mut pair = Pair {
        id: "a".into(),
        before_ns: 200,
        after_ns: 150,
        before_digest: digest.clone(),
        after_digest: digest,
    };
    let mut m = Measurements {
        fingerprint: analyze(&p, layout(), None).unwrap().fingerprint,
        pairs: vec![pair.clone()],
    };
    let compare = |m: &Measurements| analyze(&p, layout(), Some(m)).unwrap().wall;
    assert_eq!(compare(&m), Wall::Unknown);
    pair.id = "b".into();
    m.pairs.push(pair);
    assert_eq!(compare(&m), Wall::FasterInAllPairs);
    m.pairs[0].after_ns = 220;
    assert_eq!(compare(&m), Wall::NotDominant);
    m.pairs[1].after_digest = cq_cost_model::record::sha256(b"same count, different tuples");
    assert_eq!(compare(&m), Wall::OutputMismatch);
    let wrong = Layout {
        key_bytes: 0,
        ..layout()
    };
    assert!(analyze(&p, wrong, Some(&m)).is_err());
}

#[test]
fn incomplete_histogram_does_not_claim_coverage_or_offset_feasibility() {
    let mut p = profile(&[(100, 100)]);
    let l = Layout {
        max_residual_pairs: Some(20),
        ..layout()
    };
    p.total_pairs = Some(10_021);
    let a = analyze(&p, l, None).unwrap();
    assert_eq!(a.unpriced_pairs, Some(21));
    assert_eq!(a.residual_pairs, Some(21));
    assert_eq!(a.residual_fits, Some(false));
    p.total_pairs = Some(10_020);
    assert_eq!(analyze(&p, l, None).unwrap().residual_fits, Some(true));
    p.total_pairs = None;
    let a = analyze(&p, l, None).unwrap();
    assert_eq!(a.unpriced_pairs, None);
    assert_eq!(a.residual_fits, None);
    assert_eq!(a.residual_pairs, None);
    assert_eq!(a.flat_bytes, None);
}

#[test]
fn json_does_not_silently_drop_a_duplicate_key() {
    let p = r#"{"scope":"x","keys":{"k":{"left":1},"k":{"right":1}}}"#;
    assert!(
        serde_json::from_str::<Profile>(p)
            .unwrap_err()
            .to_string()
            .contains("duplicate product key")
    );
}

#[test]
fn uniform_masks_can_beat_both_flat_and_heavy_light_layouts() {
    use cq_cost_model::factorized_storage::Representation::*;
    let mut p = profile(&[(100, 100), (100, 20)]);
    let mut l = Layout {
        max_keys: 1,
        index_bytes: 128,
        ..layout()
    };
    let price = |p: &Profile, l| analyze(p, l, None).unwrap();
    let partial = price(&p, l);
    assert_eq!(partial.flat_bytes, Some(96_128));
    assert_eq!(partial.factorized_bytes, Some(17_008));
    assert_eq!(partial.least_payload, Some(Factorized));
    l.max_residual_pairs = Some(1000);
    assert_eq!(price(&p, l).least_payload, Some(Flat));
    l.uniform_bytes = Some(1024);
    assert_eq!(price(&p, l).least_payload, Some(Uniform));
    l.max_residual_pairs = None;
    assert_eq!(price(&p, l).least_payload, Some(Uniform));
    p.total_pairs = None;
    assert_eq!(price(&p, l).least_payload, None);
}
