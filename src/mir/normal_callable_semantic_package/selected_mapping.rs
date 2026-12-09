//! Exact selected-key to private semantic-batch-slot co-seal.

use std::{cell::OnceCell, collections::BTreeSet};

use crate::mir::builder::{
    SelectedCallableConsumptionRoleV1, SelectedNormalCallableKeyV1,
    VerifiedSourceBackedSameModuleCallableCatalogV1,
};
use crate::mir::callable_semantic_batch::{VerifiedResolvedCallableSemanticBatchV1, VerifiedResolvedCallableSemanticDeclarationRefV1};
use crate::parser::CallableDeclarationIdentityV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mir) enum SelectedCallableBatchMapIssueV1 {
    MissingBatchRow,
    DuplicateBatchIdentity,
    DuplicateBatchSlot,
}

#[derive(Debug)]
struct SelectedCallableBatchMapRowV1 {
    key: SelectedNormalCallableKeyV1,
    batch_slot: u32,
    identity: CallableDeclarationIdentityV1,
    role: SelectedCallableConsumptionRoleV1,
    direct_result: OnceCell<DirectResultExitsV1>,
}

/// Shape of the original value exits, independent of class and ownership.
#[derive(Debug, Default)]
pub(super) struct DirectResultExitsV1 {
    pub(super) nullable: bool,
    pub(super) construction: Option<Box<str>>,
}

impl DirectResultExitsV1 {
    fn issue(batch: &VerifiedResolvedCallableSemanticBatchV1, slot: u32) -> Self {
        let Some(declaration) = batch.declarations().find(|row| row.batch_slot() == slot) else {
            return Self::default();
        };
        batch.with_lowering_input(slot, |input| {
            use crate::mir::resolved_semantics::ResolvedLiteralSourceV1;
            let Some(sites) = input.body_shape().and_then(|shape|
                super::ordinary_new_coseal::verified_value_return_sites(input, shape)) else {
                return Self::default();
            };
            let Some(first) = sites.first() else { return Self::default(); };
            let source = input.function().expression_source();
            Self {
                nullable: sites.iter().all(|site| {
                    matches!(source.literal(site), Some(ResolvedLiteralSourceV1::Null))
                        || source.construction(site).is_some()
                }),
                construction: declaration.construction_class(first).filter(|class|
                    sites.iter().all(|site| declaration.construction_class(site).as_ref() == Some(class))),
            }
        }).unwrap_or_default()
    }
}

#[derive(Debug)]
pub(super) struct VerifiedSelectedCallableBatchMapV1 {
    catalog_brand: crate::mir::builder::SameModuleCallableCatalogBrandV1,
    rows: Box<[SelectedCallableBatchMapRowV1]>,
    declared_instance_keys: Box<[hakorune_mir_defs::CanonicalSameModuleCallableKeyV1]>,
}

impl VerifiedSelectedCallableBatchMapV1 {
    pub(super) fn declared_instance_keys(&self) -> &[hakorune_mir_defs::CanonicalSameModuleCallableKeyV1] {
        &self.declared_instance_keys
    }

    /// The original catalog token retained by this same selected-map issuer.
    pub(super) fn catalog_brand(&self) -> &crate::mir::builder::SameModuleCallableCatalogBrandV1 {
        &self.catalog_brand
    }


    pub(super) fn batch_slot(&self, key: &SelectedNormalCallableKeyV1) -> Option<u32> {
        self.row_for_key(key).map(SelectedCallableBatchMapRowRefV1::batch_slot)
    }

    pub(super) fn row_for_key(
        &self,
        key: &SelectedNormalCallableKeyV1,
    ) -> Option<SelectedCallableBatchMapRowRefV1<'_>> {
        let index = self.rows.binary_search_by(|row| row.key.cmp(key)).ok()?;
        Some(SelectedCallableBatchMapRowRefV1 { row: &self.rows[index] })
    }

    pub(super) fn direct_result(
        &self, key: &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
    ) -> Option<&DirectResultExitsV1> {
        let row = self.row_for_key(&SelectedNormalCallableKeyV1::Cataloged(key.clone()))?.row;
        Some(row.direct_result.get_or_init(|| {
            DirectResultExitsV1::issue(batch, row.batch_slot)
        }))
    }

    pub(super) fn is_main_child_key(&self, key: &SelectedNormalCallableKeyV1) -> bool {
        self.rows
            .binary_search_by(|row| row.key.cmp(key))
            .ok()
            .is_some_and(|index| self.rows[index].role.is_main_static_child())
    }

    pub(super) fn dynamic_eligible_batch_slot(&self, batch_slot: u32) -> bool {
        self.rows
            .iter()
            .find(|row| row.batch_slot == batch_slot)
            .is_some_and(|row| row.role.admits_dynamic())
    }

    pub(super) fn role_for_batch_slot(
        &self,
        batch_slot: u32,
    ) -> Option<SelectedCallableConsumptionRoleV1> {
        self.rows
            .iter()
            .find(|row| row.batch_slot == batch_slot)
            .map(|row| row.role)
    }

    pub(super) fn identity_for_batch_slot(
        &self,
        batch_slot: u32,
    ) -> Option<&CallableDeclarationIdentityV1> {
        self.rows
            .iter()
            .find(|row| row.batch_slot == batch_slot)
            .map(|row| &row.identity)
    }

    pub(super) fn main_child_selection(
        &self,
        statement: u32,
        method: crate::ast::BoxMethodInventoryOrdinalV1,
    ) -> Option<(
        &SelectedNormalCallableKeyV1,
        &CallableDeclarationIdentityV1,
        SelectedCallableConsumptionRoleV1,
    )> {
        self.rows.iter().find_map(|row| {
            (row.role.main_static_child_slot() == Some((statement, method))).then_some((
                &row.key,
                &row.identity,
                row.role,
            ))
        })
    }

    pub(super) fn key_for_batch_slot(
        &self,
        batch_slot: u32,
    ) -> Option<&SelectedNormalCallableKeyV1> {
        self.rows
            .iter()
            .find(|row| row.batch_slot == batch_slot)
            .map(|row| &row.key)
    }

    pub(super) fn keys(&self) -> impl ExactSizeIterator<Item = &SelectedNormalCallableKeyV1> {
        self.rows.iter().map(|row| &row.key)
    }
}

#[derive(Clone, Copy)]
pub(super) struct SelectedCallableBatchMapRowRefV1<'a> {
    row: &'a SelectedCallableBatchMapRowV1,
}

impl SelectedCallableBatchMapRowRefV1<'_> {
    pub(super) const fn batch_slot(self) -> u32 {
        self.row.batch_slot
    }

    pub(super) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        &self.row.identity
    }

    pub(super) fn key(&self) -> &SelectedNormalCallableKeyV1 {
        &self.row.key
    }

    pub(super) const fn role(self) -> SelectedCallableConsumptionRoleV1 {
        self.row.role
    }
}

pub(super) fn issue_selected_callable_batch_map_v1(
    catalog: &VerifiedSourceBackedSameModuleCallableCatalogV1,
    declarations: &[VerifiedResolvedCallableSemanticDeclarationRefV1<'_>],
) -> Result<VerifiedSelectedCallableBatchMapV1, SelectedCallableBatchMapIssueV1> {
    let mut used_slots = BTreeSet::new();
    let mut rows = Vec::new();
    for (key, identity, role) in catalog.selected_identities() {
        let mut matches = declarations
            .iter()
            .copied()
            .filter(|row| row.same_declaration_identity(identity));
        let Some(matched) = matches.next() else {
            return Err(SelectedCallableBatchMapIssueV1::MissingBatchRow);
        };
        if matches.next().is_some() {
            return Err(SelectedCallableBatchMapIssueV1::DuplicateBatchIdentity);
        }
        let batch_slot = matched.batch_slot();
        if !used_slots.insert(batch_slot) {
            return Err(SelectedCallableBatchMapIssueV1::DuplicateBatchSlot);
        }
        rows.push(SelectedCallableBatchMapRowV1 {
            key: key.clone(),
            batch_slot,
            identity: identity.clone(),
            role,
            direct_result: OnceCell::new(),
        });
    }
    rows.sort_by(|left, right| left.key.cmp(&right.key));
    Ok(VerifiedSelectedCallableBatchMapV1 {
        catalog_brand: catalog.catalog().brand().clone(),
        rows: rows.into_boxed_slice(),
        declared_instance_keys: catalog.catalog().keys()
            .filter(|key| key.namespace() == hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod)
            .cloned().collect(),
    })
}
