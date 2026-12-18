use cq_pipeline::{Boundary, Configuration};
use quote::{ToTokens, quote};

#[test]
fn named_grammar_is_generic_and_rejects_duplicates() {
    let config: Configuration =
        syn::parse2(quote!(pipeline { plan = a(x); physical = [b, c(y)]; surface = [d]; }))
            .unwrap();
    let defaults: Configuration =
        syn::parse2(quote!(pipeline { plan = w; ix = x; lower = y; select = z; represent = r; stage = s; print = p; }))
            .unwrap();
    let pipeline = config.resolve(defaults).unwrap();
    assert_eq!(
        pipeline.to_token_stream().to_string(),
        quote!(pipeline { d, a(x), x, y, b, c(y), z, r, s, p }).to_string()
    );
    assert!(syn::parse2::<Configuration>(quote!(pipeline { plan = a; plan = b; })).is_err());
    assert!(syn::parse2::<Configuration>(quote!(pipeline { unknown = a; })).is_err());
}

#[test]
fn representation_and_stage_overrides_keep_other_defaults() {
    let config: Configuration = syn::parse2(quote!(pipeline {
        represent = positional(positions);
        stage = chunked(batch(64));
    }))
    .unwrap();
    let defaults: Configuration = syn::parse2(quote!(pipeline {
        plan = p; ix = i; lower = l; select = s;
        represent = r; stage = b; print = out;
    }))
    .unwrap();
    assert_eq!(
        config
            .resolve(defaults)
            .unwrap()
            .to_token_stream()
            .to_string(),
        quote!(pipeline { p, i, l, s, positional(positions), chunked(batch(64)), out }).to_string()
    );
}

#[test]
fn sequence_planning_follows_all_authored_advice() {
    let config: Configuration = syn::parse_quote!(pipeline {
        plan = cq_plan; ix = ix; lower = lower; select = select;
        represent = represent; stage = stage; sequence = sequence;
        decompose = [
            authored_grade, authored_tile, authored_output,
            mini_linq::passes::plan(target::plan)
        ];
        grade = machine_grade; print = translate;
    });
    assert_eq!(
        config
            .resolve(Default::default())
            .unwrap()
            .to_token_stream()
            .to_string(),
        quote!(pipeline {
            cq_plan, ix, lower, select, represent, stage, sequence,
            authored_grade, authored_tile, authored_output,
            mini_linq::passes::plan(target::plan), machine_grade, translate
        })
        .to_string(),
    );
}

#[test]
fn sequence_phases_are_ordered_and_require_a_complete_target() {
    let defaults: Configuration = syn::parse_quote!(pipeline {
        plan = p; ix = i; lower = l; select = s;
        represent = r; stage = b; print = custom::out;
    });
    let config: Configuration = syn::parse_quote!(pipeline {
        surface = [surface];
        physical = [physical];
        structures = [structures];
        sequence = sequence;
        decompose = [tile(32), store];
        grade = sequential;
        print = translate_pull;
    });
    assert_eq!(
        config
            .resolve(defaults.clone())
            .unwrap()
            .to_token_stream()
            .to_string(),
        quote!(pipeline {
            surface, p, i, l, physical, s, structures, r, b,
            sequence, tile(32), store, sequential, translate_pull
        })
        .to_string()
    );
    for invalid in [
        quote!(sequence = sequence;),
        quote!(grade = sequential;),
        quote!(sequence = sequence; grade = sequential;),
        quote!(sequence = sequence; print = translate_pull;),
        quote!(grade = sequential; print = translate_pull;),
        quote!(sequence = sequence; grade = sequential; print_input = structures; print = own_push::push;),
        quote!(decompose = [tile(32)];),
    ] {
        let config: Configuration = syn::parse2(quote!(pipeline { #invalid })).unwrap();
        assert!(config.resolve(defaults.clone()).is_err(), "{invalid}");
    }
    let custom: Configuration = syn::parse_quote!(pipeline {
        sequence = lower_custom; grade = target_custom; print = custom::translate;
    });
    assert!(custom.resolve(defaults.clone()).is_ok());
    let mut sequence_defaults = defaults;
    sequence_defaults.sequence = Some(syn::parse_quote!(sequence));
    sequence_defaults.grade = Some(syn::parse_quote!(sequential));
    sequence_defaults.print = Some(syn::parse_quote!(translate_pull));
    assert!(
        Configuration::default()
            .resolve(sequence_defaults.clone())
            .is_ok()
    );
    let push: Configuration = syn::parse_quote!(pipeline {
        print_input = structures;
        print = own_push::push;
    });
    assert_eq!(
        push.resolve(sequence_defaults.clone())
            .unwrap()
            .to_token_stream()
            .to_string(),
        quote!(pipeline { p, i, l, s, r, b, own_push::push }).to_string()
    );
    let pull: Configuration = syn::parse_quote!(pipeline {
        print = translate_pull;
    });
    assert_eq!(
        pull.resolve(sequence_defaults)
            .unwrap()
            .to_token_stream()
            .to_string(),
        quote!(pipeline {
            p,
            i,
            l,
            s,
            r,
            b,
            sequence,
            sequential,
            translate_pull
        })
        .to_string()
    );
    // A terminal's name is opaque: this Sequence endpoint can be called `push`.
    let renamed: Configuration = syn::parse_quote!(pipeline {
        sequence = lower_custom; grade = target_custom;
        print_input = sequence; print = custom::push;
    });
    assert!(
        renamed
            .resolve(syn::parse_quote!(pipeline {
                plan = p; ix = i; lower = l; select = s;
                represent = r; stage = b; print = custom::out;
            }))
            .is_ok()
    );
}

#[test]
fn observed_boundaries_are_prefixes_of_the_resolved_queue() {
    let defaults: Configuration = syn::parse_quote!(pipeline {
        plan = p; ix = i; lower = l; select = s; represent = r; stage = t;
        sequence = q; decompose = [d]; grade = g; print = end;
    });
    for (boundary, count) in [
        (Boundary::Cq, 0),
        (Boundary::RelationalPlan, 1),
        (Boundary::IndexRequirements, 2),
        (Boundary::Physical, 3),
        (Boundary::Structures, 4),
        (Boundary::Represent, 5),
        (Boundary::Stage, 6),
        (Boundary::Sequence, 7),
        (Boundary::Decompose, 8),
        (Boundary::Grade, 9),
        (Boundary::Rust, 10),
    ] {
        let ordinary = Configuration::default().resolve(defaults.clone()).unwrap();
        let observed = Configuration::default()
            .resolve_observed(defaults.clone(), boundary, syn::parse_quote!(receiver))
            .unwrap();
        assert_eq!(observed.passes.len(), count);
        assert_eq!(
            observed
                .passes
                .iter()
                .map(ToTokens::to_token_stream)
                .collect::<Vec<_>>()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            ordinary.passes[..count]
                .iter()
                .map(ToTokens::to_token_stream)
                .collect::<Vec<_>>()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        );
    }
}

fn sequence_defaults() -> Configuration {
    syn::parse_quote!(pipeline { plan = planner; grade = sequential; print = translate_pull; })
}

#[test]
fn sequence_entry_rejects_inapplicable_lowering_phases() {
    let config: Configuration = syn::parse_quote!(pipeline { lower = custom; });
    assert!(config.resolve_sequence(sequence_defaults(), None).is_err());
}

#[test]
fn sequence_entry_runs_authored_advice_before_the_selected_planner() {
    let config: Configuration = syn::parse_quote!(pipeline {
        plan = custom(expected);
        decompose = [authored];
    });
    let pipeline = config
        .clone()
        .resolve_sequence(sequence_defaults(), None)
        .unwrap();
    assert_eq!(
        pipeline.to_token_stream().to_string(),
        quote!(pipeline { authored, custom(expected), sequential, translate_pull }).to_string(),
    );
    let observed = config
        .resolve_sequence(
            sequence_defaults(),
            Some((Boundary::Decompose, syn::parse_quote!(capture))),
        )
        .unwrap();
    assert_eq!(
        observed.to_token_stream().to_string(),
        quote!(pipeline { authored, custom(expected) } observe { capture }).to_string(),
    );
}
