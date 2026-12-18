# Terminology and source correspondence

The specification follows Abiteboul, Hull and Vianu, *Foundations of Databases*
(AHV), and the course notes at revision
`3f971516f8784ead40e8635a85dbe319ba5e4729`. Page numbers below are the book's
printed pages.

## Textbook definitions

| Term or notation | Use in this specification | Source |
| --- | --- | --- |
| `dom` | Domain of constants; distinct from the attribute and variable name sets | [AHV §3.1, p. 30](https://webdam.di.ens.fr/Alice/pdfs/Chapter-3.pdf#page=3) |
| **Sort**, `sort(R)` | Finite attribute set of a relation schema; its size is the arity | [AHV §3.1, p. 31](https://webdam.di.ens.fr/Alice/pdfs/Chapter-3.pdf#page=4) |
| **Named tuple**, `t : U → dom`; `t[V]` | Attribute-indexed tuple and its restriction | [AHV §3.2, p. 32](https://webdam.di.ens.fr/Alice/pdfs/Chapter-3.pdf#page=5) |
| **Unnamed tuple** | Ordered tuple of constants | [AHV §3.2, p. 32](https://webdam.di.ens.fr/Alice/pdfs/Chapter-3.pdf#page=5) |
| **Valuation**, `ν : X → dom` | Total assignment on its stated variable set; fixes constants when extended to terms | [AHV §4.2, p. 41](https://webdam.di.ens.fr/Alice/pdfs/Chapter-4.pdf#page=5) |
| **CQ semantics**, `q(I)` | Head tuples obtained by satisfying valuations | [AHV Definition 4.2.1 and following semantics, p. 41](https://webdam.di.ens.fr/Alice/pdfs/Chapter-4.pdf#page=5) |
| **Natural join**, **projection**, **renaming** `δ` | Named relational operators; each has an explicit input/output sort | [AHV §4.4, pp. 57–59](https://webdam.di.ens.fr/Alice/pdfs/Chapter-4.pdf#page=21) |
| **SIP graph** | Relational-atom adjacency through shared variables, with constant marks | [AHV §6.1, p. 113](https://webdam.di.ens.fr/Alice/pdfs/Chapter-6.pdf#page=9) |
| **Semijoin**, **pairwise/global consistency**, **full reducer** | Relational reduction and its universal condition over input instances | [AHV §6.4, pp. 128–129](https://webdam.di.ens.fr/Alice/pdfs/Chapter-6.pdf#page=24) |
| **Join tree**, **hypergraph**, **ear**, **GYO** | Structural objects and reduction algorithm, with their domains stated separately | [AHV §6.4, pp. 129–132](https://webdam.di.ens.fr/Alice/pdfs/Chapter-6.pdf#page=25) |

## Explicit course adaptations

- [Note 1.3][note-1.3] labels
  **valuation relation**, `Val_I(C)`, as course terminology. Its members are
  valuations satisfying a sub-body, viewed as named tuples. The specification
  makes that view precise with a naming map from variables to attributes.
  A local valuation is total on its own variable set; it may fail to extend
  to a valuation satisfying the whole query.
- The same note derives **conjunction as natural join** and defines a
  **logical join plan** as a binary expression tree. These are course
  constructions using AHV's semantics and algebra, not separately named AHV
  definitions. The specification includes the conjunction proof and the
  explicit conversion from a named projection to ordered head tuples.
- [Note 2.2][note-2.2] fixes occurrence
  identities and full shared-variable labels for the **SIP graph**.
- [Note 2.3][note-2.3] explicitly keeps
  occurrence labels in its **query hypergraph**, including equal variable
  sets. AHV's hyperedges are distinct and nonempty. The specification states
  this adaptation and treats empty residual sets separately.
- [Note 2.4][note-2.4] supplies the
  retained-variable function `keep(C)` and distinguishes **logical arity**,
  **cardinality**, and **physical tuple width**. Its pending-use set is the
  union of variables in our pending predicate identities. Our `K(C,P)` is
  that retained-sort function.
- [Note 2.5][note-2.5] uses **α-acyclic**
  for the join-tree characterization and explains **complete support** using
  global consistency. The specification retains those connections explicitly.

## Compiler-specific notation and differences

- `heading` denotes a sort; elaboration's `finish` computes a `retained` sort
  for the output projection.
- `MinArity` measures logical arity. Its name supplies no cardinality,
  physical-byte-width, or hypergraph-decomposition-width guarantee.
- The `G-Private`/`G-Absorb` system is a **variant** of AHV Algorithm 6.4.4.
  The manuscript proves that its absorptions correspond to ear removals on
  remaining original edges; its successful final root is the last isolated
  ear in the textbook presentation. Occurrence duplicates require the stated
  projection to the underlying textbook hypergraph.
- Dependency facts, valuation schedules, immutable RA prime definitions,
  finite-set denotation, pure-total Rust free-variable dependencies, core block
  interfaces, union/anti origins, and staged contexts are compiler specification
  constructs. They are not attributed to AHV as textbook definitions.
- A sort is a set of attribute names. Lexically sorting those names chooses
  a physical tuple layout; it does not sort the rows of a relation or index.
  Ordered-read traits specify a separate enumeration property. The implemented hash representations promise no such row order.
- The computed-attribute subset in RA typing records field origin for Rust
  representation; it is not an AHV definition.
- **Representation (R)** assigns each Physical result an abstraction function
  α into a bag: heading tuples use identity; positions fetch base columns via
  checked occurrence lineage and carry computed columns by value. The
  forward-simulation obligation follows [Hoare's data refinement (1972)](https://www.cs.ox.ac.uk/people/publications/type/Tony.Hoare.html);
  occurrence-ID representations relate to [Valduriez's join indices (1987)](https://doi.org/10.1145/22952.22955).
  Structural lineage coverage is checked; storage laws remain premises.
  `canon`, not representation choice, re-establishes sets.
- **Evaluation unit (E)** records scalar or chunk demand. A **stage** is a
  representable indexable pipe segment. Every admitted Rust expression is total
  by premise; stage boundaries record capabilities, not expression partiality.
  **For producer** means finite, known-length, indexable input; **unfold
  producer** means state-dependent cursor advancement. This distinction follows
  [Kiselyov et al., *Stream Fusion, to Completeness* (POPL 2017)](https://doi.org/10.1145/3009837.3009880).
  Our stage is a strictness boundary, not that paper's general notion of
  multi-stage programming; it is also distinct from the pass invocation
  protocol named `cq-stage`.
- **Control (C)** is pull/unfold versus push/fold of the same stream algebra,
  following [Shaikhha, Dashti and Koch (JFP 2018)](https://doi.org/10.1017/S0956796818000102).
  Exhaustion preserves the bag. Answer-determined early stopping can omit
  evaluations and remove panics, but cannot change successful answers.
  R and E have Structures entries; C is an emitter choice, not another IR.
- **Lookup sharing** (`share`) is an E decision: an immutable `lookup b k`
  has an eager first demand and a later force. Its coupling invariant is
  `memo = lookup b k`; without a carrier it still re-evaluates.
- **Lookup witness** is an R carrier beside a row, not a heading column or
  lineage base. Its abstraction is the cursor returned by that lookup.
  All paths must consume it before materialization, return or branch escape.
- **Expanded stage** (`expand`) is an E decision requiring the selected provider's
  declared exact finite cursor support. Native realization proves Copy and
  `ExactSizeIterator`; exclusive scan supplies a segmented virtual array.
  Provider names do not establish that contract, and it is distinct from
  Sequence's single-contiguous-array Range capability.

## Optimization names and literature terms

An identifier names a technique by its literature noun where one exists. The
tables give, for each name a reader meets in macro input, pass lists and rule
labels, the term to read it as. A row marked *project term* has no standard
name; its definition here is the authoritative one.

### Logical planning

| Name | Read it as | Source |
| --- | --- | --- |
| `Reductions::FullReducer`, `Y-Up`, `Y-Down` | Full reducer: leaf-to-root then root-to-leaf semijoins over a join tree. Acyclic scopes only | Bernstein and Goodman 1981; Yannakakis 1981 |
| `Reductions::FilteredFullReducer` | Both full-reducer passes, kept only on edges whose support subtree carries a filter, plus exact atom-to-block semijoins. Not a full reducer | Yannakakis 1981 |
| `Reductions::PartialReducer`, `R-PartialReducer` | One children-first semijoin pass over the tree rooted at the outer relation of a left-deep plan. A semijoin program that is not a full reducer | Bernstein and Chiu 1981 |
| planner `Hypergraph`, config key `hypergraph` | *Project term.* Source order with `FilteredFullReducer` when the query has blocks, `FullReducer` on an acyclic query without blocks, and no reduction on a cyclic one. It names neither a width nor a decomposition | |
| `G-Private`, `G-Absorb` | The two GYO reduction rules: delete a variable occurring in one edge; delete an edge contained in another | Graham 1979; Yu and Özsoyoğlu 1979 |
| `Ranking::Connected` | Left-deep enumeration that avoids cross products | Ono and Lohman 1990 |
| `Ranking::MinArity` | Greedy choice of the next atom by the logical arity of the joined result. No width guarantee | |
| `Split::AtomAtATime` / `Split::VariableAtATime` | Atom-at-a-time (binary-join style) versus variable-at-a-time (Generic Join) binding | Ngo, Ré and Rudra 2013; Veldhuizen 2014 |
| planner `Transfer` | Predicate transfer with exact semijoins, forward then backward, before the join phase. No Bloom filters | Yang et al. 2024 |
| planner `LookupExpand`, `Plan-LookupExpand`, `O-LookupExpand*`, `CK-LookupExpand`, config keys `le`, `le_runs` | Lookup and Expand: probe early, expand the matching rows at first demand | Birler, Kemper and Neumann 2024 |
| `restrict`, `O-Restrict` | Selection pushdown | |
| `known(at(level k))` | Placement of an anti-join probe at level `k` of the plan | |

### Physical and structure rewrites

| Name | Read it as | Source |
| --- | --- | --- |
| `canon`, `PH-Canon` | Duplicate elimination (δ, `DISTINCT`). Unrelated to the canonical database of the chase | |
| `eager_distinct` | Duplicate elimination pushed below column-dropping projections: eager grouping without aggregates | Yan and Larson 1995 |
| `normalized_key_distinct` | Duplicate elimination by sorting order-preserving packed keys | Graefe 2006 |
| `min_chain_cover_indexes` | Index selection by a minimum chain cover of the demanded key prefixes | Subotić et al. 2018 |
| `smallest_intersections`, `smallest(...)` | k-way intersection driven by the smallest candidate set, the intersection primitive of Generic Join | Ngo, Ré and Rudra 2013 |
| `merge_joins` | Sort-merge join | |
| `join_filter` | Runtime join filter (sideways information passing) | Mackert and Lohman 1986 |
| `lazy_semijoins` | Deferred build of a semijoin's membership structure | |
| `retain_streams`, `EXT-RetainStream` | Materialization of a pipeline's result (a pipeline breaker) | Neumann 2011 |
| `retain_lookups`, lookup *witness* | Carrying the match cursor a lookup returns to the later expansion that consumes it | Birler, Kemper and Neumann 2024 |
| `expand_lookups`, *expanded stage* | Batched expansion of lookup ranges through a prefix sum over their lengths (flattening) | Blelloch 1990 |
| `repr = positions`, `positions(r, s)` | Late materialization over row identifiers | Abadi et al. 2007; Valduriez 1987 |
| `stage = batch N` | Vector-at-a-time evaluation of a pipe segment | Boncz, Zukowski and Nes 2005 |
| `MinMax`, `summary minmax`, `PruneMode` | Zone maps (small materialized aggregates) | Moerkotte 1998 |
| `hoist` | Loop-invariant code motion over a dependency-closed prefix | |

### Storage and runtime

| Name | Read it as | Source |
| --- | --- | --- |
| `RadixSplineRun` (CPU, Metal) | Sorted run indexed by a radix table over an error-bounded spline | Kipf et al. 2020 |
| `RadixDirectoryRun` (CUDA) | Sorted run with an exact radix-prefix directory and no spline | |
| `SortedRun` | Sorted-array index | |
| `Sketch` | HyperLogLog distinct-count sketch | Flajolet et al. 2007; Ertl 2017 |
| `GroupProvider` | Group-by aggregation by direct addressing on a dense key domain, otherwise by sorted segments | |
| `Share::ResumePasses`, `resume_passes(n)` | Multi-pass work list: `n` launches of one dispatch, each resuming the expansions the previous launch saved. Unrelated to a search or semi-naive frontier | |
| `balance_expansions;`, `GPU-BalanceOutput` | Load-balanced search: heavy expansions are listed with a prefix sum of their output rows, and every block takes an equal slice of output positions and finds its entry by binary search | Davidson et al. 2014 |
| `balance_expansions;`, `GPU-BalanceLevels` | Work list for the first expansion level: ranges with many children are listed and handed out in batch-sized chunks. The one keyword requests both balancing mechanisms | Merrill et al. 2012 |
| `work_sharing(...)`, `no_work_sharing;`, `GPU-WorkSharing` | Work sharing: a busy block publishes the rest of an expansion to one common pool, and idle blocks claim parts of it. There is no per-block deque, so it is not work stealing | Blumofe and Leiserson 1999 |
| `factorize_delta;`, `GPU-KeyFactorization` | Key-payload factorization of the outermost relation: the join runs once per distinct key and the payload rows are attached afterwards | Olteanu and Závodný 2015 |
| `Cuts.span` | Sum over phases of the largest indivisible unit, the additive term of the bound `W / P + span` | Graham 1969; Brent 1974 |
| `skew::frontier`, `frontier_row` | *Project term.* Rows the last level writes below a phase cut. Not a search frontier | |
| `TopKCoverage` | Bounds on the target work covered by the source profile's top-`k` keys | |

### Project terms kept

- **grade**, `graded <machine> { ... }`: assignment of every Sequence
  definition to a level of a hierarchical machine model. The check is a
  placement check; it is not a graded type system.
- **stage**: a strictness boundary of a pipe segment (see above), and
  separately the pass invocation protocol `cq-stage`.
- **evidence**: optimizer statistics with a recorded provenance and basis.
- **canonical**: of an index, the one layout that owns duplicate elimination
  for a result; of an answer, its sorted distinct normal form.

### Words with more than one meaning

Qualify these wherever the sense is not fixed by the surrounding type:
`partition` (contiguous chunk, key cover, root decomposition), `witness`
(existential row, lookup cursor), `membership` (exact semijoin, key-only
index, Bloom "maybe"), `retain` (rows, columns, cursors, indexes), `split`
(binding granularity, GPU launch division), `factor` (key/payload
factorization, scale factor), `packed` (normalized key, bit-packed block),
`radix` (index, sort), `rank` (filter class, cost ranking, bitmap rank).

### Rule-label prefixes

A label is `PREFIX-Name`. The prefix identifies the component that owns the
rule; [rules.tsv](rules.tsv) gives each rule's source location.

| Prefix | Owner |
| --- | --- |
| `CQ`, `A`, `H`, `G` | `cq-lang-cq`: queries, atoms, the query hypergraph and GYO reduction |
| `VO`, `WF` | `cq-lang-vo`: valuation orders and well-formedness |
| `O`, `S`, `D`, `CK` | `cq-order`: order construction, ranking, predicate placement and checks |
| `R`, `Y` | `cq-reduce`: semijoin reduction and the two full-reducer passes |
| `RL` | `cq-relational-lowering` |
| `RA` | `cq-lang-ra`: relational algebra and its rewrites |
| `PH`, `P` | `cq-lang-physical` and physical realization |
| `IX` | `cq-lang-ix` and index policy |
| `STR`, `SEL`, `ST` | `cq-lang-structures`, structure selection and the staging protocol |
| `BE`, `PL` | `cq-lang-sequence` and the Sequence planner |
| `EXT` | external rewrites |
| `GPU`, `GR`, `DL` | the GPU backend |
| `RT`, `LD` | `cq-storage` runtime and loading |
| `Plan` | the stock planners |
| `DR` | the TPC-H driver |

These correspondences establish which definitions and adaptations are being
used. They do not discharge the implementation and host-language proof
obligations listed in [denotation.tex](denotation.tex).

[note-1.3]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/03-the-plan-that-meant-the-same-thing.md
[note-2.2]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/04-the-picture-that-did-not-choose.md
[note-2.3]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/04-the-variables-inside-the-picture.md
[note-2.4]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/05-the-variables-the-plan-still-needed.md
[note-2.5]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/06-the-order-the-compiler-chose.md
