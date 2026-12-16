//! Positive transitive closure restricted to the diagonal. Only endpoints of
//! input edges are interned; neither vertex labels nor path counts size a table.
use crate::HashMap;
use rayon::prelude::*;

/// Emit `(v, v)` once for every vertex on a nonempty directed cycle. Expected
/// linear time (hash interning) and linear space, including both DFS stacks.
pub fn diagonal(edges: impl IntoIterator<Item = (u32, u32)>) -> impl Iterator<Item = (u32, u32)> {
    let (mut vertices, arcs) = graph(edges);
    mark(&mut vertices, &arcs, 0);
    answers(vertices)
}

/// Dispatch independent ranges of weak components to the current Rayon pool.
/// Use serial DFS for small graphs or when edge order offers no useful split.
pub fn par_diagonal(
    edges: impl IntoIterator<Item = (u32, u32)>,
    threshold: usize,
) -> impl Iterator<Item = (u32, u32)> {
    let (mut vertices, arcs) = graph(edges);
    // A few thousand vertices per task amortize scheduling and the DFS stacks.
    const MIN_BATCH: usize = 4096;
    let mut cuts = Vec::new();
    if arcs.len() >= threshold && vertices.len() > 2 * MIN_BATCH {
        let workers = rayon::current_num_threads();
        if workers > 1 {
            let grain = vertices.len().div_ceil(4 * workers).max(MIN_BATCH);
            cuts = partition(vertices.len(), &arcs, grain);
        }
    }
    if cuts.is_empty() {
        mark(&mut vertices, &arcs, 0);
    } else {
        let mut rest = vertices.as_mut_slice();
        let mut base = 0;
        let mut tasks = Vec::with_capacity(cuts.len());
        for end in cuts {
            let (batch, tail) = rest.split_at_mut(end - base);
            tasks.push((base, batch));
            rest = tail;
            base = end;
        }
        tasks
            .into_par_iter()
            .for_each(|(base, batch)| mark(batch, &arcs, base));
    }
    answers(vertices)
}

struct Vertex {
    label: u32,
    cyclic: bool,
    first: usize,
    // Tarjan preorder: 0 before discovery, MAX after removal from `active`.
    number: usize,
    low: usize,
}

struct Arc {
    // Distinct endpoints are a subset of the u32 label space. Both IDs fit
    // in one 64-bit word even though the number of arcs need not fit in u32.
    source: u32,
    target: u32,
    next: usize,
}

// Build linked adjacency in one pass. Self edges decide singleton membership
// directly and can be omitted from both the weak and strong traversals.
fn graph(edges: impl IntoIterator<Item = (u32, u32)>) -> (Vec<Vertex>, Vec<Arc>) {
    let edges = edges.into_iter();
    let hint = edges.size_hint().0;
    let mut ids = HashMap::<u32, u32>::default();
    let mut vertices = Vec::with_capacity(hint);
    let mut arcs = Vec::with_capacity(hint);
    let mut base = 0;
    let mut dense = 0;
    for (from, to) in edges {
        let mut intern = |label: u32| {
            // A consecutive prefix of first-seen labels needs no hash table.
            // Freeze it at the first gap; even a later fill goes in the map.
            let id = vertices.len();
            if id == 0 {
                base = label;
            }
            let offset = label.wrapping_sub(base) as usize;
            if offset < dense {
                return offset;
            }
            if dense == id && offset == id {
                dense += 1;
            } else {
                if ids.is_empty() {
                    ids.reserve(hint.saturating_sub(dense));
                }
                let index = *ids.entry(label).or_insert(id as u32) as usize;
                if index != id {
                    return index;
                }
            }
            vertices.push(Vertex {
                label,
                cyclic: false,
                first: usize::MAX,
                number: 0,
                low: 0,
            });
            id
        };
        let source = intern(from);
        if from == to {
            vertices[source].cyclic = true;
        } else {
            let target = intern(to);
            let next = std::mem::replace(&mut vertices[source].first, arcs.len());
            arcs.push(Arc {
                source: source as u32,
                target: target as u32,
                next,
            });
        }
    }
    (vertices, arcs)
}

fn answers(vertices: Vec<Vertex>) -> impl Iterator<Item = (u32, u32)> {
    vertices
        .into_iter()
        .filter_map(|v| v.cyclic.then_some((v.label, v.label)))
}

// Iterative Tarjan. `first` is the suspended DFS frame's next arc. A tree
// child returns its lowlink on unwind; an already discovered target contributes
// its preorder only while still active (MAX cannot decrease a lowlink).
fn mark(vertices: &mut [Vertex], arcs: &[Arc], base: usize) {
    let mut path = Vec::new();
    let mut active = Vec::new();
    let mut clock = 0;
    #[cfg(test)]
    let mut rank = 0;
    for start in 0..vertices.len() {
        if vertices[start].number != 0 {
            continue;
        }
        path.push(start);
        while let Some(&v) = path.last() {
            let vertex = &mut vertices[v];
            if vertex.number == 0 {
                clock += 1;
                vertex.number = clock;
                vertex.low = clock;
                active.push(v);
            }
            if let Some(arc) = arcs.get(vertex.first) {
                vertex.first = arc.next;
                let w = arc.target as usize - base;
                let number = vertices[w].number;
                if number == 0 {
                    path.push(w);
                } else {
                    vertices[v].low = vertices[v].low.min(number);
                }
                continue;
            }
            path.pop();
            let low = vertex.low;
            if low == vertex.number {
                // The suffix down to v is precisely one SCC. A singleton is
                // cyclic only if graph construction saw its self edge.
                let multiple = active.last() != Some(&v);
                loop {
                    let w = active.pop().unwrap();
                    vertices[w].cyclic |= multiple;
                    vertices[w].number = usize::MAX;
                    // Tests retain the component's sink-first rank in the dead lowlink.
                    #[cfg(test)]
                    {
                        vertices[w].low = rank;
                    }
                    if w == v {
                        break;
                    }
                }
                #[cfg(test)]
                {
                    rank += 1;
                }
            }
            if let Some(&parent) = path.last() {
                vertices[parent].low = vertices[parent].low.min(low);
            }
        }
    }
}

// A split at k is safe if all earlier arcs have both endpoints below k and
// all later arcs have both endpoints at least k. Record promising splits in
// order, retracting any a later endpoint invalidates. Interleaved components
// can share a batch: no union-find, vertex permutation or arc rewrite needed.
fn partition(n: usize, arcs: &[Arc], grain: usize) -> Vec<usize> {
    let mut cuts = Vec::new();
    let mut frontier = 0;
    let mut last = 0;
    for arc in arcs {
        let lo = arc.source.min(arc.target) as usize;
        let hi = arc.source.max(arc.target) as usize;
        while lo < last {
            cuts.pop();
            last = cuts.last().copied().unwrap_or(0);
        }
        if lo >= frontier && lo - last >= grain && n - lo >= grain {
            cuts.push(lo);
            last = lo;
        }
        frontier = frontier.max(hi + 1);
    }
    if !cuts.is_empty() {
        cuts.push(n);
    }
    cuts
}

#[cfg(test)]
mod tests;
