use cq_cost_model::skew::keyed::{Error, Profile, Scope, TopKCoverage, Work};

fn scope(query: &str) -> Scope {
    Scope {
        input: "graph/dictionary-1".into(),
        domain: "vertex".into(),
        query: query.into(),
        operator: "first expansion with delta 0".into(),
        epoch: 1,
    }
}

#[test]
fn align_by_key_and_sum_conditional_work() {
    let s = scope("tc");
    let p = Profile::observe(s.clone(), [(7, 1000, 0), (3, 2, 6), (3, 1, 4), (4, 1, 14)]).unwrap();
    assert_eq!(
        p.total(),
        Work {
            probes: 1004,
            children: 30
        }
    );
    assert_eq!(
        p.at(&s, &7),
        Some(Work {
            probes: 1000,
            children: 0
        })
    );
    assert_eq!(p.at(&s, &9), Some(Work::default()));
    assert_eq!(
        p.top(&s, 1).unwrap(),
        vec![(
            &3,
            Work {
                probes: 3,
                children: 16
            }
        )]
    );
    let pressure = p.pressure(2.try_into().unwrap());
    assert_eq!(
        (
            pressure.peak,
            pressure.fair,
            pressure.above_fair,
            pressure.excess
        ),
        (16, 15, 1, 1)
    );
    for other in [
        scope("sg"),
        Scope {
            epoch: 2,
            ..s.clone()
        },
        Scope {
            operator: "after distinct".into(),
            ..s.clone()
        },
    ] {
        assert!(p.top(&other, 1).is_none());
        assert!(p.at(&other, &3).is_none());
    }
}

#[test]
fn top_k_coverage_only_in_same_dictionary_and_domain() {
    let s = scope("tc");
    let p = Profile::observe(s.clone(), [(1, 1, 10), (2, 1, 3), (3, 1, 3), (4, 1, 3)]).unwrap();
    let q = Profile::observe(scope("sg"), [(1, 1, 4), (2, 1, 9), (4, 1, 1), (5, 1, 11)]).unwrap();
    assert_eq!(
        p.top_k_coverage(&q, 2).unwrap(),
        TopKCoverage {
            k: 2,
            min: 4,
            max: 13,
            ideal: 20
        }
    );
    assert_eq!(
        p.top_k_coverage(&q, 3).unwrap(),
        TopKCoverage {
            k: 3,
            min: 5,
            max: 14,
            ideal: 24
        }
    );
    assert_eq!(
        p.top_k_coverage(&q, 99).unwrap(),
        TopKCoverage {
            k: 4,
            min: 14,
            max: 14,
            ideal: 25
        }
    );
    assert_eq!(p.top_k_coverage(&q, 0).unwrap().ideal, 0);
    for other in [
        Scope {
            input: "elsewhere".into(),
            ..s.clone()
        },
        Scope {
            domain: "edge".into(),
            ..s.clone()
        },
    ] {
        let q = Profile::observe(other, [(1, 1, 10)]).unwrap();
        assert_eq!(p.top_k_coverage(&q, 1), Err(Error::DifferentKeySpace));
    }
}

#[test]
fn arithmetic_is_checked_and_no_work_is_not_a_hot_key() {
    let s = scope("q");
    let m = u64::MAX;
    assert!(matches!(
        Profile::observe(s.clone(), [(1, m, m), (2, m, m)]),
        Err(Error::Overflow)
    ));
    let p = Profile::observe(s.clone(), [(0, 1, 0)]).unwrap();
    assert!(p.top(&s, 32).unwrap().is_empty());
    assert_eq!(p.pressure(8.try_into().unwrap()).peak, 0);
    assert!(matches!(
        Profile::observe(scope(""), [(0, 1, 1)]),
        Err(Error::IncompleteScope)
    ));
}
