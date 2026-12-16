# Using MiniLinq from Rust

Use `mini-linq` with `cq-storage` to compile a join into a Rust iterator. There is no query server to start. For rules that depend on their own output, directly or through other rules, see [SRDatalog](https://github.com/lian-project/srdatalog) (`cq-datalog` v0.5.0-alpha.1), a separate repository.

## Build a consumer

From the [repository root](../README.md#quick-start), create a sibling crate. Use the same toolchain as the checkout. The paths below assume the checkout is named `mini-linq`.

```sh
cargo new --edition 2024 --vcs none ../impact
```

Add these entries under **the existing** `[dependencies]` heading in `../impact/Cargo.toml`. `cq-storage` must be a direct dependency because the generated Rust refers to it. Use the same checkout for both crates.

```toml
mini-linq = { path = "../mini-linq/distributions/mini-linq" }
cq-storage = { path = "../mini-linq/runtime/cq-storage" }
```

Replace `../impact/src/main.rs` with this program:

```rust
#![recursion_limit = "512"]

fn main() {
    // Each pair is (importer, dependency).
    let depends = [(2_i32, 1_i32), (4, 1), (4, 3), (9, 8)];
    let affected = [(1_i32,), (3,)];

    let direct = mini_linq::mini_linq! {
        struct Direct;
        relation Depends(package: i32, dependency: i32) = (depends);
        relation Affected(package: i32) = (affected);
        answer(p) :- Depends(p, d), Affected(d);
    };
    let mut direct: Vec<i32> = direct.map(|(p,)| *p).collect();
    direct.sort_unstable();
    assert_eq!(direct, [2, 4]);
    println!("direct: {direct:?}");
}
```

Run from the MiniLinq checkout so rustup selects the pinned toolchain:

```sh
cargo run --manifest-path ../impact/Cargo.toml
```

Expected: `direct: [2, 4]`. The shared variable `d` matches each dependency to an affected package. Package `4` imports both `1` and `3`, but `answer(p)` projects away `d` and returns `4` only once. Sorting makes the output deterministic; it does not remove duplicates.

## Data and results

- **Rows are tuples.** A single column still has a trailing comma, e.g. `(1_i32,)`. Fields in each host row follow the declaration order. Inputs are sets of distinct complete rows; distinct keys alone are not required.
- **Borrowing is visible.** `answer(p)` above returns a one-tuple with a borrowed field. Keep its host alive while iterating. The `map` copies the `i32` into the result vector.
- **Results are sets, not ordered lists.** Do not depend on insertion or traversal order. Embedded Rust must be pure and total.
- **Loading is separate.** Add `cq-load` from `io/cq-load` for typed file input. `relation_loaders!` takes schema declarations, not a query. `Loader` canonicalizes rows. `CsvOptions` configures parsing; the optional `parquet` feature enables Parquet. See [loading contracts](../io/cq-load/src/lib.rs) for headers, nulls and codecs.

## Planning and inspection

| Entry point | Use it for |
| --- | --- |
| `mini_linq::mini_linq!` | Compile a query with the default CPU pipeline. |
| `mini_linq::compile!` | Select passes in a named pipeline. Omitted phases keep their defaults. A bracketed queue runs exactly the passes supplied. |
| `mini_linq::planning::prefix_valuation` | Given `&cq_lang_cq::Program` and `&PlanOptions`, return the normalized CQ and checked valuation order in a `syn::Result`. |
| `mini_linq::planning::compile_prefix_with_steps` | Return the relational plan, normalized CQ, valuation and lowering correspondence, in that order. |

To control the direct query, replace its macro invocation with the following. The order is checked against the query; it is not a general hint that can be silently ignored.

```rust
let direct = mini_linq::compile! {
    pipeline { plan = mini_linq::passes::plan(order(Affected, Depends)); }
    struct Direct;
    relation Depends(package: i32, dependency: i32) = (depends);
    relation Affected(package: i32) = (affected);
    answer(p) :- Depends(p, d), Affected(d);
};
```

To inspect the plan, put `observe { boundary = vo; stage = ::core::stringify; }` before `pipeline` in `compile!`. Replace the collection, sorting, assertion and output after the macro with `println!("{direct}");`. The macro now produces a string containing the checked valuation instead of an iterator. It does not execute the query.

For a compiler extension, use [the pass protocol](../compiler/cq-stage/src/lib.rs) and [named routes](../compiler/cq-pipeline/src/lib.rs). See [planner ownership](DESIGN.md#planner-ownership) before changing a shared default.

## Reference documentation

Generate the reference from your exact checkout:

```sh
cargo doc --locked --no-deps -p mini-linq -p mini-linq-macros -p cq-planning -p cq-storage -p cq-load
```

Open `target/doc/mini_linq/index.html`. For a missing-crate error in an expansion, check the direct dependencies and their names first. For a rejected order, check that it identifies the intended relation occurrences, especially for self-joins.
