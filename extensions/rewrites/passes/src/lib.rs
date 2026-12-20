//! External, checked transformations for Physical and Structures programs.
//!
//! These functions accept the same opaque argument tokens as their proc macros.
//! Structures rewrites take the separate Physical program first, followed by
//! Structures annotations and argument tokens, and return only the annotations.
//! Callers retain the supplied Physical program; no Physical program is embedded
//! in the Structures result.
//! They preserve declarations, graph, Rust expressions, keys, and unrelated
//! decisions. `materialize_streams` records explicit materialization. Shared `retype` and
//! `materialize_base_relations` helpers are owned by `cq_structure_selection`.
//! Correspondence belongs to the public language checks. `hoist` and
//! `min_driven_intersections` move independent relational definitions earlier;
//! opaque Rust payloads and their dependency/Before contracts are preserved.

//! Physical rewrites preserve union/anti operands, block paths and branch-scoped Before requirements.
//! Canonicality propagation treats union as a possible overlap and anti as retaining the left heading.
//!
//! Core blocks denote `bottom + Set`: `{ B1 } | { B2 }` unions projected
//! answers; `{ B1 } else { B2 }` selects the first nonempty arm. F is the free
//! heading and I the common new interface; other binders remain branch-local.
//! Join distributes over union; fallback is `B1 union (B2 anti_F B1)`.
//! Rust keeps a branch ancestry tree: union siblings unordered, fallback ordered;
//! each arm retains prefix Before facts and fallback anti steps. Rust `||` keeps
//! its existing recognition. Only fallback construction proves union arms
//! disjoint; literal values prove nothing, and no data keys or constraints are assumed.
//!
#![forbid(unsafe_code)]

mod indexes;
mod physical;
mod registry;
mod structures;

pub use cq_structure_selection::{materialize_base_relations, retype};
pub use registry::{invoke_physical, invoke_structures};

pub use indexes::{chain_cover, check_chain_cover, min_chain_cover_indexes};
pub use physical::{
    eager_distinct, hoist, lazy_semijoins, materialize_streams, merge_joins,
    min_driven_intersections,
};
pub use structures::{
    carry_lookup_cursors, hashed_runs, join_filter, membership, normalized_key_distinct,
    radix_spline_runs, sorted_runs, vectorize_expansions,
};
