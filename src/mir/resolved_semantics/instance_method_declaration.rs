//! Resolver-owned nominal Box identity for declared instance methods.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_RESOLVER_CATALOG_BRAND: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ResolverCatalogBrandV1(u64);

impl ResolverCatalogBrandV1 {
    fn issue() -> Result<Self, ResolverNominalTypeEnvironmentIssueV1> {
        let value = NEXT_RESOLVER_CATALOG_BRAND
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1)
            })
            .map_err(|_| ResolverNominalTypeEnvironmentIssueV1::BrandExhausted)?;
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ResolverNominalBoxTypeIdV1 {
    brand: ResolverCatalogBrandV1,
    slot: u32,
}

impl ResolverNominalBoxTypeIdV1 {
    pub(crate) const fn brand(self) -> ResolverCatalogBrandV1 {
        self.brand
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolverNominalBoxDeclarationInputV1 {
    source_statement_ordinal: u32,
    source_name: Box<str>,
}

impl ResolverNominalBoxDeclarationInputV1 {
    pub(crate) fn new(source_statement_ordinal: u32, source_name: impl Into<Box<str>>) -> Self {
        Self {
            source_statement_ordinal,
            source_name: source_name.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolverNominalTypeEnvironmentIssueV1 {
    BrandExhausted,
    DuplicateSourceStatement { statement_ordinal: u32 },
    DuplicateSourceName { name: Box<str> },
}

#[derive(Debug)]
pub(crate) struct ResolverNominalTypeEnvironmentV1 {
    declarations: BTreeMap<u32, ResolverNominalBoxDeclarationV1>,
}

#[derive(Debug)]
struct ResolverNominalBoxDeclarationV1 {
    source_name: Box<str>,
    type_id: ResolverNominalBoxTypeIdV1,
}

impl ResolverNominalTypeEnvironmentV1 {
    pub(crate) fn issue(
        inputs: impl IntoIterator<Item = ResolverNominalBoxDeclarationInputV1>,
    ) -> Result<Self, ResolverNominalTypeEnvironmentIssueV1> {
        let brand = ResolverCatalogBrandV1::issue()?;
        let mut declarations = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (slot, input) in inputs.into_iter().enumerate() {
            if declarations.contains_key(&input.source_statement_ordinal) {
                return Err(
                    ResolverNominalTypeEnvironmentIssueV1::DuplicateSourceStatement {
                        statement_ordinal: input.source_statement_ordinal,
                    },
                );
            }
            if names
                .insert(input.source_name.clone(), input.source_statement_ordinal)
                .is_some()
            {
                return Err(ResolverNominalTypeEnvironmentIssueV1::DuplicateSourceName {
                    name: input.source_name,
                });
            }
            let slot = u32::try_from(slot)
                .map_err(|_| ResolverNominalTypeEnvironmentIssueV1::BrandExhausted)?;
            let type_id = ResolverNominalBoxTypeIdV1 { brand, slot };
            declarations.insert(
                input.source_statement_ordinal,
                ResolverNominalBoxDeclarationV1 {
                    source_name: input.source_name,
                    type_id,
                },
            );
        }
        Ok(Self { declarations })
    }

    pub(crate) fn source_declaration(
        &self,
        statement_ordinal: u32,
    ) -> Option<(&str, ResolverNominalBoxTypeIdV1)> {
        self.declarations
            .get(&statement_ordinal)
            .map(|declaration| (declaration.source_name.as_ref(), declaration.type_id))
    }
}

#[cfg(test)]
#[path = "instance_method_declaration_tests.rs"]
mod tests;
