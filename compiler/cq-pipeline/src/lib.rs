//! Named MiniLinq routes over the ordered [`cq_stage::Pipeline`] protocol.
//!
//! The facade accepts the named configuration below. This crate knows phase
//! names, but does not resolve macro types. Omitted single phases use caller-supplied
//! defaults; omitted pass lists are empty. Sequence targets must opt in together.
//! ```text
//! pipeline {
//!   plan = Path[(tokens)]; ix = Path; lower = Path;
//!   physical = [Path[(tokens)], ...]; select = Path;
//!   structures = [Path[(tokens)], ...]; represent = Path; stage = Path;
//!   sequence = Path; decompose = [Path[(tokens)], ...]; grade = Path; print = Path;
//!   surface = [Path[(tokens)], ...];
//! }
//! ```
//! Planning options use that same invocation argument slot, for example
//! `plan = mini_linq::passes::plan(no_reduce);` opts out of the facade's
//! default PartialReducer semijoin reduction without adding a phase-level setting.
//! Sequence decomposition planning uses `decompose = [authored_advice(...),
//! mini_linq::passes::plan(target::plan)];`. The target-owned planner macro
//! obtains its machine and catalog; shared protocol crates never import targets.
//! Advice executes in list order, so authored grades, tiles and output decisions
//! precede planning. `grade` then validates the completed target placement.
//! Surface passes receive raw CQ tokens before the CQ contract. They expand
//! authored `name!{...}` clauses. The planner then parses and checks CQ.
//!
//! Physical records `pipe`, `let`, `exists`, `canon`, `probe first` or
//! `probe min_driven`, `merge`, `semi eager` or `semi lazy`, `point`, and `range`.
//! Structures records built Rust types and levels, each host read's fallback
//! type, and each canonical boundary's dedup type, including computed heads.
//! A printer consumes these decisions through the checked pass queue.
//!
//! ```text
//! structures { providers { hash_index = ::cq_storage::HashIndex<'_, _, _> { reads [exact, membership], supports [keys], build typed, join_filter }; keyset = ::cq_storage::dispatch::KeySet<_> { reads [membership], build typed }; host_scan = ::core::iter::Map<_, _> { reads [], build typed }; sort = ::cq_storage::dedup::Sort { reads [distinct], build inferred, shared }; vec = ::std::vec::Vec<_> { reads [], build typed, accounting rows }; }
//!   result = @hash_index as ::cq_storage::HashIndex<'_, _, _> [key];
//!   host_result host result(reader) = @keyset as ::cq_storage::dispatch::KeySet<_> [key];
//!   host_result host scan = @host_scan as ::core::iter::Map<_, _> [];
//!   result rows = @sort as ::cq_storage::dedup::Sort; result canon = rows;
//!   returned head = @sort as ::cq_storage::dedup::Sort;
//!   retained rows = @vec as ::std::vec::Vec<_>;
//! }
//! ```
//! Host fallbacks are recorded per reader/key, including the initial scan of
//! retained host renames. `candidates`/`membership` record supplemental min-driven
//! intersection reads. Lazy membership selects `KeySet<_, false>` by default;
//! `exists` retains unit rows in `::cq_storage::Exists`, consuming the full input.
//!
//! Rewrite checks are exported by the languages: Physical preserves RA′ erasure
//! and admissible demand supplies; Structures preserves Physical and discharges
//! every read and boundary. RA′ compares relational facts and opaque total Rust
//! payloads with their free-variable bindings. VO preserves CQ, valuation erasure,
//! existing reductions and dependency coverage. IX preserves RA′. Contracted CQ rewrites are identity;
//! surface expansions operate on raw tokens before that boundary. Known invalid
//! standard representations fail contracts; rustc checks arbitrary user types
//! against the generated Build, read and dedup obligations.
//!

use cq_stage::{Invocation, Pipeline};
use syn::parse::{Parse, ParseStream};
use syn::{Token, braced};

mod kw {
    syn::custom_keyword!(pipeline);
}

/// Selectable outputs of the resolved facade queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Cq,
    Vo,
    RelationalPlan,
    IndexRequirements,
    Physical,
    Structures,
    Represent,
    Stage,
    Sequence,
    Decompose,
    Grade,
    Rust,
}

impl Parse for Boundary {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let name: syn::Ident = input.parse()?;
        match name.to_string().as_str() {
            "cq" => Ok(Self::Cq),
            "vo" => Ok(Self::Vo),
            "relational_plan" => Ok(Self::RelationalPlan),
            "index_requirements" => Ok(Self::IndexRequirements),
            "physical" => Ok(Self::Physical),
            "structures" => Ok(Self::Structures),
            "represent" => Ok(Self::Represent),
            "stage" => Ok(Self::Stage),
            "sequence" => Ok(Self::Sequence),
            "decompose" => Ok(Self::Decompose),
            "grade" => Ok(Self::Grade),
            "final_rust" => Ok(Self::Rust),
            _ => Err(syn::Error::new_spanned(
                name,
                "unknown observation boundary",
            )),
        }
    }
}

/// Declared input language of a configured terminal. Macro spelling is opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintInput {
    Structures,
    Sequence,
}

/// Named phases. Missing single passes inherit from the caller’s defaults.
#[derive(Clone, Debug, Default)]
pub struct Configuration {
    pub plan: Option<Invocation>,
    pub ix: Option<Invocation>,
    pub lower: Option<Invocation>,
    pub physical: Vec<Invocation>,
    pub select: Option<Invocation>,
    pub structures: Vec<Invocation>,
    pub represent: Option<Invocation>,
    pub stage: Option<Invocation>,
    pub sequence: Option<Invocation>,
    pub decompose: Vec<Invocation>,
    pub grade: Option<Invocation>,
    pub print: Option<Invocation>,
    pub print_input: Option<PrintInput>,
    pub surface: Vec<Invocation>,
}
/// Print the named program, not a resolved queue: the owning roles must
/// survive replay even if an extension renames or inserts invocations.
impl quote::ToTokens for Configuration {
    fn to_tokens(&self, out: &mut proc_macro2::TokenStream) {
        use quote::quote;
        let mut body = proc_macro2::TokenStream::new();
        macro_rules! phase {
             ($field:ident) => {
                 if let Some(value) = &self.$field {
                     body.extend(quote!($field = #value;));
                 }
             };
             ([$field:ident]) => {
                 if !self.$field.is_empty() {
                     let values = &self.$field;
                     body.extend(quote!($field = [#(#values),*];));
                 }
             };
         }
        phase!([surface]);
        phase!(plan);
        phase!(ix);
        phase!(lower);
        phase!([physical]);
        phase!(select);
        phase!([structures]);
        phase!(represent);
        phase!(stage);
        phase!(sequence);
        phase!([decompose]);
        phase!(grade);
        if let Some(language) = self.print_input {
            body.extend(match language {
                PrintInput::Structures => quote!(print_input = structures;),
                PrintInput::Sequence => quote!(print_input = sequence;),
            });
        }
        phase!(print);
        out.extend(quote!(pipeline { #body }));
    }
}
impl Parse for Configuration {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<kw::pipeline>()?;
        let contents;
        braced!(contents in input);
        let mut config = Self::default();
        let mut seen = std::collections::BTreeSet::new();
        while !contents.is_empty() {
            let name: syn::Ident = contents.parse()?;
            if !seen.insert(name.to_string()) {
                return Err(syn::Error::new_spanned(name, "duplicate pipeline phase"));
            }
            contents.parse::<Token![=]>()?;
            match name.to_string().as_str() {
                "plan" => config.plan = Some(contents.parse()?),
                "ix" => config.ix = Some(contents.parse()?),
                "lower" => config.lower = Some(contents.parse()?),
                "select" => config.select = Some(contents.parse()?),
                "represent" => config.represent = Some(contents.parse()?),
                "stage" => config.stage = Some(contents.parse()?),
                "sequence" => config.sequence = Some(contents.parse()?),
                "grade" => config.grade = Some(contents.parse()?),
                "print" => config.print = Some(contents.parse()?),
                "print_input" => {
                    let language: syn::Ident = contents.parse()?;
                    config.print_input = Some(match language.to_string().as_str() {
                        "structures" => PrintInput::Structures,
                        "sequence" => PrintInput::Sequence,
                        _ => {
                            return Err(syn::Error::new_spanned(
                                language,
                                "expected structures or sequence",
                            ));
                        }
                    });
                }
                "physical" | "structures" | "surface" | "decompose" => {
                    let list;
                    syn::bracketed!(list in contents);
                    let entries = list
                        .parse_terminated(Invocation::parse, Token![,])?
                        .into_iter()
                        .collect();
                    match name.to_string().as_str() {
                        "physical" => config.physical = entries,
                        "structures" => config.structures = entries,
                        "decompose" => config.decompose = entries,
                        _ => config.surface = entries,
                    }
                }
                _ => return Err(syn::Error::new_spanned(name, "unknown pipeline phase")),
            }
            contents.parse::<Token![;]>()?;
        }
        Ok(config)
    }
}
impl Configuration {
    pub fn resolve(self, defaults: Self) -> syn::Result<Pipeline> {
        self.resolve_prefix(defaults, None)
    }

    /// Resolve the ordinary queue, retaining exactly its requested prefix.
    pub fn resolve_observed(
        self,
        defaults: Self,
        boundary: Boundary,
        receiver: syn::Path,
    ) -> syn::Result<Pipeline> {
        self.resolve_prefix(defaults, Some((boundary, receiver)))
    }

    /// Complete Sequence programs start at decomposition. Here `plan` is a
    /// Sequence planner, not the relational planner used by CQ entry.
    pub fn resolve_sequence(
        self,
        defaults: Self,
        observation: Option<(Boundary, syn::Path)>,
    ) -> syn::Result<Pipeline> {
        if self.ix.is_some()
            || self.lower.is_some()
            || !self.physical.is_empty()
            || self.select.is_some()
            || !self.structures.is_empty()
            || self.represent.is_some()
            || self.stage.is_some()
            || self.sequence.is_some()
            || !self.surface.is_empty()
        {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "complete Sequence input accepts only plan, decompose, grade and print phases",
            ));
        }
        let mut passes = self.decompose;
        let missing =
            || syn::Error::new(proc_macro2::Span::call_site(), "missing pipeline default");
        passes.push(self.plan.or(defaults.plan).ok_or_else(missing)?);
        let decomposed = passes.len();
        passes.push(self.grade.or(defaults.grade).ok_or_else(missing)?);
        let graded = passes.len();
        passes.push(self.print.or(defaults.print).ok_or_else(missing)?);
        let observer = if let Some((boundary, receiver)) = observation {
            let cutoff = match boundary {
                Boundary::Sequence => 0,
                Boundary::Decompose => decomposed,
                Boundary::Grade => graded,
                Boundary::Rust => passes.len(),
                _ => {
                    return Err(syn::Error::new_spanned(
                        receiver,
                        "boundary precedes complete Sequence input",
                    ));
                }
            };
            passes.truncate(cutoff);
            Some(receiver)
        } else {
            None
        };
        Ok(Pipeline {
            passes,
            observer,
            ..Pipeline::default()
        })
    }

    /// Formal rule ST-Endpoint: Terminal routing consumes the declared input language, never the macro path.
    fn resolve_prefix(
        self,
        defaults: Self,
        observation: Option<(Boundary, syn::Path)>,
    ) -> syn::Result<Pipeline> {
        let explicit_sequence =
            self.sequence.is_some() || self.grade.is_some() || !self.decompose.is_empty();
        let authored_advice = self.plan.is_some()
            || !self.physical.is_empty()
            || self.select.is_some()
            || !self.structures.is_empty()
            || self.represent.is_some()
            || self.stage.is_some();
        let explicit_print = self.print.is_some();
        let endpoint = self.print_input.or(defaults.print_input);
        let structures_terminal = endpoint == Some(PrintInput::Structures);
        if structures_terminal && explicit_sequence {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "Structures-consuming print cannot follow Sequence phases",
            ));
        }
        let default_sequence_target =
            !structures_terminal && defaults.sequence.is_some() && defaults.grade.is_some();
        let sequence = self.sequence.or_else(|| {
            (!structures_terminal)
                .then_some(defaults.sequence)
                .flatten()
        });
        let grade = self
            .grade
            .or_else(|| (!structures_terminal).then_some(defaults.grade).flatten());
        let sequence_target = sequence.is_some()
            || grade.is_some()
            || !self.decompose.is_empty()
            || endpoint == Some(PrintInput::Sequence);
        let print = self.print.or(defaults.print);
        if sequence_target
            && (sequence.is_none()
                || grade.is_none()
                || (!explicit_print && !default_sequence_target))
        {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "sequence, grade and a Sequence-consuming print must be selected together",
            ));
        }
        let mut passes = self.surface;
        let mut cutoff = None;
        let mut record = |boundary, length| {
            if observation
                .as_ref()
                .is_some_and(|(selected, _)| *selected == boundary)
            {
                cutoff = Some(length);
            }
        };
        record(Boundary::Cq, passes.len());
        let missing =
            || syn::Error::new(proc_macro2::Span::call_site(), "missing pipeline default");
        passes.push(self.plan.or(defaults.plan).ok_or_else(missing)?);
        record(Boundary::RelationalPlan, passes.len());
        passes.push(self.ix.or(defaults.ix).ok_or_else(missing)?);
        record(Boundary::IndexRequirements, passes.len());
        passes.push(self.lower.or(defaults.lower).ok_or_else(missing)?);
        passes.extend(self.physical);
        record(Boundary::Physical, passes.len());
        passes.push(self.select.or(defaults.select).ok_or_else(missing)?);
        passes.extend(self.structures);
        record(Boundary::Structures, passes.len());
        passes.push(self.represent.or(defaults.represent).ok_or_else(missing)?);
        record(Boundary::Represent, passes.len());
        passes.push(self.stage.or(defaults.stage).ok_or_else(missing)?);
        record(Boundary::Stage, passes.len());
        passes.extend(sequence);
        if sequence_target {
            record(Boundary::Sequence, passes.len());
        }
        if !explicit_sequence && !authored_advice && sequence_target {
            passes.extend(defaults.decompose);
        } else {
            passes.extend(self.decompose);
        }
        if sequence_target {
            record(Boundary::Decompose, passes.len());
        }
        passes.extend(grade);
        if sequence_target {
            record(Boundary::Grade, passes.len());
        }
        passes.push(print.ok_or_else(missing)?);
        record(Boundary::Rust, passes.len());
        let observer = if let Some((_, receiver)) = observation {
            let cutoff = cutoff.ok_or_else(|| {
                syn::Error::new_spanned(
                    &receiver,
                    "observation boundary is absent from the configured pipeline",
                )
            })?;
            passes.truncate(cutoff);
            Some(receiver)
        } else {
            None
        };
        Ok(Pipeline {
            passes,
            observer,
            ..Pipeline::default()
        })
    }
}
