#[test]
fn packaged_facade_accepts_an_external_rewrite() {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Key(i32);
    // Inputs are sets. Projection, not duplicate input rows, requires the
    // sort-backed answer boundary inspected by the external rewrite.
    let rows = [(Key(1), 0_i32), (Key(1), 1), (Key(2), 2)];
    let answer: Vec<_> = mini_linq::compile! {
        pipeline { structures = [external_pass_fixture::accept_sort(a + (b * c))]; }
        struct Q; relation rows(x: Key, i: i32); answer(x) :- rows(x, i);
    }
    .collect();
    assert_eq!(answer.len(), 2);
    assert!(std::ptr::eq(answer[0].0, &rows[0].0));
}

#[test]
fn external_connected_order_replaces_the_default_without_changing_emitted_rust() {
    let r = [(1_i32, 2_i32), (3, 4)];
    let s = [(2_i32, 5_i32), (4, 9)];
    let t = [(5_i32, 6_i32), (7, 8)];
    macro_rules! query {
        ($($pipeline:tt)*) => {
            mini_linq::compile! {
                $($pipeline)*
                struct Q;
                relation r(x:i32, y:i32);
                relation t(z:i32, w:i32);
                relation s(y:i32, z:i32);
                answer(x,w) :- r(x,y), t(z,w), s(y,z);
            }
        };
    }
    // An explicit plan suppresses implicit decomposition; keep that phase fixed.
    macro_rules! replacement {
        ($($observation:tt)*) => {
            query! {
                $($observation)*
                pipeline {
                    plan = external_pass_fixture::connected;
                    decompose = [mini_linq::passes::plan_sequential];
                }
            }
        };
    }
    let stock = query!(observe { boundary = relational_plan; stage = ::core::stringify; } pipeline {});
    let expected = query! {
        observe { boundary = relational_plan; stage = ::core::stringify; }
        pipeline { plan = mini_linq::passes::plan(order(r,s,t)); }
    };
    assert_eq!(stock, expected, "the bridge s must move ahead of t");
    assert_eq!(stock, replacement!(observe { boundary = relational_plan; stage = ::core::stringify; }));
    assert_eq!(
        query!(observe { boundary = final_rust; stage = ::core::stringify; } pipeline {}),
        replacement!(observe { boundary = final_rust; stage = ::core::stringify; }),
    );
    assert_eq!(replacement!().collect::<Vec<_>>(), [(&1, &6)]);
}

#[test]
fn packaged_testkit_supplies_corpus_oracles_and_authored_rewrites() {
    let scenario = cq_testkit::SCENARIOS
        .iter()
        .find(|scenario| scenario.name == "triangle")
        .unwrap();
    let case = scenario.case().unwrap();
    assert_eq!(
        cq_testkit::cq_semantics::evaluate_cq(&case.parse_cq().unwrap(), &case.database()),
        case.expected_rows()
    );
    let source = scenario.parse_physical().unwrap();
    let target = cq_testkit::rewrites::merged(&source).unwrap();
    cq_testkit::physical::contract::check(&target).unwrap();
    cq_testkit::physical::check_rewrite(&source, &target).unwrap();
}
