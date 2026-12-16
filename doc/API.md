# Using MiniLinq and SRDatalog from Rust

The public interface is a set of Rust crates and procedural macros. There is no query server to start. For a nonrecursive query, use `mini-linq` with `cq-storage`. Add `cq-datalog` when a relation depends on its own output, directly or through other rules.

## Build a consumer

From the [repository root](../README.md#quick-start), create a sibling crate. Use the same toolchain as the checkout. The paths below assume the checkout is named `mini-linq`.

```sh
cargo new --edition 2024 --vcs none ../impact
```

Add these entries under **the existing** `[dependencies]` heading in `../impact/Cargo.toml`. `cq-storage` must be a direct dependency because the generated Rust refers to it. Keep the three crates on the same revision.

```toml
mini-linq = { path = "../mini-linq/distributions/mini-linq" }
cq-storage = { path = "../mini-linq/runtime/cq-storage" }
cq-datalog = { path = "../mini-linq/frontends/datalog/facade/cq-datalog" }
```

Replace `../impact/src/main.rs` with this program:

```rust
fn main() {
    // (importer, dependency). Packages 2 and 3 form a cycle.
    let depends = [(2_i32, 1_i32), (3, 2), (2, 3), (4, 2), (4, 3), (9, 8)];
    let affected = [(1_i32,)];

    let direct = mini_linq::mini_linq! {
        struct Direct;
        relation Depends(package: i32, dependency: i32) = (depends);
        relation Affected(package: i32) = (affected);
        answer(p) :- Depends(p, d), Affected(d);
    };
    let direct: Vec<i32> = direct.map(|(p,)| *p).collect();
    assert_eq!(direct, [2]);

    let impacted = cq_datalog::datalog! {
        struct Impact;
        relation Depends(package: i32, dependency: i32) = (depends);
        relation Affected(package: i32) = (affected);
        relation Impacted(package: i32);
        output Impacted;
        Impacted(*p) :- Affected(p);
        Impacted(*p) :- Depends(p, d), Impacted(d);
    };
    let mut impacted: Vec<i32> = impacted.map(|(p,)| p).collect();
    impacted.sort_unstable();
    assert_eq!(impacted, [1, 2, 3, 4]);
    println!("direct: {direct:?}; impacted: {impacted:?}");
}
```

Run from the MiniLinq checkout so rustup selects the pinned toolchain:

```sh
cargo run --manifest-path ../impact/Cargo.toml
```

Expected: `direct: [2]; impacted: [1, 2, 3, 4]`. The recursive answer includes the seed itself. Package `4` is reached twice but appears once. Sorting makes the output deterministic; it does not remove duplicates.

## Data and results

- **Rows are tuples.** A single column still has a trailing comma, e.g. `(1_i32,)`. Fields in each host row follow the declaration order. Inputs are sets of distinct complete rows; distinct keys alone are not required.
- **Borrowing is visible.** `answer(p)` above returns a one-tuple with a borrowed field. Keep its host alive while iterating. The Datalog head `Impacted(*p)` copies the `i32` into a derived tuple. A non-`Copy` value needs an explicit ownership strategy.
- **Results are sets, not ordered lists.** Do not depend on insertion or traversal order. Embedded Rust must be pure and total. Introducing unbounded new values in a recursive rule can prevent termination.
- **Loading is separate.** Add `cq-load` from `io/cq-load` for typed file input. `relation_loaders!` takes schema declarations, not a query. `Loader` canonicalizes rows. `CsvOptions` configures parsing; the optional `parquet` feature enables Parquet. See [loading contracts](../io/cq-load/src/lib.rs) for headers, nulls and codecs.

## Planning and inspection

| Entry point | Use it for |
| --- | --- |
| `mini_linq::mini_linq!` | Compile a query with the default CPU pipeline. |
| `mini_linq::compile!` | Select passes in a named pipeline. Omitted phases keep their defaults. A bracketed queue runs exactly the passes supplied. |
| `cq_datalog::datalog!` | Compile insert-only rules with explicit `output` relations. The recursive planner selects variants and rounds; its nested `cq = pipeline { … };` controls rule-body compilation. |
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

For a diagnostic instead of an iterator, put `observe { boundary = vo; stage = ::core::stringify; }` before `pipeline` in `compile!`. This captures the checked valuation at compile time. It does not time or execute the query.

For a compiler extension, use [the pass protocol](../compiler/cq-stage/src/lib.rs) and [named routes](../compiler/cq-pipeline/src/lib.rs). For recursive workloads, see [the two planner boundaries](DESIGN.md#planner-ownership) before changing a shared default.

## Reference documentation

Generate the reference from your exact checkout:

```sh
cargo doc --locked --no-deps -p mini-linq -p mini-linq-macros -p cq-planning -p cq-datalog -p cq-storage -p cq-load
```

Open `target/doc/mini_linq/index.html` or `target/doc/cq_datalog/index.html`. For a missing-crate error in an expansion, check the direct dependencies and their names first. For a rejected order, check repeated occurrences and conflicting per-rule advice before changing the planner.
