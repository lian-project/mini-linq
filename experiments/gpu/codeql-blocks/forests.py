#!/usr/bin/env python3
"""Encode DominanceEdges.ql CSV without splitting any weakly connected component."""
from pathlib import Path
import sys

import numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import connected_components


def encode(src, dest, name, target):
    raw = np.loadtxt(src / f'{name}.csv', dtype=np.int64, skiprows=1, delimiter=',', ndmin=2)
    ids, index = np.unique(raw.ravel(), return_inverse=True)
    if len(ids) >= 2**32:
        raise ValueError('node codes exceed u32')
    rows = index.reshape(-1, 2).astype('<u4')
    _, first = np.unique(rows.view('<u8').ravel(), return_index=True)
    rows = rows[np.sort(first)]
    graph = csr_matrix((np.ones(len(rows), dtype=bool), rows.T), shape=(len(ids), len(ids)))
    count, cc = connected_components(graph, connection='weak')
    degree = np.diff(graph.indptr)
    # Only a sizing estimate: follow one parent per node. Evaluation and
    # validation retain ALL edges, including nodes with multiple parents.
    up = np.arange(len(ids), dtype=np.uint32)
    up[rows[:, 0]] = rows[:, 1]
    cost = (degree > 0).astype(np.int64)
    for _ in range(len(ids).bit_length()):
        if not np.any(cost[up]):
            break
        cost += cost[up]
        up = up[up]
    else:
        raise ValueError('cyclic parent pointers')
    weights = np.bincount(cc, weights=cost).astype(np.int64)
    partitions = np.zeros(count, dtype=np.uint32)
    batch = load = 0
    for i, size in enumerate(weights):
        if load and load + size > target:
            batch += 1
            load = 0
        partitions[i] = batch
        load += size
    part = partitions[cc]
    if not np.array_equal(part[rows[:, 0]], part[rows[:, 1]]):
        raise ValueError('a component was cut')
    print(name, 'edges', len(rows), 'multi-parent', (degree > 1).sum(), 'max depth estimate', cost.max())
    for b in range(batch + 1):
        subset = rows[part[rows[:, 0]] == b]
        nodes, local = np.unique(subset.ravel(), return_inverse=True)
        prefix = dest / f'{name}-{b:03}'
        local.astype('<u4').tofile(prefix.with_suffix('.u32'))
        ids[nodes].astype('<i8').tofile(prefix.with_suffix('.ids'))
        print(prefix.name, len(nodes), len(subset), cost[nodes].sum())


if __name__ == '__main__':
    src, dest = map(Path, sys.argv[1:3])
    dest.mkdir(exist_ok=True, parents=True)
    for relation in ['parent', 'postParent']:
        encode(src, dest, relation, int(sys.argv[3]) if len(sys.argv) > 3 else 400_000_000)
