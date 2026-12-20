# Rule conformance: dialect separation

Scope: DIA-Zero (`doc/formal/composition.tex`, Dialect separation) at
`ee2b0c9f`. The rule forbids core and every dialect from naming a dialect
outside their transitive bases, in a Cargo edge or in any token: identifier,
keyword, string, emitted path, comment or specification text. Every row below
is `failing` unless marked otherwise. A row names one class of violation with representative anchors;
the complete lexical ledger, with the commands that produced it, was a
read-only census of every ordered pair of groups (session artifact
`survey2-DialectLeaks.md`), not a gate run.

The [SRDatalog audit](https://github.com/lian-project/srdatalog/blob/main/doc/formal/CONFORMANCE.md) records the separate
Datalog, parallel, GPU Datalog and recursive planner groups.

## MiniLinq partition

| Group | Packages | Declared bases |
|---|---|---|
| Core | `languages/`, `passes/`, `facade/`, `runtime/`, `io/` | none |
| GPU CQ | `backends/gpu/{sequence, sequence-runtime, relational-runtime, device-columns, printer-runtime, tiles, compress, compress-host}` | core |
| CQ features | each other `features/<name>` group (planners, rewrites, own-dialect, stacked-ir, diverged-ra, extensions, join-filters, composition, inspection, sequence-rewrites, sequence-tasks, sequence-conformance) | core |
| Compositions (not dialects) | `benchmarks/workloads`; `applications/tpch`; `testkit/`; `tools/fixtures/` | any |

## Failing sites

| Rule | TeX | Code anchor | Premises as written | What the code does | Status | Invariant |
|---|---|---|---|---|---|---|
| DIA-Zero (core → Datalog) | `doc/formal/composition.tex` | `languages/cq-lang-vo/src/ordering.rs:20-27`; `planning/cq-planning/src/lib.rs:22` | Core names no dialect | VO grammar parses and checks Datalog seed/delta occurrences, `DriverPolicy::{WrittenOrder,DeltaFirst}` and an upstream permutation; facade comments cite Datalog Fork | **failing** | Core VO carries only core planning vocabulary |
| DIA-Zero (core → Datalog) | `doc/formal/composition.tex` | `runtime/cq-evidence/src/lib.rs:20-21,96,930`; `foundation/cq-syntax/src/declared_evidence.rs:22-40` | Core names no dialect | Evidence schema checks recursive-round conventions and the closed target strings `cpu`, `cpu-par`, `gpu`; declared evidence has a `delta` view | **failing** | Core evidence describes datasets, keys and degrees only |
| DIA-Zero (core → Datalog, GPU Datalog) | `doc/formal/composition.tex` | `runtime/cq-word/src/lib.rs:1-3,28` | Core names no dialect | The audited revision named a Datalog PatchedWindow32 codec in the core runtime. The shared device implementation now belongs to `gpu-relational-runtime` | **failing** | Core runtime is the ABI core passes emit |
| DIA-Zero (core → GPU CQ) | `doc/formal/composition.tex` | `languages/cq-lang-sequence/src/lib.rs` (`Machine`, `Dispatch`, `Analysis`, `Refining`); `backends/gpu/sequence/ir/src/lib.rs` | Core names no dialect | Resolved by ST-Refine: core `Machine` carries only the neutral target hooks `refine` and `root_partition`; launch, binding, publication and realization records, `reserve_previous` and `roots spread` live in the GPU refinement IR `cq-lang-gpu`, carried by `cq_stage::Refinement`. `rg -i 'gpu\|cuda\|datalog\|reserve_previous\|spread'` over `languages/cq-lang-sequence`, `passes/cq-sequence-{plan,pull,lowering}` is empty | **exact** | Sequence names no machine (`backend_ir.tex`, level definition) |
| DIA-Zero (core → GPU Datalog) | `doc/formal/composition.tex` | `backends/gpu/sequence/ir/src/launch.rs` (`request_caller_owned`, `request_resume_passes`); `backends/gpu/sequence/core/src/arena.rs` (`translate_arena_mode`) | Core names no dialect | Resolved: caller-owned completion (ex-`HeadCursor`) and resume passes are checked GPU-IR rewrites; `factorize_delta` is a recorded GPU terminal argument. Core Sequence has no fixpoint vocabulary | **exact** | Core Sequence knows no fixpoint protocol |
| DIA-Zero (core → GPU CQ) | `doc/formal/composition.tex` | `languages/cq-lang-structures/src/provider.rs:12-15,170` | Core names no dialect | Structures grammar has `RadixAdvice` and GPU native ABI records. (The planner's root-tile and retain policy moved to `backends/gpu/sequence/core/src/plan.rs`; core planning keeps only PL-RootParts and PL-Reserve.) | **failing** | Core planning and Structures name no target |
| DIA-Zero (core spec → dialects) | `doc/formal/composition.tex` | `doc/formal/compiler.tex`; `doc/formal/gpu.tex`; `doc/formal/rules.tsv` | Core specification names no dialect | The core paper includes the shared incremental and GPU refinement documents (GPU rules moved out of `backend_ir.tex` into `gpu.tex`, still input by `compiler.tex`), GPU driver rules and a feature list in `composition.tex`; `rules.tsv` anchors rules in `features/` or `backends/gpu` paths | **failing** | Each dialect document stands outside the core paper |
| DIA-Zero (rewrites → GPU CQ) | `doc/formal/composition.tex` | `extensions/rewrites/passes/src/structures.rs:306` | Siblings name each other only as declared bases | A core-feature rewrite declares `::cq_gpu_runtime::HashedRun` | **failing** | CQ features name no target dialect |
| DIA-Zero (extensions → Datalog) | `doc/formal/composition.tex` | `frontends/extensions/cq-ext-recursion/src/expansion.rs:4,51` | Siblings name each other only as declared bases | The comments now cite EXT-ActiveDomain and EXT-AnswerOwnership in `doc/formal/incremental.tex` | **exact** for these comments | Extensions cite core rules only |
| DIA-Zero (CQ feature ↔ CQ feature) | `doc/formal/composition.tex` | `backends/own-push/src/lib.rs:458`; `conformance/sequence/Cargo.toml:14` | Siblings name each other only as declared bases | The push printer's error names the Tasks translation; sequence-conformance depends on sequence-tasks without a declared base | **failing** | Every feature-to-feature edge is a declared base |
| DIA-Zero (GPU CQ → GPU Datalog) | `doc/formal/composition.tex` | `backends/gpu/sequence/core/src/arena.rs:62,128-138`; `backends/gpu/sequence/core/src/datalog.rs:7`; `backends/gpu/device-columns/src/memory.rs:71,219,521` | A base names no extension | The audited revision carried `DatalogRule`, emitted a recursive runtime path and used `GPU_DATALOG_*` keys. Shared packing now belongs to `gpu-relational-runtime`; this is not a new vocabulary census | **failing** | GPU CQ is usable without GPU Datalog |
