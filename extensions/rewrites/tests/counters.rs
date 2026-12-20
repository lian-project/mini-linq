//! One finite fan experiment; this is not a WCOJ growth proof.
use cq_storage::counters::{self, Snapshot};
use cq_testkit::{Database, Rows, SCENARIOS, cq_semantics};

type Run = fn(&[(i32, i32)], &[(i32, i32)], &[(i32, i32)]) -> Rows;

macro_rules! runner {
    ($name:ident; $($rewrite:path),* $(,)?) => {
        #[allow(non_snake_case)]
        fn $name(R: &[(i32, i32)], S: &[(i32, i32)], T: &[(i32, i32)]) -> Rows {
            cq_rewrite_test_driver::adjacent_triangle! {
                pipeline {
                    $($rewrite,)*
                    mini_linq::passes::select,
                    mini_linq::passes::sequence, mini_linq::passes::sequential, mini_linq::passes::translate_pull
                }
            }.map(|(a, b, c)| vec![*a, *b, *c]).collect()
        }
    };
}

runner!(first;);
runner!(eager_distinct; cq_rewrites::eager_distinct);
runner!(min_driven; cq_rewrites::min_driven_intersections);
runner!(combined; cq_rewrites::eager_distinct, cq_rewrites::min_driven_intersections);

#[test]
fn canonical_prefixes_and_min_driven_intersections_reduce_fan_work() {
    let n = 48;
    let r: Vec<_> = (0..n).map(|b| (0, b)).collect();
    let s: Vec<_> = (0..n).flat_map(|b| (0..n).map(move |c| (b, c))).collect();
    let t = [(0, 0)]; // corpus T has declaration order (c, a)
    let database: Database = [
        ("R", r.as_slice()),
        ("S", s.as_slice()),
        ("T", t.as_slice()),
    ]
    .into_iter()
    .map(|(name, rows)| {
        (
            name.to_owned(),
            rows.iter().map(|(a, b)| vec![*a, *b]).collect(),
        )
    })
    .collect();
    let scenario = SCENARIOS
        .iter()
        .find(|s| s.name == "variable_at_a_time_triangle")
        .unwrap();
    let expected = cq_semantics::evaluate_cq(&scenario.parse_cq().unwrap(), &database);
    assert_eq!(expected, (0..n).map(|b| vec![0, b, 0]).collect());

    let measured = |run: Run| -> Snapshot {
        counters::reset();
        let actual = run(&r, &s, &t);
        let work = counters::snapshot();
        assert_eq!(actual, expected);
        assert!(work.distinct_insertions > 0);
        work
    };
    let first = measured(first);
    let eager_distinct = measured(eager_distinct);
    let min_driven = measured(min_driven);
    let combined = measured(combined);
    eprintln!(
        "fan n={n}: first={first:?}\neager_distinct={eager_distinct:?}\nsmallest={min_driven:?}\ncombined={combined:?}"
    );
    assert!(eager_distinct.rows_enumerated < first.rows_enumerated);
    assert!(eager_distinct.lookups < first.lookups);
    assert!(min_driven.rows_enumerated < first.rows_enumerated);
    // STR-FullKey makes eager_distinct's T[a,c] probe contains-only: neither a
    // successful witness nor exhaustion enters the storage cursor counters
    // (cq-print/access.rs::host_lookup, cq-storage/adaptive.rs::contains).
    // Its scans are R twice, S once and T once; payload cursors yield n R
    // rows and n*n S rows. Four scans, one R cursor and n S cursors exhaust.
    let n = n as u64;
    assert_eq!(eager_distinct.index_builds, 3);
    assert_eq!(eager_distinct.rows_enumerated, 2 * n * n + 3 * n + 1);
    assert_eq!(
        eager_distinct.cursor_steps,
        eager_distinct.rows_enumerated + n + 5
    );
    assert_eq!(eager_distinct.lookups, n * n + n + 1);
    assert_eq!(eager_distinct.candidate_insertions, 0);

    // MinDriven counts both S[b] and T[a], enumerates T's one c per b, and
    // checks S[b,c] (cq-physical-realization/intersection.rs). Its separate
    // eager S membership build scans n*n rows, replacing the n*n S payload
    // rows above, but candidate enumeration adds n rows. The extra build
    // scan also exhausts once: total rows rise by n and cursor steps by n+1.
    // Counts + candidate reads + membership checks cost four lookups per b,
    // plus the initial R[a] lookup, rather than quadratic T membership work.
    assert_eq!(combined.index_builds, eager_distinct.index_builds + 1);
    assert_eq!(combined.rows_enumerated, eager_distinct.rows_enumerated + n);
    assert_eq!(combined.cursor_steps, eager_distinct.cursor_steps + n + 1);
    assert_eq!(combined.lookups, 4 * n + 1);
    assert_eq!(combined.candidate_insertions, n);
    assert!(combined.lookups < eager_distinct.lookups);
    assert!(combined.rows_enumerated < min_driven.rows_enumerated);
    assert!(combined.rows_enumerated < first.rows_enumerated);
}

#[test]
#[allow(non_snake_case)]
fn active_min_driven_matches_authored_corpus_answers_and_empty_inputs() {
    let case = SCENARIOS
        .iter()
        .find(|s| s.name == "variable_at_a_time_triangle")
        .unwrap()
        .case()
        .unwrap();
    let rows = |name| {
        case.inputs
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap()
            .1
            .iter()
            .map(|r| (r[0], r[1]))
            .collect::<Vec<_>>()
    };
    let R = rows("R");
    let S = rows("S");
    let T = rows("T");
    for run in [first, eager_distinct, min_driven, combined] {
        assert_eq!(run(&R, &S, &T), case.expected_rows());
        assert!(run(&[], &S, &T).is_empty());
        assert!(run(&R, &[], &T).is_empty());
        assert!(run(&R, &S, &[]).is_empty());
    }
}
