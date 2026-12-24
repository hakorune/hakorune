//! Family dispatch for a retained aggregate refusal. Membership comes from
//! original Instance arguments and the existing construction issuer, not AST names.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1;
use crate::mir::resolved_semantics::{
    NamedArrayAppendOnlySourceV1, NamedArrayConstructionSourceV1, NamedArrayHolderSourceLoanV1,
    NamedArrayRequirementIssueV1, NamedArrayRequirementV1, ResolvedLexicalRefV1,
    ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1, VerifiedResolvedMethodCallSourceV1,
};

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn select_failed_array_initializer_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    brands: Option<&crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1>,
    targets: &super::super::super::lexical_instance_call::PreparedLexicalInstanceCallSourceTargetsV1,
    site: &OwnedExprSiteV1,
    request: BorrowedCallActualRequestV1<'_>,
) -> Result<bool, OrdinaryNewCoSealIssueV1> {
    let BorrowedCallActualRequestV1::NamedArrayHolderInitializer(binding) = request else {
        return Ok(true);
    };
    let Some(brands) = brands else {
        return Ok(false);
    };
    let refuse = |issue: String| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(site.clone(), issue);
    let targets = targets.as_ref().map_err(|issue| refuse(issue.clone()))?;
    let ledger = input
        .forest()
        .callable_source_ledger(input.owner())
        .map_err(|issue| {
            refuse(format!(
                "[freeze:contract][array-holder/source-ledger]: {issue:?}"
            ))
        })?;
    for target in targets
        .iter()
        .filter_map(|row| row.as_ref().ok().and_then(Option::as_ref))
        .filter(|row| row.call_site().owner() == input.owner())
    {
        for argument in target.argument_sites() {
            let Some(read) = ledger.method_call(argument) else {
                continue;
            };
            if read.receiver()
                != ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding))
                || crate::mir::core_method_result_kind::lookup_core_method_result_row_v2(
                    "ArrayBox",
                    read.selector(),
                    read.arity(),
                )
                .is_none_or(|row| row.op != crate::mir::core_method_op::CoreMethodOp::ArrayGet)
            {
                continue;
            }
            let identity = match NamedArrayConstructionSourceV1::issue(
                &ledger,
                read,
                batch.ordinary_box_coverage(),
                brands,
            ) {
                Ok(identity) => identity,
                Err(NamedArrayRequirementIssueV1::NotNamedArray) => continue,
                Err(issue) => {
                    return Err(refuse(format!(
                        "[freeze:contract][array-holder/source-membership]: {issue:?}"
                    )))
                }
            };
            if identity.binding() == binding
                && identity.owner() == site.owner()
                && identity.construction() == site.site()
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn issue_counted_array_sources_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    brands: Option<&crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1>,
    source: Option<&super::super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1>,
    selected: &VerifiedSelectedCallableBatchMapV1,
    core_methods: Option<&crate::mir::normal_callable_semantic_package::core_method_source::SourceCoreMethodCallRowsV1>,
    results: crate::mir::resolved_semantics::CallableValueResultSourcesV1<'_, '_>,
) -> Result<(Vec<NamedArrayHolderSourceLoanV1>, bool), String> {
    let (Some(brands), Some(shape), Ok(ledger)) = (
        brands, input.body_shape(), input.forest().callable_source_ledger(input.owner()),
    ) else {
        return Ok((Vec::new(), false));
    };
    // The original static argument is a mandatory loan, even when its Array
    // fails the optional proof of local ownership.
    let requires_borrow = source.is_some_and(|source| {
        source.original_static_input_sources_v1()
            .filter(|call| call.call_site().owner() == input.owner())
            .filter(|call| {
                let target = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(call.target().clone());
                selected.batch_slot(&target) == Some(call.target_batch_slot())
            })
            .any(|call| call.parameters().iter().zip(call.argument_sites()).any(|(formal, argument)| {
                formal.demand == crate::mir::resolved_semantics::HomeDemandV1::Handle
                    && formal.kind.is_ordinary_borrowed_handle()
                    && NamedArrayConstructionSourceV1::reaches_allocation_v1(
                        &ledger, argument, batch.ordinary_box_coverage(), brands,
                    )
            }))
    });
    let counted = NamedArrayAppendOnlySourceV1::issue_local_groups_v1(
        &ledger, shape, batch.ordinary_box_coverage(), brands,
        &|identity| {
            source.is_none_or(|source| matches!(
                source.named_array_holder_source_v1(
                    &OwnedExprSiteV1::new(identity.owner(), identity.construction().clone()),
                    identity.binding(), true,
                ),
                Ok(None)
            ))
        },
        &|call| match core_methods?.get(call)?.contract().named_array_requirement()? {
            NamedArrayRequirementV1::Construction(requirement) => Some(requirement),
            _ => None,
        },
        &|call| core_methods?.get(call).map(|row| row.contract()),
        results,
    )?;
    Ok((counted, requires_borrow))
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn completed_array_static_result_v1<'a>(
    site: &OwnedExprSiteV1,
    source: Option<&'a super::super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1>,
    completed: &crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractBuilderV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
) -> Option<(
    &'a std::sync::Arc<VerifiedResolvedMethodCallSourceV1>,
    crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1,
)> {
    use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Repr;
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1 as Class;
    let original = super::super::super::lexical_instance_call::original_static_source_v1(
        source?, site,
    ).ok().flatten()?;
    let representation = match completed.completed_static_lifecycle_class_v1(selected, original)? {
        Class::Text => Repr::ExactString,
        Class::Dynamic => Repr::NullableText,
        _ => return None,
    };
    Some((original.method_source(), representation))
}

/// Mandatory holders retain their original error and source evidence. The
/// optional counted allocation is already selected when this consult runs.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn named_array_initializer_source_v1(
    input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    brands: Option<&crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1>,
    source: Option<&super::super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1>,
    core_methods: Option<&crate::mir::normal_callable_semantic_package::core_method_source::SourceCoreMethodCallRowsV1>,
    result_sources: crate::mir::resolved_semantics::CallableValueResultSourcesV1<'_, '_>,
    allow_text_copy: bool,
    required_walk: bool,
    counted_sources: &[NamedArrayHolderSourceLoanV1],
    site: &OwnedExprSiteV1,
    binding: BindingRefV1,
) -> Result<
    Option<crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1>,
    OrdinaryNewCoSealIssueV1,
> {
    let refuse = |issue: String| OrdinaryNewCoSealIssueV1::borrowed_formal_ingress(site.clone(), issue);
    if site.owner() != input.owner() || binding.owner() != input.owner() {
        return Err(refuse(
            "[freeze:contract][array-holder/source-membership]".into(),
        ));
    }
    if let Some(source) = source {
        if let Some(loan) = source
            .named_array_holder_source_v1(site, binding, true)
            .map_err(&refuse)?
        {
            return Ok(Some(loan));
        }
    }
    if let Some(loan) = counted_sources.iter().find(|loan| {
        loan.binding() == binding && &loan.construction() == site
    }) {
        return Ok(Some(loan.clone()));
    }
    let Some(brands) = brands else {
        return Ok(None);
    };
    let ledger = input
        .forest()
        .callable_source_ledger(input.owner())
        .map_err(|issue| {
            refuse(format!(
                "[freeze:contract][array-holder/source-ledger]: {issue:?}"
            ))
        })?;
    let identity = match NamedArrayConstructionSourceV1::issue_for_binding(
        &ledger,
        binding,
        batch.ordinary_box_coverage(),
        brands,
    ) {
        Ok(identity) => identity,
        Err(
            NamedArrayRequirementIssueV1::NotNamedArray
            | NamedArrayRequirementIssueV1::InitializerMissing
            | NamedArrayRequirementIssueV1::ConstructionMissing
            | NamedArrayRequirementIssueV1::DeclarationCollision
            | NamedArrayRequirementIssueV1::ReassignedReceiver
            | NamedArrayRequirementIssueV1::ConstructorShape,
        ) => return Ok(None),
        Err(issue) => {
            return Err(refuse(format!(
                "[freeze:contract][array-holder/source-membership]: {issue:?}"
            )))
        }
    };
    if identity.construction() != site.site() {
        return Err(refuse(
            "[freeze:contract][array-holder/source-membership]".into(),
        ));
    }
    let empty_transfer = input.body_shape().and_then(|shape| {
        crate::mir::resolved_semantics::NamedArrayEmptyTransferSourceV1::issue(
            &ledger, shape, &identity,
        )
    });
    if empty_transfer.is_some() {
        return Ok(Some(
            crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1::from_construction(
                identity,
                empty_transfer,
            ),
        ));
    }
    let core_result = |call: &SourceExprSiteV1| core_methods?.get(call).map(|row| row.contract());
    let text_requirement = |call: &SourceExprSiteV1| match core_result(call)?.named_array_requirement()? {
        NamedArrayRequirementV1::Construction(requirement) => Some(requirement),
        _ => None,
    };
    let required_text = core_methods.is_some_and(|methods| methods.values().any(|row| {
        matches!(row.contract().named_array_requirement(),
            Some(NamedArrayRequirementV1::Construction(original))
                if original.owner() == site.owner()
                    && original.binding() == binding
                    && original.construction() == site.site())
    }));
    // Opening the walk for a selected neighbour must not make this holder
    // inherit the legacy scan's eager element obligations.
    let legacy_elements = (required_walk && source.is_some()) || required_text;
    if let Some(body_shape) = input.body_shape().filter(|_| legacy_elements) {
        let source = NamedArrayAppendOnlySourceV1::issue_for_construction_v1(
            &ledger,
            identity.clone(),
            batch.ordinary_box_coverage(),
            brands,
            body_shape,
            &text_requirement,
            &core_result,
            result_sources,
        ).map_err(|issue| refuse(format!(
            "[freeze:contract][array-holder/append-source]: {issue:?}"
        )))?;
        if source.is_text_copy() && !allow_text_copy {
            let issue = crate::mir::resolved_semantics::NamedArrayAppendOnlySourceIssueV1::CandidateSource;
            let push = OwnedExprSiteV1::new(input.owner(), source.appends()[0].call().clone());
            return Err(refuse(format!("[freeze:contract][array-holder/append-source]: {issue:?} at {push:?}")));
        }
        return Ok(Some(if source.is_value_append() || source.is_counted_map_append_v1() {
            NamedArrayHolderSourceLoanV1::from_append_only(identity, std::rc::Rc::new(source))
        } else {
            NamedArrayHolderSourceLoanV1::from_construction(identity, None)
        }));
    }
    Ok(None)
}
