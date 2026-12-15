use crate::{Pool, Result};
use std::{any::Any, cell::OnceCell, marker::PhantomData, sync::Arc};

/// One immutable numeric input of one `print_rounds(resident("..."))` site.
/// Keep this handle outside the evaluation loop, not outside the database's
/// lifetime. Its borrow prevents changes to the rows. Dropping it releases
/// the retained device publications; no global lookup or pointer key is used.
pub struct ResidentInput<'a, T> {
    rows: &'a [T],
    publication: OnceCell<(Arc<Pool>, Box<dyn Any>)>,
}

// The printer supplies a local type unique to each declaration. Equal Rust
// types for two layouts do not imply equal column permutations or packings.
struct Publication<Site, Layouts>(PhantomData<Site>, Layouts);

impl<'a, T> ResidentInput<'a, T> {
    pub fn new(rows: &'a [T]) -> Self {
        Self {
            rows,
            publication: OnceCell::new(),
        }
    }

    #[doc(hidden)]
    pub fn rows(&self) -> &'a [T] {
        self.rows
    }

    #[doc(hidden)]
    pub fn prepare<Site: 'static, L: 'static>(
        &self,
        pool: &Arc<Pool>,
        build: impl FnOnce() -> Result<L>,
    ) -> Result<&L> {
        if self.publication.get().is_none() {
            let value = Publication::<Site, L>(PhantomData, build()?);
            self.publication
                .set((pool.clone(), Box::new(value)))
                .map_err(|_| "recursive resident input initialization")?;
        }
        let (owner, publication) = self.publication.get().unwrap();
        if !Arc::ptr_eq(owner, pool) {
            return Err("resident input used on a different CUDA stream".into());
        }
        let value = publication
            .downcast_ref::<Publication<Site, L>>()
            .ok_or("resident input used for a different relation or program")?;
        Ok(&value.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_does_not_publish_and_replay_cannot_rebind_the_site() -> Result<()> {
        struct First;
        struct Other;
        let pool = crate::thread_pool()?;
        let input = ResidentInput::new(&[(1u32, 2u32)]);
        assert!(input
            .prepare::<First, usize>(&pool, || Err("interrupted".into()))
            .is_err());
        let first = input.prepare::<First, _>(&pool, || Ok(Box::new(42u32)))?;
        let again = input.prepare::<First, Box<u32>>(&pool, || panic!("unexpected rebuild"))?;
        assert!(std::ptr::eq(first, again));
        assert!(input
            .prepare::<Other, _>(&pool, || Ok(Box::new(5u32)))
            .is_err());
        Ok(())
    }
}
