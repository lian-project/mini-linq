<p align="center"><img src="doc/assets/lian.svg" width="88" alt="Lian Project"></p>
<h1 align="center">MiniLinq + SRDatalog</h1>
<p align="center">Write a join or a recursive rule. Compile it to Rust.</p>
<p align="center"><a href="doc/API.md">Rust API</a> · <a href="doc/DESIGN.md">Design</a> · <a href="doc/formal/README.md">Specification</a> · <a href="CONTRIBUTING.md">Contribute</a></p>

**MiniLinq** compiles relational queries over Rust collections at macro expansion time. **SRDatalog** adds recursive rules: it computes new facts in rounds and uses MiniLinq for the queries inside each rule. Both live in this repository, so a compiler change and its recursive callers can be reviewed together.

## Quick start

Install [rustup](https://rustup.rs/) and a native linker. The repository pins its Rust toolchain. The first build fetches dependencies; neither example needs a database, a GPU or a dataset download.

```sh
git clone https://github.com/Lian-Project/mini-linq.git
cd mini-linq
cargo run --locked -p mini-linq-composition-example
cargo run --locked -p cq-datalog --example reach
```

The [first program](examples/composition/src/main.rs) joins a slice, a hash map and an ordered map. The [second](frontends/datalog/examples/reach.rs) starts at node `1` and prints `1`, `2`, `3`, `4` on separate lines. The cycle `2 → 3 → 2` adds no new answers, and the disconnected edge `8 → 9` adds none either.

## One graph, two questions

Suppose `depends(a, b)` means package `a` imports `b`. Start with the packages in `affected`.

**Who imports one of them directly?** A shared variable joins the two input relations.

```rust
let direct = mini_linq::mini_linq! {
    struct Direct;
    relation Depends(package: i32, dependency: i32) = (depends);
    relation Affected(package: i32) = (affected);
    answer(p) :- Depends(p, d), Affected(d);
};
```

**Who is affected through any number of imports?** Seed a derived relation and extend it until no new tuples appear.

```rust
let impacted = cq_datalog::datalog! {
    struct Impact;
    relation Depends(package: i32, dependency: i32) = (depends);
    relation Affected(package: i32) = (affected);
    relation Impacted(package: i32);
    output Impacted;
    Impacted(*p) :- Affected(p);
    Impacted(*p) :- Depends(p, d), Impacted(d);
};
```

[Run both queries in your own crate](doc/API.md). The example includes cyclic dependencies and two distinct paths to the same package.

## Find your entry point

| Task | Start here |
| --- | --- |
| Load CSV or Parquet and borrow rows | [IO](io/cq-load/src/lib.rs) · [storage contracts](doc/STORAGE.md) |
| Choose a join order or inspect a checked plan | [Planner API](doc/API.md#planning-and-inspection) · [pass composition](DEVELOPMENT.md#compose-a-pipeline) |
| Change recursive evaluation | [Datalog API](frontends/datalog/facade/cq-datalog/src/lib.rs) · [planner ownership](doc/DESIGN.md#planner-ownership) |
| Explore parallel or device targets | [CPU parallelism](backends/parallel) · [experimental CUDA](backends/gpu/README.md) · [Metal](doc/MAC-IMPLEMENTATION.md) |
| Generate inputs or compare engines | [Benchmark guide](doc/BENCHMARKS.md) · [applications](applications) |
| Work on the compiler | [Repository map and gates](DEVELOPMENT.md) · [formal rules](doc/formal/rules.tsv) |

## Status and license

This is research software. Use a source revision, not a presumed crates.io release. The Rust Datalog facade is named `cq-datalog`; SRDatalog is the engine name. Device targets have separate toolchains and capabilities.

Part of [Lian Project · 联](https://github.com/Lian-Project). This repository preserves the history of [StarGazerM/mini_linq](https://github.com/StarGazerM/mini_linq). Workspace code is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. [Dependencies](doc/DEPENDENCIES.md) retain their own licenses.
