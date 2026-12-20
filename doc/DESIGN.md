# MiniLinq design

Every planning, execution, and representation decision lives in an IR program.
Customization is a pass A → B, a checked rewrite L → L, or an authored IR.
Grammars and precise contracts live in crate `//!` documentation;
[formal/rules.tsv](formal/rules.tsv) maps formal rules to their sources.

## Meaning

Queries compose in the finite-set monad. Every embedded `if`, `let` or `for`
expression is opaque, pure and total by premise: a panic means the plan is
wrong. The compiler preserves the expression unchanged and places it where
its free variables are bound (the whole environment for lexically opaque
syntax). There is no Rust recognition, splitting, arithmetic rewriting, type
classification or written-order dependency beyond those free variables.
I/O, mutation and evaluation counts are outside the meaning.

Only explicit `where P` has relational predicate semantics: representation
equality/order, membership, ranges, conjunction and disjunction over query
variables, literals and closed Rust operands. Closed operands are stored as
`Term::Closed(syn::Expr)` and evaluated once on the host. Only `where` supplies
predicate-derived reads, filter ranks, reduction supports, domains and join
equalities; atom literals remain occurrence restrictions. Rust trait bounds
enforce operations, not representation laws. Types belong to rustc; sizes and
encodings come from recorded provider and codec facts.

The source-order reference and planned query return the same set under these
premises. CQ → VO owns placement and join decisions; downstream passes refine
representations without moving predicates or changing joins. Device Rust is
emitted verbatim for cuda-oxide only when its read columns have identity device
representations and other inputs are closed captures; otherwise it runs at
host. Codec-encoded comparisons use `where` with host-encoded closed operands.

`{ B1 } | { B2 }` is union; `{ B1 } else { B2 }` is ordered fallback. Union
combines both sets and permits sibling reordering as refinement. Fallback uses
the first nonempty branch, so later branch Rust runs only after earlier branches
are empty. Mixed operators require nesting. Empty and single-branch blocks fail
compilation. Common new bindings form the interface I; other new bindings stay
local and cannot occur in a suffix or head. Declared interface types agree.
Multiple rules for one head are a union with that head's variables as interface.

The laws are `ctx ⋈ (B1 ∪ B2) = (ctx ⋈ B1) ∪ (ctx ⋈ B2)` and
`B1 else B2 = B1 ∪ (B2 ▷_F B1)`, where F is the block's free heading. Blocks
are decorrelated into a derived relation over F ∪ I when no branch contains Rust; a finite
prefix domain supplies free columns without branch generators. If those columns
come from prefix lets, reductions wait for that context and filter its retained
prefix; the positions are recorded in VO. Other blocks use
per-row arms with one prefix stream. Free-variable bindings extend into arms;
union siblings are unordered and fallback siblings are ordered.
Rust environment packets record lexical names and written source paths, so
a positive context semijoin can reference prefix Rust without making it arm Rust.
Positive semijoins distribute into arms while negative operands remain the
original named branch results. No input keys or constraints are assumed.

Normalization leaves literals in body atoms, makes their other arguments distinct
variables, inserts positioned equalities and Rust binds, and turns computed heads
into final binds. A literal such as `R(a, 7)` reads the relation of matching rows
with the literal column dropped; it is not the guard `R(a,b), if b == 7`.
Elaboration records `rename R {a -> a} constants {b = 7}`. Expressions such as
`meta.asia` still use positioned binds. Ordering records
valuation order and atom-at-a-time/variable-at-a-time granularity in VO; reduction records relational
tree semijoins; elaboration writes RA′. IX adds exact demand descriptors without
changing RA′. Physical records operators, modes, intersection choices, semijoin
eagerness, and canonical boundaries. Structures adds concrete build, host
fallback, retained-row, and dedup types. Later passes consume those decisions.
The source-order reference is `cq_order::compile_source_order`, followed by
`cq_relational_lowering::compile`; relational lowering does not own reference scheduling.
Host builds print direct `Build::build` calls. Neither a `build!` dispatch macro
nor `AutoDense` capability selection remains. Closed capture values are owned
plainly; `cq_print::own_captures` clones only the values read by each move
closure, including nested closures, rather than inserting `Arc` handles.

## Programs and storage

Programs parse, print, and check independently; annotations parse and check
against separately supplied base programs. VO annotates CQ's occurrences,
Structures annotates Physical, and Sequence annotates their realization.
IX contains RA′. RA′ and Physical stand alone over `cq-syntax`.

IX correspondence checks each keyed RA read against a recorded requirement,
rejects unused descriptors, and verifies `iN` naming in first-use order without
replaying index construction. Its checked read-to-requirement association lets
Physical lowering consume recorded Const/Range supply and join key ordinals;
lowering does not rediscover selection classes or intersect join headings.
The independent Physical correspondence check still verifies keyed-read demands.

Declarations supply ordered columns and optional leaf expressions. Declaration
order fixes host layout. Native keyed access requires explicit `host [k..]
reads [...]` declarations and a matching per-reader Structures record; rustc
checks the selected runtime trait. A single nonleading read may use
`IndexedColumn<N>` for its declared slot, preserving payload-column order.
Without a matching declaration, selection records a fallback built lazily
once. A declared native capability that the Rust type lacks is an error,
not an autoref fallback. Const/range reads use their recorded native read or
scan/filter. Those predicate reads are distinct from literal-bearing atom
occurrences: every index for such an occurrence holds only its filtered,
projected data, including retained rows when it is a stream source.
Building that data uses recorded native point access or a host scan/filter,
without changing the retained relation.
Only the occurrence's row source is constant-specific. Its ordinary `let`
entries, retained rows, and indexes use the same selection and build machinery
as every other retained relation; no occurrence-specific `payload/constants`
storage annotation is added. On GPU the filtered occurrence table is produced
in the build phase, so its query stream kernel reads it without a literal test.
Built structures answer reads at their recorded key levels. Host types establish
no plan canonicality.

A derived `pipe` has one stream consumer; fused block arms may share their
recorded prefix pipe, which is consumed once. A `let` retains rows or indexes.
Reusable host renames without literal bindings remain `pipe`. An `exists` consumes its entire source
and retains nonemptiness. A `canon` boundary and noninjective computed head use
the recorded dedup type. Merge requires ordered inputs. The printer preserves
these choices, borrows host/built fields, and emits runtime trait obligations.
A runtime representation has an abstraction function α; its reads and builds
must commute with α. Storage-law tests exercise these premises.

The back end separates representation **R**, evaluation unit **E**, and control
**C** ([formal model](formal/backend.tex)). R records tuples or base-occurrence
positions with owned computed columns; its contract checks lineage coverage,
while storage laws require every operation to commute with its bag abstraction.
E records scalar or batched demand on representable, indexable pipe segments.
Absent R/E entries mean tuples/scalar; the default vectorization pass records the
former fixed 128-row probe lookahead. Unsupported batch representations may
end a stage without making Rust partial.
C is the emitter's pull/unfold or push/fold realization of one stream algebra:
exhaustion preserves the bag and answer-determined stopping preserves answers.
Canonical boundaries establish sets; every layer retains the recorded plan,
original Rust payloads and free-variable bindings.

A point or range `let` used only by keyed probes and semijoins on one shared
key records one index, for example `filtered = HashIndex [b] payload [b,c]
constants {a = "a"};`. The payload annotation is the projected row schema:
the index extracts its non-constant key and stores the remaining fields.
The selection or derived union's chained scan streams directly into that build. Constant fields come from
program text when downstream expressions need them. Structures checks that
the projection and constant bindings cover every downstream column use.
Derived unions record the same projected schema on every direct or curried
index. Index construction replays their chained scan; a row-scan consumer
keeps an explicit `rows` decision. Correlated unions retain one prefix stream;
other results with multiple independent indexes keep a `rows` decision.
realization follows that recorded decision without inferring retention.

## Checks and evidence

A language contract checks a program against any separately supplied base
programs and returns facts its consumers use. A pass's independent
`check(source, target)` checks both contracts and its erasure, refinement,
demand, or representation obligations without rerunning `compile`.
Free admissible choices remain free. A printer has no independent
Rust semantic checker: rustc trait checks, expansion fixtures, and executed
oracle agreement supply distinct evidence.

Folder boundaries constrain language dependencies to shared syntax, the pass
protocol, and their base language. Passes depend on their endpoints, with explicit
adapter dependencies for `cq-physical-realization`, `cq-sequence-pull`, and
`cq-sequence-plan`'s checked selection/lowering adapters. Shared Sequence rewrites
live in `cq_sequence_plan::rewrites`; provider retyping and host retention live
in `cq_structure_selection`. Feature macros call these core-owned implementations.
Runtime crates have no compiler dependencies. Language, pass, and facade crates
have no Cargo features. `cq-testkit` depends only on languages and runtime;
CPU target planning/translation conformance and workload-dependent tests live
in `conformance/sequence`, not in an optional core backedge.
The isolation gate tests declared dependency closures, including dev dependencies.

## Planner ownership

MiniLinq plans one relational query at a time. The caller supplies the query,
pass queue and any evidence. The defaults do not depend on which compiler
or application called MiniLinq.

| Change | Start here | Contract with other components |
|---|---|---|
| Relational order and reductions | `planning/cq-planning`, `passes/cq-order`, `passes/cq-reduce` | Check normalized CQ → VO and preserve answer sets. |
| Alternative CQ strategies | `planning/planners/{plan,macros}` | Select a pass in `plan`, not a switch on the calling engine. |
| Cost model | `planning/planners/model` | Rank records without depending on a caller's compiler adapter. |
| Device execution | `backends/gpu/sequence`, `backends/gpu/relational-runtime` | Implement the checked plan. Keep fixpoint policy out of shared kernels. |

For the same normalized CQ, `prefix_valuation` uses explicit order first,
then declared evidence, otherwise connected/atom-at-a-time ordering. `ordering(...)`
records context for later access decisions; it does not rank joins.

[SRDatalog](https://github.com/lian-project/srdatalog) is a downstream
compiler. It chooses rule variants, delta drivers, shared layouts and rounds.
A different driver can change the query it sends to MiniLinq. Its `cq-cost`
adapter exports compiler facts and validates advice for a specific invocation;
a change to one rule's plan need not change MiniLinq's default.

Cargo metadata cannot see Rust paths emitted by macros. Check both direct
consumers and generated Rust when changing runtime interfaces. For example,
GPU Sequence uses `gpu-relational-runtime` for packed keys and radix layouts.

### Workload and evidence ownership

Generators (`benchmarks/workloads/src/generate.rs`, `benchmarks/gpu/compare`)
own input shapes, seeds and exports. Applications own engine bindings.
Evaluation runners own the timed interval, answer validator and raw results;
reports must be reproducible from those results without rerunning the engine.
Keep these downstream of production crates. A planner can consume declared
evidence, not a benchmark script or a workload-specific branch. When changing
a generator, record the input identity separately from the engine revision;
when changing a clock or validator, distinguish the new measurements from
earlier ones.

## Extending

The facade accepts this named grammar; `Path(tokens)` supplies optional opaque
arguments to a pass. Omitted single phases use the core defaults; omitted lists
are empty. Surface passes run first, before CQ parsing and its contract.

```text
pipeline {
    surface = [Path(tokens), ...];
    plan = Path(tokens); ix = Path; lower = Path;
    physical = [Path(tokens), ...]; select = Path;
    structures = [Path(tokens), ...];
    represent = Path(tokens); stage = Path(tokens);
    sequence = Path(tokens); decompose = [Path(tokens), ...];
    grade = Path(tokens); print = Path(tokens);
}
```

The resolved order is surface → plan → ix → lower → physical rewrites →
select → Structures rewrites → represent → stage → sequence → decompose →
grade → print. The shipped CPU target is `sequence` → `sequential` →
`translate_pull`; the translator also emits the profile-counter variant.
For a Structures terminal such as `own_push::push`, specify
`print_input = structures;` and omit sequence, grade and decompose to bypass
the Sequence phases. Without that declaration a printer consumes Sequence;
its path alone does not change the input language.
A pass macro receives
`arguments { tokens }; pipeline { remaining_paths }; <program>`; the
arguments packet is omitted when empty. An authored IR can start directly at
a compatible macro with an explicit queue.

Use `cq_stage::pass::<In, Out>` for a language-changing pass and
`cq_stage::rewrite::<L>` for a same-language rewrite. Flat languages implement
`Parse`, `ToTokens`, and `cq_stage::Language`; annotation layers implement
`cq_stage::Annotation<Base>` and `ToTokens`. Structures uses `Base = &P`;
Sequence uses `Base = (&P, &S)`. Their carriers implement `Language`.
The protocol checks source and target contracts and queue shape; a changing
pass supplies its own independent correspondence check. `rewrite` also invokes
`Language::check_rewrite`, which passes both base stacks to an annotation's
rewrite checker.
Only a terminal Rust printer can end the queue. Failures become
`compile_error!`. Pass arguments record choices in target IR; subsequent passes
receive complete programs.

VO continuations carry `ordering { cq { ... } vo { valuation ... } }`.
`cq_stage::Valuation::<C, V>::pass` receives `(cq, vo, args)` and its
`rewrite` returns `(C, V)`. The VO printer emits only the valuation annotation;
its `Annotation<&CQ>` contract checks the explicitly supplied normalized CQ.
Planning returns that normalized CQ alongside VO rather than reconstructing it
at a consumer.

Physical continuations carry the Physical program. After selection they carry
`realization { physical { ... } structures { ... } }`; after Sequence lowering
they also carry `sequence { ... }`. Each member is independently printed.
Use `cq_stage::Structures::<P, S>::rewrite` with a `(physical, structures, args)`
closure returning `(P, S)`, or `cq_stage::Sequence::<P, S, Q>::rewrite` with a
`(physical, structures, sequence, args)` closure returning `(P, S, Q)`.
Their `pass::<Out>` methods give consumers the same separate arguments.
Language-changing passes construct target carriers with `Structures::new` or
`Sequence::new`.
ST-Realization checks each annotation's references and obligations against the
actual separate base programs, not token-prefix equality. Authored entry parses
Physical first, then Structures against Physical, then (when present) Sequence
against Physical and Structures. Neither annotation embeds its base programs.
Checked continuations use the realization envelope above.

Observers receive only the selected printed IR, never the transport envelope.

The root Cargo workspace groups portable core, all feature consumers, formal
examples and fixtures, and CPU benchmarks for shared compilation and lock
resolution. Membership is not a dependency permission: core-to-feature edges
remain forbidden and are checked independently. GPU/oxide and Metal packages
retain separate workspaces at `backends/gpu` and `backends/metal`;
external-packaging fixtures intentionally retain standalone topology.

Features are external consumers, with versioned public core dependencies and
local development paths. `python3 tools/check_external.py` packages every core
crate, relocates every feature and its sibling consumer dependencies outside
the checkout, substitutes packaged core sources, and builds all targets and
runs consumer tests. Vendoring includes every repository feature's third-party
closure from the owning workspace lock rather than accidental core dependencies.
Escapes are checked using canonical filesystem paths, including symlinked
temporary directories. Positive, sibling-closure, and in-tree-only negative
fixtures always run.
Consumer tests own byte-identical mirrors of any core test fixtures they use in
their own `tests/fixtures/`; they must not include fixtures through core-tree paths.

The public API gate compares reviewed rustdoc-derived signatures.

External printers preserve recorded operators and representations or reject
unsupported choices. Their emitted Rust must refine written-order answers,
retain original Rust expressions and their free-variable bindings, respect pipe consumption and
ordered-read requirements, and keep hosts immutable for a run. External
surface extensions compose checked queries in ordinary Rust.

General cost search, a proven WCOJ bound, bag semantics, and incremental
evaluation remain separate research work; finite workload measurements and
oracle agreement do not prove those properties.
