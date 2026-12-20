//! Inspect the min-driven intersection rewrite on one triangle query.
//! From benchmarks/workloads: cargo run -p cq-workloads --example inspect_fan

use cq_workloads::pipelines::{
    Pipeline,
    ir::{Choice, Operator},
};
use quote::ToTokens;

fn main() -> syn::Result<()> {
    let source = syn::parse_quote! {
        struct Triangle;
        relation r(a: i32, b: i32);
        relation s(b: i32, c: i32);
        relation t(a: i32, c: i32);
        answer(a, b, c) :- r(a, b), s(b, c), t(a, c);
    };
    // SourceOrder/variable-at-a-time planning exposes candidate probes. Canonicalize their
    // prefixes before recording which candidate can drive each intersection.
    let pipeline = Pipeline {
        plan: 1, // source_order, variable_at_a_time
        canon: true,
        smallest: true,
        ..Default::default()
    };
    let physical = pipeline.physical(&source)?;
    println!("{}", physical.to_token_stream());

    // Inspect the recorded decision, rather than inferring it from timing.
    let min_driven_choices = physical
        .program
        .definitions
        .iter()
        .filter(|definition| match &definition.operator {
            Operator::Probe(_, probe) => matches!(probe.choice, Some(Choice::MinDriven(_))),
            _ => false,
        })
        .count();
    println!("active min-driven choices: {min_driven_choices}");
    Ok(())
}
