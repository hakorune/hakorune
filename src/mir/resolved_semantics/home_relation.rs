//! Home demands, branded source relations, and caller lifetime anchors.
//!
//! The core instance target resolver uses a fresh relation brand for each
//! issue.

use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_HOME_RELATION_BRAND: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct HomeRelationBrandV1(u64);

impl HomeRelationBrandV1 {
    fn issue() -> Result<Self, HomeRelationRejectV1> {
        let value = NEXT_HOME_RELATION_BRAND
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .map_err(|_| HomeRelationRejectV1::BrandExhausted)?;
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HomeDemandV1 {
    Handle,
    Home,
    Trivial,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HomeRelationRejectV1 {
    BrandExhausted,
}

#[derive(Debug)]
pub(crate) struct HomeRelationBrandIssuerV1 {
    brand: HomeRelationBrandV1,
}

impl HomeRelationBrandIssuerV1 {
    pub(crate) fn issue() -> Result<Self, HomeRelationRejectV1> {
        Ok(Self {
            brand: HomeRelationBrandV1::issue()?,
        })
    }

    pub(crate) const fn brand(&self) -> HomeRelationBrandV1 {
        self.brand
    }
}

#[cfg(test)]
#[path = "home_relation_tests.rs"]
mod tests;

/// Common caller lifetime identity only. Original reads and payload class
/// stay on their own source loans; no leaf read stands for a joined value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BorrowedLifetimeAnchorV1 {
    Entry { root: super::BindingRefV1, caller_support: crate::mir::instruction::BorrowedResultSupportV1 },
    Owned { root: super::BindingRefV1, acquisition: super::OwnedExprSiteV1 },
}
