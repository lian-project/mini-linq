# Contributing to MiniLinq

Start from `main` and keep the smallest independently reviewable change on a topic branch. If two changes need the same new interface, land the interface and its contract first. State which callers can branch from it and which checks still require hardware.

| Area | Where to work | Boundary |
| --- | --- | --- |
| `relational` | `languages`, `passes`, `planning/cq-planning`, `planning/planners` | Keep shared defaults independent of the calling engine. |
| `costing` | `planning/planners/model` | Score records without depending on a downstream compiler adapter. |
| `kernels` | `runtime`, `backends` | Check both direct callers and generated Rust before moving a shared type. |
| `workloads` | `applications/tpch`, `benchmarks/workloads` | Keep generator and engine inputs reproducible. |
| `evaluation` | `benchmarks`, comparison and reporting scripts | Name the answer check and timed interval. Preserve the original data. |
| `tooling` | `tools`, `.github` | Preserve package isolation and the CPU-only entry path. |

Submit changes to recursive rules, round planning, the `cq-cost` adapter and Datalog applications in [SRDatalog](https://github.com/lian-project/srdatalog). If a change spans both repositories, land the [shared contract](doc/DESIGN.md#planner-ownership) here first. Then update SRDatalog's pinned MiniLinq revision and lockfiles, test the affected recursive callers there, and link the two pull requests. A local MiniLinq edit does not change SRDatalog's Git dependency.

## Before opening a pull request

Run the affected tests first. For a planner change, start with the dependency checks, declared evidence and public pipeline:

```sh
PYTHONPATH=tools python3 -m unittest tools/test_check_dependencies.py
cargo test --locked -p cq-planning --test declared_evidence
cargo test --locked -p mini-linq --test pipeline
```

Use `python3 tools/test_regressions.py --changed-since origin/main --list` to inspect downstream coverage. Follow the [gate protocol](tools/README.md) for the final selection. Don't substitute `cargo test --workspace`: optional instrumentation changes the feature set. For API changes, include a consumer example and review the public API diff rather than blindly regenerating snapshots.

In the PR, explain the behavior before and after, relevant input or plan, and commands run. For a performance claim, include a reproducible [benchmark comparison](doc/BENCHMARKS.md). For a new dependency revision, include the [source and lockfile checks](doc/DEPENDENCIES.md).
