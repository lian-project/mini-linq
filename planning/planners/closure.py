"""Offline placement of binary transitive closure on whole weak components.

The target is a bound on answer rows per source window, not peak memory.
Only source IDs are windowed: every lookup sees the full component. The
planner consumes dense edge IDs, never benchmark or relation names.
"""
from dataclasses import dataclass
import heapq

import numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import connected_components


@dataclass(frozen=True)
class Batch:
    rank: int
    index: int
    nodes: np.ndarray  # local ID -> global ID, sorted
    edges: np.ndarray  # dense local endpoints
    ends: tuple[int, ...]  # exclusive source window ends
    bound: int


def _bounds(graph, component, sizes):
    # Pointer doubling sums depths exactly on single-parent forests. Stop at
    # branching vertices; a branching leaf can charge all its parents' paths,
    # even if some overlap. For interior branches and cycles use the entire
    # component as a safe per-source ceiling (including self-reachability).
    degree = np.diff(graph.indptr)
    single = degree == 1
    up = np.arange(len(degree), dtype=graph.indices.dtype)
    up[single] = graph.indices[graph.indptr[:-1][single]]
    depth = single.astype(np.int64)
    span = 1
    while span < len(up) and np.any(depth[up]):
        depth += depth[up]
        up = up[up]
        span *= 2
    branching = degree > 1
    unsafe = np.zeros(len(sizes), dtype=bool)
    unsafe[component[depth[up] != 0]] = True
    if branching.any():
        parents = graph.indices
        unsafe[component[parents[branching[parents]]]] = True
        # Only sum paths for leaves; a parent is never one of these leaves.
        leaves = np.flatnonzero(branching & ~unsafe[component])
        for node in leaves:
            paths = parents[graph.indptr[node]:graph.indptr[node + 1]]
            depth[node] = min(sizes[component[node]], len(paths) + depth[paths].sum())
    if unsafe.any():
        mask = unsafe[component] & (degree != 0)
        depth[mask] = sizes[component[mask]]
    return depth


def _place(weights, target, workers):
    # Longest processing time first across workers. Preserve input component
    # order on one worker so a benchmark's batches have stable local IDs.
    order = range(len(weights)) if workers == 1 else np.argsort(-weights, kind='stable')
    queue = [(0, rank) for rank in range(workers)]
    sizes = [0] * workers
    indices = [0] * workers
    partition = np.empty(len(weights), dtype=np.int64)
    names = {}
    for i in order:
        total, rank = queue[0]
        size = int(weights[i])
        if sizes[rank] and sizes[rank] + size > target:
            indices[rank] += 1
            sizes[rank] = 0
        sizes[rank] += size
        partition[i] = names.setdefault((rank, indices[rank]), len(names))
        heapq.heapreplace(queue, (total + size, rank))
    return partition, names


def _windows(bounds, target):
    prefix = np.cumsum(bounds, dtype=np.int64)
    ends = []
    start = 0
    base = 0
    while start < len(prefix):
        end = int(prefix.searchsorted(base + target, side='right'))
        if end <= start:
            raise ValueError('one source exceeds the answer budget')
        base = int(prefix[end - 1])
        ends.append(end)
        start = end
    return tuple(ends), base


def plan(rows, nodes, target, workers):
    """Yield checked batches one at a time; uint32 offsets bound each window."""
    if not 0 < target < 2**32 or workers < 1:
        raise ValueError('expected a positive u32 answer budget and positive worker count')
    if not 0 <= nodes < 2**32 or (len(rows) and (rows.min() < 0 or rows.max() >= nodes)):
        raise ValueError('endpoint outside dense u32 domain')
    if not len(rows):
        return
    graph = csr_matrix((np.ones(len(rows), dtype=bool), rows.T), shape=(nodes, nodes))
    count, component = connected_components(graph, connection='weak')
    sizes = np.bincount(component)
    bounds = _bounds(graph, component, sizes)
    del graph
    if bounds.max() > target:
        raise ValueError('one source exceeds the answer budget')
    weights = np.zeros(count, dtype=np.int64)
    np.add.at(weights, component, bounds)
    partition, names = _place(weights, target, workers)
    part = partition[component]
    edge_batch = part[rows[:, 0]]
    if not np.array_equal(edge_batch, part[rows[:, 1]]):
        raise ValueError('a component was cut')
    for (rank, index), b in names.items():
        subset = rows[edge_batch == b]
        local_nodes, local = np.unique(subset.ravel(), return_inverse=True)
        costs = bounds[local_nodes]
        ends, total = _windows(costs, target)
        start = 0
        for end in ends:
            if not start < end <= len(costs) or costs[start:end].sum() > target:
                raise ValueError('invalid source window')
            start = end
        if start != len(costs):
            raise ValueError('incomplete source windows')
        yield Batch(rank, index, local_nodes, local.reshape(-1, 2).astype('<u4'), ends, total)
