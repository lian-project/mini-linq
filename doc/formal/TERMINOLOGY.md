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
- The `GYO-Vertex`/`GYO-Edge` system is a **variant** of AHV Algorithm 6.4.4.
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
| `GYO-Vertex`, `GYO-Edge` | The two GYO reduction rules: delete a variable occurring in one edge; delete an edge contained in another | Graham 1979; Yu and Özsoyoğlu 1979 |
| `Prefix(Connected)`, `Ranking::Connected` | Grow a left-deep join by preferring an atom sharing a bound variable; disconnected components still need products. | |
| `Ranking::MinArity` | Greedy choice of the next atom by the logical arity of the joined result. No width guarantee | |
| `Split::AtomAtATime` / `Split::VariableAtATime` | Atom-at-a-time (binary-join style) versus variable-at-a-time (Generic Join) binding | Ngo, Ré and Rudra 2013; Veldhuizen 2014 |
| planner `PredicateTransfer` | Predicate transfer with exact semijoins, forward then backward, before the join phase. No Bloom filters | Yang et al. 2024 |
| planner `LookupExpand`, `Plan-LookupExpand`, `O-LookupExpand*`, `CK-LookupExpand`, config keys `le`, `le_runs` | Lookup and Expand: probe early, expand the matching rows at first demand | Birler, Kemper and Neumann 2024 |
| `restrict`, `O-Restrict` | Selection pushdown | |
| `Filtered`, `H-FilterRank`, `H-FilterStrength` | Among equally connected atoms, prefer constant equality, then ordered bounds, then other tests. | |
| `Elimination`, `H-MCSTie` | Reverse the numbering from maximum cardinality search to obtain a variable elimination order. | |
| `Access`, `RL-Bounded`, `residual` | Use a bounded index read and evaluate residual predicates on candidates. | |
| `no_reduce` | Disable automatic semijoin reduction without forbidding explicit reductions. | |
| `block_cuts`, `R-Placement` | Identify atom–block semijoin edges on shared columns, excluding correlated blocks from reducer graphs. | |
| `DeclaredEvidence`, `O-EvidenceLookupExpand` | Use declared keys and counts to start with the largest eligible root from which the other reads are functional. | |
| `cq-index-policy`, `index_demands` | Extract required access paths from relational operators, keeping occurrence and union paths distinct. | |
| `RL-Finish`, `retained` | Project to live head inputs, retaining the full heading for a computed head. | |
| `Witness::Any` | Stop a union at its first success when existence alone determines the answer. | |
| `PH-HeadDedup`, `disjoint_unions` | Check output uniqueness and use anti-join lineage to prove disjoint union arms before omitting duplicate elimination. | |
| `antijoin(Rel@i at k)` | Placement of an anti-join probe at level `k` of the plan | |

### Physical and structure rewrites

| Name | Read it as | Source |
| --- | --- | --- |
| `canon`, `PH-Canon` | Duplicate elimination (δ, `DISTINCT`). Unrelated to the canonical database of the chase | |
| `eager_distinct` | Duplicate elimination pushed below column-dropping projections: eager grouping without aggregates | Yan and Larson 1995 |
| `normalized_key_distinct` | Duplicate elimination by sorting order-preserving packed keys | Graefe 2006 |
| `min_chain_cover_indexes` | Index selection by a minimum chain cover of the demanded key prefixes | Subotić et al. 2018 |
| `min_driven_intersections`, `min_driven(...)` | k-way intersection driven by the smallest candidate set, the intersection primitive of Generic Join | Ngo, Ré and Rudra 2013 |
| `merge_joins` | Sort-merge join | |
| `join_filter` | Runtime join filter (sideways information passing) | Mackert and Lohman 1986 |
| `lazy_semijoins` | Deferred build of a semijoin's membership structure | |
| `membership` rewrite | Select a key-only existence index when no reader needs payloads. | |
| `retype` | Substitute a compatible access method for a selected provider. | |
| `BuildSidecar`, `SidecarBuilder` | Fuse filter construction with the owning index build by observing each key. | |
| `policy abandon`, `JOIN_FILTER_ABANDON_PERCENT` | Skip a runtime join filter when its key count exceeds the configured budget. | |
| `hashed_runs`, `HashedRun` | Group composite keys by hash bucket and recheck every key column for exact matches. | |
| `split_payload`, `items columns`, `items rows` | Choose columnar payloads for eligible partial reads and contiguous rows for whole-record reads. | |
| `dedup::Packed`, `OrderKey`, GPU `Packing`, `PackedRow` | Normalize fields into packed keys whose order preserves tuple order. | |
| `positional(...)`, `selection`, `Selection` | Represent a selection vector as a bitmap of surviving row positions. | |
| `TestMode::Encoded`, `PreserveCarrier`, decode class `C` | Test encoded values or carry codes downstream without materializing logical values. | |
| `chain`, `trie`, `candidate_prefixes` | Share compatible key prefixes in a multilevel index; `candidate_prefixes` reports candidate reads for intersection plans. | |
| `adaptive_membership`, `AdaptiveKeySet` | Use direct bitmap addressing for a suitable domain and hashed membership otherwise. | |
| `materialize_streams`, `EXT-MaterializeStream` | Materialization of a pipeline's result (a pipeline breaker) | Neumann 2011 |
| `carry_lookup_cursors`, lookup *witness* | Carrying the match cursor a lookup returns to the later expansion that consumes it | Birler, Kemper and Neumann 2024 |
| `vectorize_expansions`, *expanded stage* | Batched expansion of lookup ranges through a prefix sum over their lengths (flattening) | Blelloch 1990 |
| `cq-represent`, `repr = positions`, `positions(r, s)` | Late materialization over row identifiers | Abadi et al. 2007; Valduriez 1987 |
| `vectorize = batch N` | Vector-at-a-time evaluation of a pipe segment | Boncz, Zukowski and Nes 2005 |
| `MinMax`, `summary minmax`, `PruneMode` | Use zone maps (small materialized aggregates, SMA) to skip blocks whose extrema exclude a match. | Moerkotte 1998 |
| `hoist` | Loop-invariant code motion over a dependency-closed prefix | |

### Storage and runtime

| Name | Read it as | Source |
| --- | --- | --- |
| `RadixSplineRun` (CPU, Metal) | Sorted run indexed by a radix table over an error-bounded spline | Kipf et al. 2020 |
| `RadixDirectoryRun` (CUDA) | Sorted run with an exact radix-prefix directory and no spline | |
| `sorted_runs`, `SortedRun` | Index rows in a sorted array for ordered and exact reads. | |
| `HyperLogLog` | HyperLogLog distinct-count sketch | Flajolet et al. 2007; Ertl 2017 |
| `GroupProvider` | Group-by aggregation by direct addressing on a dense key domain, otherwise by sorted segments | |
| `Share::ResumePasses`, `resume_passes(n)` | Multi-pass work list: `n` launches of one dispatch, each resuming the expansions the previous launch saved. Unrelated to a search or semi-naive frontier | |
| `balance_expansions;`, `GPU-BalanceOutput` | Load-balanced search: heavy expansions are listed with a prefix sum of their output rows, and every block takes an equal slice of output positions and finds its entry by binary search | Davidson et al. 2014 |
| `balance_expansions;`, `GPU-BalanceLevels` | Work list for the first expansion level: ranges with many children are listed and handed out in batch-sized chunks. The one keyword requests both balancing mechanisms | Merrill et al. 2012 |
| `work_sharing(...)`, `no_work_sharing;`, `GPU-WorkSharing` | Work sharing: a busy block publishes the rest of an expansion to one common pool, and idle blocks claim parts of it. There is no per-block deque, so it is not work stealing | Blumofe and Leiserson 1999 |
| `factorize_delta;`, `GPU-KeyFactorization` | Key-payload factorization of the outermost relation: the join runs once per distinct key and the payload rows are attached afterwards | Olteanu and Závodný 2015 |
| `Cuts.span` | Sum over phases of the largest indivisible unit, the additive term of the bound `W / P + span` | Graham 1969; Brent 1974 |
| `skew::frontier`, `frontier_row` | *Project term.* Rows the last level writes below a phase cut. Not a search frontier | |
| `TopKCoverage` | Bounds on the target work covered by the source profile's top-`k` keys | |
| `S1`, `S1LittleEndian` | Specify the versioned little-endian byte layout for column scans. | |
| `KeyDomain`, `Offset`, `Rank` | Encode keys by subtracting a common minimum or by dense rank in an ordered dictionary. | |
| `pair_bitmap` | Cache exact pair membership in a paged bitmap indexed by high-code rank. | |
| `PackedRun`, owner-leaf packed merge | Store frame-of-reference blocks and use fence keys to partition merge work. | |
| `PS-Heavy`, `Heavy` | Keep small key sets exactly and track heavy-hitter candidates with Misra–Gries counters for large sets. | |
| Metal `BloomFilter` | Probe one bit in each of eight words of a split-block Bloom filter; positives still need an exact check. | |
| `tight_order`, `TightOrder` | Radix-sort GPU publication keys over significant bits determined from device-side extrema. | |
| `reserve_previous`, `reserve_previous_output`, `GPU-ReservePrevious` | Size an optimistic output reservation from previous validated row counts. | |
| `small_cut`, `try_fresh_small` | Submit eligible small batches for single-block duplicate elimination and set difference without first downloading the result count. | |
| `EpochCut` | Validate active writers together at one stream synchronization point before admission. | |

### Sequence scheduling

| Name | Read it as | Source |
| --- | --- | --- |
| `store` | Materialize a producer's rows at a pipeline boundary. | |
| `store_level` | Materialize prefix-sum offsets for a flatten operation. | |
| `publish` | Separate producer execution from publication of its result at another machine level. | |
| `tile`, `Tiling::Distribute`, `Tiling::Strip` | Split a loop into contiguous chunks for distribution or strip-mining within one part. | |
| `segment` | Materialize expansion offsets and tile the flattened child domain. | |
| `output count`, `reserve`, `bounded` | Count before writing, reserve optimistically and retry on overflow, or use a declared capacity. | |
| `grade`, `graded`, `machine_grade` | Assign Sequence definitions to execution levels in a hierarchical machine. | |
| `evidence`, `record_evidence` | Attach optimizer statistics with their provenance and measurement basis. | |
| `key_partition`, `PartitionK` | Route rows by a key projection for parallel consumers; an empty key permits contiguous partitions for unique input. | |
| `sharded`, `Sharded<I>` | Route builds and probes to the same index partition by hashing the lookup key. | |
| `partial_groups`, `group_partial` | Aggregate locally over input partitions, then combine partial states by group. | |
| `lookup_after_expand` | Count upstream expansions crossed by shrinking lookups in a pipeline. | |
| `copies` | Estimate row traffic due to intermediate materialization. | |
| `retain`, `GR-RetainPrefix` | Materialize an expanded prefix to expose more parallel work to the next GPU dispatch. | |
| `sink_cut`, `PL-SinkCut` | Move a materialization boundary past eligible filters so only survivors are stored. | |
| `select_from_catalog` | Select the first eligible provider by read capabilities and placement, preferring the recorded token. | |

### Cost and statistics

| Name | Read it as | Source |
| --- | --- | --- |
| `frames` | Count intermediate bindings at a valuation step. | |
| `VP-Cost`, `W0`, row-work | Sum estimated prefix bindings for a variable order; the logical measure `W0` instead sums natural-join output cardinalities on an instance. | |
| `Dynamic`, `Memo` | Use dynamic programming to memoize the least-cost completion of each valuation state. | |
| `greedy` | Choose one move at a time when enumeration exceeds its state budget. | |
| `RK-Margin`, `MARGIN` | Require a multiplicative improvement in estimated work to replace the incumbent plan on cost alone. | |
| `RK-Robust`, `RK-Unit`, `Worst` | When cost gains are insufficient, compare worst-case expansion per initial binding. | |
| `M_R(K)`, `max_degree`, `safe_upper` | Bound join fan-out by maximum key multiplicity using certified upper bounds rather than approximate observations. | |
| `PS-Sequence`, `DegreeSequence`, `cascade` | Bound multilevel work by aligning high degrees with the largest permitted binding multiplicities. | |
| `Move::Place`, `Lookup`, `Bind` | Expand an occurrence, test for a match or bind its next variable. | |
| `Factored`, `factor_ratio` | Estimate evaluation once per distinct delta key using the ratio of distinct keys to rows. | |
| `DatasetEvidence`, `Claim`, `Source` | Record each statistic's dataset, assertion type and provenance. | |
| `LeScaled`, `eliminate` | Use Fourier–Motzkin elimination on linear constraints including scaled inequalities to check parametric dominance. | |

### Project terms kept

- **stage**: a strictness boundary of a pipe segment (see above), and
  separately the pass invocation protocol `cq-stage`.
- **canonical**: of an index, the one layout that owns duplicate elimination
  for a result; of an answer, its sorted distinct normal form.

### One word, several meanings

| Word | Meanings by context |
| --- | --- |
| `partition` | Sequence: contiguous tile or key-based cover; GPU: root decomposition; parallel Datalog: Rayon scan chunk; propagation: key range. |
| `witness` | Bounded read: satisfying row; union: first success; index: lookup cursor; shared join prefix: intermediate bindings. |
| `membership` | Semijoin: exact existence; index selection: key-only read certificate; Bloom filter: possible match. |
| `retain` | Physical: rows or live columns; lookup: match cursor; storage: reusable index. |
| `split` | GPU: output work list, first-level work list or child slices; Doop preprocessing: peel sources and sinks around cycles. |
| `factor` | GPU: delta key and payload; planner: grouping key; size bound: block of columns keyed by earlier blocks; storage: product under a key; benchmarks: scale factor. |
| `shared` | GPU: expansion pool; Datalog: common join prefix or filter view; cost model: index build charged across consumers. |
| `linear` | Polonius: rewritten subset rule; dominance: transitive-closure route; propagation: one recursive occurrence per step. |
| `sweep` | Recursion: propagate through a graph; benchmarks: vary a parameter over a series of runs. |
| `rank` | Ordering: filter class; planner: cost preference; bitmap: population before a position; merge: co-rank on a diagonal. |
| `packed` | Dedup: normalized key; runs: frame-of-reference block; FastLanes: bit-packed column; sort: key decoration. |
| `radix` | Index: prefix directory; sort: digit passes; GPU set: unique complete keys without payload. |
| `range` | Predicate: interval; provider: ordered access capability; GPU: deferred range publication stores parents rather than children. |
| `absorb` | GYO: remove a contained edge; relational algebra: bypass a redundant semijoin; restriction: discharge a predicate. |
| `greedy` | Join order: minimize next arity; fit check: minimize next degree factor; valuation search: minimize next step; stratum planning: reuse indexes. |
| `cache` | Storage: reusable membership results; execution: tile-local mask; hardware: locality of memory accesses. |
| `count` | Aggregation: cardinality; index: bucket length; output: sizing pass. |
| `reserve` | GPU output: optimistic capacity; append buffer: claim a range of slots. |
| `native` | Host reads: direct provider dispatch; device columns: physical encoding distinct from FastLanes. |
| `default` | Compiler: omitted option's policy; benchmark: baseline configuration for that workload. |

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
| `VP` | Variable-order planning: binding order and prefix work |
| `PS` | Planner statistics: degree profiles and heavy keys |
| `RK` | Plan ranking: estimates, margins and robustness |
| `FV`, `C`, `E` | Free variables, clause readiness and predicate domains |
| `CT`, `Block` | Structural constraint preservation and block union semantics |
| `GYO` | Vertex deletion, edge containment and stuck residuals in hypergraph reduction |
| `MinDriven` | Invocation selector resolution against producer metadata |
| `L`, `CTX` | Retention across lowering and consumer-supplied context |
| `IF`, `ORD` | Host interface and representation order assumptions |
| `INC`, `BK` | Support and observation laws, and fold/unfold equivalence |
| `T` | Sequence interpreters: Tasks, Pull and GPU |
| `Op`, `Sum`, `Count`, `Fit` | Arithmetic and aggregate range checks and their bounds |
| `IO`, `SQ` | GPU loader key verification and Sequence expansion counters |
| `ADM`, `DIA` | Set admission laws and dialect dependency restrictions |

These correspondences establish which definitions and adaptations are being
used. They do not discharge the implementation and host-language proof
obligations listed in [denotation.tex](denotation.tex).

[note-1.3]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/03-the-plan-that-meant-the-same-thing.md
[note-2.2]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/04-the-picture-that-did-not-choose.md
[note-2.3]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/04-the-variables-inside-the-picture.md
[note-2.4]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/05-the-variables-the-plan-still-needed.md
[note-2.5]: https://github.com/StarGazerM/modern-query-processing-notes/blob/3f971516f8784ead40e8635a85dbe319ba5e4729/06-the-order-the-compiler-chose.md
