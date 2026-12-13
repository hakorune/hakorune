//! Sole ordinary-New source claim preparation, before Home-prefix verification.
//! Selected callables and the original AppMain loan share one result draft/fixpoint.
use super::*;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::container_field_uses::MapFieldPayloadLoansV1;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::BorrowedAppMainSourceLoanV1;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn prepare_source_claims<'a>(
    batch: &'a VerifiedResolvedCallableSemanticBatchV1,
    selected: &'a VerifiedSelectedCallableBatchMapV1,
    app_main: Option<&BorrowedAppMainSourceLoanV1<'_>>,
    instance_constructors: &'a VerifiedInstanceConstructorSemanticBatchV1,
    parameter_contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    field_writers: Rc<field_write_claim::OriginalFieldWriterInventoryV1>,
    entry_home: Option<&crate::mir::resolved_semantics::VerifiedInstanceEntryHomeCatalogV1>,
) -> Result<
    (
        field_write_claim::OrdinaryNewFieldWriteClaimsV1,
        field_write_claim::OwnedFieldResidencesV1,
        result_class_claim::OrdinaryNewResultClassClaimsV1,
        BTreeMap<hakorune_mir_defs::CanonicalObjectIdV1, Option<Box<[OwnedFieldChildV1]>>>,
        MapFieldPayloadLoansV1<'a>,
    ),
    OrdinaryNewCoSealIssueV1,
> {
    // Writer observation was sealed once before constructor finalization.
    // Result-class claims retain their original AppMain/source checks here.
    let mut result_class_draft = result_class_claim::OrdinaryNewResultClassClaimDraftV1::new();
    for declaration in batch.declarations() {
        let main = app_main.filter(|main| main.batch_slot() == declaration.batch_slot());
        let source_key = if let Some(main) = main {
            if !main.matches_function(
                declaration.owner(),
                declaration.batch_slot(),
                main.catalog_key(),
            ) {
                return Err(OrdinaryNewCoSealIssueV1::AppMainIdentityMissing);
            }
            Some(main.catalog_key().clone())
        } else {
            selected
                .keys()
                .filter_map(|selected_key| {
                    let SelectedNormalCallableKeyV1::Cataloged(key) = selected_key else {
                        return None;
                    };
                    (selected.batch_slot(selected_key) == Some(declaration.batch_slot()))
                        .then(|| key.clone())
                })
                .next()
        };
        batch
            .with_lowering_input(declaration.batch_slot(), |input| {
                if let Some(key) = &source_key {
                    if main.is_some_and(|main| {
                        !main.matches_function(input.owner(), declaration.batch_slot(), key)
                    }) {
                        return Err(OrdinaryNewCoSealIssueV1::AppMainIdentityMissing);
                    }
                    result_class_draft.observe_function(input, key, declaration);
                }
                Ok(())
            })
            .map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)??;
    }
    let payloads = MapFieldPayloadLoansV1::new(
        batch, selected, instance_constructors, Rc::clone(&field_writers),
    );
    let (field_write_claims, field_residences) =
        field_writers.project_claims(batch.ordinary_box_coverage(), instance_constructors);
    // A provider `new` mints no `local`-bound claim, so its child's
    // owned-field inventory would never reach the ledger through a claim.
    // Seal it here against the same residences; unproven children stay
    // explicitly unadmitted for every cleanup consumer.
    let mut owned_field_children = BTreeMap::new();
    seal_provider_owned_children_v1(
        batch,
        instance_constructors,
        &field_residences,
        &mut owned_field_children,
    )?;
    let mut callable_result_classes = result_class_draft.finish(
        batch.ordinary_box_coverage(),
        batch,
        selected,
        app_main,
        &field_write_claims,
        parameter_contracts,
        instance_constructors,
        entry_home,
        &payloads,
    );
    result_class_claim::attach_source_child_relations_v1(
        &mut callable_result_classes,
        batch,
        selected,
        app_main,
        instance_constructors,
        &field_write_claims,
        parameter_contracts,
    )?;
    callable_result_classes.attach_receiver_fields_v1(batch, instance_constructors)
        .map_err(|(site, issue)| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(site, issue))?;
    Ok((
        field_write_claims,
        field_residences,
        callable_result_classes,
        owned_field_children,
        payloads,
    ))
}

/// Consume the source solver's qualified product before an owned plan is issued.
fn validate_declared_borrowed_source_v1(
    declaration: crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1<'_>,
    key: Option<&SelectedNormalCallableKeyV1>,
    claims: &result_class_claim::OrdinaryNewResultClassClaimsV1,
) -> Result<(), crate::mir::normal_callable_semantic_package::physical_header::CallablePhysicalHeaderIssueV1> {
    let Some(read) = declaration.borrowed_result() else { return Ok(()); };
    let agrees = match (read.support(), key) {
        (crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultSupportV1::Formal { ordinal, .. },
         Some(SelectedNormalCallableKeyV1::Cataloged(key))) =>
            claims.get(key) == Some(&result_class_claim::OrdinaryNewResultClassV1::NullableForwarded { ordinal })
                && claims.borrowed_result_declaration_v1(key).is_some_and(|original| std::sync::Arc::ptr_eq(original, read)),
        (crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultSupportV1::Receiver { binding },
         Some(SelectedNormalCallableKeyV1::Cataloged(key))) =>
            claims.borrowed_result_declaration_v1(key).is_some_and(|original| std::sync::Arc::ptr_eq(original, read))
                && claims.checked_original_source_roots_v1(key, read.owner()).is_ok_and(|roots|
                    !roots.is_empty() && roots.iter().all(|root| root.supports_receiver_v1(binding, read.declared_type()))),
        _ => false,
    };
    if agrees { Ok(()) } else {
        Err(crate::mir::normal_callable_semantic_package::physical_header::CallablePhysicalHeaderIssueV1::UnsupportedResultAnnotation {
            _batch_slot: declaration.batch_slot(), _name: read.declared_type().into(),
        })
    }
}

/// Enforce explicit declarations only when consuming the completed Facts product.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn require_declared_borrowed_results_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1, selected: &VerifiedSelectedCallableBatchMapV1,
    claims: &result_class_claim::OrdinaryNewResultClassClaimsV1,
) -> Result<(), OrdinaryNewCoSealIssueV1> {
    for declaration in batch.declarations() {
        validate_declared_borrowed_source_v1(declaration,
            selected.key_for_batch_slot(declaration.batch_slot()), claims)
            .map_err(OrdinaryNewCoSealIssueV1::CompletionSeed)?;
    }
    Ok(())
}
