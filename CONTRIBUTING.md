# Contributing to MiniLinq and SRDatalog

Start from `main` and keep the smallest independently reviewable change on a topic branch. If two changes need the same new interface, land the interface and its contract first. State which callers can branch from it and which checks still require hardware.

| Area | Where to work | Boundary |
| --- | --- | --- |
| `relational` | `languages`, `passes`, `planning/cq-planning` | A default affects standalone queries and rule bodies. |
| `srdatalog` | `frontends/datalog`, `backends/parallel`, `backends/gpu/datalog` | Choose rule variants, drivers, layouts and rounds. Send checked advice to a specific query. |
| `costing` | `planning/planners` | Keep record scoring separate from compiler-specific adoption. |
| `kernels` | `runtime`, `backends` | Check both direct callers and generated Rust before moving a shared type. |
| `workloads` | `applications`, `benchmarks/workloads` | Keep generator and engine inputs reproducible. |
| `evaluation` | `benchmarks`, comparison and reporting scripts | Name the answer check and timed interval. Preserve the original data. |
| `tooling` | `tools`, `.github` | Preserve package isolation and the CPU-only entry path. |

## Before opening a pull request

Run the affected tests first. For planner changes these cover the standalone and recursive entry points:

```sh
PYTHONPATH=tools python3 -m unittest tools/test_check_dependencies.py
cargo test --locked -p cq-planning --test declared_evidence
cargo test --locked -p cq-datalog-fork --test round --test correspondence
```

Use `python3 tools/test_regressions.py --changed-since origin/main --list` to inspect downstream coverage. Follow the [gate protocol](tools/README.md) for the final selection. Don't substitute `cargo test --workspace`: optional instrumentation changes the feature set. For API changes, include a consumer example and review the public API diff rather than blindly regenerating snapshots.

In the PR, explain the behavior before and after, relevant input or plan, and commands run. For a performance claim, include a reproducible [benchmark comparison](doc/BENCHMARKS.md). For a new dependency revision, include the [source and lockfile checks](doc/DEPENDENCIES.md).
