use super::*;

// Generate every partial permutation without consulting the variable order.
// It is legal iff the first read supplying each requested variable, in order
// and with repeats removed, visits every position of the trace in sequence.
fn oracle(q: &[&[usize]], initial: &[usize], order: &[usize]) -> BTreeSet<Vec<usize>> {
    let mut legal = BTreeSet::new();
    let mut pending = vec![Vec::<usize>::new()];
    while let Some(trace) = pending.pop() {
        let mut next = 0;
        let covered = order.iter().all(|v| {
            if initial.contains(v) {
                return true;
            }
            let Some(at) = trace.iter().position(|&id| q[id].contains(v)) else {
                return false;
            };
            if at > next {
                return false;
            }
            if at == next {
                next += 1;
            }
            true
        });
        for id in 0..q.len() {
            if trace.contains(&id) {
                continue;
            }
            let mut longer = trace.clone();
            longer.push(id);
            pending.push(longer);
        }
        if covered && next == trace.len() {
            legal.insert(trace);
        }
    }
    legal
}

#[test]
fn introducing_reads_match_partial_permutations() {
    let mut proof = std::env::var_os("CQ_ROCQ_LOWERING").map(|path| (path, String::from(
        "From Stdlib Require Import List.\nFrom Calculus Require Lowering.\nImport ListNotations.\n")));
    // Two identical occurrences compete at the root; later choices can
    // supply multiple variables at once or leave another read necessary.
    let joins: &[&[usize]] = &[&[0, 1], &[0, 1], &[0, 2], &[1, 2], &[2, 3]];
    type Case<'a> = (&'a [&'a [usize]], &'a [usize], &'a [usize], &'a [usize]);
    let cases: &[Case<'_>] = &[
        (&[], &[], &[], &[]),
        (joins, &[], &[0, 1, 2, 3], &[]),
        (joins, &[3], &[3, 2, 1, 0], &[]),
        (joins, joins[0], &[0, 1, 2, 3], &[0]),
        (joins, joins[0], &[1, 0], &[0]),
        (&[&[0], &[0, 1]], &[], &[0, 2], &[]),
    ];
    for (case, &(q, initial, order, prefix)) in cases.iter().enumerate() {
        let n = q
            .iter()
            .copied()
            .flatten()
            .chain(order)
            .max()
            .map_or(0, |v| v + 1);
        let model = Model {
            occurrences: q
                .iter()
                .enumerate()
                .map(|(clause, vars)| Occurrence {
                    clause,
                    rows: Selection {
                        relation: format!("R{}", vars.len()),
                        fixed: vec![],
                    },
                    changing: prefix.contains(&clause),
                    member: !prefix.is_empty(),
                    columns: vars.iter().enumerate().map(|(i, &v)| (v, i)).collect(),
                })
                .collect(),
            changing: prefix.first().copied(),
            names: (0..n).map(|v| format!("v{v}")).collect(),
            holders: (0..n)
                .map(|v| (0..q.len()).filter(|&id| q[id].contains(&v)).collect())
                .collect(),
            sizes: vec![Some(1.0); q.len()],
            facts: &HashMap::new(),
            sequences: &HashMap::new(),
            expected: RefCell::default(),
            read: RefCell::default(),
        };
        let supplied = initial.iter().fold(0u64, |mask, v| mask | 1 << v);
        let expected = oracle(q, initial, order);
        for prefer_last in [false, true] {
            let owners = model
                .holders
                .iter()
                .map(|ids| {
                    if prefer_last {
                        ids.last().copied().unwrap_or(UNBOUND)
                    } else {
                        UNBOUND
                    }
                })
                .collect::<Vec<_>>();
            let mut stack = prefix.to_vec();
            let mut traces = BTreeSet::new();
            assert!(
                model.lowerings(order, &owners, supplied, &mut stack, &mut |trace| {
                    let suffix = trace.strip_prefix(prefix).unwrap();
                    assert!(traces.insert(suffix.to_vec()), "duplicate {trace:?}");
                    true
                })
            );
            assert_eq!(stack, prefix);
            assert_eq!(traces, expected, "case {case}, prefer_last={prefer_last}");
            if !traces.is_empty() {
                let mut calls = 0;
                assert!(
                    !model.lowerings(order, &owners, supplied, &mut stack, &mut |trace| {
                        calls += 1;
                        let suffix = trace.strip_prefix(prefix).unwrap();
                        assert!(traces.contains(suffix));
                        if let Some(v) = order.iter().find(|v| !initial.contains(v)) {
                            let ids = &model.holders[*v];
                            assert_eq!(
                                suffix.first(),
                                if prefer_last { ids.last() } else { ids.first() }
                            );
                        }
                        false
                    })
                );
                assert_eq!(calls, 1);
                assert_eq!(stack, prefix);
            }
            if let Some((_, text)) = &mut proof {
                let actual = traces.into_iter().collect::<Vec<_>>();
                let args = format!("{q:?} {initial:?} {order:?} {actual:?}").replace(',', ";");
                text.push_str(&format!("Example lowering_{case}_{prefer_last} : Lowering.agrees {args} = true.\nProof. vm_compute. reflexivity. Qed.\n"));
            }
        }
    }
    if let Some((path, text)) = proof {
        std::fs::write(path, text).unwrap();
    }
}
