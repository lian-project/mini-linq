<p align="center"><img src="doc/assets/lian.svg" width="88" alt="Lian Project"></p>
<h1 align="center">MiniLinq</h1>
<p align="center">Compile relational queries over Rust collections to iterators.</p>
<p align="center"><a href="doc/API.md">Rust API</a> · <a href="doc/DESIGN.md">Design</a> · <a href="doc/formal/README.md">Specification</a> · <a href="CONTRIBUTING.md">Contribute</a></p>

**MiniLinq** plans joins at macro expansion time. The generated Rust borrows your data and returns distinct answer tuples. You can use the default CPU pipeline or choose individual passes and inspect the resulting plan.

For recursive rules, see [SRDatalog](https://github.com/lian-project/srdatalog) (`cq-datalog` v0.5.0-alpha.1). It uses MiniLinq to compile rule bodies and manages the rounds that derive new facts. MiniLinq builds and runs independently.

## Quick start

Install [rustup](https://rustup.rs/) and a native linker. The repository pins its Rust toolchain. The first build fetches dependencies; the example needs no database, GPU or dataset download.

```sh
git clone https://github.com/lian-project/mini-linq.git
cd mini-linq
cargo run --locked -p mini-linq-composition-example
```

The [example](examples/composition/src/main.rs) joins a slice, a hash map and an ordered map. The [query](examples/composition/src/lib.rs) returns references. The program copies and sorts the values for display:

```text
Borrowed heterogeneous join: [(1, 10, 100), (1, 10, 101), (2, 20, 200)]
```

## Write a join

Which packages directly import an affected dependency? A shared variable `d` joins the two inputs:

```rust
let depends = [(2_i32, 1_i32), (4, 1), (4, 3), (9, 8)];
let affected = [(1_i32,), (3,)];

let direct = mini_linq::mini_linq! {
    struct Direct;
    relation Depends(package: i32, dependency: i32) = (depends);
    relation Affected(package: i32) = (affected);
    answer(p) :- Depends(p, d), Affected(d);
};
```

The answer contains `2` and `4`. Package `4` matches both affected dependencies but appears only once. [Run the query in your own crate](doc/API.md#build-a-consumer) or [choose a join order](doc/API.md#planning-and-inspection).

## Find your entry point

| Task | Start here |
| --- | --- |
| Load CSV or Parquet and borrow rows | [IO](io/cq-load/src/lib.rs) · [storage contracts](doc/STORAGE.md) |
| Choose a join order or inspect a checked plan | [Planner API](doc/API.md#planning-and-inspection) · [pass composition](DEVELOPMENT.md#compose-a-pipeline) |
| Explore parallel or device targets | [CPU tasks](backends/sequence-tasks) · [experimental CUDA](backends/gpu/README.md) · [Metal](doc/MAC-IMPLEMENTATION.md) |
| Find a query, SQL peer or device plan | [Query inventory](https://github.com/lian-project/workloads/blob/main/catalog/README.md) · [TPC-H](applications/tpch) |
| Generate inputs or compare engines | [Benchmark map](benchmarks/README.md) · [Benchmark guide](doc/BENCHMARKS.md) |
| Work on the compiler | [Repository map and gates](DEVELOPMENT.md) · [formal rules](doc/formal/rules.tsv) |

## Status and license

This is research software. Use a source revision, not a presumed crates.io release. Device targets have separate toolchains and capabilities.

Part of [Lian Project · 联](https://github.com/Lian-Project). This repository preserves the history of [StarGazerM/mini_linq](https://github.com/StarGazerM/mini_linq). Workspace code is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. [Dependencies](doc/DEPENDENCIES.md) retain their own licenses.
