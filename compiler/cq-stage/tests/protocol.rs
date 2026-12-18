use cq_stage::{Language, pass, rewrite};
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};

#[derive(Clone)]
struct Number(syn::LitInt);
impl Parse for Number {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse().map(Self)
    }
}
impl ToTokens for Number {
    fn to_tokens(&self, output: &mut TokenStream) {
        self.0.to_tokens(output);
    }
}
impl Language for Number {
    fn check(&self) -> syn::Result<()> {
        if self.0.base10_parse::<u32>()? == 0 {
            Err(syn::Error::new_spanned(&self.0, "zero is inadmissible"))
        } else {
            Ok(())
        }
    }
    fn check_rewrite(source: &Self, target: &Self) -> syn::Result<()> {
        if source.0 == target.0 {
            Ok(())
        } else {
            Err(syn::Error::new_spanned(&target.0, "value changed"))
        }
    }
}
#[test]
fn target_contract_runs_before_continuation() {
    let tokens = pass::<Number, Number>(quote!(pipeline { consumer }; 1), |_, _| {
        Ok(Number(syn::parse_quote!(0)))
    });
    diagnostic_message(tokens.clone());
    assert!(!tokens.to_string().contains("consumer !"));
}
#[test]
fn rewrite_correspondence_is_additional_to_the_contract() {
    let tokens = rewrite::<Number>(quote!(pipeline { consumer }; 1), |_, _| {
        Ok(Number(syn::parse_quote!(2)))
    });
    diagnostic_message(tokens);
}
#[test]
fn source_contract_precedes_the_transform() {
    let tokens = pass::<Number, Number>(quote!(pipeline { consumer }; 0), |_, _| {
        panic!("invalid source reached f")
    });
    diagnostic_message(tokens);
}

fn diagnostic_message(tokens: TokenStream) -> String {
    let expression: syn::ExprBlock = syn::parse2(tokens.clone()).unwrap();
    assert_eq!(expression.block.stmts.len(), 1);
    let syn::Stmt::Macro(diagnostic) = &expression.block.stmts[0] else {
        panic!("expected one diagnostic macro");
    };
    assert_eq!(
        diagnostic.mac.path.segments.last().unwrap().ident,
        "compile_error"
    );
    // Also require the entire rejection to compose as an ordinary expression,
    // rather than merely accepting a standalone list of macro statements.
    syn::parse2::<syn::Expr>(quote!(Some(#tokens))).unwrap();
    syn::parse2::<syn::LitStr>(diagnostic.mac.tokens.clone())
        .unwrap()
        .value()
}

#[test]
fn combined_pass_failures_form_one_diagnostic_expression() {
    const COMPONENTS: [&str; 2] = ["first component", "second component"];
    let first = syn::Error::new(proc_macro2::Span::call_site(), COMPONENTS[0]);
    let second = syn::Error::new(proc_macro2::Span::call_site(), COMPONENTS[1]);
    let tokens = rewrite::<Number>(quote!(pipeline { consumer }; 1), |_, _| {
        let mut errors = first;
        errors.combine(second);
        Err(errors)
    });
    assert_eq!(
        diagnostic_message(tokens).lines().collect::<Vec<_>>(),
        COMPONENTS
    );
}

#[test]
fn source_and_delegation_failures_form_diagnostic_expressions() {
    let source = pass::<Number, Number>(quote!(pipeline { consumer }; 0), |_, _| {
        panic!("invalid source reached the producer")
    });
    assert!(!diagnostic_message(source).is_empty());
    let delegated = cq_stage::delegate(quote!(
        arguments { first, second }; pipeline { consumer }; 1
    ));
    assert!(!diagnostic_message(delegated).is_empty());
}
#[test]
fn opaque_arguments_and_remaining_pipeline_are_forwarded() {
    let tokens = rewrite::<Number>(
        quote!(arguments { x + (y * z) }; pipeline { other(a ! { b }), final_pass }; 1),
        |source, args| {
            assert_eq!(args.to_string(), "x + (y * z)");
            Ok(source.clone())
        },
    );
    assert_eq!(
        tokens.to_string(),
        quote!(other! { arguments { a ! { b } }; pipeline { final_pass }; 1 }).to_string()
    );
}
#[test]
fn only_a_terminal_printer_can_end_the_pipeline() {
    let tokens = pass::<Number, syn::Expr>(quote!(pipeline {}; 1), |n, _| {
        syn::parse2(n.to_token_stream())
    });
    assert_eq!(tokens.to_string(), "1");
    let tokens = rewrite::<Number>(quote!(pipeline {}; 1), |n, _| Ok(n.clone()));
    diagnostic_message(tokens);
}
#[test]
fn target_delegation_preserves_context_and_continuation_verbatim() {
    let packet = quote!(
        context { consumer = canonical };
        pipeline { grade, printer };
        opaque source tokens
    );
    assert_eq!(
        cq_stage::delegate(quote!(arguments { target::plan }; #packet)).to_string(),
        quote!(target::plan! { #packet }).to_string(),
    );
    assert_eq!(
        cq_stage::delegate(quote!(arguments { target::plan }; pipeline {}; 1)).to_string(),
        quote!(target::plan! { pipeline {}; 1 }).to_string(),
    );
    diagnostic_message(cq_stage::delegate(quote!(
        arguments { target::plan, extra }; pipeline {}; 1
    )));
}

#[derive(Clone)]
struct Facts(cq_stage::Context);

impl Parse for Facts {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let contents;
        syn::braced!(contents in input);
        Ok(Self(contents.parse()?))
    }
}

impl ToTokens for Facts {
    fn to_tokens(&self, output: &mut TokenStream) {
        let facts = &self.0;
        output.extend(quote!({ #facts }));
    }
}

impl Language for Facts {
    fn check(&self) -> syn::Result<()> {
        Ok(())
    }

    fn check_rewrite(_: &Self, _: &Self) -> syn::Result<()> {
        Ok(())
    }

    fn context(&self) -> cq_stage::Context {
        self.0.clone()
    }
}

fn next_input(tokens: TokenStream) -> TokenStream {
    syn::parse2::<syn::Macro>(tokens).unwrap().tokens
}

#[test]
fn recorded_facts_require_exact_envelope_on_direct_entry() {
    for facts in [quote!(consumer = canonical)] {
        let output = pass::<Facts, Facts>(quote!(pipeline { printer }; { #facts }), |_, _| {
            panic!("unauthorized facts reached transform")
        });
        assert!(output.to_string().contains("CTX-Entry"));

        // Opaque packets at ordinary passes cannot authorize new facts.
        let output = pass::<Facts, Facts>(
            quote!(arguments { #facts }; pipeline { printer }; { #facts }),
            |_, _| panic!("ordinary pass authorized facts"),
        );
        assert!(output.to_string().contains("CTX-Entry"));
    }
}

#[test]
fn matching_lower_select_packets_cannot_replace_source_envelopes() {
    for facts in [quote!(consumer = canonical)] {
        let output = cq_stage::pass_with_context::<Facts, Facts>(
            quote!(arguments { #facts }; pipeline { printer }; { #facts }),
            syn::parse2,
            |_, _| panic!("matching packet authorized factful reentry"),
        );
        assert!(output.to_string().contains("compile_error"));
        assert!(output.to_string().contains("CTX-Entry"));

        let output = cq_stage::pass_with_context::<Facts, Facts>(
            quote!(
                arguments { #facts };
                context { #facts };
                pipeline { printer };
                { #facts }
            ),
            syn::parse2,
            |source, _| Ok(source.clone()),
        );
        assert_eq!(
            output.to_string(),
            quote!(printer! { context { #facts }; pipeline {}; { #facts } }).to_string()
        );
    }
}

#[test]
fn checked_continuation_preserves_facts_and_opaque_arguments() {
    let output = cq_stage::pass_with_context::<Facts, Facts>(
        quote!(
            arguments { consumer = canonical };
            pipeline { arbitrary(x + (y * z)), printer };
            {}
        ),
        syn::parse2,
        |_, args| Ok(Facts(syn::parse2(args)?)),
    );
    let output = rewrite::<Facts>(next_input(output), |source, args| {
        assert_eq!(args.to_string(), "x + (y * z)");
        Ok(source.clone())
    });
    let output = pass::<Facts, syn::Expr>(next_input(output), |source, args| {
        assert!(source.0.consumer_canonical);
        assert!(args.is_empty());
        Ok(syn::parse_quote!(42))
    });
    assert_eq!(output.to_string(), "42");
}

#[test]
fn printed_program_reentry_does_not_inherit_context() {
    let source: Facts = syn::parse_quote!({ consumer = canonical });
    let pipeline: cq_stage::Pipeline = syn::parse_quote!(pipeline {
        continuation,
        printer
    });
    let invocation = pipeline.start(source.to_token_stream()).unwrap();
    let output = pass::<Facts, Facts>(next_input(invocation), |_, _| {
        panic!("printed facts were trusted on reentry")
    });
    assert!(output.to_string().contains("compile_error"));
    assert!(output.to_string().contains("CTX-Entry"));
}

#[test]
fn continuation_context_must_equal_source_not_authorize_future_facts() {
    for input in [
        quote!(
            context { consumer = canonical };
            pipeline { printer }; {}
        ),
        quote!(
            context {};
            pipeline { printer }; { consumer = canonical }
        ),
    ] {
        let output = rewrite::<Facts>(input, |_, _| panic!("stale context reached transform"));
        assert!(output.to_string().contains("CTX-Entry"));
    }

    let output = rewrite::<Facts>(
        quote!(
            context {};
            pipeline { printer }; {}
        ),
        |_, _| Ok(syn::parse_quote!({ consumer = canonical })),
    );
    diagnostic_message(output);
}

#[test]
fn ordinary_pass_cannot_introduce_facts_and_packets_must_record_them() {
    let output = pass::<Facts, Facts>(
        quote!(arguments { consumer = canonical }; pipeline { printer }; {}),
        |_, _| Ok(syn::parse_quote!({ consumer = canonical })),
    );
    diagnostic_message(output);

    let output = cq_stage::pass_with_context::<Facts, Facts>(
        quote!(arguments { consumer = canonical }; pipeline { printer }; {}),
        syn::parse2,
        |source, _| Ok(source.clone()),
    );
    diagnostic_message(output);
}

#[test]
fn dropping_recorded_facts_drops_the_continuation_envelope() {
    let output = pass::<Facts, Facts>(
        quote!(
            context { consumer = canonical };
            pipeline { printer }; { consumer = canonical }
        ),
        |_, _| Ok(syn::parse_quote!({})),
    );
    assert_eq!(
        output.to_string(),
        quote!(printer! { pipeline {}; {} }).to_string()
    );
}

#[test]
fn continuation_context_rejects_removed_host_facts() {
    for facts in [
        quote!(host_set R),
        quote!(host_set R discharged),
        quote!(consumer = canonical, host_set R discharged),
    ] {
        assert!(syn::parse2::<cq_stage::Context>(facts).is_err());
    }
}

#[test]
fn observation_captures_checked_nonterminal_and_terminal_payloads() {
    let observed = rewrite::<Number>(
        quote!(pipeline {} observe { ::core::stringify }; 1),
        |source, _| Ok(source.clone()),
    );
    assert_eq!(
        observed.to_string(),
        quote!(::core::stringify! { 1 }).to_string()
    );
    let rejected = rewrite::<Number>(
        quote!(pipeline {} observe { ::core::stringify }; 1),
        |_, _| Ok(Number(syn::parse_quote!(0))),
    );
    diagnostic_message(rejected);
    let rust = pass::<Number, syn::Expr>(
        quote!(pipeline {} observe { ::core::stringify }; 1),
        |_, _| Ok(syn::parse_quote!(unbound_input.into_iter())),
    );
    assert_eq!(
        rust.to_string(),
        quote!(::core::stringify! { unbound_input.into_iter() }).to_string()
    );
}

#[test]
fn observation_survives_continuations_without_changing_arguments() {
    let tokens = rewrite::<Number>(
        quote!(pipeline { next(opaque) } observe { receiver }; 1),
        |source, _| Ok(source.clone()),
    );
    assert_eq!(
        tokens.to_string(),
        quote!(next! { arguments { opaque }; pipeline {} observe { receiver }; 1 }).to_string()
    );
}

#[derive(Clone)]
struct ConsumedNumber {
    number: Number,
    consumer: Option<cq_stage::OutputConsumer>,
}

impl Parse for ConsumedNumber {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        Ok(Self {
            number: input.parse()?,
            consumer: cq_stage::OutputConsumer::parse_optional(input)?,
        })
    }
}
impl ToTokens for ConsumedNumber {
    fn to_tokens(&self, output: &mut TokenStream) {
        self.number.to_tokens(output);
        self.consumer.to_tokens(output);
    }
}
impl Language for ConsumedNumber {
    fn check(&self) -> syn::Result<()> {
        self.number.check()?;
        self.consumer
            .as_ref()
            .map_or(Ok(()), cq_stage::OutputConsumer::check)
    }
    fn check_rewrite(source: &Self, target: &Self) -> syn::Result<()> {
        Number::check_rewrite(&source.number, &target.number)
    }
    fn output_consumer(&self) -> Option<&cq_stage::OutputConsumer> {
        self.consumer.as_ref()
    }
}

fn output_consumer() -> cq_stage::OutputConsumer {
    syn::parse_quote!(output_consumer {
        "outer"; head ["group", "witness", "amount"]; value_reads ["group", "amount"];
    })
}

#[test]
fn consumer_requirement_roundtrips_and_rejects_malformed_identities() {
    let demand = output_consumer();
    let pipeline: cq_stage::Pipeline =
        syn::parse2(quote!(pipeline { arbitrary } observe { receiver } #demand)).unwrap();
    let printed = pipeline.to_token_stream();
    let reparsed: cq_stage::Pipeline = syn::parse2(printed.clone()).unwrap();
    assert_eq!(reparsed.output_consumer, Some(demand));
    assert_eq!(reparsed.to_token_stream().to_string(), printed.to_string());
    for malformed in [
        quote!(output_consumer { ""; head ["a"]; value_reads ["a"]; }),
        quote!(output_consumer { "fold"; head ["a", "a"]; value_reads ["a"]; }),
        quote!(output_consumer { "fold"; head ["a"]; value_reads ["a", "a"]; }),
        quote!(output_consumer { "fold"; head ["a"]; value_reads ["missing"]; }),
    ] {
        assert!(syn::parse2::<cq_stage::OutputConsumer>(malformed).is_err());
    }
}

#[test]
fn intermediate_passes_forward_consumer_requirement_without_context_facts() {
    let demand = output_consumer();
    let output = rewrite::<Number>(
        quote!(arguments { opaque }; pipeline { renamed::selection(options), terminal } #demand; 1),
        |source, args| {
            assert_eq!(args.to_string(), "opaque");
            Ok(source.clone())
        },
    );
    assert_eq!(
        output.to_string(),
        quote!(renamed::selection! {
            arguments { options }; pipeline { terminal } #demand; 1
        })
        .to_string()
    );
    let delegated = cq_stage::delegate(quote!(
        arguments { other::owner }; pipeline { terminal } #demand; 1
    ));
    assert_eq!(
        delegated.to_string(),
        quote!(other::owner! { pipeline { terminal } #demand; 1 }).to_string()
    );
}

#[test]
fn selection_binds_original_consumer_once_before_any_terminal() {
    let demand = output_consumer();
    for terminal in [quote!(pull), quote!(renamed::tasks)] {
        let output = cq_stage::pass_with_output_consumer::<Number, ConsumedNumber>(
            quote!(pipeline { #terminal } #demand; 1),
            |_| Ok(Default::default()),
            |number, _, consumer| {
                Ok(ConsumedNumber {
                    number: number.clone(),
                    consumer: consumer.cloned(),
                })
            },
        );
        assert_eq!(
            output.to_string(),
            quote!(
                #terminal! { pipeline {}; 1 #demand }
            )
            .to_string()
        );
        let invocation: syn::Macro = syn::parse2(output).unwrap();
        let result = pass::<ConsumedNumber, syn::Expr>(invocation.tokens, |source, _| {
            assert_eq!(source.consumer.as_ref(), Some(&demand));
            assert!(source.context().is_empty());
            Ok(syn::parse_quote!(1))
        });
        assert_eq!(result.to_string(), "1");
    }
}

#[test]
fn consumer_provenance_rejects_dropped_changed_and_unsolicited_bindings() {
    let demand = output_consumer();
    for changed in [
        None,
        Some(cq_stage::OutputConsumer {
            value_reads: vec!["group".into()],
            ..demand.clone()
        }),
        Some(cq_stage::OutputConsumer {
            original_consumer: "other".into(),
            ..demand.clone()
        }),
    ] {
        let output = cq_stage::pass_with_output_consumer::<Number, ConsumedNumber>(
            quote!(pipeline { terminal } #demand; 1),
            |_| Ok(Default::default()),
            |number, _, _| {
                Ok(ConsumedNumber {
                    number: number.clone(),
                    consumer: changed,
                })
            },
        );
        assert!(diagnostic_message(output).contains("ST-Consumer"));
    }
    let output =
        pass::<Number, ConsumedNumber>(quote!(pipeline { terminal } #demand; 1), |number, _| {
            Ok(ConsumedNumber {
                number: number.clone(),
                consumer: Some(demand.clone()),
            })
        });
    assert!(diagnostic_message(output).contains("ST-Consumer"));
    let output =
        rewrite::<ConsumedNumber>(quote!(pipeline { terminal }; 1 #demand), |source, _| {
            let mut target = source.clone();
            target.consumer.as_mut().unwrap().value_reads.clear();
            Ok(target)
        });
    assert!(diagnostic_message(output).contains("ST-Consumer"));
    let output = cq_stage::pass_with_output_consumer::<ConsumedNumber, ConsumedNumber>(
        quote!(pipeline { terminal } #demand; 1 #demand),
        |_| Ok(Default::default()),
        |source, _, _| Ok(source.clone()),
    );
    assert!(diagnostic_message(output).contains("ST-Consumer"));
}

#[test]
fn consumer_requirements_do_not_authorize_restricted_context_or_skip_selection() {
    let demand = output_consumer();
    for envelope in [quote!(), quote!(context {};)] {
        let output = cq_stage::pass_with_output_consumer::<Facts, ConsumedNumber>(
            quote!(#envelope pipeline { printer } #demand; { consumer = canonical }),
            |_| Ok(Default::default()),
            |_, _, _| panic!("inexact context reached consumer selection"),
        );
        assert!(diagnostic_message(output).contains("CTX-Entry"));
    }
    let output = pass::<Number, syn::Expr>(quote!(pipeline {} #demand; 1), |_, _| {
        Ok(syn::parse_quote!(1))
    });
    assert!(diagnostic_message(output).contains("ST-Consumer"));
}
