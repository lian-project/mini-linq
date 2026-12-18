use super::*;

fn sorted(rows: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut rows: Vec<_> = rows.collect();
    rows.sort_unstable();
    rows
}

// Warshall over bits, starting with the actual adjacency (no reflexive seed).
fn closure(edges: &[(u32, u32)]) -> [u8; 4] {
    let mut rows = [0u8; 4];
    for &(x, y) in edges {
        rows[x as usize] |= 1 << y;
    }
    for k in 0..4 {
        for i in 0..4 {
            if rows[i] & (1 << k) != 0 {
                rows[i] |= rows[k];
            }
        }
    }
    rows
}

// Check the stronger component certificate as well as its diagonal projection:
// every member can reach and be reached from the root inside its component,
// and every cross-component edge has strictly decreasing rank.
fn check_ranks(vertices: &[Vertex], edges: &[(u32, u32)]) {
    let mut ranks = [usize::MAX; 4];
    let mut roots = [None; 4];
    for v in vertices {
        ranks[v.label as usize] = v.low;
        roots[v.low].get_or_insert(v.label);
    }
    let mut internal = Vec::new();
    for &(x, y) in edges {
        let (a, b) = (ranks[x as usize], ranks[y as usize]);
        assert_ne!(a, usize::MAX);
        assert_ne!(b, usize::MAX);
        if a == b {
            internal.push((x, y));
        } else {
            assert!(a > b, "rank violation on {x}->{y} in {edges:?}");
        }
    }
    let reach = closure(&internal);
    for v in vertices {
        let root = roots[v.low].unwrap();
        if v.label != root {
            assert_ne!(reach[root as usize] & (1 << v.label), 0, "{edges:?}");
            assert_ne!(reach[v.label as usize] & (1 << root), 0, "{edges:?}");
        }
    }
}

#[test]
fn all_directed_graphs_through_four_vertices() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    pool.install(|| {
        for n in 0..=4u32 {
            let mut edges = Vec::new();
            for mask in 0..(1u32 << (n * n)) {
                edges.clear();
                for x in 0..n {
                    for y in 0..n {
                        if mask & (1 << (x * n + y)) != 0 {
                            edges.push((x, y));
                        }
                    }
                }
                let reach = closure(&edges);
                let expected: Vec<_> = (0..n)
                    .filter(|&i| reach[i as usize] & (1 << i) != 0)
                    .map(|i| (i, i))
                    .collect();
                let (mut vertices, arcs) = graph(edges.iter().copied());
                mark(&mut vertices, &arcs, 0);
                check_ranks(&vertices, &edges);
                assert_eq!(sorted(answers(vertices)), expected, "{edges:?}");
                assert_eq!(
                    sorted(par_diagonal(edges.iter().copied(), 0)),
                    expected,
                    "{edges:?}"
                );
            }
        }
    });
}

#[test]
fn sparse_labels_parallel_arcs_and_singletons() {
    let edges = [
        (u32::MAX, 0),
        (0, u32::MAX),
        (0, u32::MAX),
        (0, 11),
        (11, 19),
        (19, 19),
        (19, 19),
        (23, 29),
        (23, 29),
    ];
    let expected = [(0, 0), (19, 19), (u32::MAX, u32::MAX)];
    assert_eq!(sorted(diagonal(edges)), expected);
    for workers in [1, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap();
        pool.install(|| assert_eq!(sorted(par_diagonal(edges, 0)), expected));
    }
}

#[test]
fn late_edges_join_earlier_ranges_before_parallel_dfs() {
    const N: u32 = 5000;
    let edges = (0..3)
        .flat_map(|j| (j * N..(j + 1) * N - 1).map(|i| (i, i + 1)))
        .chain([(N - 1, N), (2 * N - 1, 2 * N), (3 * N - 1, 1)])
        .chain((3 * N..4 * N - 1).map(|i| (i, i + 1)))
        .chain([(4 * N - 1, 3 * N + 1)]);
    let expected = (1..3 * N).chain(3 * N + 1..4 * N).map(|i| (i, i));
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    pool.install(|| assert!(sorted(par_diagonal(edges, 0)).into_iter().eq(expected)));
}

#[test]
fn gap_in_consecutive_labels_can_be_filled_later() {
    let edges = [(u32::MAX, 0), (0, 2), (2, 1), (1, 2), (1, 0), (0, 2)];
    let expected = [(0, 0), (1, 1), (2, 2)];
    assert_eq!(
        sorted(diagonal(edges.into_iter().filter(|_| true))),
        expected
    );
}

#[test]
fn deep_path_and_back_edge_do_not_use_the_call_stack() {
    const LAST: u32 = 100_000;
    let path = (0..LAST).map(|i| (i, i + 1));
    assert_eq!(diagonal(path.clone()).next(), None);
    let cycle = path.chain([(LAST, 1)]);
    assert!(
        sorted(diagonal(cycle))
            .into_iter()
            .eq((1..=LAST).map(|i| (i, i)))
    );
}

#[test]
fn interleaved_weak_components_with_acyclic_tails() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    pool.install(|| {
        let edges = (0..512u32)
            .flat_map(|i| (0..32).map(move |j| (j + i * 32, j + (i + 1) * 32)))
            .chain((0..32).step_by(2).map(|j| (j + 500 * 32, j + 32)));
        let expected =
            (1..=500).flat_map(|i| (0..32).step_by(2).map(move |j| (j + i * 32, j + i * 32)));
        assert!(sorted(par_diagonal(edges, 0)).into_iter().eq(expected));
    });
}
