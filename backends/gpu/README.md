# Experimental GPU Sequence backend

This workspace builds MiniLinq's Sequence compiler, device-column providers,
GPU runtimes and TPC-H queries. Use [`gpu-relational-runtime`](relational-runtime/src/lib.rs)
for packed tuples, radix sets and candidate arenas. For recursive programs,
see the [SRDatalog GPU guide](https://github.com/Lian-Project/srdatalog/blob/HEAD/backends/gpu/README.md); Datalog rounds,
sweep closure and union projection are built in that repository.

**Audit scope (2026-11-02):** implementation descriptions below were checked
against repository revision `7e187597c478cfcbc5ff9daf61c520c3ce984106`.
Commands are reproduction instructions, not evidence that this revision passed
them. Measurement tables are retained historical results at their cited
revisions/dates, not current benchmark baselines or current test inventories.
Where a retained claim lacks a checked-in measurement artifact, it is explicitly
marked unverified. Do not compare different query versions, timing boundaries,
or profiled and unprofiled runs as a paired speedup.

The main workspace uses checked Sequence programs, resident compressed columns,
and explicit GPU grading. `cq-gpu-sequence` exposes `machine()` and the direct
`translate(&Program, &Analysis)` API alongside the pipeline macros
`machine_grade!` and `translate!`. The grading macro checks the authored grades
against `machine()`; it does not assign placements or choose a plan.

A GPU pipeline explicitly selects `sequence = ::mini_linq::passes::sequence`,
records its decomposition with `decompose = [...]`, then selects
`grade = ::cq_gpu_sequence::machine_grade` and
`print = ::cq_gpu_sequence::translate`. Sequence rewrites carry decisions:
`store_level` places storage, `tile` records tile size and items, `choose`
records guarded alternatives, `output` records publication protocol/capacity,
and `grade` records machine placements. Canonicalization remains a Sequence
`canon` term with its recorded implementation. Translator rejection is not a
license to substitute another query or plan.

The translator must decide nothing (T-Gpu, `doc/formal/backend_ir.tex`
§"Refinement and the emitter"): kernels, barriers and launch shapes come from
grading and recorded analysis. The former emitter decisions are now checked
records: `Partition::{One,Tiles,Fanout,DynamicTiles}` and kernel occupancy for dispatch
geometry, `Publication::DeferredRange`, `OffsetScan::DeviceExclusive`,
`FoldCompletion::BlockPartials`, `InitialCapacity` (GPU-DispatchReservation)
and recorded metadata synchronization. A dispatch without a tile decision is
no longer launched as one block: `Partition::One { max_rows }` requires
evidence that the root fits one block pass with no expansion after it
(GPU-OnePart), and an expanding root that fits one tile records `Fanout`, whose
resident blocks split disjoint child intervals (GPU-ChildSlice). The old literal
grid cap and one-block offset/fold completion are historical. See [Sequence contract §6](../../doc/SEQUENCE-PLAN.md#6-experimentsgpusequence-cuda-translation-replaces-experimentsgpuprinter-at-cutover),
[`realize.rs`](sequence/core/src/realize.rs), and
[`emit.rs`](sequence/core/src/emit.rs). New decisions must likewise be recorded
and checked before emission.

Rust `if`/`let` expressions remain opaque, total Rust. Device execution requires
identity representation for every column read; codec-backed reads execute on the
host. Device Rust uses cuda-oxide-specialized callables with query-closed inputs
captured on the host, without arithmetic recognition or wrapping rewrites.
Only `where` predicates compare encoded columns: closed operands use the recorded
column codec once on the host. Provider traits supply scalar widths and bounds.
Computed bindings are lane-local values; sibling lanes may read parent-owned
values through their owner index, but maps never write shared parent slots.
Resident inputs retain their owning pool. A query whose inputs are entirely host
values acquires the shared device-0 thread pool for its recorded GPU publications.

## Build and run

The [GPU manifest](Cargo.toml) pins [cuda-oxide](https://github.com/Lian-Project/cuda-oxide)
and [RCCL](https://github.com/Lian-Project/rccl) by commit and lists the local
patches. Use the exact cuda-oxide revision from that manifest. Set the
`backend` path in [the wrapper configuration](.cargo/cuda-oxide.toml) to your
built `librustc_codegen_cuda.so`.
Radix, merge, count, scan and range scratch take an allocator, and the runtime
passes its RCCL pool so no CUB/Thrust scratch is allocated outside the pool.
It uses cuda-oxide's Rust **1.99.1** SIMT toolchain, with `RUSTC_BOOTSTRAP=1`
configured for the compiler backend. Build the backend and install `cargo-oxide`
from that pinned fork's nested `cuda-oxide/` workspace; the backend path is
configured in `.cargo/cuda-oxide.toml`.
The monorepo keeps host crates at its root and device/codegen crates under
`cuda-oxide/crates`. Rebuild the configured release backend from the pinned
checkout with `RUSTC_BOOTSTRAP=1 cargo build --release --lib --target-dir target`
in `cuda-oxide/crates/rustc-codegen-cuda`.
The configured backend is built from that pinned commit ("Remove quadratic
passes from the device pipeline"). Measured against the previous pin
`299eda41b` on `cq-gpu-sequence-runtime` (530 device functions): device
pipeline about 52 s to 16 s, with byte-identical PTX for it and the four device
crates below it (evidence: `design-notes/oxide-profile/`).

The shared host bindings require CUDA 13.0 or newer. With the HPC SDK layout,
bindgen also needs the separate cuRAND headers under `math_libs`.
From this directory, with that backend:

```sh
export CUDA_HOME=/opt/nvidia/hpc_sdk/Linux_x86_64/25.9/cuda/13.0
export BINDGEN_EXTRA_CLANG_ARGS=-I/opt/nvidia/hpc_sdk/Linux_x86_64/25.9/math_libs/13.0/targets/x86_64-linux/include
cargo oxide build --arch sm_89 -- --release --workspace
cargo oxide test --arch sm_89 -- --release --workspace
```

Release build dependencies also use optimization level 3: the build-time
compression catalog shares CUDA-containing crates with the runtime, and their
device address-space lowering requires optimized codegen.

The workspace's `.cargo/cuda-oxide.toml` selects `sm_89` and enables
`CUDA_OXIDE_MATERIALIZE_CUBIN` for the **cargo-oxide wrapper**. This is equivalent
to passing `--materialize-cubin --arch sm_89`: ordinary device code keeps the
LLVM optimization/PTX pipeline, and provenance-checked `ptxas` assembles its
native cubin during the build. Materialization does not force the different
libNVVM optimizer. Artifacts that require NVVM IR retain their libNVVM/nvJitLink
route. At the final host link, retained local/dependency inputs produce
`__cuda_oxide_linked` for cross-crate generic kernels (including RCCL), using
the same PTX merge semantics as the nonmaterialized loader. Compile-only inputs
live in unanchored, linker-excluded archive members; they are not embedded in
the final runtime image or parsed by module loading.
`cuda-host::load_bundle` selects each ordinary module's cubin; the generic loader
selects the linked cubin instead of merging PTX at runtime. Keep invoking
`cargo oxide`, not raw `cargo`; the wrapper fingerprints the compiler/toolkit
inputs and supplies the required
materializer handshake. Do not set the internal materialization variable around
raw Cargo. Cubins target the configured GPU architecture rather than providing
the runtime PTX bridge to other architectures; rebuild with the appropriate
`--arch` when changing GPUs.

Formatting needs no CUDA toolchain: run `cargo fmt --all --check` from this
directory. `--all` also checks local path dependencies outside this workspace.
To exercise formatting without changing files or failing on existing style
differences, use `cargo fmt --all -- --emit stdout`; `--check` additionally
requires every included source to already match rustfmt.

### Lookup/Expand child counters

Build with `CQ_EXPANSION_COUNTERS=1` to instrument GPU Sequence and CPU pull
expansions. This is a **compile-time** opt-in; build scripts track its presence,
so rebuilding without it restores the uninstrumented generated code. Do not
use a counter build for timings. No Rust expression or Rust type is inspected.

```sh
CQ_EXPANSION_COUNTERS=1 cargo oxide build --arch sm_89 -- --release -p cq-gpu-tpch
# Run the chosen query, saving stderr as counters.log.
python3 ../../tools/expansion_report.py < counters.log
```

GPU counters sum `u64` children at each fused range expansion **before**
downstream closing predicates/lookups. The block leader adds the collective
child count, never one atomic per lane/child. Deferred range publication counts
the same children without materializing them. Only the successful capacity
attempt is reported; overflow attempts are not observations. Static IDs are
the checked Sequence program/module, publication definition, and expansion
ordinal in its emitted chains.

`cq_expansion` stderr records contain `rule`, `variant`, `iteration`, `program`,
`definition`, `stage`, and `children`. `cq_expansion_output` contains the
definition's closing output and `admitted`. Reporting is automatic after each
successful dispatch and the denominator is that definition's closing output
before any separate canonicalization or later host aggregation.

The report tool sums each rule/variant/definition/stage across iterations and
prints JSON, including `largest_preclosing`, `admitted`, and
`largest_preclosing_per_output` (`null` for zero output). It does not add
duplicate admission copies from different definitions.

For per-rule counters and recursive admission, see
[SRDatalog's counter instructions](https://github.com/Lian-Project/srdatalog/blob/HEAD/backends/gpu/README.md#lookupexpand-child-counters).

For CPU pull and Tasks, also enable the consuming crate's `cq-storage/counters` feature.
Call `cq_storage::counters::reset()` before the query, fully exhaust/drop its
iterator, then print `cq_storage::counters::render_expansions()` or inspect
`expansions()`. Stage labels are `Sequence-definition/Physical-result`; the
`output` counter is the final query iterator. Counts occur on child production
before closing consumers, including exact/range/intersection expansions.
Without the storage feature the wrappers are identity functions; without
`CQ_EXPANSION_COUNTERS` the printer emits no wrappers at all.
Operator profiling can be enabled at the same time: child producers remain
ordinary expressions visible to closure ownership analysis, so nested pull
closures and Tasks workers retain their own profile/provider handles.

### Historical evidence for grading and plan selection

#### P3.3 evidence ordering and grading (2026-10-31)

Historical acceptance snapshot; “treatment” below means the measured P3.3
revision, not the current checkout. The dated
[`p33-evidence.results.json.gz`](../../benchmarks/gpu/compare/p33-evidence.results.json.gz) is the
source for this table; later P6b DOOP measurements are summarized below.

The automatic TPC-H route records manifest counts and TPC-H primary keys in
the VO (O-EvidenceLookupExpand); a key-functional root replaces the written root only
when it dominates it (count ≥, filter rank ≥, no neighbour other than the
written root filtered as strongly). Grading retains a prefix of a sub-tile
root up to 65,536 rows and segments later fan-out (GR-RetainPrefix,
GR-SegmentFanout). Against `c1b75718`, generated GPU code changes only for
H04 automatic (SF1, SF10) and H02/H11 advised at SF10; d85 is identical.
Same protocol as below (5 AB/BA pairs, 1 warmup + 5 samples, bootstrap
20,000 resamples, seed 3303), all answers exact; H05 step R uses the
preserved step-R order as advice.

| Target | `c1b75718` median ms | P3.3 treatment median ms | Treatment/base [95% CI] |
|---|---:|---:|---:|
| H04 SF1 automatic | 0.990 | 0.647 | 0.661 [0.652, 0.676] |
| H04 SF10 automatic | 11.677 | 5.810 | 0.500 [0.497, 0.503] |
| d85 SF1 automatic (identical code) | 1.487 | 1.492 | 1.007 [0.996, 1.022] |
| H02 SF10 advised | 138.259 | 102.115 | 0.733 [0.720, 0.745] |
| H11 SF10 advised | 12.915 | 5.433 | 0.422 [0.417, 0.427] |
| H05 SF1 step-R order | 10.097 | 1.216 | 0.121 [0.119, 0.124] |
| H05 SF10 step-R order | 124.742 | 8.658 | 0.070 [0.069, 0.070] |

Before the neighbour clause, an unfiltered Lineitem root (reduced by
date-filtered Orders in the baseline) displaced the filtered PartSupp written
root in d85: 1.363 [1.358, 1.367]. Raw pairs and page faults:
[`../../benchmarks/gpu/compare/p33-evidence.results.json.gz`](../../benchmarks/gpu/compare/p33-evidence.results.json.gz).

#### P3.3-lite removal acceptance (2026-10-30)

At this historical removal checkpoint, automatic GPU routes decomposed the
planner's recorded order; Sequence lookup-first and optional-filter adaptive
replanning had been deleted. Five fresh-process interleaved AB/BA pairs compare
against baseline `0072f5f`. TPC-H uses one warmup and five samples per process;
DOOP uses the synchronized `GPU_DATALOG_PHASES=1` fixpoint phase. The GPU was
idle before every invocation. Intervals below are paired treatment/baseline
ratios, percentile bootstrap, 20,000 resamples, seed 3303 (lower is better).

| Target | `0072f5f` median ms | P3.3-lite treatment median ms | Treatment/baseline [95% CI] |
|---|---:|---:|---:|
| H05 SF1 automatic | 7.409 | 1.752 | 0.236 [0.235, 0.237] |
| H05 SF10 automatic | 68.649 | 13.084 | 0.191 [0.190, 0.191] |
| DOOP xalan fixpoint | 1590.302 | 1481.221 | 0.931 [0.930, 0.934] |
| DOOP batik fixpoint | 5654.268 | 4464.366 | 0.789 [0.788, 0.791] |
| H04 SF1 automatic | 0.798 | 0.968 | 1.213 [1.169, 1.225] |

All 26 automatic TPC-H queries at SF1 and H05 at SF10 matched the DuckDB
answers on every invocation. Every DOOP run matched 40/40 reference counts.
All 52 advised GPU executor bodies (26 queries × two scales) are identical
after normalizing only generated kernel-name hexadecimal salts. The concurrent
recorded canon-strategy migration changes those salts and CPU reference
interpreters, not advised GPU execution.

H04 is the only ratio interval wholly above 1. Its preserved CQ order retains
filtered Lineitem and probes it from Orders. The removed rewrite instead
retained date-filtered Orders and streamed Lineitem through semijoin/probe,
using one dispatch with four items per lane. Decomposition materializes the
recorded Lineitem provider and uses two dispatches with one item per lane.
Build time falls 0.263→0.002 ms, but kernel time rises 0.422→0.854 ms.
This is the loss of a downstream join-order optimization; no Sequence
reordering is reintroduced to hide it. Full per-query ratios, samples,
binary hashes, advised-code hashes and the two H04 plans are retained in
[`../../benchmarks/gpu/compare/p33-replanning.results.json.gz`](../../benchmarks/gpu/compare/p33-replanning.results.json.gz).

### Relational GPU runtime

`gpu-relational-runtime` provides `Packing`/`Column` encodings and ordinary
`RadixDirectoryRun<W, u64, ()>` full-key sets on the resident-column `Pool`.
A full-key set publishes a typed view over immutable runs. Its logical
key/payload split is a prefix boundary, not a split into radix item columns.
See [radix layouts](relational-runtime/src/radix_directory_run.rs) and
[scalar schemas](relational-runtime/src/layout.rs).
The narrowest word is u64, u128, or `[u64; L]` for larger schemas.
Array lanes are most-significant first; native u128 keeps
its native in-memory lane order. Integer columns use their full declared width;
signed columns flip the sign bit, and the first tuple column occupies the most
significant packed bits. `prefix_range` returns inclusive bounds, including the
maximum word without overflow.

Canonical `fresh` sorts, deduplicates and subtracts all accepted complete keys
on-device without changing state, returning an immutable `SortedBatch`.
Separate `append_sorted` publication requires a sorted, unique batch disjoint
from accepted keys. All secondary layouts derive from that same admitted
batch: bijective column permutation preserves uniqueness and cardinality,
but sorting must restore the new order. Negative projections independently
deduplicate, since projection need not be injective. Recorded delta moves
are unchanged. Maintained views use `republish(&state)`; initial construction
uses `from_sorted(pool, packing, params, batch)`, and delta replacement uses
`with_sorted(batch, params)` to retain kernels and field descriptors.
Final output uses `publish_rows` (`relational-runtime/src/publish.rs`): rows in
key order, decoded on all host threads straight into the result, the longest
run streamed through pinned staging; `to_rows` remains for diagnostics and
the Sequence host fallback. Full-key views require the state/snapshot's
construction-only set witness, established by `new_set` and preserved by set
append/replacement. Occurrence publication into that state is rejected;
unit item columns alone are not a uniqueness certificate.

`RadixDirectoryRunParams` consumes explicit settings: ratio is at least two, merge tiles
contain at least one row, and compiled run/permutation kernels require 256
threads. Unsupported geometry is rejected rather than adjusted. Full keys are
retained regardless of directory resolution. Work is ordered on the owning
pool's stream.
Packed permutation, wide-word radix gather, admission membership and wide merge
size their grid-stride launches from the loaded kernel's CUDA occupancy,
capped by the work domain; they do not assume a particular device's grid cap.

```sh
cargo oxide test --arch sm_89 -- --release -p gpu-relational-runtime
cargo oxide test --arch sm_89 -- --release -p gpu-relational-runtime --test runs -- --ignored --nocapture
```

The ignored probe is a runtime workload, not acceptance evidence. The
[measurement archive](relational-runtime/measurements) describes the original
builds under their historical package name. To run the current packed replay,
select `-p gpu-relational-runtime --features packed-radix --bin packed-replay`.
The `radix-counters` and `admission-trace` features belong to the same crate.

### Radix relation hole inputs and candidate arenas

A checked `radix_relation` input binds a complete-key `RadixLayout` snapshot
(`GPU-Runs`). Scans visit every run; logical key-prefix lookups encode probe
operands once and search an inclusive key interval per run, with block-uniform
expansion. Membership ORs over runs, and only demanded fields are decoded
from complete keys; no fictitious item payload is read. A recorded lookup on
nonleading columns obtains a sorted, permuted provider view that retains each
original run's rows. Unused selection fallbacks do not construct providers.
Scalar widths come from the native `Scalar` provider trait; codec-declared
symbols use u32 codes, with no 128-bit tuple cap.
`cq_gpu_sequence::translate_arena(&mut arena)` (`GPU-Arena`) publishes head rows
packed most-significant-first in head order into a `CandidateArena` and returns
a `CandidateBatch` (u64 lanes, native low-first for u128 and most-significant
first for larger words; length; packing; retained owners). The hole must be
consumer-canonical: the batch is a candidate bag for canonical `fresh`.
Sizing keeps the dispatch's output protocol, so each attempt reads its
metadata back; candidate rows are never downloaded. Arena invocations omit
the redundant final stream synchronize and phase timing events by default.
`cq_gpu_runtime::enable_arena_timing(true)` opts the current thread into those
events, the final fence, and `take_last_timings()` publication. Required metadata
validation and device overflow/failure checks are unchanged; retained owners
and the pool stream order protect asynchronous work.
The explicitly recorded `output reserve_previous` protocol is supported only by
the arena terminal. Its initial capacity is
the arena's last validated row count for the selected Round hole, not a
relation-wide count or a proven bound (zero initially or after `clear`).
Keys-only attempts may use the full capacity of the leased slot.
Each attempt counts all rows and checks sticky failure flags; an undersized
attempt is discarded and replayed against unchanged inputs at the required
capacity before publication. Shrinking, growing, and empty rounds remain exact,
and retained batches cannot be overwritten by subsequent leases.
Other output protocols are unchanged.
Declared run layouts also realize native keyed Host fallbacks: scan and keyed
reader records remain distinct, and lookups reuse the supplied runs without
building another index.

```sh
cargo oxide test --arch sm_89 -- --release -p cq-gpu-sequence --test run_holes
```

For the checked recursive pipeline that publishes these candidate batches,
see [whole-program GPU Datalog](https://github.com/Lian-Project/srdatalog/blob/HEAD/backends/gpu/README.md#whole-program-gpu-datalog).

### Planner-driven 26-query TPC-H suite

`tpch` is one crate with one binary, `cq-gpu-tpch`. Its authoritative frontend
is the 26 authored `../../applications/tpch/gpu/queries/*.stages` programs. CPU workload Rust remains
an independent reference and is not parsed by the GPU compiler. The checked,
printable stage IR explicitly declares producers, captures, dependencies,
owned publications and terminal projections; embedded Rust stays opaque.
Each CQ stage uses the checked CQ → VO → RA → Physical → Structures passes,
catalog selection, Sequence lowering, grading and translation.
The default build generates only `advised`
executors, using explicit pipeline choices followed by decomposition-only
completion. Automatic generation is opt-in: build with
`CQ_GPU_TPCH_AUTOMATIC=1` to also generate `automatic` executors using
`cq_sequence_plan::decompose` plus existing grading. The advised recipe
path remains unchanged; automatic Sequence relational replanning is removed.
The manifest loader records provider encoding facts separately from logical Rust
types. Relational-only columns may use manifest scalar or dictionary codes, with
closed `where` operands encoded on the host. Rust arithmetic and conditional binds
are never rewritten into dictionary operations; logical host adapters handle
expressions reading nonidentity columns. Neither loader nor translator chooses a plan.

The default loader reads each declared table projection. Dictionary-domain
columns retain published `u32` codes; explicit domain identities, not Rust
type spellings, select this representation. Shared CQ domain normalization
captures all closed operands once on the host, using exact/lower/upper runtime
operations for sorted dictionaries. Output-only dictionary domains are not
evaluated. Integer-only relations retain resident uploads and share columns
between aliases. Dates use i32 epoch days and decimals use scale-2 integers
when the recorded scalar representation supports relational-only reads.
Catalog provider tokens declare their native ABI, contiguous-range promise and
bounds source. Loader-authored input instances record their logical/storage
columns and codecs; no ABI or scalar support is inferred from Rust spelling.
Non-run membership probes compare every key in the full-width row carrier;
secondary keys are not narrowed to u32. Contiguous selection bounds intersect,
including equality constraints, so contradictory selections remain empty.
An unmapped live generated row read is a compilation error rather than a
zero-valued fallback. GPU launch checking independently validates recorded
offset and synchronization obligations and requires positive tile sizes.

Opaque text predicates are authored as dictionary input producers and receive
each distinct string once; their code sets feed relational operations.
Arbitrary host producers declare dependencies explicitly, retain their Rust
payloads, and convert domain-marked columns at publication. Terminal projection
slots and dictionary domains control final text publication. Neither a method
named `literal`/`publish` nor a function named `dictionary_where`/`date` is
recognized by the frontend. The synthetic String-guard regression checks the
declared dictionary producer and closed-operand boundary against Sequential
and explicit expected keys.

All generated TPC-H queries, including H05 in both modes, use the shared
runtime Offset/Rank domain loader. Integer-key membership is static schema
data; minima, significant bits and sparse Rank mappings are frozen at load.
GPU and Sequential outputs are decoded back to source keys before comparison.
H05 has no separate catalog/profile path. Its advised pipeline records Region → Nation → Customer → Orders →
Lineitem → Supplier, retains the Customer prefix, and uses the R schedule:
one 256-row input partition and 1024-row/items-4 segmented Orders and Lineitem
expansions. Its unchanged fully-bound Supplier probe receives the checked
one-level `membership(...)` Structures certificate, so Sequence lowers it to a
filtering lookup without expanding witnesses. It does not call the authored
H05 implementation. H09 advises Part → Lineitem → PartSupp → Orders → Supplier →
Nation and retains the filtered Part leaf using its checked numeric carrier;
the substring predicate remains at its authored source position.

The binary accepts repeatable `--query <name>`, `--scale sf1|sf10`, and
`--mode automatic|advised` filters. Omitted filters select every query, both
scales and all built modes (advised only by default). Every run writes its selected inventory to the optional
positional results path, including filtered runs. `--baseline FILE` retains
prior per-query best measurements and reports ratios; without it, an existing
output file is captured before replacement. `--authored FILE` reads the
`gpu-h05-compiled` R measurements and reports the same-scale comparison.
Advised H05 performance acceptance requires SF10 total ≤ 10.35 ms and, when
provided, no slower than the measured authored R. A failed timing gate keeps
the exactness/timing evidence and exits unsuccessfully.
`tools/gpu_gate.sh` runs that advised H05 SF10 acceptance command under the
same GPU lock as the crate suites and writes `target/gpu-gate-h05-sf10.json`.
Exactness-only tests are not a substitute for this timing gate. Column-backed
index sources retain a host publication grade: their recorded GPU source
provider builds consume resident column descriptors directly, without an
identity-copy device dispatch. Rebuilding a row-oriented native provider
continues to require descendant row work.

`--base-codec for|plain64|native|hostfor|delta` selects the resident layout
of base columns. Domain-normalized integer keys currently require `for` or
`hostfor`; incompatible modes are rejected explicitly. The default is `for`.
Device readers dispatch on each column's recorded codec. `--base-cache DIR`
(only with `hostfor`) persists and reuses host-packed loader columns. Each
file is bound to its source column's path, length, mtime and stored-byte
SHA-256, and key columns are rehashed before they certify a set. Each
result row reports the query's `base_columns` load accounting (outside query
timings). `benchmarks/storage/gpu_base_codec.py` runs rotated paired
campaigns over these layouts.


`TPCH_GPU_ADVICE=/path/advice.json` selects build-time per-query overrides.
Each entry is a pipeline object, for example:

```json
{
  "h03": {
    "plan": "no_reduce, order(Customer, Orders, Lineitem)",
    "physical": [],
    "structures": [],
    "sequence": []
  }
}
```

`plan` uses the CPU `order(...)`, `no_reduce`, `reduce(T with S)` and
`skip(T with S)` conventions. Physical advice accepts `materialize_streams(...)`,
`hoist(...)`, `materialize_base_relations(...)`, `eager_distinct(...)` and
`min_driven_intersections(...)`; Structures advice accepts `min_chain_cover_indexes(...)`,
`membership(...)`, and `retype(...)`. Sequence entries parse the planner's
public `Advice` syntax, including `store`, `store_level`, `tile`, `partition`,
`segment`, `output`, `grade`, and `evidence from authored("source") { ... }`. CPU workload
`advise plan(...)` hints are not imported. GPU advice stays in its existing
explicit catalog/override interface; CPU-specific reduction hints cannot
silently replace the measured GPU baseline.

Each accepted report includes `stage_source`, `terminal_stages` and
`terminal_direct`; each entry in `stages` includes `sequence_input`,
`sequence_trace`, `sequence_planned`, publication facts, symbolic cost and a
resolved `pipeline`. For a single-stage query, copy
`{ \"query_name\": report.stages[0].pipeline }` into the override file to replay
it. A query-level override applies to every stage, so one stage's resolved
pipeline is not a replay specification for an arbitrary multistage query.
`complete: true` means the Sequence trace already records the complete
schedule and is not replanned. Manifest row counts are recorded as evidence,
never fabricated selectivities. Replay coverage checks exact program equality.

```sh
export CUDA_HOME=/opt/nvidia/hpc_sdk/Linux_x86_64/25.9/cuda/13.0
export BINDGEN_EXTRA_CLANG_ARGS=-I/opt/nvidia/hpc_sdk/Linux_x86_64/25.9/math_libs/13.0/targets/x86_64-linux/include
cargo oxide build --arch sm_89 -- --release -p cq-gpu-tpch
cargo oxide test --arch sm_89 -- --release -p cq-gpu-tpch -- --nocapture
./target/release/cq-gpu-tpch
```

The binary visits both SF1 and SF10 and writes
[`../../benchmarks/gpu/compare/gpu_tpch.results.json`](../../benchmarks/gpu/compare/gpu_tpch.results.json). For accepted
translations it performs one warmup plus five measured iterations. The shared
`testkit/bench-check` helper fully compares the first measured sample of each
binary/configuration against `answer.retail_<query>.tsv` and its `.count`;
later samples check exact answer counts and up to 1,000 seeded actual tuples
for reference membership (all if smaller). References are indexed outside the
sample loop. Reports distinguish full and sampled checks, with seed, counts and
validation seconds; historical result files retain their original policy.
The binary reports median CUDA-event total/build/kernels/dedup milliseconds.
Input loading, answer download and validation are outside those event intervals.
Conformance tests remain fully exact. SF1 also
compares the GPU answer to independent Sequential translation of the identical
Physical using `cq_testkit::conformance::assert_answers_equal`, the external
target API used by H05 (`assert_conformant` itself exposes only CPU targets).
The suite conformance tests cover built modes and reject unexpected planning
failures; H07 now requires a positive exact run rather than an expected catalog
rejection. `TPCH_GPU_DATA_ROOT` changes the fixture root at build time.
Each query runs all its iterations inside a same-thread `QueryScope`. Generated
thread-local caches register release hooks; scope teardown drops their owning
references, runtime scratch, and per-program modules before the next query
loads. Caches remain reusable across warmup and measured iterations. The suite
uses one process and one calling thread; teardown is outside query timings.
The historical cache-lifetime investigation (2026-10-24, `dc518657`) found that
a fresh worker thread let H09/H21's large downloaded answers fragment its malloc
arena, delaying subsequent host-publication allocations inside the build interval.
That four-query subset showed H09 totals around 45–66 ms, with an
occasional ~820 ms sample: glibc consolidates the freed answer allocations on
a later provider allocation. This is host work inside the build timing, not
slower device kernels. Reusing the numeric-bound readback vector moved that
cost to another allocation rather than removing it, so that experiment was
discarded. Full-suite timings and the subset variance are both recorded below.
The original unmodified executable on the same four-query subset also has the
outlier: H09 samples 52.276, 843.368, 44.806, 52.410, 44.807 ms (median 52.276).
Thus subset allocator sensitivity predates this fix; the same-thread cleanup
subset measured 66.436 ms, rather than the worker-thread version's 807.611 ms.
The ignored `sequential_sf10_queries_release_device_memory` GPU regression
runs H09 and D85 sequentially and checks `cuMemGetInfo` after each query against
the pre-query free-memory baseline (64 MiB allowance for driver bookkeeping).
Run it alone on an idle device after building all advised executors:
`cargo oxide test --arch sm_89 -- --release -p cq-gpu-tpch tests::sequential_sf10_queries_release_device_memory -- --ignored --exact --test-threads=1 --nocapture`.
The [SF10 lifetime regression measurements](../../benchmarks/gpu/compare/gpu_tpch_vram.results.json)
(`dc518657`, 2026-10-24; not a current inventory or a remeasurement of the later
authored-stage suite) record all 25 compiled queries exact in one process, with zero free-memory
delta after every query (49,617,043,456 bytes free before and after each).
Before the fix, per-expansion thread-local `RangeWorkspace` and
`PackedColumnsAdapter` owners kept their pools' arenas alive across queries:
free memory fell to 814,219,264 bytes and D85 failed with an OOM. Explicit
release hooks remove those owners without changing plans or kernels. The
merged cuda-host module cache is bounded per native context and needs no
external API change. That historical full inventory exited 1 for H14/H19
translation rejections, not a runtime failure; its H05 timing gate passed at
10.275 ms. That run's full-suite totals versus
`performance_report.md` are H05 10.275 vs 10.314 ms, H09 44.588 vs 44.563 ms,
H21-positive 40.053 vs 40.158 ms, and D85 26.925 vs 26.935 ms.
Statistics-derived H07 advice and its comparison with H07-block are recorded in
[`../../benchmarks/gpu/compare/tpch_statistics.md`](../../benchmarks/gpu/compare/tpch_statistics.md).

H14 is absent from the current authored-stage inventory
([`../../applications/tpch/gpu/src/source.rs`](../../applications/tpch/gpu/src/source.rs)); no GPU support claim is made here.
Current H19 declares explicit dictionary domains and `StringCode` columns in
[`../../applications/tpch/gpu/queries/h19.stages`](../../applications/tpch/gpu/queries/h19.stages), with relational string
guards and a revenue aggregate. The loader's `dictionary_types` consumes
declared domains, not special recognition of an `intern(...)` function.

The following H19 measurements are the historical author-interned query
checkpoint (`4cbe5eea`, 2026-10-24), before the current staged query contract.
They are not timings or output counts for today's H19 aggregate:
The [author-interned full-suite run](../../benchmarks/gpu/compare/gpu_tpch_intern.results.json) passed
all 26 supported queries at SF1 and SF10 in one process (52 exact results).
H19 total/build/query medians are SF1 9.254/0.002/9.253 ms and SF10
24.375/0.002/24.373 ms; [the performance addendum](../../benchmarks/gpu/compare/performance_report.md#author-interned-h19-addendum)
compares these with the report's DuckDB t1/t24 baselines.

Historical initial inventory (retained README account at audit revision
`7e187597`, not an independently located raw acceptance log), before subsequent
translation fixes: all eleven queries were rejected at both scales, so **no GPU
exactness, conformance agreement, or timing is claimed**. The release build and
13 tests passed (two source/encoding tests plus eleven explicit rejection
reports). No compiler gap was patched around. The table abbreviates only the
large `syn::Type` debug payload in catalog errors; the JSON preserves each full
error, failed phase, complete term, and imported CPU query. DuckDB values are
the existing per-query t24 medians, converted from seconds to milliseconds.

| query | SF1 exact | SF10 exact | GPU total ms SF10 (build/kernels/dedup) | DuckDB t24 SF10 ms | status |
|---|---|---|---|---|---|
| h03 | not run | not run | — | 167 | translate rejected: Sequence lookup lacks checked Physical row provenance |
| h05 | not run | not run | — | 172 | planner rejected: P-Decompose: unmet catalog obligation Provider; `r13`, `[nation_key, supplier_key]`, Range, `DeviceColumns` |
| h07 | not run | not run | — | 137 | translate rejected: T-Gpu: provider predicate requires a recorded contiguous range selection |
| h07_block | not run | not run | — | 139 | planner rejected: BE-Boundary: a dispatch must have one unambiguous outer stored space (definition `r3`) |
| h08 | not run | not run | — | 116 | planner rejected: P-Decompose: unmet catalog obligation Provider; `r11`, `[supplier_key]`, Range, `DeviceColumns` |
| h09 | not run | not run | — | 4472 | planner rejected: BE-Partial: opaque Physical Rust must be evaluated at host before dispatch |
| h21_positive | not run | not run | — | 3942 | translate rejected: T-Gpu: provider bound must be a constant or host parameter |
| d19 | not run | not run | — | 204 | planner rejected: P-Decompose: unmet catalog obligation Provider; `r8`, `[part_key]`, Range, `DeviceColumns` |
| d27 | not run | not run | — | 79 | translate rejected: Sequence lookup lacks checked Physical row provenance |
| d72_inner | not run | not run | — | 292 | planner rejected: P-Decompose: unmet catalog obligation Provider; `r9`, `[supplier_key]`, Range, `DeviceColumns` |
| d85 | not run | not run | — | 191 | planner rejected: P-Decompose: unmet catalog obligation Provider; `r14`, `[part_key]`, Range, `DeviceColumns` |

### TPC-H data

TPC-H datasets are `/data/tpch-gpu/sf1` and `/data/tpch-gpu/sf10` (ignored,
never committed). Regenerate all authored CQ projections and reference answers
from each directory's existing `dbgen.duckdb`, from the repository root:

```sh
python3 benchmarks/gpu/compare/export_tpch.py --root /data/tpch-gpu --sf 1 10
```

The exporter reads authored declarations and SQL from
`benchmarks/workloads/src/queries/retail/tpch/*.rs`, including both
`retail_kernel!` and explicit `NAME`/`SQL`/`relation_loaders!` forms.
The current corpus includes grouped folds and negation as well as positive CQ
kernels; it is not uniformly the original TPC-H/TPC-DS SQL. The GPU frontend
still reads `.stages`, not CPU Rust. See [`export_tpch.py`](../../benchmarks/gpu/compare/export_tpch.py).

The column table below describes the historical initial positive-query export,
not the complete current union. Current exports derive their column inventories
from those declarations and record each query's `required_columns` in the manifest.

| Table | Exported columns |
|---|---|
| customer | c_custkey, c_nationkey, c_mktsegment |
| orders | o_orderkey, o_custkey, o_orderdate, o_orderstatus |
| lineitem | l_orderkey, l_partkey, l_suppkey, l_shipdate, l_quantity, l_receiptdate, l_commitdate |
| supplier | s_suppkey, s_nationkey |
| nation | n_nationkey, n_regionkey, n_name |
| region | r_regionkey, r_name |
| part | p_partkey, p_brand, p_type, p_name |
| partsupp | ps_partkey, ps_suppkey, ps_availqty |

`manifest.json` schema version 3 (version 2 remains readable) contains `sf`, `byte_order: "little"`,
`binary_bytes`, `constants` (the original H05 date bounds and ASIA ID),
`relations`, and `queries`. Each relation has `rows` and a `columns` array;
each column has `name`, physical `type` (`i32`/`i64`), `logical_type`,
`encoding`, and `file`. Binary files are headerless aligned columns in original
database row order. Encodings:

* `plain`: signed integer keys/quantities, with the declared Rust width.
* `days_since_epoch`: signed i32 dates, `epoch: "1970-01-01"`, `unit: "day"`.
* `dictionary`: i32 indices into the named UTF-8 `dictionary` (`*.dict.txt`),
  one lexicographically sorted value per line, `dictionary_index_base: 0`;
  `dictionary_entries` records cardinality. Dictionaries are per column.
* `scaled_integer`: i64 decimal values with `scale: 2`; divide by 100 to decode.
  Thus the D72 `l_quantity > 20.00` guard compares encoded values to 2000.

Version 3 adds per-relation `verified_keys`: each entry has `set: "verified"`,
`rows`, `types` keyed by column name, and `columns` mapping each key column to
the SHA-256 of its stored bytes. Preparation sorts the actual key tuples once;
declared TPC-H constraints are only candidate keys, never trusted evidence.
Both native and Source/Catalog loaders hash the bytes they decode and omit
projection deduplication only when all key columns are loaded with matching
hashes, widths and row count. A projection such as H03 Lineitem, which omits
`l_linenumber`, still deduplicates. Dictionary keys and host-built relations do
not use this shortcut. No query/compiler annotation is created.

To prepare manifests without modifying shared datasets (requires NumPy):

```sh
python3 benchmarks/gpu/compare/export_tpch.py --root /data/tpch-gpu --sf 1 10 \
  --manifest-only /data/design-notes/dataset-manifests
TPCH_GPU_MANIFEST=/data/design-notes/dataset-manifests/sf1.json <SF1-loader-command>
```

`Manifest::load_with_manifest(root, path)` and
`Source::load_with_manifest(root, path)` provide explicit overrides. Relative
column paths always resolve against the dataset root, not the override's
directory. The dataset owner may adopt the generated `sfN.json` as that scale's
`manifest.json` after review; ordinary export also publishes verified keys.

Every `queries.<query>` entry records source path, exact SQL,
`required_columns` grouped by table (the complete per-query input inventory),
answer filename, distinct answer count, and timing filename. Answers are
`answer.retail_<query>.tsv` plus `.count`, sorted by all output columns.
`duckdb_timing.retail_<query>.json` retains the original timing schema:
engine/version, SQL, seconds, one warmup and five measured complete SELECT
runs (including grouped folds), and thread-keyed warmup/samples/median at 1 and 24 threads. Raw CLI logs
are retained per query/thread count; timings include normal result emission,
not a COUNT wrapper or the separate sorted answer export. H05 additionally
retains `answer.tsv`, `answer.count`, and `duckdb_timing.json`.

All pre-existing `.bin` files are SHA-256 checked before and after export;
`binary_checksums.json` records both maps and requires equality, preserving
the H05 binary inputs byte-for-byte. The manifest is published only after all
columns, checksums, answers, and timings complete. Temporary projected TSVs
are removed after conversion.

Historical initial positive-query export: distinct counts and DuckDB median
wall times in seconds (five samples after one warmup). These tables and the
byte totals are retained from the README at audit revision `7e187597`; the
original local manifests/logs are not checked-in evidence here, so their
measurement date and exact raw provenance remain unverified. They do not
describe the expanded staged suite or establish current directory sizes.

| Query (`retail_` prefix) | SF1 count | SF1 1 thread | SF1 24 threads | SF10 count | SF10 1 thread | SF10 24 threads |
|---|---:|---:|---:|---:|---:|---:|
| d19 | 8,962 | 0.086 | 0.096 | 90,015 | 0.600 | 0.204 |
| d27 | 357 | 0.078 | 0.023 | 3,575 | 0.806 | 0.079 |
| d72_inner | 5,344 | 0.232 | 0.119 | 53,966 | 1.648 | 0.292 |
| d85 | 8,962 | 0.058 | 0.035 | 90,015 | 0.655 | 0.191 |
| h03 | 11,620 | 0.054 | 0.034 | 114,003 | 0.735 | 0.167 |
| h05 | 7,242 | 0.062 | 0.024 | 72,983 | 0.681 | 0.172 |
| h07 | 5,501 | 0.064 | 0.030 | 54,142 | 0.724 | 0.137 |
| h07_block | 5,501 | 0.062 | 0.029 | 54,142 | 0.724 | 0.139 |
| h08 | 2,603 | 0.069 | 0.018 | 24,254 | 0.918 | 0.116 |
| h09 | 319,402 | 0.694 | 0.466 | 3,261,612 | 7.327 | 4.472 |
| h21_positive | 302,284 | 0.514 | 0.418 | 2,930,274 | 5.438 | 3.942 |

| Bytes (logical file sizes) | SF1 | SF10 |
|---|---:|---:|
| Binary columns | 325,773,800 | 3,256,586,628 |
| String dictionaries | 6,753,882 | 67,493,549 |
| Named query answer TSVs | 12,386,099 | 143,352,887 |
| Entire directory, including database, logs, and H05 copies | 757,972,236 | 7,876,436,632 |

That initial export was reported to have passed before/after SHA-256 equality
for all 13 pre-existing H05 `.bin` files per scale and to contain 11 query
inventories and 8 tables. This is a historical report, not the current manifest inventory.

`h05-reference` remains the independent H05 reference implementation.
The Sequence H05 example in `sequence/examples/h05.rs` is also available with
`--features cq-gpu-sequence/cuda-oracle`.

The executable H05 conformance test uses the checked-in
`sequence/tests/support/h05_program.rs` fixture for CUDA and translates that
fixture's **same Physical program** through default CPU structure selection,
Sequence lowering, and the Sequential translator for its reference:

```sh
cargo oxide test --arch sm_89 -- --release -p cq-gpu-sequence --test h05_conformance -- --nocapture
```

It loads `/data/tpch-gpu/sf1` once with the same catalog and resident bindings as
the H05 example, then downloads those exact encoded input rows for the CPU.
The shared `cq-testkit` answer comparator checks canonical answer sets in
`(order, supplier, nation)` order. This is conformance to the Physical reference,
not a claim that the CPU runs the GPU's provider types or identical Sequence
terms. It does not use `answer.tsv` or a handwritten join as its reference.
If the dataset directory is absent, it prints an explicit `SKIP` before CUDA
initialization; loading or CUDA failures with the directory present fail the
test. It also runs in the default `cargo oxide test --arch sm_89 -- --release -p cq-gpu-sequence`
suite without feature flags; only the standalone example requires `cuda-oracle`.

### Historical H05 step-order experiment (P3.2, 2026-10-30, `7a1c19df`)

The tables below retain the pre-P3.3 experiment. The P3.3 evidence table above
records later step-R results with retained-prefix/fan-out grading; do not read
the old “Automatic/default” row as the current default's performance.

The opt-in workload configurations `step_r`, `step_r_lookups`, and
`step_r_retained` leave existing configurations unchanged. `step_r` requests
`no_reduce, order(Region, Nation, Customer, Orders, Lineitem, Supplier)`.
The final Supplier read introduces no variable: it checks the full
`(nation_key, supplier_key)` cycle key. There is no k-way intersection in R.
`step_r_lookups` first checks Customer and Supplier on `nation_key`, then
expands Customer and completes Supplier after Lineitem.

GPU overrides are [`../../applications/tpch/gpu/h05_step_r.json`](../../applications/tpch/gpu/h05_step_r.json) and
[`../../applications/tpch/gpu/h05_step_r_lookups.json`](../../applications/tpch/gpu/h05_step_r_lookups.json), selected with
`TPCH_GPU_ADVICE` while compiling only H05 (`CQ_GPU_TPCH_QUERIES=h05`).
Both use default Sequence decomposition, not an authored Sequence or a second
`plan(machine)` reorder, so the CQ-advised R traversal is preserved.
The lookup variant additionally needs `materialize_base_relations()`; without it,
catalog selection rejects `r6: missing retained rows type`.

On RTX 6000 Ada, five interleaved forward/reverse blocks gave the following
median milliseconds [95% percentile-bootstrap CI of block medians].
GPU blocks contain five measured runs after one warmup; CPU blocks contain
one measured run after one warmup with the default worker and one Rayon
thread. Every measured answer was checked exactly (7,242 SF1 / 72,983 SF10).
Input loading is excluded; query index/provider builds are included.

| Variant | CPU SF1 | GPU SF1 | GPU SF10 |
|---|---:|---:|---:|
| Automatic/default | 39.918 [39.325, 41.375] | 7.413 [7.403, 7.430] | 68.714 [68.644, 68.821] |
| Existing advised R recipe | not a CPU configuration | 1.190 [1.186, 1.216] | 8.617 [8.515, 8.917] |
| Existing CPU `advised` (Lineitem-first, **not R**) | 37.851 [35.791, 38.471] | — | — |
| Step-order R | 387.729 [381.005, 392.901] | 10.005 [9.998, 10.015] | 124.022 [123.751, 124.270] |
| Step-order R + early cycle lookups | 395.083 [386.620, 402.455] | 14.081 [14.076, 14.094] | 176.169 [175.951, 176.228] |
| Step-order R + `carry_lookup_cursors` | 395.679 [387.584, 397.264] | CPU-only | CPU-only |
| Step-order R + Lineitem `join_filter` | rejected: no covering exact probe/semijoin | CPU-only | CPU-only |

The filter rejection is intentional evidence, not a fallback: R materializes
Lineitem as a keyed right-hand provider, rather than a scan covered by a
downstream scalar probe. Changing its order to make a filter admissible would
measure a different variant. Likewise, the existing CPU `advised` configuration
must not be mislabeled as the GPU R recipe.

The timing result rules out CQ order alone as the explanation for the
automatic-versus-R GPU gap. Preserving R without its scheduling recipe is
slower than automatic: its Sequence tiles the Region root (five rows, one
ASIA survivor), with all later fan-outs nested underneath. The existing
R recipe instead stores the Customer prefix, then segments Orders and
Lineitem expansion into independent work. This placement of parallel work,
plus provider/materialization choices and full-key Supplier membership,
distinguishes the fast R recipe; the experiment does not individually
attribute the remaining cost to each choice. Early cycle lookups prune no
selected nation here. On CPU, disabling reductions and building the R-side
indexes is substantially worse than the default reduced plan. No automatic
planning policy is changed on the basis of this result.

A diagnostic run with `recipe.automatic=true` is retained separately in the
evidence: it invokes `plan(machine)` after CQ advice and rewrites R into a
Lineitem/date-root schedule. Its SF10 medians were 59.269 ms (R advice) and
61.732 ms (R+lookups), **not** timings of the preserved R traversal.

Separate CPU expansion-count runs report the same largest preclosing stage,
184,082 children / 7,242 distinct outputs = **25.419**, for all five measured
CPU configurations. R's expansion stages are Nation 5, Customer 30,183,
Orders 46,008, and Lineitem 184,082; the cycle closes at 7,243 rows before
distinct. Its early Customer/Supplier nation lookups both retain all five
nations. This is not a CPU fan-out reduction: the default already uses the
ASIA/date reductions. Legacy operator counters instead show peak retained
bytes increasing from 5,172,200 (default/advised) to 132,807,464 (R and
R+retention), or 133,104,440 (R+lookups). That difference corroborates the
index-build/materialization explanation for the CPU regression.

The GPU's largest individual preclosing stage and final closing **bag**
output per invocation are below. Counter ratios use bag output, unlike the
CPU final-iterator counter above; distinct GPU answers remain 7,242/72,983.
All values come from separate `CQ_EXPANSION_COUNTERS=1` builds, not timings.

| Variant | GPU SF1 children / closing output (ratio) | GPU SF10 children / closing output (ratio) |
|---|---:|---:|
| Automatic | 36,718 / 7,243 (5.069) | 366,425 / 72,985 (5.021) |
| Existing advised R recipe | 184,082 / 7,243 (25.415) | 1,825,856 / 72,985 (25.017) |
| Preserved step-order R | 184,082 / 7,243 (25.415) | 1,825,856 / 72,985 (25.017) |
| Preserved R + early lookups | 184,082 / 7,243 (25.415) | 1,825,856 / 72,985 (25.017) |

For preserved R, the stages are Nation 5/5, Customer 30,183/300,270,
Orders 46,008/456,771, and Lineitem 184,082/1,825,856 (SF1/SF10).
The lookup variant adds a final 7,243/72,985 stage but does not reduce any
earlier stage. Automatic's forward-provider rewrites produce smaller
individual expansion stages yet run much slower than the R recipe:
minimizing the largest fan-out alone is not a valid GPU cost model here.

[Raw samples, bootstrap intervals, exactness, all per-stage counts, plans,
and reproduction commands](../../benchmarks/gpu/compare/h05_step_advice.results.json) retain
both the preserved-order experiment and the automatic-rescheduling diagnostic.
GPU counter reports aggregate six invocations and include normalized
per-invocation values. Intermediate definition outputs count publication
units, which need not equal flattened tuples (the R Customer-prefix store
reports five units although its child counter is 30,183 at SF1); only the
final closing output is used in the ratios above.

## Authored advice and rejection boundaries

The resident H05 A/B/R and identity-chain callers author their Sequence programs
directly, then apply checked store/output/grade rewrites. They do not infer
grades or provider choices from generated temporary names.

| Former decision | Recorded Sequence decision |
|---|---|
| Retained prefix/build | Explicit `store` at its authored level |
| Sorted/prefix lookup representation | `RangeProvider` with the same recorded key levels |
| Expansion batch and `tile(256,4)` | Explicit `tile 1024 items 4` and flatten boundaries |
| Device deduplication | `canon` with the constrained `radix_set` full-row `RadixLayout` token |
| Output allocation | Explicit `output(count)` for exact count publication; bounded/reserved protocols must be authored separately |
| Execution placement | `grade(gpu, ...)`, checked by `machine_grade` |

For the resident identity chain, the former `capacity(Input)` bound is
interpreted explicitly as `output count;`: the identity result length is
known from its input. No unsupported dynamic-capacity term is introduced.

`frontier(8)`, `directory(rank)`, and the legacy resume/retry policies have no
one-to-one Sequence advice mapping. They are not silently passed to the new
terminal or asserted to be equivalent to count publication. No size-guarded
alternative was authored for these callers, so none is invented with `choose`.

H05 A/B explicitly publish the reduced Nation semijoin `r2` with an authored
`R2 = store ...` graded at device (EXT-SeqStore), and a recorded
`RangeProvider [nation]` Structures choice. The store is present before source
contract checking; a later rewrite cannot establish scope for an earlier
`lookup r2`. The provider is built only after that store is published; the
translator neither chooses the representation nor substitutes R.

Recorded range providers can consume published device row stores or canonical
packed-key stores, not just base relations. Owning source descriptors project
row-major fields with a stride and packed fields with their recorded
base/shift/width; they retain the publication without an intermediate
row-to-column copy or full unpack. Selection, key sorting, and payload gathering
read those same views. Store publication must precede provider construction;
no provider layout or new Sequence term is inferred.

Checked `compact` membership reads retain their Physical row provenance through
later maps, projections, and payload lookups, even when one provider serves
both existence and payload reads. Row-valued bounds in a recorded device
`compact` are evaluated in each lane against that lane's row; they are not
converted into host provider-build intervals. Host provider selections still
require the recorded contiguous range supported by their adapter.

The compiled triangle keeps its original `i64` relation and now translates
normally, with positive translation and executable tuple-comparison tests in
place of the rejection fixture. Range payloads support `u32`, `i32`, and full
signed `i64`, including values outside the 32-bit domain. Their fused gather
and FOR packing preserves 64-bit extrema and decodes without narrowing.
`triangle-compiled EDGES --check` uploads native i64 IDs, executes the default
`probe first` plan over Range providers, and compares actual GPU tuples with
its CPU reference (`triangle-smallest` is the authored min-driven configuration).
It reports one discarded warmup and five measured resident calls, including
per-call and median GPU build/kernel/dedup/total timings and query wall time.
`--check` separately times the CPU tuple reference and checks every GPU call.
Input loading/upload, answer download, and reference checks are excluded from
the query samples.
The recorded directory requires a dense domain fitting its u32 addressing;
signed keys are normalized by the provider's recorded `min(0, bounds.min)` base.
Domain and sentinel sizes are checked, and payload values remain signed.
Canonical publication uses ordinary full-row/unit-item `RadixLayout` sets.
The constrained `radix_set` token promises Distinct, unlike the generic
occurrence-preserving family. Shared stable radix ordering compares every
lane, including headings beyond 128 bits. `SetBuild` records checked construction
parameters, including block width; the consumed FOR codec's scalar or resident
domains determine the lane extent at setup. No schema narrowing, type-syntax
recognition, ID remapping or alternate query plan is substituted. Counts stay
resident; sorted unique owned prefixes can be adopted without a sort/copy.
Per-thread/pool sort, permutation, compaction and count scratch is reused on the
pool stream; immutable publications own separate keys and metadata. Smaller
calls sort only their live prefix. `QueryScope` releases cached scratch without
a host wait; direct runtime callers can call `radix_directory_run::release_set_scratch`.
Radix controls use grow-only reuse per thread, pool and key/pair policy; their
allocator and stream remain owned until scratch release. Sequence and reference
runtime temporaries, generated group flags, and lexicographic-sort scratch also
use the execution pool rather than CUDA's separate async allocator.

The original allocation counts for recursive workloads are in
[SRDatalog's measurement notes](https://github.com/Lian-Project/srdatalog/blob/HEAD/backends/gpu/README.md#pooled-scratch-allocation).
## Historical device-store and i64 acceptance

The 2026-10-22 checkpoint (`ddef2065`) recorded an NVIDIA RTX 6000 Ada Generation
(driver 580.178.04), an `sm_89` release build/test pass, 22 tests and doc tests,
and a formal inventory of 228 rules. Those counts are not current gate results;
the linked timing JSON below substantiates H05 samples, not those separate
build/test/formal claims. Positive source coverage includes provider construction
after publication, i64 triangle execution, signed payload extrema and stored
column descriptors. No checks were rerun for this documentation audit.

These H05 measurements use one discarded warmup and five measured resident
calls. Every A/B/R call and the reference compare complete tuples against
`answer.tsv`; all are exact. GPU time includes base provider construction,
dispatches, device-store provider construction, and final canonicalization.
The latter provider builds occur inside the reported kernel phase, after the
base-build timing boundary. Upload and answer download are excluded.

| Workload | Exact rows | Sequence GPU ms | Reference GPU ms | Sequence wall ms | Reference wall ms |
|---|---:|---:|---:|---:|---:|
| H05 A SF1 | 7,242 | 2.526368 | 1.922624 | 2.587867 | 1.931820 |
| H05 B SF1 | 7,242 | 1.796928 | 1.922624 | 1.855975 | 1.931820 |
| H05 R SF1 | 7,242 | 2.129568 | 1.922624 | 2.192349 | 1.931820 |
| H05 A SF10 | 72,983 | 18.664608 | 9.899072 | 18.731918 | 9.909329 |
| H05 B SF10 | 72,983 | 10.202752 | 9.899072 | 10.264289 | 9.909329 |
| H05 R SF10 | 72,983 | 10.323200 | 9.899072 | 10.388337 | 9.909329 |

`triangle-compiled` (default) runs `probe first [b]` over Range providers
(`r [b]`, `s [a][c]`, full-row set output). `triangle-smallest` is an authored
configuration that runs `probe min_driven [b]` over two radix layouts
(`r [b][c]`, `s [a][c]`, GPU-MinDriven), with the same set output. Historically, with `--check`
on `/data/dataset/graph/com-dblp.ungraph.txt` (1,049,866 distinct native-i64
edges) both produce exactly 2,224,385 tuples, equal to the independent CPU
reference on every call; `triangle-smallest` is also exact on the same graph
with IDs relabeled across the full signed i64 domain
(`x * 0x9E3779B97F4A7C15` wrapping), which the dense Range directory cannot
represent.

Later paired triangle timing (`af735660`, 2026-11-01;
[`../../benchmarks/gpu/compare/p4_gpu_triangle_smallest.paired.json`](../../benchmarks/gpu/compare/p4_gpu_triangle_smallest.paired.json),
RTX 6000 Ada, timing and GPU locks held, five interleaved process pairs,
each one warmup plus five resident calls; medians of per-process medians), DBLP:

| Triangle binary (DBLP) | Build ms | Kernel ms | Dedup ms | GPU total ms | Minor faults |
|---|---:|---:|---:|---:|---:|
| `triangle-compiled` (probe first, Range) | 0.485 | 1.347 | 0.303 | 2.129 | 24,712 |
| `triangle-smallest` (probe min_driven, radix) | 0.975 | 1.939 | 0.366 | 3.278 | 22,765 |

In that paired run, min-driven was 1.54× slower in GPU total (bootstrap 95% CI
1.52–1.55×); it remains opt-in. The following profiling figures are retained
from the `af735660` README account, not from the paired JSON (which contains
timing samples, medians and ratios): their raw nsys/ncu captures are not cited
as checked-in evidence and remain unverified by this audit.
The first min-driven kernel reportedly took 3.795 ms (2.42× total): nsys
attributed 77% of GPU time to the dispatch kernel, whose children recomputed
every side's counts and choice per candidate. The parent now counts and
chooses once and passes the choice in the child position tag
(ChoiceCarrier::PositionTag), and a one-run chosen side passes its first key
slot so children skip `distinct_at`. ncu on the remaining kernel (2.36 ms
under profiling, 64 registers, 61% achieved occupancy, 20% memory and 39%
SM throughput) indicates a latency-bound chain of dependent u128 binary
searches (prefix interval, membership, the authored `lookup s [a,c]`)
against the Range plan's one dense-directory read per edge; build also
doubles (radix grouping of two u128-keyed layouts).

The H05 samples are retained in
`../../benchmarks/gpu/compare/gpu_sequence_device_stores.results.json` and
`../../benchmarks/gpu/compare/gpu_sequence_device_stores.reference.sf{1,10}.json`.

## Historical cutover validation (2026-10-22, `358012d9`)

The checked-in [`cutover summary`](../../benchmarks/gpu/compare/gpu_sequence_cutover.summary.json)
records both workspace build/test commands passing on NVIDIA RTX 6000 Ada,
`sm_89`, with 16 main-workspace tests, one exercising three schema UI cases,
and a formal inventory of 226 rules. This is acceptance of that revision, not
today's gate status or rule count. The GPU interpretation marker lives in `sequence/core`.
The generated CUDA exports have expansion-specific names so multiple query
expansions in one binary do not collide.

H05 medians below use one discarded warmup plus five measured calls. Both
implementations compare full answer tuples against the independent
`answer.tsv`; the identity-chain answer is checked after explicit download.
GPU times include resident index build, query, and deduplication, not input
loading/upload or answer download. Chain time is separate, not added to R.

| Workload | Exact rows | Sequence GPU ms | Reference GPU ms | Sequence wall ms | Reference wall ms | Chain GPU ms |
|---|---:|---:|---:|---:|---:|---:|
| H05 R SF1 | 7,242 | 2.086272 | 1.895552 | 2.148636 | 1.906872 | 0.181888 |
| H05 R SF10 | 72,983 | 10.139392 | 9.759232 | 10.206828 | 9.769801 | 0.228640 |

`printer-smoke` passed its nonempty and empty cases. `printer-oracle` passed
resident projection for empty/sorted/unsorted/duplicate inputs and repeated
head projection. These do not claim the old runtime certificate, multiword
key, or resumable-provider coverage.

Historical cutover validation compiled the then-unsupported H05 A/B and
signed-i64 triangle rejection fixtures independently. Those fixtures have now
been removed in favor of positive device-store provider and i64 translation
tests; the historical rejection results in the archived cutover summary are
not current support boundaries.

The **legacy** workspace also built independently. Its Datalog oracle passed
eight scenarios, and its handwritten triangle oracle passed seven cases
(including 3,999,859 answers in the million-degree case), against independent
CPU count/materialization checks. The cvc5 ddisasm smoke run checked all eleven
outputs exactly against the CPU implementation: fixed point 8,482.319 ms,
upload 21.342 ms, CPU reference 28,605.944 ms, 878 checked rounds. That is one
smoke run, not a median or a Sequence performance claim.

Machine-readable evidence:
[`summary`](../../benchmarks/gpu/compare/gpu_sequence_cutover.summary.json),
[`R and chain samples`](../../benchmarks/gpu/compare/gpu_sequence_cutover.results.json), and
[`SF10 reference samples`](../../benchmarks/gpu/compare/gpu_sequence_cutover.reference.sf10.json).
SF1 reference medians/samples were captured from reference stdout in the
summary; its single-object output file was overwritten by the SF10 invocation.

## Grouped GPU folds

`group` consumes an explicitly published canonical valuation store: `canon`
deduplicates every named body column, not the aggregate arguments. Its host
boundary orchestrates resident radix key ordering, adjacent-key owner offsets,
and collaborative segment-local count/sum/min/max kernels. Integer sum widths
follow the declared codec; overflow publishes failure rather than a partial
answer. Empty keyed input has no owners; empty global input has one identity.

Grouped results expose `checked_len()` and `to_host()` through `GroupedRows`.
They retain separate value/validity columns, preserving every i64 value while
decoding empty extrema as `Option::None`, and retain ancestor output statuses.
The translator does not add publication or canonicalization decisions.

The `group` integration test covers checked translation and duplicate-valued
distinct valuations. Runtime tests cover extrema, empty groups and arithmetic
failure. `grouped_h01` computes the CPU corpus's DISTINCT-valuation SQL oracle
against `/data/tpch-gpu/sf{1,10}/dbgen.duckdb`, compares exact aggregate tuples,
and reports GPU and DuckDB t24 wall times. A saved `duckdb_timing.json` is reused
only when its SQL matches H01; the normal H05 timing is not substituted.

## Historical negation GPU acceptance

The original negation checkpoint expanded the then CPU-importing suite to
15 workload sources, including H04, H04-not-exists, H16 and H22. Current
executors instead consume explicit authored stage programs; see
[`../../applications/tpch/gpu/src/source.rs`](../../applications/tpch/gpu/src/source.rs) for the current inventory.
The historical test exercised negative membership for the latter three and
positive membership for H04, with wildcard H22 keys as existential witnesses.
This is not a claim that the current frontend imports CPU source initializers.

The checkpoint's advised order was `Lineitem, Orders` for H04, `Orders` for
H04-not-exists, `Part, Partsupp` for H16, and `Customer` for H22, with `no_reduce`.
At that checkpoint the importer executed the original `LateLineitem` and
`BadSupplier` setup initializers once while loading. Derived-input construction,
manifest loading and initial uploads were outside its query interval; provider
construction and uploads from retained host rows, including string predicates,
were inside `build`. Current producers are explicit `.stages` declarations.
DuckDB's existing t24 measurements execute the complete independent SQL;
these are not identical end-to-end timing boundaries.

Historical release sm_89 report: one warmup and five measured iterations,
all eight answers reported exact against TSVs, with SF1 Sequential agreement.
The only cited raw artifact is the external file below; its measurement date
and results are unverified by this repository-only audit (README at `7e187597`).

| query | scale | rows | GPU total ms (build / kernels / dedup) | DuckDB t24 ms |
|---|---|---:|---:|---:|
| h04 | SF1 | 52,523 | 1.158 (0.511 / 0.519 / 0.126) | 33 |
| h04_not_exists | SF1 | 4,695 | 37.901 (37.653 / 0.135 / 0.110) | 15 |
| h16 | SF1 | 118,274 | 1.549 (1.304 / 0.090 / 0.150) | 111 |
| h22 | SF1 | 14,086 | 1.072 (0.927 / 0.043 / 0.102) | 21 |
| h04 | SF10 | 526,040 | 10.363 (5.039 / 5.033 / 0.291) | 311 |
| h04_not_exists | SF10 | 47,631 | 380.482 (379.280 / 1.053 / 0.148) | 92 |
| h16 | SF10 | 1,186,602 | 10.217 (9.752 / 0.155 / 0.307) | 1,047 |
| h22 | SF10 | 140,489 | 7.490 (7.298 / 0.060 / 0.131) | 132 |

Evidence: `/data/tpch-gpu/box13b-negation.json`, generated by
`./target/release/cq-gpu-tpch /data/tpch-gpu/box13b-negation.json --mode advised --query h04 --query h04_not_exists --query h16 --query h22`.
H04-not-exists is slower than DuckDB at both scales; its measured build cost
dominates, rather than the inverted membership kernel.

## Static shared-memory and generated-source contracts

`machine()` records a 101,376-byte block shared-memory capacity. BE-Resource
derives target-independent dispatch demands, including every choice arm and
the checked live-column type/codec facts. `core::layout` owns the byte/alignment
formula used both by grading and by the emitter. An advised plan exceeding the
capacity is rejected before translation, with its publication, required bytes
and capacity. Automatic planning considers explicit publication boundaries
between expanding stages and choices; the emitter never chooses a fallback.

Kernel signatures and their launch arguments retain only parameters referenced
by each generated body, preserving declaration order. This includes column and
provider views, prior stores, packing fields, domains, enables, and output
pointers. [`prune_kernel_parameters`](sequence/core/src/emit.rs) emits a
const assertion that accumulates each retained parameter's `size_of` and
`align_of`: a parameter area of 4096 bytes or more fails compilation with
`BE-Resource: kernel parameter area must be below 4096 bytes`.
This is a generated compile-time check, not a translator diagnostic reporting
the byte demand and live parameter count. It does not move parameters into
device memory or change the recorded plan.

Catalog `levels` describe provider reads, not construction. Resident
`RangeProvider` and `radix_set` tokens are device/block/lane tokens;
host-only row providers remain host-only even when their inputs are built there.

The TPC-H build script parses its generated module as a `syn::File` and writes
`prettyplease::unparse` output. Generated-code warnings are scoped out at the
module boundary; ordinary handwritten code retains its diagnostics. The retained
README account reports an interrupted automatic-suite library compile exceeding
54 minutes, then 398.31 seconds after formatting (482.87 seconds for the whole
release build). No raw timing artifact or measurement revision is cited for
those numbers; they remain **unverified historical compilation observations**
at audit revision `7e187597`, not current compile or query performance.
