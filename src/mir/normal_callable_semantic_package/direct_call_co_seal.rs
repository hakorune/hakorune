//! Private source/target co-seal validation for the normal semantic package.
//!
//! This module owns only the existing validation helper. It issues no semantic
//! product and does not create a second direct-call authority.

use std::collections::BTreeMap;

use crate::mir::builder::{
    CanonicalSameModuleCallableKeyV1, SameModuleCallableNamespaceV1, SelectedNormalCallableKeyV1,
    VerifiedSourceBackedSameModuleCallableCatalogV1,
};
use crate::mir::callable_semantic_batch::{
    ResolvedCallableDeclarationModeV1, ResolvedCallableSemanticBatchIssueV1,
    VerifiedResolvedCallableSemanticBatchV1,
};
use crate::mir::resolved_semantics::FunctionOwnerIdV1;

use super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1;

/// Validate the expected Cataloged owner/site/provenance relation against the
/// resolver-issued source-unit index. Actual raw lineage remains a later
/// Builder boundary; an observation without an exact target/header still
/// fails closed at this package gate.
pub(super) fn validate_cataloged_source_co_seal_v1(
    catalog: &VerifiedSourceBackedSameModuleCallableCatalogV1,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
) -> Result<BTreeMap<FunctionOwnerIdV1, CanonicalSameModuleCallableKeyV1>, ResolvedCallableSemanticBatchIssueV1> {
    let declaration_catalog = catalog.catalog();
    if !declaration_catalog
        .brand()
        .is_same(declaration_catalog.selected_source_inventory().brand())
        || !declaration_catalog.brand().is_same(selected.catalog_brand())
    {
        return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
    }

    let mut omitted_callers = BTreeMap::new();
    let app_main_identity = declaration_catalog
        .source_backed_app_main()
        .map(|main| main.parser_identity());
    for declaration in batch.declarations() {
        if app_main_identity.is_some_and(|identity| declaration.identity().same_as(identity)) {
            // App Main has no selected catalog row.  Its exact owner/forest
            // relation is validated by the dedicated pre-install gate below.
            continue;
        }
        let slot = declaration.batch_slot();
        if let Some(omitted) =
            catalog.omitted_closed_app_static_for_identity(declaration.identity())
        {
            if omitted.namespace() != SameModuleCallableNamespaceV1::StaticBoxMethod
                || declaration_catalog.declaration(omitted).is_none()
                || selected.key_for_batch_slot(slot).is_some()
                || declaration.mode() != ResolvedCallableDeclarationModeV1::StaticBoxMethod
                || declaration.parameter_count() != omitted.arity()
                || omitted_callers.insert(declaration.owner(), omitted.clone()).is_some()
            {
                return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
            }
            continue;
        }
        let Some(key) = selected.key_for_batch_slot(slot) else {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        };
        let Some(identity) = selected.identity_for_batch_slot(slot) else {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        };
        let Some((catalog_key, catalog_identity, _role)) = catalog
            .selected_identities()
            .find(|(candidate, _, _)| **candidate == *key)
        else {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        };
        if !identity.same_as(catalog_identity)
            || !declaration.same_declaration_identity(catalog_identity)
        {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        }

        let Some(_source_site) = declaration_catalog
            .selected_source_inventory()
            .site(catalog_key)
        else {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        };
        let Some(catalog_key) = (match key {
            SelectedNormalCallableKeyV1::Cataloged(key)
                if key.namespace() == SameModuleCallableNamespaceV1::StaticBoxMethod =>
            {
                Some(key)
            }
            _ => None,
        }) else {
            continue;
        };
        let Some(declaration_row) = declaration_catalog.declaration(catalog_key) else {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        };
        let expected_parameter_count =
            u32::try_from(declaration_row.params().len()).unwrap_or(u32::MAX);
        if catalog_key.arity() != expected_parameter_count
            || declaration.parameter_count() != expected_parameter_count
        {
            return Err(ResolvedCallableSemanticBatchIssueV1::UnissuedDirectCallObservation);
        }

    }
    Ok(omitted_callers)
}
