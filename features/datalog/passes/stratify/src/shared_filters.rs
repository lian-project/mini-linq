//! Optional factoring before SCC selection. For two or more consumers of
//! `R(k,p), E(k,constant,_)`, introduce `H(k,p) :- R(k,p), E(k,constant,_)`.
//! Only R grows; E is an input. H is a set of at most |R| rows. Inlining H
//! recovers the original positive conjunction, including all bindings. Every
//! fixed point extends uniquely with H, and projection preserves the least
//! fixed point. H may arrive a round later, so stratify and derive the entire
//! semi-naive cover *after* factoring. No host/device validity flags are needed.
use crate::{compile as stratify, source, strata};
use cq_datalog_support::{Fresh, columns, equalities, filters};
use cq_syntax::{Atom, rust, symbol_name};
use source::{BodyItem, Program, views};
use std::collections::BTreeSet;

/// Column positions, not variable spellings, identify a shared semijoin.
/// Unlisted input columns are wildcards; repeated filter keys stay repeated.
#[derive(PartialEq, Eq)]
struct Pattern {
    base: usize,
    projected: Vec<usize>,
    filter: usize,
    keys: Vec<(usize, usize)>,
    constants: Vec<(usize, syn::Expr)>,
}

struct Site {
    rule: usize,
    base: usize,
    filter: usize,
}

fn candidate(p: &Program, analysis: &source::Analysis, rule: usize) -> Option<(Pattern, Site)> {
    let query = &p.rules[rule];
    let head = analysis.positions[&symbol_name(&query.head.relation)];
    if !analysis.graph.reach[head][head] {
        return None;
    }
    // Don't move bindings across Rust, negation, blocks or aggregates.
    let prefix: Vec<_> = query
        .body
        .iter()
        .map_while(|item| match item {
            BodyItem::Positive { atom } => {
                Some((analysis.positions[&symbol_name(&atom.relation)], atom))
            }
            _ => None,
        })
        .collect();
    let changing = |i: usize| analysis.graph.reach[i][head];
    if prefix.iter().filter(|(i, _)| changing(*i)).count() < 2 {
        return None;
    }
    let mut selected = None;
    let locals = views::rule_variables(query);
    for (f, &(filter, predicate)) in prefix.iter().enumerate() {
        if p.declarations[filter].value.is_none() {
            continue;
        }
        let constants = filters(predicate);
        if constants.is_empty() || constants.iter().any(|(_, e)| !views::closed(e, &locals)) {
            continue;
        }
        let keys: BTreeSet<_> = predicate.variables().map(symbol_name).collect();
        if keys.is_empty() {
            continue;
        }
        for (b, &(base, input)) in prefix.iter().enumerate() {
            if !changing(base) || !equalities(input).is_empty() || !filters(input).is_empty() {
                continue;
            }
            let vars: BTreeSet<_> = input.variables().map(symbol_name).collect();
            if !keys.is_subset(&vars) {
                continue;
            }
            // Prefer a leaf, not a bridge: every binding shared with another
            // positive occurrence in this prefix must be a filter key.
            if prefix.iter().enumerate().any(|(i, (_, other))| {
                i != b
                    && i != f
                    && other
                        .variables()
                        .map(symbol_name)
                        .any(|v| vars.contains(&v) && !keys.contains(&v))
            }) {
                continue;
            }
            // Without a cost signal don't choose between competing anchors.
            if selected.is_some() {
                return None;
            }
            let bindings = predicate
                .args
                .iter()
                .enumerate()
                .filter_map(|(i, arg)| {
                    let v = rust::variable(arg)?;
                    let column = input
                        .args
                        .iter()
                        .position(|a| rust::variable(a) == Some(v))?;
                    Some((i, column))
                })
                .collect::<Vec<_>>();
            if bindings.len() != predicate.variables().count() {
                return None;
            }
            let pattern = Pattern {
                base,
                projected: columns(input),
                filter,
                keys: bindings,
                constants: constants.clone(),
            };
            selected = Some((
                pattern,
                Site {
                    rule,
                    base: b,
                    filter: f,
                },
            ));
        }
    }
    selected
}

fn project(input: &Atom, name: &syn::Ident, columns: &[usize]) -> Atom {
    let mut atom = input.clone();
    atom.relation = name.clone();
    atom.args = columns.iter().map(|&i| input.args[i].clone()).collect();
    atom
}

/// Keep the normal stratifier's source-preservation check intact. Only this
/// opt-in translation introduces private IDBs, before any views or advice.
pub fn compile(source: &Program) -> syn::Result<strata::Program> {
    if source.specialized() || !source.invariants.is_empty() || source.observer.is_some() {
        return stratify(source);
    }
    let analysis = source::contract::check(source)?;
    let mut groups: Vec<(Pattern, Vec<Site>)> = Vec::new();
    for i in 0..source.rules.len() {
        let Some((pattern, site)) = candidate(source, &analysis, i) else {
            continue;
        };
        if let Some((_, sites)) = groups.iter_mut().find(|(p, _)| *p == pattern) {
            sites.push(site);
        } else {
            groups.push((pattern, vec![site]));
        }
    }
    groups.retain(|(_, sites)| sites.len() >= 2);
    if groups.is_empty() {
        return stratify(source);
    }
    let mut target = source.clone();
    let mut fresh = Fresh::new(source);
    for (pattern, sites) in groups {
        let name = fresh.id("semijoin");
        let input = &source.declarations[pattern.base];
        let mut decl = input.clone();
        decl.name = name.clone();
        decl.hosts.clear();
        decl.columns = pattern
            .projected
            .iter()
            .map(|&i| input.columns[i].clone())
            .collect();
        target.declarations.push(decl);
        target
            .models
            .insert(symbol_name(&name), syn::parse_quote!(set));
        for (n, site) in sites.iter().enumerate() {
            let query = &source.rules[site.rule];
            let BodyItem::Positive { atom } = &query.body[site.base] else {
                unreachable!()
            };
            let read = project(atom, &name, &pattern.projected);
            if n == 0 {
                let base = &query.body[site.base];
                let filter = &query.body[site.filter];
                target
                    .rules
                    .push(syn::parse_quote!(#read :- #base, #filter;));
                target.labels.push(None);
            }
            let body = &mut target.rules[site.rule].body;
            body[site.base] = BodyItem::Positive { atom: read };
            *body = std::mem::take(body)
                .into_iter()
                .enumerate()
                .filter_map(|(i, item)| (i != site.filter).then_some(item))
                .collect();
        }
    }
    stratify(&target)
}
