//! Deterministic order selection and independent correspondence checks.
//!
//! The source meaning is the desugared written order in `bottom + Set`.
//! Relational steps may move earlier across opaque Rust, which keeps its
//! payload, relative order, free-variable binders and written Before sets.
//! Column equality assumes Leibniz identity. No execution counts are preserved.
//! All heuristics plan blocks recursively: SourceOrder retains position, Prefix ranks a block by connectivity and heading arity, Elimination/GYO use its hyperedge, and VariableAtATime plans reuse derived prefix indices.
//! Hypergraph semijoins retain negative originals.
//! PredicateTransfer runs forward then backward before the join phase,
//! using exact semijoins rather than Bloom filters.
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

pub use cq_lang_cq as cq;
pub use cq_lang_ra as ra;
pub use cq_lang_vo as vo;

use cq_order::{Heuristic, Options, Ranking, Split};
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Ident, Token};

mod lookup_expand;

pub use cq_planning::{PlanOptions, compile_prefix, prefix_valuation};

/// The eleven supported planning passes. Ranking selects written IR at compile
/// time; it introduces no configuration carried into execution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Planner {
    #[default]
    SourceOrderAtomAtATime,
    SourceOrderVariableAtATime,
    Hypergraph,
    /// Predicate transfer with connected growth within each written atom run.
    /// Predicate, binding and block boundaries stay fixed. Forward then
    /// backward semijoins precede the join phase.
    PredicateTransfer,
    /// Lookup early, expand full correlated rows at first demand, with PartialReducer.
    LookupExpand,
    PrefixConnectedAtomAtATime,
    PrefixConnectedVariableAtATime,
    PrefixMinArityAtomAtATime,
    PrefixMinArityVariableAtATime,
    EliminationAtomAtATime,
    EliminationVariableAtATime,
}

impl Planner {
    pub const ALL: [Self; 11] = [
        Self::SourceOrderAtomAtATime,
        Self::SourceOrderVariableAtATime,
        Self::Hypergraph,
        Self::PredicateTransfer,
        Self::LookupExpand,
        Self::PrefixConnectedAtomAtATime,
        Self::PrefixConnectedVariableAtATime,
        Self::PrefixMinArityAtomAtATime,
        Self::PrefixMinArityVariableAtATime,
        Self::EliminationAtomAtATime,
        Self::EliminationVariableAtATime,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::SourceOrderAtomAtATime => "source_order_atom_at_a_time",
            Self::SourceOrderVariableAtATime => "source_order_variable_at_a_time",
            Self::Hypergraph => "hypergraph",
            Self::PredicateTransfer => "predicate_transfer",
            Self::LookupExpand => "lookup_expand",
            Self::PrefixConnectedAtomAtATime => "prefix_connected_atom_at_a_time",
            Self::PrefixConnectedVariableAtATime => "prefix_connected_variable_at_a_time",
            Self::PrefixMinArityAtomAtATime => "prefix_min_arity_atom_at_a_time",
            Self::PrefixMinArityVariableAtATime => "prefix_min_arity_variable_at_a_time",
            Self::EliminationAtomAtATime => "elimination_atom_at_a_time",
            Self::EliminationVariableAtATime => "elimination_variable_at_a_time",
        }
    }

    fn ordering(self) -> Options {
        // Formal rule Plan-Generic: SourceOrder/VariableAtATime records variable-at-a-time valuation steps.
        let (heuristic, split) = match self {
            Self::SourceOrderAtomAtATime | Self::Hypergraph | Self::LookupExpand => {
                (Heuristic::SourceOrder, Split::AtomAtATime)
            }
            Self::SourceOrderVariableAtATime => (Heuristic::SourceOrder, Split::VariableAtATime),
            // Preserve introducing-binding boundaries and same-boundary filter
            // preference; shared cq-order still enforces I1/I2/I3.
            Self::PredicateTransfer => (Heuristic::SourceOrderConnected, Split::AtomAtATime),
            Self::PrefixConnectedAtomAtATime => {
                (Heuristic::Prefix(Ranking::Connected), Split::AtomAtATime)
            }
            Self::PrefixConnectedVariableAtATime => (
                Heuristic::Prefix(Ranking::Connected),
                Split::VariableAtATime,
            ),
            Self::PrefixMinArityAtomAtATime => {
                (Heuristic::Prefix(Ranking::MinArity), Split::AtomAtATime)
            }
            Self::PrefixMinArityVariableAtATime => {
                (Heuristic::Prefix(Ranking::MinArity), Split::VariableAtATime)
            }
            Self::EliminationAtomAtATime => (Heuristic::Elimination, Split::AtomAtATime),
            Self::EliminationVariableAtATime => (Heuristic::Elimination, Split::VariableAtATime),
        };
        Options { heuristic, split }
    }

    fn reductions(self, source: &cq::Program) -> cq_reduce::Options {
        // Formal rule Plan-Graph: Hypergraph uses tree reductions only in acyclic scopes and exact block cuts in any scope.
        cq_reduce::Options {
            semijoins: if self == Self::Hypergraph
                && source
                    .query
                    .body
                    .iter()
                    .any(|item| matches!(item, cq::BodyItem::Block(_)))
            {
                cq_reduce::Reductions::FilteredFullReducer
            } else if self == Self::Hypergraph && cq::hypergraph::Analysis::of(source).acyclic {
                cq_reduce::Reductions::FullReducer
            } else if matches!(self, Self::PredicateTransfer | Self::LookupExpand) {
                // The forward pass into the stream and the backward pass are
                // added to the stream scope by `predicate_transfer`.
                cq_reduce::Reductions::PartialReducer
            } else {
                cq_reduce::Reductions::None
            },
        }
    }
}

impl Parse for Planner {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        if input.is_empty() {
            return Ok(Self::default());
        }
        let kind: Ident = input.parse()?;
        if kind == "hypergraph" {
            return Ok(Self::Hypergraph);
        }
        if kind == "predicate_transfer" {
            return Ok(Self::PredicateTransfer);
        }
        if kind == "lookup_expand" {
            return Ok(Self::LookupExpand);
        }
        let ranking = if kind == "prefix" {
            let ranking: Ident = input.parse()?;
            match ranking.to_string().as_str() {
                "connected" => Some(false),
                "min_arity" => Some(true),
                _ => {
                    return Err(syn::Error::new_spanned(
                        ranking,
                        "expected connected or min_arity",
                    ));
                }
            }
        } else if kind == "source_order" || kind == "elimination" {
            None
        } else {
            return Err(syn::Error::new_spanned(
                kind,
                "expected source_order, hypergraph, predicate_transfer, lookup_expand, prefix, or elimination",
            ));
        };
        input.parse::<Token![,]>()?;
        let split: Ident = input.parse()?;
        let variable_at_a_time = match split.to_string().as_str() {
            "atom_at_a_time" => false,
            "variable_at_a_time" => true,
            _ => {
                return Err(syn::Error::new_spanned(
                    split,
                    "expected atom_at_a_time or variable_at_a_time",
                ));
            }
        };
        Ok(
            match (kind.to_string().as_str(), ranking, variable_at_a_time) {
                ("source_order", _, false) => Self::SourceOrderAtomAtATime,
                ("source_order", _, true) => Self::SourceOrderVariableAtATime,
                ("elimination", _, false) => Self::EliminationAtomAtATime,
                ("elimination", _, true) => Self::EliminationVariableAtATime,
                ("prefix", Some(false), false) => Self::PrefixConnectedAtomAtATime,
                ("prefix", Some(false), true) => Self::PrefixConnectedVariableAtATime,
                ("prefix", Some(true), false) => Self::PrefixMinArityAtomAtATime,
                ("prefix", Some(true), true) => Self::PrefixMinArityVariableAtATime,
                _ => unreachable!("validated planner grammar"),
            },
        )
    }
}

impl ToTokens for Planner {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        tokens.extend(match self {
            Self::SourceOrderAtomAtATime => quote!(source_order, atom_at_a_time),
            Self::SourceOrderVariableAtATime => quote!(source_order, variable_at_a_time),
            Self::Hypergraph => quote!(hypergraph),
            Self::PredicateTransfer => quote!(predicate_transfer),
            Self::LookupExpand => quote!(lookup_expand),
            Self::PrefixConnectedAtomAtATime => quote!(prefix connected, atom_at_a_time),
            Self::PrefixConnectedVariableAtATime => quote!(prefix connected, variable_at_a_time),
            Self::PrefixMinArityAtomAtATime => quote!(prefix min_arity, atom_at_a_time),
            Self::PrefixMinArityVariableAtATime => quote!(prefix min_arity, variable_at_a_time),
            Self::EliminationAtomAtATime => quote!(elimination, atom_at_a_time),
            Self::EliminationVariableAtATime => quote!(elimination, variable_at_a_time),
        });
    }
}

/// Normalize CQ and return it alongside its chosen schedule, split and tree reductions.
pub fn compile_valuation(
    source: &cq::Program,
    planner: Planner,
) -> syn::Result<(cq::Program, vo::Program)> {
    cq::contract::check(source)?;
    let normal = cq::normal::normalize(source)?;
    let ordering = planner.ordering();
    let ordered = if planner == Planner::LookupExpand {
        // Lookup & Expand reschedules the prefix with every predicate at its prefix
        // position; restrictions are recorded on its schedule.
        let unrestricted = cq_order::compile_unrestricted(&normal, &ordering)?;
        cq_order::check(&normal, &unrestricted, &ordering)?;
        let mut scheduled = lookup_expand::compile(&normal, &unrestricted)?;
        cq_order::restrict(&normal, &mut scheduled)?;
        scheduled
    } else {
        let ordered = cq_order::compile(&normal, &ordering)?;
        cq_order::check(&normal, &ordered, &ordering)?;
        ordered
    };
    let reductions = planner.reductions(&normal);
    let reduced = cq_reduce::compile(&normal, &ordered, &reductions)?;
    cq_reduce::check(&normal, &ordered, &reduced, &reductions)?;
    let valuation = if planner == Planner::PredicateTransfer {
        predicate_transfer(&normal, &reduced)?
    } else {
        reduced
    };
    Ok((normal, valuation))
}

/// Predicate transfer on a PartialReducer-reduced plan with shared connected ordering.
/// The reduction tree is rooted at the stream; when that is the largest
/// relation the root coincides with RPT's LargestRoot. After the PartialReducer forward
/// pass into every other clause, the stream is reduced by each child whose
/// subtree carries a filter or block cut, then the backward pass reduces every
/// child atom, parents first, by its parent when a filter lies outside the
/// child's subtree. As in RPT, no transfer starts from a side without filters.
/// Inner block scopes keep their PartialReducer reductions.
/// Formal rule Plan-PredicateTransfer: PartialReducer forward pass, then the stream's forward edges, then the backward pass, all before the stream.
fn predicate_transfer(source: &cq::Program, reduced: &vo::Program) -> syn::Result<vo::Program> {
    let analysis = vo::contract::check(source, reduced)?;
    let graph = cq::hypergraph::Analysis::of(source);
    let body = &source.query.body;
    let steps = &reduced.valuation.steps;
    // Scopes with opaque Rust keep PartialReducer only. There, the structural RA
    // correspondence check rejects some sound transfer schedules (a backward
    // reduction by a support already reduced by its target, with split
    // projected reads; fuzz seeds 91 and 97: "projection correlations differ").
    let opaque = steps.iter().any(|step| {
        matches!(
            step,
            vo::Step::Guard(..) | vo::Step::Let(..) | vo::Step::For(..)
        )
    });
    let Some(root) = cq_reduce::outer(steps, &graph).filter(|_| !opaque) else {
        return Ok(reduced.clone());
    };
    let parents = cq_reduce::rooted(&graph.reduction_tree, root);
    let mut children: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (&child, &parent) in &parents {
        children.entry(parent).or_default().push(child);
    }
    let mut filtered: std::collections::BTreeSet<usize> =
        cq_reduce::filter_ranks(body, steps, &graph)
            .into_iter()
            .filter(|&(_, rank)| rank < 3)
            .map(|(clause, _)| clause)
            .collect();
    filtered.extend(
        cq_reduce::block_cuts(&graph, body)
            .into_iter()
            .map(|(atom, _)| atom),
    );
    let subtree = |node: usize| {
        let mut nodes = vec![node];
        let mut pending = vec![node];
        while let Some(next) = pending.pop() {
            for &child in children.get(&next).into_iter().flatten() {
                nodes.push(child);
                pending.push(child);
            }
        }
        nodes
    };
    let is_atom = |clause: usize| body[clause].atom().is_some();
    // RPT transfers along join predicates only: an edge sharing no variable
    // (a product) carries no key. Blocks may depend on context bound by
    // earlier clauses; atom-to-block cuts are already PartialReducer reductions, so
    // transfers use atom supports only.
    let edge = |target: usize, support: usize| {
        is_atom(target) && is_atom(support) && !graph.shared(target, support).is_empty()
    };
    let mut extra = Vec::new();
    for &child in children.get(&root).into_iter().flatten() {
        if edge(root, child) && subtree(child).iter().any(|c| filtered.contains(c)) {
            extra.push(cq_reduce::semijoin(&analysis, &graph, root, child));
        }
    }
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        for &child in children.get(&parent).into_iter().flatten() {
            let inside = subtree(child);
            if edge(child, parent) && filtered.iter().any(|c| !inside.contains(c)) {
                extra.push(cq_reduce::semijoin(&analysis, &graph, child, parent));
            }
        }
        pending.extend(children.get(&parent).into_iter().flatten().rev());
    }
    let mut target = reduced.clone();
    let first = target
        .valuation
        .steps
        .iter()
        .position(|step| matches!(step, vo::Step::Atom(..) | vo::Step::Block(..)))
        .unwrap_or(target.valuation.steps.len());
    target.valuation.steps.splice(first..first, extra);
    vo::contract::check(source, &target)?;
    Ok(target)
}

/// CQ→RA′ through the public order, reduce and elaborate APIs. Relational
/// predicate placement is recorded by ordering (O-Restrict) and applied by
/// elaboration; opaque Rust always stays in its chain.
/// Hypergraph and PredicateTransfer then apply the checked redundant-support absorption
/// and Lookup & Expand the dead-expansion elimination of `cq-ra-rewrites`.
pub fn compile(source: &cq::Program, planner: Planner) -> syn::Result<ra::Program> {
    let (normal, valuation) = compile_valuation(source, planner)?;
    let (target, steps) = cq_relational_lowering::compile(&normal, &valuation)?;
    cq_relational_lowering::check(&normal, &valuation, &target, &steps)?;
    let target = match planner {
        Planner::Hypergraph | Planner::PredicateTransfer => {
            cq_ra_rewrites::eliminate_redundant_semijoins(&target)?
        }
        Planner::LookupExpand => cq_ra_rewrites::eliminate_implied_joins_and_semijoins(&target)?,
        _ => target,
    };
    check(source, &target)?;
    Ok(target)
}

/// Preserve normalized CQ, the selected VO and pre-rewrite lowering correspondence.
/// The executable target is checked and simplified exactly as in [`compile`].
pub fn compile_with_steps(
    source: &cq::Program,
    planner: Planner,
) -> syn::Result<(
    ra::Program,
    cq::Program,
    vo::Program,
    ra::Program,
    cq_relational_lowering::Steps,
)> {
    let (normal, valuation) = compile_valuation(source, planner)?;
    let (lowered, steps) = cq_relational_lowering::compile(&normal, &valuation)?;
    cq_relational_lowering::check(&normal, &valuation, &lowered, &steps)?;
    let target = match planner {
        Planner::Hypergraph | Planner::PredicateTransfer => {
            cq_ra_rewrites::eliminate_redundant_semijoins(&lowered)?
        }
        Planner::LookupExpand => cq_ra_rewrites::eliminate_implied_joins_and_semijoins(&lowered)?,
        _ => lowered.clone(),
    };
    check(source, &target)?;
    Ok((target, normal, valuation, lowered, steps))
}

/// Independently check an authored valuation, including split and selected
/// reducer obligations in every block branch. Rankings are not reselected.
pub fn check_valuation(
    source: &cq::Program,
    target: &vo::Program,
    planner: Planner,
) -> syn::Result<()> {
    cq::contract::check(source)?;
    let normal = cq::normal::normalize(source)?;
    let mut erased = target.clone();
    fn erase_reductions(steps: &mut Vec<vo::Step>) {
        steps.retain_mut(|step| match step {
            vo::Step::Reduce(..) => false,
            vo::Step::Block(block, _) => {
                for branch in &mut block.branches {
                    erase_reductions(&mut branch.steps);
                }
                true
            }
            _ => true,
        });
    }
    erase_reductions(&mut erased.valuation.steps);
    if planner == Planner::LookupExpand {
        cq_order::lookup_expand::check(&normal, &erased)?;
    } else {
        cq_order::check(&normal, &erased, &planner.ordering())?;
    }
    if planner == Planner::PredicateTransfer {
        // Formal rule CK-PredicateTransfer: The transfer schedule equals the one recomputed from the erased plan.
        let reductions = planner.reductions(&normal);
        let expected =
            predicate_transfer(&normal, &cq_reduce::compile(&normal, &erased, &reductions)?)?;
        if expected != *target {
            return Err(syn::Error::new_spanned(
                &target.valuation,
                "reductions differ from the predicate-transfer schedule",
            ));
        }
        return Ok(());
    }
    cq_reduce::check(&normal, &erased, target, &planner.reductions(&normal))
}

/// Check CQ→RA′ refinement against the exact written normal-form schedule,
/// independently of the planner and its chosen ranking. This uses the core's
/// occurrence/Rust-chain contract; it never compiles or reselects a target plan.
pub fn check(source: &cq::Program, target: &ra::Program) -> syn::Result<()> {
    cq::contract::check(source)?;
    let normal = cq::normal::normalize(source)?;
    let steps = source_order_steps(&normal.query.body, &std::collections::BTreeSet::new(), None);
    let analysis = vo::order::analyze_reference(&normal, &steps)?;
    cq_relational_lowering::check_reference(&normal, &steps, &analysis, target)
}

fn source_order_steps(
    body: &cq::CommaList<cq::BodyItem>,
    context: &std::collections::BTreeSet<String>,
    parent: Option<(vo::Occurrence, usize)>,
) -> Vec<vo::Step> {
    let mut bound = context.clone();
    let mut steps = Vec::new();
    for (clause, item) in body.iter().enumerate() {
        let path = parent.as_ref().map_or_else(
            || vo::Occurrence::new(clause),
            |(path, j)| path.child(*j, clause),
        );
        steps.push(match item {
            cq::BodyItem::Positive { atom } => {
                bound.extend(atom.variables().map(cq::symbol_name));
                vo::Step::Atom(
                    vo::Subatom {
                        relation: atom.relation.clone(),
                        at: Default::default(),
                        clause: path,
                        paren: Default::default(),
                        access: None,
                        columns: atom
                            .variables()
                            .cloned()
                            .map(vo::Column::Variable)
                            .collect(),
                    },
                    Default::default(),
                )
            }
            cq::BodyItem::Block(block) => {
                let facts = block.analyze(&bound);
                let context = if facts.rust {
                    bound.clone()
                } else {
                    facts.free.keys().cloned().collect()
                };
                let branches = block
                    .branches
                    .iter()
                    .enumerate()
                    .map(|(j, branch)| vo::blocks::Branch {
                        brace: branch.brace,
                        steps: source_order_steps(&branch.body, &context, Some((path.clone(), j))),
                    })
                    .collect();
                bound.extend(facts.interface.keys().cloned());
                vo::Step::Block(
                    vo::blocks::Block {
                        source: vo::Subatom {
                            relation: syn::Ident::new("block", proc_macro2::Span::call_site()),
                            at: Default::default(),
                            clause: path,
                            paren: Default::default(),
                            access: None,
                            columns: facts
                                .free
                                .values()
                                .chain(facts.interface.values())
                                .cloned()
                                .map(vo::Column::Variable)
                                .collect(),
                        },
                        kind: block.kind,
                        placement: if facts.rust {
                            vo::blocks::Placement::Correlated
                        } else {
                            vo::blocks::Placement::Decorrelated
                        },
                        branches,
                    },
                    Default::default(),
                )
            }
            cq::BodyItem::Equality(e) => vo::Step::Equality(e.clone(), Default::default()),
            cq::BodyItem::Constraint(c) => vo::Step::Constraint(c.clone(), Default::default()),
            cq::BodyItem::Negation(n) => vo::Step::Negation(n.clone(), Default::default()),
            cq::BodyItem::Filter(g) => vo::Step::Guard(g.clone(), Default::default()),
            cq::BodyItem::Let(b) => {
                bound.extend(cq::rust::bindings(&b.pattern).iter().map(cq::symbol_name));
                vo::Step::Let(b.clone(), Default::default())
            }
            cq::BodyItem::For(generator) => {
                bound.extend(
                    cq::rust::bindings(&generator.pattern)
                        .iter()
                        .map(cq::symbol_name),
                );
                vo::Step::For(generator.clone(), Default::default())
            }
            _ => unreachable!("checked CQ normal form"),
        });
    }
    steps
}

#[cfg(test)]
mod prefix_tests {
    use super::*;

    #[test]
    fn options_reject_duplicate_singletons_and_trailing_commas() {
        for tokens in [
            quote!(order(R), order(S)),
            quote!(no_reduce, no_reduce),
            quote!(no_reduce,),
            quote!(reduce(R with S),),
        ] {
            assert!(syn::parse2::<PlanOptions>(tokens).is_err());
        }
    }

    #[test]
    fn prefix_exposes_the_same_checked_valuation_it_elaborates() {
        let source: cq::Program = syn::parse_quote! {
            struct Query;
            relation R(x:i32);
            relation S(x:i32, y:i32);
            answer(x, y) :- R(x), S(x, y);
        };
        for tokens in [
            quote!(),
            quote!(no_reduce),
            quote!(order(S, R), no_reduce, reduce(R with S)),
        ] {
            let options = syn::parse2::<PlanOptions>(tokens).unwrap();
            let (normal, valuation) = prefix_valuation(&source, &options).unwrap();
            let target = compile_prefix(&source, &options).unwrap();
            let (_, steps) = cq_relational_lowering::compile(&normal, &valuation).unwrap();
            cq_relational_lowering::check(&normal, &valuation, &target, &steps).unwrap();
        }
        let invalid = syn::parse2(quote!(no_reduce, skip(R with S))).unwrap();
        assert!(compile_prefix(&source, &invalid).is_err());
    }
}
