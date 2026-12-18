# Generating and comparing workloads

A workload defines a question and its input. An engine computes the answer. A benchmark specifies which work the clock includes. Keep these three choices separate when comparing implementations.

| Task | Entry point | What to preserve |
| --- | --- | --- |
| Generate deterministic relations | [Generator](../benchmarks/workloads/src/generate.rs) and [dataset validation](../benchmarks/workloads/src/dataset.rs) | Query, generation configuration, seed, scenario, scale and row counts |
| Prepare TPC-H inputs | [Export script](../benchmarks/gpu/compare/export_tpch.py) and [CPU methodology](../benchmarks/workloads/tpch-methodology.txt) | Source version, scale factor, representation, ordering and input hashes |
| Run TPC-H queries | [CPU workloads](../benchmarks/workloads) and [GPU application](../applications/tpch/gpu) | Query variant, plan, selected columns and canonical answers |
| Compare hardware targets | [CPU storage](../benchmarks/storage), [CUDA](../benchmarks/gpu) and [Metal](../benchmarks/metal) | Machine, toolchain, build flags, warmup, repetition order and clock boundaries |

For recursive workloads such as DOOP and the Datalog oracle, use [SRDatalog](https://github.com/lian-project/srdatalog). Its `applications/` directory retains the original paths. For comparisons across the split, record both the SRDatalog revision and its pinned MiniLinq revision.

## Start with correctness

The CPU workload commands require the DuckDB CLI on `PATH` or `DUCKDB_CLI` pointing to the executable. Run from the repository root. These are separate operations, not prerequisites for the [Rust examples](API.md).

```sh
cargo xtask golden
cargo xtask fuzz --cases 20
```

`Coverage` plants valid witnesses and near misses. `EmptyInput` tests a missing input; `NoMatch` tests a nonmatching distribution. Changing the scale is not a substitute for either. A query can produce the correct count but the wrong rows. Prefer full answer comparison; explicitly label a digest or count-only check.

## Collect comparable timings

Run `cargo xtask bench --tpch --sf 0.1` for the small CPU comparison after reviewing the [timing protocol](../tools/README.md). The [retail workload matrix](../benchmarks/workloads/README) is not a claim of complete, audited TPC-H coverage.

1. Record the Git revision, dataset identity, generator arguments and selected plan. Preserve the unmodified raw outputs separately from derived tables.
2. Name the timed interval: loading, index building, evaluation, output transfer and serialization are distinct costs. Do not compare a kernel-only time to a process wall time.
3. Record validation failures, unsupported plans and timeouts alongside successful runs. A missing answer is not a zero-duration measurement.
4. Keep large generated inputs and traces out of source control. Report the run command and enough metadata to reconstruct the inputs.

A benchmark may select a public pipeline or supply evidence. Production compiler and runtime crates must not depend on generators, runners or experiment scripts.
