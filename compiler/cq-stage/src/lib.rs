//! Checked token-stream pass protocol.
//!
//! A pass receives `pipeline { Path(arguments), Path, ... }; <program>`.
//! [`pass`] parses and checks its source, calls the transformation with the
//! current pass's opaque argument tokens, checks the target, and invokes the
//! next macro. Arguments are delivered as `arguments { ... };` before the
//! pipeline. [`rewrite`] additionally checks language correspondence.
//!
//! [`Pipeline`] is an ordered queue of [`Invocation`]s. The caller chooses the
//! sequence and starts it with [`Pipeline::start`]; the protocol does not add
//! default passes or interpret phase names.
//!
//! [`Structures`] and [`Sequence`] carry the realization stack as separately
//! printed programs. Their pass/rewrite closures receive Physical, Structures,
//! and (where present) Sequence as separate typed arguments. Continuations use
//! `realization { physical { ... } structures { ... } sequence { ... } }`,
//! omitting Sequence before its lowering. [`Annotation`] parses and checks each
//! annotation against its separately supplied upper programs. Observers print
//! the selected IR; a Sequence boundary (`sequence`, `decompose`, `grade`)
//! prints the complete checked `realization { .. }` stack, because a Sequence
//! program is checked against, and means nothing without, its exact bases.
//! Authored entry parses Physical, then Structures against Physical, then Sequence
//! against both bases; annotations do not embed upper programs. The carrier checks
//! these actual seams rather than comparing printed token prefixes.
//!
//! Restricted context facts enter only through [`pass_with_context`] (the
//! lower/select adapters). Checked continuations carry a separate
//! `context { consumer = canonical };` envelope after
//! arguments. Its facts must equal the source's recorded facts; ordinary passes
//! cannot add facts. Printing an IR does not print this envelope, so factful
//! re-entry requires an explicit exact envelope from the enclosing compiler.
//! Lower/select arguments introduce facts only into a fact-free source; matching
//! arguments never replace an envelope. Fact-free expansions omit the context
//! envelope, and pass arguments remain opaque.
//!
//! An `output_consumer { ... }` continuation requirement is separate from those
//! facts. It records original output identities and the values read by an outer
//! checked context. Ordinary passes forward it opaquely; selection binds it once
//! through [`pass_with_output_consumer`]. It never authorizes removing dedup.

pub mod planning;
pub mod route;

mod realization;
pub use realization::{Annotation, Refinement, Sequence, Structures, Valuation};

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Token, braced, parenthesized};

mod kw {
    syn::custom_keyword!(pipeline);
    syn::custom_keyword!(arguments);
    syn::custom_keyword!(context);
    syn::custom_keyword!(consumer);
    syn::custom_keyword!(canonical);
    syn::custom_keyword!(observe);
    syn::custom_keyword!(output_consumer);
    syn::custom_keyword!(head);
    syn::custom_keyword!(value_reads);
    syn::custom_keyword!(planning_tables);
}

/// Public contract implemented by standalone IR languages and realization carriers.
/// Annotation layers implement [`Annotation`] against their separate bases instead.
/// Rust expressions terminate the pipeline; raw token streams are used only by
/// surface expansion passes.
pub trait Language: Parse + ToTokens {
    fn check(&self) -> syn::Result<()>;
    fn check_rewrite(source: &Self, target: &Self) -> syn::Result<()>;
    /// Printed selected IR. Annotation carriers print only their annotation,
    /// except [`Sequence`], which prints its complete stack.
    fn program_tokens(&self) -> TokenStream {
        self.to_token_stream()
    }
    /// Restricted facts recorded in this program, not ambient Rust assumptions.
    fn context(&self) -> Context {
        Context::default()
    }
    /// Original output demand bound by the owning selection boundary.
    fn output_consumer(&self) -> Option<&OutputConsumer> {
        None
    }
    fn terminal() -> bool {
        false
    }
}

impl Language for TokenStream {
    fn check(&self) -> syn::Result<()> {
        Ok(())
    }
    fn check_rewrite(_: &Self, _: &Self) -> syn::Result<()> {
        Ok(())
    }
}
impl Language for syn::Expr {
    fn check(&self) -> syn::Result<()> {
        Ok(())
    }
    fn check_rewrite(source: &Self, target: &Self) -> syn::Result<()> {
        if source == target {
            Ok(())
        } else {
            Err(syn::Error::new_spanned(
                target,
                "Rust expression rewrites require their own semantic check",
            ))
        }
    }
    fn terminal() -> bool {
        true
    }
}

/// Facts whose provenance must survive the checked pass queue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub consumer_canonical: bool,
}
impl Context {
    pub fn is_empty(&self) -> bool {
        !self.consumer_canonical
    }

    pub fn is_subset(&self, other: &Self) -> bool {
        !self.consumer_canonical || other.consumer_canonical
    }

    fn extend(&mut self, other: &Self) {
        self.consumer_canonical |= other.consumer_canonical;
    }
}
impl Parse for Context {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut context = Self::default();
        while !input.is_empty() {
            input.parse::<kw::consumer>()?;
            input.parse::<Token![=]>()?;
            input.parse::<kw::canonical>()?;
            if context.consumer_canonical {
                return Err(input.error("CTX-Entry: duplicate consumer context fact"));
            }
            context.consumer_canonical = true;
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(context)
    }
}
impl ToTokens for Context {
    fn to_tokens(&self, output: &mut TokenStream) {
        if self.consumer_canonical {
            output.extend(quote!(consumer = canonical));
        }
    }
}

/// Value demand of an enclosing checked consumer, not an optimization premise.
/// `head` preserves the complete original output order, including ignored
/// witnesses; `value_reads` names only fields whose logical values are read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputConsumer {
    pub original_consumer: String,
    pub head: Vec<String>,
    pub value_reads: Vec<String>,
}

impl OutputConsumer {
    pub fn check(&self) -> syn::Result<()> {
        let fail = |message| syn::Error::new(proc_macro2::Span::call_site(), message);
        if self.original_consumer.is_empty() || self.head.iter().any(String::is_empty) {
            return Err(fail("ST-Consumer: output identities must not be empty"));
        }
        let head: BTreeSet<_> = self.head.iter().collect();
        let reads: BTreeSet<_> = self.value_reads.iter().collect();
        if head.len() != self.head.len() || reads.len() != self.value_reads.len() {
            return Err(fail("ST-Consumer: duplicate output identity"));
        }
        if !reads.is_subset(&head) {
            return Err(fail(
                "ST-Consumer: value reads must name original head fields",
            ));
        }
        Ok(())
    }

    pub fn parse_optional(input: ParseStream<'_>) -> syn::Result<Option<Self>> {
        if input.peek(kw::output_consumer) {
            input.parse().map(Some)
        } else {
            Ok(None)
        }
    }
}

impl Parse for OutputConsumer {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<kw::output_consumer>()?;
        let body;
        braced!(body in input);
        let original_consumer: syn::LitStr = body.parse()?;
        body.parse::<Token![;]>()?;
        body.parse::<kw::head>()?;
        let head;
        syn::bracketed!(head in body);
        let head = head
            .parse_terminated(|input| input.parse::<syn::LitStr>(), Token![,])?
            .into_iter()
            .map(|field| field.value())
            .collect();
        body.parse::<Token![;]>()?;
        body.parse::<kw::value_reads>()?;
        let reads;
        syn::bracketed!(reads in body);
        let value_reads = reads
            .parse_terminated(|input| input.parse::<syn::LitStr>(), Token![,])?
            .into_iter()
            .map(|field| field.value())
            .collect();
        body.parse::<Token![;]>()?;
        if !body.is_empty() {
            return Err(body.error("ST-Consumer: unexpected output consumer fields"));
        }
        let consumer = Self {
            original_consumer: original_consumer.value(),
            head,
            value_reads,
        };
        consumer.check()?;
        Ok(consumer)
    }
}

impl ToTokens for OutputConsumer {
    fn to_tokens(&self, output: &mut TokenStream) {
        let Self {
            original_consumer,
            head,
            value_reads,
        } = self;
        output.extend(quote!(output_consumer {
            #original_consumer; head [#(#head),*]; value_reads [#(#value_reads),*];
        }));
    }
}

/// A macro path with argument tokens whose interpretation belongs to that pass.
#[derive(Clone, Debug)]
pub struct Invocation {
    pub path: syn::Path,
    pub arguments: TokenStream,
}
impl Parse for Invocation {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let path = input.parse()?;
        let arguments = if input.peek(syn::token::Paren) {
            let contents;
            parenthesized!(contents in input);
            contents.parse()?
        } else {
            TokenStream::new()
        };
        Ok(Self { path, arguments })
    }
}
impl ToTokens for Invocation {
    fn to_tokens(&self, output: &mut TokenStream) {
        let path = &self.path;
        let args = &self.arguments;
        if args.is_empty() {
            output.extend(quote!(#path));
        } else {
            output.extend(quote!(#path(#args)));
        }
    }
}

/// Remaining passes, in execution order. Each continuation consumes one entry.
#[derive(Clone, Debug, Default)]
pub struct Pipeline {
    pub passes: Vec<Invocation>,
    /// Diagnostic receiver invoked with the final checked payload, not a continuation.
    pub observer: Option<syn::Path>,
    /// Pending checked outer-consumer requirement, consumed only by selection.
    pub output_consumer: Option<OutputConsumer>,
    /// Producer-owned side tables, consumed by advice at its own invocation.
    pub planning: Option<planning::Planning>,
}
impl Parse for Pipeline {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<kw::pipeline>()?;
        let contents;
        braced!(contents in input);
        let passes = contents
            .parse_terminated(Invocation::parse, Token![,])?
            .into_iter()
            .collect();
        let observer = if input.peek(kw::observe) {
            input.parse::<kw::observe>()?;
            let receiver;
            braced!(receiver in input);
            let path = receiver.parse()?;
            if !receiver.is_empty() {
                return Err(receiver.error("expected one observer macro path"));
            }
            Some(path)
        } else {
            None
        };
        let output_consumer = OutputConsumer::parse_optional(input)?;
        let planning = if input.peek(kw::planning_tables) {
            Some(input.parse()?)
        } else {
            None
        };
        Ok(Self {
            passes,
            observer,
            output_consumer,
            planning,
        })
    }
}
impl ToTokens for Pipeline {
    fn to_tokens(&self, output: &mut TokenStream) {
        let passes = &self.passes;
        output.extend(quote!(pipeline { #(#passes),* }));
        if let Some(receiver) = &self.observer {
            output.extend(quote!(observe { #receiver }));
        }
        self.output_consumer.to_tokens(output);
        self.planning.to_tokens(output);
    }
}
impl Pipeline {
    /// Start this pipeline with unchecked tokens (surface expansion is allowed).
    /// This does not authorize recorded facts: a factful payload still requires
    /// an exact context envelope at the receiving pass (CTX-Entry).
    pub fn start(self, program: TokenStream) -> syn::Result<TokenStream> {
        self.start_with_context(program, Context::default())
    }

    fn start_with_context(
        mut self,
        program: TokenStream,
        context: Context,
    ) -> syn::Result<TokenStream> {
        if self.passes.is_empty() {
            if let Some(receiver) = self.observer {
                return Ok(quote!(#receiver! { #program }));
            }
            return Err(syn::Error::new_spanned(
                program,
                "pipeline requires a final printer",
            ));
        }
        let next = self.passes.remove(0);
        let path = next.path;
        let args = next.arguments;
        let context = if context.is_empty() {
            TokenStream::new()
        } else {
            quote!(context { #context };)
        };
        Ok(if args.is_empty() {
            quote!(#path! { #context #self ; #program })
        } else {
            quote!(#path! { arguments { #args }; #context #self ; #program })
        })
    }
}

struct Input<L> {
    args: TokenStream,
    context: Option<Context>,
    pipeline: Pipeline,
    program: L,
}
impl<L: Parse> Parse for Input<L> {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let args = if input.peek(kw::arguments) {
            input.parse::<kw::arguments>()?;
            let contents;
            braced!(contents in input);
            let tokens = contents.parse()?;
            input.parse::<Token![;]>()?;
            tokens
        } else {
            TokenStream::new()
        };
        let context = if input.peek(kw::context) {
            input.parse::<kw::context>()?;
            let contents;
            braced!(contents in input);
            let context = contents.parse()?;
            input.parse::<Token![;]>()?;
            Some(context)
        } else {
            None
        };
        let pipeline = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Self {
            args,
            context,
            pipeline,
            program: input.parse()?,
        })
    }
}

/// Parse In, check its contract, run f, check Out, then invoke the next pass.
/// Arguments are opaque to this crate; a pass records their meaning in its IR.
/// Formal rule ST-Next: Parse and transform a payload, then emit the selected next macro invocation.
/// Formal rule ST-Context: Expand the pass invocation in its enclosing Rust context.
pub fn pass<In: Language, Out: Language>(
    input: TokenStream,
    f: impl FnOnce(&In, TokenStream) -> syn::Result<Out>,
) -> TokenStream {
    run(
        input,
        |_| Ok(Context::default()),
        false,
        |source, args, _, _| f(source, args),
        |_, _| Ok(()),
    )
}

/// Run a producer with side tables consumed by later planning advice.
pub fn pass_with_planning<In: Language, Out: Language>(
    input: TokenStream,
    f: impl FnOnce(&In, TokenStream, &mut Option<planning::Planning>) -> syn::Result<Out>,
) -> TokenStream {
    run(
        input,
        |_| Ok(Context::default()),
        false,
        |source, args, _, planning| f(source, args, planning),
        |_, _| Ok(()),
    )
}

/// Run a rewrite with producer-owned side tables; never inspect future passes.
pub fn rewrite_with_planning<L: Language>(
    input: TokenStream,
    f: impl FnOnce(&L, TokenStream, Option<&planning::Planning>) -> syn::Result<L>,
) -> TokenStream {
    run(
        input,
        |_| Ok(Context::default()),
        false,
        |source, args, _, planning| f(source, args, planning.as_ref()),
        L::check_rewrite,
    )
}

/// Introduce facts named by a lower/select argument packet into a fact-free source.
///
/// Unlike [`pass`], this entry point may introduce facts, but every authorized
/// fact must be recorded in the target. Already-factful sources require an exact
/// context envelope, even when arguments name the same facts, and packets cannot
/// add facts to those sources. The argument parser is supplied by the lower/select
/// implementation, so ordinary pass packets stay opaque.
/// Formal rule CTX-Entry: Admit recorded restricted facts only with an exact context envelope.
pub fn pass_with_context<In: Language, Out: Language>(
    input: TokenStream,
    authorize: impl FnOnce(TokenStream) -> syn::Result<Context>,
    f: impl FnOnce(&In, TokenStream) -> syn::Result<Out>,
) -> TokenStream {
    run(
        input,
        authorize,
        false,
        |source, args, _, _| f(source, args),
        |_, _| Ok(()),
    )
}

/// Bind a pending outer-consumer requirement into the selected target exactly
/// once. This does not introduce a canonical-consumer or host-set fact.
pub fn pass_with_output_consumer<In: Language, Out: Language>(
    input: TokenStream,
    authorize: impl FnOnce(TokenStream) -> syn::Result<Context>,
    f: impl FnOnce(&In, TokenStream, Option<&OutputConsumer>) -> syn::Result<Out>,
) -> TokenStream {
    run(
        input,
        authorize,
        true,
        |source, args, consumer, _| f(source, args, consumer),
        |_, _| Ok(()),
    )
}

/// Run an L → L pass and the language's exported correspondence check.
pub fn rewrite<L: Language>(
    input: TokenStream,
    f: impl FnOnce(&L, TokenStream) -> syn::Result<L>,
) -> TokenStream {
    run(
        input,
        |_| Ok(Context::default()),
        false,
        |source, args, _, _| f(source, args),
        L::check_rewrite,
    )
}

/// Delegate an invocation's checked packet to a target-owned macro path.
///
/// The sole argument is the destination macro. The remaining context envelope,
/// pipeline and program are forwarded verbatim: delegation cannot manufacture
/// authorization or replace the destination's source and rewrite checks.
pub fn delegate(input: TokenStream) -> TokenStream {
    use syn::parse::Parser;
    let parser = |input: ParseStream<'_>| -> syn::Result<TokenStream> {
        input.parse::<kw::arguments>()?;
        let arguments;
        braced!(arguments in input);
        let target: syn::Path = arguments.parse()?;
        if !arguments.is_empty() {
            return Err(arguments.error("expected a target planner macro path"));
        }
        input.parse::<Token![;]>()?;
        let packet: TokenStream = input.parse()?;
        Ok(quote!(#target! { #packet }))
    };
    parser.parse2(input).unwrap_or_else(error_expression)
}

// A checked pass is expanded in expression position. Combined checker/candidate
// failures must remain one diagnostic expression, not adjacent macro invocations
// that Rust would parse as malformed expression syntax.
fn error_expression(errors: syn::Error) -> TokenStream {
    use std::fmt::Write;

    let span = errors.span();
    let mut message = String::new();
    for error in errors {
        if !message.is_empty() {
            message.push('\n');
        }
        write!(&mut message, "{error}").unwrap();
    }
    let diagnostic = syn::Error::new(span, message).into_compile_error();
    quote!({ #diagnostic })
}

/// Formal rule ST-Observe: Invoke a diagnostic receiver only after checking the selected prefix's result.
fn run<In: Language, Out: Language>(
    input: TokenStream,
    authorize: impl FnOnce(TokenStream) -> syn::Result<Context>,
    bind_consumer: bool,
    f: impl FnOnce(
        &In,
        TokenStream,
        Option<&OutputConsumer>,
        &mut Option<planning::Planning>,
    ) -> syn::Result<Out>,
    correspondence: impl FnOnce(&In, &Out) -> syn::Result<()>,
) -> TokenStream {
    let result = (|| {
        let mut input: Input<In> = syn::parse2(input)?;
        let source_context = input.program.context();
        if input
            .context
            .as_ref()
            .is_some_and(|context| context != &source_context)
        {
            return Err(syn::Error::new_spanned(
                &input.program,
                "CTX-Entry: continuation context must exactly match the source's recorded facts",
            ));
        }
        if !source_context.is_empty() && input.context.is_none() {
            return Err(syn::Error::new_spanned(
                &input.program,
                "CTX-Entry: recorded context facts require an explicit exact context envelope",
            ));
        }
        let authorized = authorize(input.args.clone())?;
        if !source_context.is_empty() && !authorized.is_subset(&source_context) {
            return Err(syn::Error::new_spanned(
                &input.program,
                "CTX-Entry: lower/select argument packets may introduce facts only into a fact-free source",
            ));
        }
        input.program.check()?;
        let consumer = if bind_consumer {
            input.pipeline.output_consumer.take()
        } else {
            None
        };
        let target = f(
            &input.program,
            input.args,
            consumer.as_ref(),
            &mut input.pipeline.planning,
        )?;
        if bind_consumer {
            if input.program.output_consumer().is_some()
                || target.output_consumer() != consumer.as_ref()
            {
                return Err(syn::Error::new_spanned(
                    &target,
                    "ST-Consumer: selection must bind exactly the original consumer requirement",
                ));
            }
        } else if target.output_consumer().is_some()
            && target.output_consumer() != input.program.output_consumer()
        {
            return Err(syn::Error::new_spanned(
                &target,
                "ST-Consumer: only selection may bind original consumer requirements",
            ));
        }
        if Out::terminal() && input.pipeline.output_consumer.is_some() {
            return Err(syn::Error::new_spanned(
                &target,
                "ST-Consumer: output requirement must be bound before the terminal",
            ));
        }
        target.check()?;
        correspondence(&input.program, &target)?;
        let target_context = target.context();
        let mut allowed = source_context;
        allowed.extend(&authorized);
        if !target_context.is_subset(&allowed) {
            return Err(syn::Error::new_spanned(
                &target,
                "CTX-Entry: only lower/select argument packets may introduce context facts",
            ));
        }
        if !authorized.is_subset(&target_context) {
            return Err(syn::Error::new_spanned(
                &target,
                "CTX-Entry: lower/select must record every authorized context fact",
            ));
        }
        if input.pipeline.passes.is_empty() {
            if let Some(receiver) = input.pipeline.observer {
                let target = target.program_tokens();
                Ok(quote!(#receiver! { #target }))
            } else if Out::terminal() {
                Ok(target.to_token_stream())
            } else {
                Err(syn::Error::new_spanned(
                    target,
                    "pipeline ended before its Rust printer",
                ))
            }
        } else if Out::terminal() {
            Err(syn::Error::new_spanned(
                target,
                "Rust printer must be the final pass",
            ))
        } else {
            input
                .pipeline
                .start_with_context(target.to_token_stream(), target_context)
        }
    })();
    result.unwrap_or_else(error_expression)
}
