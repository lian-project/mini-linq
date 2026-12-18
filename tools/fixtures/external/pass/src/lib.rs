use proc_macro::TokenStream;

/// Independently select connected, whole-atom prefixes for positive joins.
/// The public advice elaborator, not the stock ranking, constructs the VO.
#[proc_macro]
pub fn connected(input: TokenStream) -> TokenStream {
    use cq_lang_cq as cq;
    use std::collections::BTreeSet;

    cq_stage::pass_with_planning::<cq::Program, cq_lang_ra::Program>(
        input.into(),
        |source, arguments, planning| {
            if !arguments.is_empty() {
                return Err(syn::Error::new_spanned(arguments, "expected no options"));
            }
            let normal = cq::normal::normalize(source)?;
            let mut pending = Vec::new();
            for (index, item) in normal.query.body.iter().enumerate() {
                let cq::BodyItem::Positive { atom } = item else {
                    return Err(syn::Error::new_spanned(item, "expected a positive join"));
                };
                pending.push((index, atom));
            }
            let mut bound = BTreeSet::new();
            let mut order = Vec::with_capacity(pending.len());
            while !pending.is_empty() {
                let next = pending.iter().position(|(_, atom)| {
                    atom.variables().any(|variable| bound.contains(&cq::symbol_name(variable)))
                }).unwrap_or(0);
                let (index, atom) = pending.remove(next);
                bound.extend(atom.variables().map(cq::symbol_name));
                order.push(cq_order::OrderAtom {
                    relation: atom.relation.clone(),
                    occurrence: Some(index),
                    columns: None,
                });
            }
            let ordered = cq_order::compile_explicit(&normal, &order)?;
            cq_order::check_advice(&normal, &ordered, &order)?;
            let options = cq_reduce::Options { semijoins: cq_reduce::Reductions::PartialReducer };
            let reduced = cq_reduce::compile(&normal, &ordered, &options)?;
            cq_reduce::check(&normal, &ordered, &reduced, &options)?;
            let (target, steps) = cq_relational_lowering::compile(&normal, &reduced)?;
            cq_relational_lowering::check(&normal, &reduced, &target, &steps)?;
            *planning = Some(cq_stage::planning::Planning {
                reads: cq_planning::first_reads(&normal, &reduced),
                steps: steps.0,
            });
            Ok(target)
        },
    ).into()
}

#[proc_macro]
pub fn accept_sort(input: TokenStream) -> TokenStream {
    cq_stage::Structures::<cq_lang_structures::physical::Program, cq_lang_structures::Program>::rewrite(input.into(), |physical, source, arguments| {
        if arguments.to_string() != "a + (b * c)" { return Err(syn::Error::new_spanned(arguments, "opaque arguments changed")); }
        let analysis = cq_lang_structures::contract::check(physical, source)?;
        for canonical in analysis.canonical.values() {
            let cq_lang_structures::CanonSource::Rows(provider) = canonical else {
                panic!("expected a sort-backed canonical rows index");
            };
            assert_eq!(provider.token, "sort");
            assert_eq!(&provider.ty, &syn::parse_quote!(::cq_storage::dedup::Sort));
        }
        for provider in analysis.head_dedup.values() {
            assert_eq!(provider.token, "sort");
            assert_eq!(&provider.ty, &syn::parse_quote!(::cq_storage::dedup::Sort));
        }
        Ok((physical.clone(), source.clone()))
    }).into()
}
