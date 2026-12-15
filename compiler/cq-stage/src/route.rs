//! Open, first-order compiler paths. Ports are the extension's Rust types,
//! including complete annotation stacks, not names in a central registry.
//! `O` names the observation a closing context demands (e.g. canonical rows
//! rather than just support). A declaration is a *trusted signature* of a
//! macro, not a proof of its implementation. The selected queue still enters
//! each actual macro's language and correspondence checks.
use crate::{Invocation, Language, Pipeline};
use std::marker::PhantomData;

/// Incompatible carriers cannot be sequenced, including after a choice:
///
/// ```compile_fail
/// use cq_stage::route::Route;
/// let q = Route::<proc_macro2::TokenStream, proc_macro2::TokenStream, ()>::id();
/// let r = Route::<syn::Expr, syn::Expr, ()>::id();
/// q.then(r);
/// ```
///
/// A finite path from `A` to `B` preserving `O`. Neither a common result
/// language nor equal prices allow a change of observation.
///
/// ```compile_fail
/// use cq_stage::route::Route;
/// struct Support;
/// struct Multiplicity;
/// let p = Route::<syn::Expr, syn::Expr, Support>::id();
/// let q = Route::<syn::Expr, syn::Expr, Multiplicity>::id();
/// p.then(q);
/// ```
pub struct Route<A: Language, B: Language, O> {
    passes: Vec<Invocation>,
    ports: PhantomData<fn(A, O) -> (B, O)>,
}

impl<A: Language, O> Route<A, A, O> {
    pub fn id() -> Self {
        Self {
            passes: Vec::new(),
            ports: PhantomData,
        }
    }
}

impl<A: Language, B: Language, O> Route<A, B, O> {
    /// Declare one edge in the composition crate, never in statistical data.
    pub fn step(pass: Invocation) -> syn::Result<Self> {
        if A::terminal() {
            return Err(syn::Error::new_spanned(
                pass,
                "cannot continue after a terminal",
            ));
        }
        Ok(Self {
            passes: vec![pass],
            ports: PhantomData,
        })
    }

    pub fn then<C: Language>(self, next: Route<B, C, O>) -> Route<A, C, O> {
        let mut passes = self.passes;
        passes.extend(next.passes);
        Route {
            passes,
            ports: PhantomData,
        }
    }

    /// Eliminate the type indices only at the existing macro protocol.
    pub fn into_passes(self) -> Vec<Invocation> {
        self.passes
    }

    /// Retain the caller's diagnostic, consumer and producer-owned tables.
    pub fn before(self, mut rest: Pipeline) -> Pipeline {
        let mut passes = self.passes;
        passes.extend(rest.passes);
        rest.passes = passes;
        rest
    }
}

/// Streaming finite choice. `P` can be a typed route, a complete fork, or a
/// dialect's own joint plan. Score *whole* alternatives when state is shared.
/// A missing price cannot establish strict improvement; ties keep the first.
/// No ranking code is run by the selected macro queue.
pub struct Choice<P, C> {
    pub plan: P,
    pub cost: Option<C>,
}

impl<A: Language, B: Language, O> Choice<Route<A, B, O>, u64> {
    /// Product of independent, additively priced choices. Resource sharing
    /// requires quoting the joint program instead. Overflow is not a cheap
    /// path, nor evidence that the compiler should reject a valid query.
    pub fn then<C: Language>(
        self,
        next: Choice<Route<B, C, O>, u64>,
    ) -> Choice<Route<A, C, O>, u64> {
        let cost = self.cost.zip(next.cost).and_then(|(a, b)| a.checked_add(b));
        Choice::new(self.plan.then(next.plan), cost)
    }
}

impl<P, C: PartialOrd> Choice<P, C> {
    pub fn new(plan: P, cost: Option<C>) -> Self {
        Self { plan, cost }
    }

    pub fn or(self, other: Self) -> Self {
        match (&self.cost, &other.cost) {
            (Some(old), Some(new)) if new < old => other,
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Path = Route<proc_macro2::TokenStream, proc_macro2::TokenStream, ()>;

    #[test]
    fn unknown_is_not_zero_and_overflow_does_not_win() {
        let price = |n| Choice::new(Path::id(), n);
        let overflow = price(Some(u64::MAX)).then(price(Some(1)));
        assert_eq!(price(Some(5)).or(overflow).cost, Some(5));
        assert_eq!(price(None).or(price(Some(1))).cost, None);
        assert_eq!(
            price(Some(5)).or(price(None)).or(price(Some(1))).cost,
            Some(1)
        );
        assert_eq!(
            price(Some(5)).or(price(None).or(price(Some(1)))).cost,
            Some(5)
        );
    }
}
