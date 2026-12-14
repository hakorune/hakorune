//! Family dispatch for a retained aggregate refusal. Membership comes from
//! original Instance arguments and the existing construction issuer, not AST names.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1;
use crate::mir::resolved_semantics::{
    NamedArrayConstructionSourceV1, NamedArrayRequirementIssueV1, ResolvedLexicalRefV1,
    ResolvedMethodCallReceiverSourceV1,
};

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn select_failed_array_initializer_v1(
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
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

/// The source Home walk owns every ordinary local Array allocation, including
/// those whose later method receivers have changed bindings.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn has_named_array_allocation_v1(
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    ordinary: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    brands: &crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1,
) -> bool {
    let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else { return false; };
    let has_allocation = ledger.initializer_relations().any(|local| {
        NamedArrayConstructionSourceV1::issue_allocation_v1(&ledger, local.binding(), ordinary, brands).is_ok()
    });
    has_allocation
}

/// Borrow the existing selected element row first. A bare construction can
/// retain an initializer obligation, but cannot escape a selected row's refusal.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::coseal_issue) fn named_array_initializer_source_v1(
    input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    brands: Option<&crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1>,
    source: Option<&super::super::super::lexical_instance_call::PreparedBorrowedFormalIngressV1>,
    core_methods: Option<&crate::mir::normal_callable_semantic_package::core_method_source::SourceCoreMethodCallRowsV1>,
    result_sources: crate::mir::resolved_semantics::CallableValueResultSourcesV1<'_, '_>,
    allow_text_copy: bool,
    counted_only: bool,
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
    let identity = match NamedArrayConstructionSourceV1::issue_allocation_v1(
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
        if counted_only { return Ok(None); }
        return Ok(Some(
            crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1::from_construction(
                identity,
                empty_transfer,
            ),
        ));
    }
    if let Some(body_shape) = input.body_shape() {
        match crate::mir::resolved_semantics::NamedArrayAppendOnlySourceV1::issue_for_construction_v1(
            &ledger,
            identity.clone(),
            batch.ordinary_box_coverage(),
            brands,
            body_shape,
            allow_text_copy,
            &|call| match core_methods?.get(call)?.contract().named_array_requirement()? {
                crate::mir::resolved_semantics::NamedArrayRequirementV1::Construction(requirement) => Some(requirement),
                _ => None,
            },
            &|call| core_methods?.get(call).map(|row| row.contract()),
            result_sources,
        ) {
            Ok(source) if source.is_text_copy() && !allow_text_copy => {
                let issue = crate::mir::resolved_semantics::NamedArrayAppendOnlySourceIssueV1::CandidateSource;
                let push = OwnedExprSiteV1::new(input.owner(), source.appends()[0].call().clone());
                return Err(refuse(format!("[freeze:contract][array-holder/append-source]: {issue:?} at {push:?}")));
            }
            Ok(source) if source.is_counted_local_v1()
                || (!counted_only && (source.is_value_append() || source.is_counted_map_append_v1())) =>
            {
                return Ok(Some(crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1::from_append_only(
                    identity,
                    std::rc::Rc::new(source),
                )));
            }
            Ok(_) => {}
            Err(crate::mir::resolved_semantics::NamedArrayAppendOnlySourceIssueV1::Construction(
                NamedArrayRequirementIssueV1::ReassignedReceiver,
            )) => return Ok(None),
            Err(_) if counted_only => return Ok(None),
            Err(issue) => return Err(refuse(format!(
                "[freeze:contract][array-holder/append-source]: {issue:?}"
            ))),
        }
    }
    Ok((!counted_only).then(|| {
        crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1::from_construction(identity, None)
    }))
}
