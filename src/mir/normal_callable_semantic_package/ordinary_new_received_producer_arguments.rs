//! Local acquisition observes the original forwarded producer's source only.
//! Original incoming target and Facts are authority; input phase stays separate.
use super::*;
use super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::candidate::OrdinaryNewCandidate;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::result_class_claim::{
    OrdinaryNewResultClassClaimsV1, OrdinaryNewResultClassV1,
};
use crate::mir::resolved_semantics::home_new_prefix::{
    BorrowedCallArgumentsV1, LocalCallResultClassV1, ObjectCallSourceSupportV1,
};

/// Select only the existing original object acquisition, before any emitter.
/// Syntax-level Dynamic origin cannot replace this closed source/return loan.
pub(in crate::mir::normal_callable_semantic_package) fn original_owned_call_target_v1<'a>(
    source: &'a Result<PreparedBorrowedFormalIngressV1, String>,
    targets: &PreparedLexicalInstanceCallSourceTargetsV1,
    classes: &OrdinaryNewResultClassClaimsV1,
    site: &OwnedExprSiteV1,
) -> Result<Option<&'a super::super::LexicalInstanceCallSourceTargetV1>, String> {
    let original = unique_original_at_site(source.as_ref().ok(), site, "original-not-unique")?;
    let prepared = prepared_at_site(targets, site);
    let owns = original.and_then(|row| row.source.instance())
        .is_some_and(|target| target.owning_object_local_input_v1().is_some())
        || prepared.iter().any(|target| target.owning_object_local_input_v1().is_some());
    if !owns {
        return Ok(None);
    }
    require_prepared_targets(targets)?;
    let ingress = source.as_ref().map_err(Clone::clone)?;
    let original = original.ok_or_else(|| freeze("original-missing"))?;
    let target = original.source.require_instance()?;
    let loan = ingress.original_owning_object_input_source_v1(target)?
        .ok_or_else(|| freeze("nullable-input-missing"))?;
    classes.recheck_owning_object_local_input_roots_v1(loan).map_err(freeze)?;
    if !matches_prepared_target(&prepared, original, target)
        || loan.destination().owner() != site.owner() || !loan.matches_target(target) {
        return Err(freeze("nullable-input-identity"));
    }
    Ok(Some(target))
}

pub(in crate::mir::normal_callable_semantic_package) fn received_producer_arguments_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    actuals: &PendingBorrowedFormalActualsV1,
    targets: &PreparedLexicalInstanceCallSourceTargetsV1,
    candidates: &[OrdinaryNewCandidate],
    classes: &OrdinaryNewResultClassClaimsV1,
    site: &OwnedExprSiteV1,
    destination: BindingRefV1,
    requested: LocalCallResultClassV1,
    fields: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    field_alias: Option<(
        BindingRefV1,
        &str,
        &crate::mir::resolved_semantics::home_new_prefix::FieldAliasPathV1,
    )>,
) -> Result<Option<BorrowedCallArgumentsV1>, String> {
    let original = unique_original_at_site(source.as_ref().ok(), site, "original-not-unique")?;
    let prepared = prepared_at_site(targets, site);
    let project_received_object = |target, result, unavailable| {
        let arguments = super::object_arguments::project_pending_object_target_arguments_v1(
            source, contracts, actuals, target, None,
        )?;
        if matches!(arguments, ObjectCallSourceSupportV1::Unavailable) {
            return Err(freeze(unavailable));
        }
        Ok(Some(BorrowedCallArgumentsV1::SourceObject { result, arguments }))
    };
    let original_target = original.and_then(|row| row.source.instance());
    let anchor = original_target.or_else(|| prepared.first().copied());
    let Some(anchor) = anchor else {
        // An error lacks a site: absence is not evidence of non-selection.
        source.as_ref().map_err(Clone::clone)?;
        for row in targets.as_ref().map_err(Clone::clone)? {
            row.as_ref().map_err(Clone::clone)?;
        }
        return Ok(None);
    };
    if anchor.owning_object_local_input_v1().is_some() {
        let target = original_owned_call_target_v1(source, targets, classes, site)?
            .ok_or_else(|| freeze("nullable-input-missing"))?;
        let ingress = source.as_ref().map_err(Clone::clone)?;
        let loan = ingress
            .original_owning_object_input_source_v1(target)?
            .ok_or_else(|| freeze("nullable-input-missing"))?;
        if loan.destination() != destination {
            return Err(freeze("nullable-input-identity"));
        }
        let result = if loan.nullable() {
            LocalCallResultClassV1::Nullable
        } else {
            LocalCallResultClassV1::Handle
        };
        if requested != result {
            return Ok(None);
        }
        return project_received_object(target, result, "nullable-input-arguments-missing");
    }
    if let Ok(ingress) = source {
        if let Some((loan, binding)) =
            ingress.recheck_field_producer_source_v1(anchor, classes, fields)?
        {
            require_prepared_targets(targets)?;
            let original = original.ok_or_else(|| freeze("field-producer/original-missing"))?;
            let target = original.source.require_instance()?;
            if prepared != [target]
                || loan.source() != target
                || original.callee != target.callee_owner()
                || binding != destination
                || !matches!(loan.result_class(), OrdinaryNewResultClassV1::Object(_))
            {
                return Err(freeze("field-producer/source-identity"));
            }
            if requested != LocalCallResultClassV1::Handle {
                return Ok(None);
            }
            return project_received_object(target, requested, "field-producer/arguments-missing");
        }
    }
    if let Ok(ingress) = source {
        if ingress.recheck_field_producer_callee_v1(anchor, classes, fields)? {
            require_prepared_targets(targets)?;
            let original = original.ok_or_else(|| freeze("field-local/original-missing"))?;
            let target = original.source.require_instance()?;
            if !matches_prepared_target(&prepared, original, target)
            {
                return Err(freeze("field-local/source-identity"));
            }
            classes
                .check_owning_local_object_source_v1(batch, selected, target, destination)
                .map_err(freeze)?;
            if requested != LocalCallResultClassV1::Handle {
                return Ok(None);
            }
            return project_received_object(target, requested, "field-local/arguments-missing");
        }
    }
    // Existing qualified/leaf/scalar source rows remain on their own protocol.
    if anchor.object_producer_dependencies().is_none() {
        if anchor.object_return_sources().is_none()
            && classes
                .object_return_dependencies(anchor.target(), anchor.callee_owner())
                .is_some()
        {
            return Err(freeze("producer-dependency-missing"));
        }
        if matches!(classes.get(anchor.target()), Some(OrdinaryNewResultClassV1::Object(_))) {
            require_prepared_targets(targets)?;
            let original = original.ok_or_else(|| freeze("fresh-result/original-missing"))?;
            let target = original.source.require_instance()?;
            if !matches_prepared_target(&prepared, original, target)
                || target.call_site() != site
                || target.target() != anchor.target()
                || destination.owner() != site.owner()
            {
                return Err(freeze("fresh-result/target-identity"));
            }
            let loan = classes
                .object_call_source_v1(batch, selected, target)
                .map_err(freeze)?;
            if !matches!(loan.result_class(), OrdinaryNewResultClassV1::Object(_))
                || loan.roots().is_empty()
                || loan.roots().iter().any(|root| {
                    !matches!(
                        root.origin(),
                        crate::mir::normal_callable_semantic_package::ordinary_new_coseal::result_class_claim::ResultValueOriginV1::Fresh(class)
                            if class.as_ref() == loan.class()
                    )
                })
            {
                return Err(freeze("fresh-result/source-kind"));
            }
            if requested != LocalCallResultClassV1::Handle {
                return Ok(None);
            }
            return project_received_object(target, LocalCallResultClassV1::Handle, "fresh-result/arguments-unavailable");
        }
        return Ok(None);
    }
    source.as_ref().map_err(Clone::clone)?;
    let original = original.ok_or_else(|| freeze("original-missing"))?;
    let target = original.source.require_instance()?;
    require_prepared_targets(targets)?;
    if !matches_prepared_target(&prepared, original, target) {
        return Err(freeze("prepared-target-identity"));
    }
    let dependencies = classes
        .object_return_dependencies(target.target(), target.callee_owner())
        .ok_or_else(|| freeze("producer-dependency-missing"))?;
    if dependencies.is_empty()
        || target.object_producer_dependencies() != Some(dependencies.as_ref())
    {
        return Err(freeze("producer-dependency-identity"));
    }
    let Some(result) = classes.get(target.target()).and_then(OrdinaryNewResultClassV1::local_call_result) else {
        return Err(freeze("producer-result-missing"));
    };
    let receiver = target.receiver_binding()?;
    let receiver_source_matches = match field_alias {
        Some((binding, class, path)) => {
            let root_matches = match &path.root_source {
                crate::mir::resolved_semantics::home_new_prefix::FieldAliasRootSourceV1::OwnedHome { acquisition } => {
                    acquisition.owner() == site.owner()
                }
                crate::mir::resolved_semantics::home_new_prefix::FieldAliasRootSourceV1::InstanceEntry { .. } => {
                    path.root != binding
                }
            };
            binding == receiver
                && binding.owner() == site.owner()
                && class == target.target().owner()
                && path.root.owner() == site.owner()
                && path.edges.last().is_some_and(|(alias, _)| *alias == binding)
                && root_matches
        }
        None => {
            let mut matching = candidates.iter().filter(|row| row.destination == receiver);
            let candidate = matching.next();
            candidate.is_some_and(|candidate| {
                matching.next().is_none()
                    && candidate.site.owner() == site.owner()
                    && candidate.class.as_ref() == target.target().owner()
            })
        }
    };
    if !receiver_source_matches
        || target.is_self_receiver()
        || destination.owner() != site.owner()
        || receiver.owner() != site.owner()
        || target.call_site() != site
        || target.argument_sites().len() != target.target().arity() as usize
    {
        return Err(freeze("claim-local-identity"));
    }
    if result != requested {
        return Ok(None);
    }
    project_received_object(target, result, "arguments-unavailable")
}

/// The field-alias receiver lane adds one source check to the same producer
/// issuer: the original resolved method target must agree with the alias
/// binding and its declared box class before the existing result/argument
/// checks can issue a received object.
pub(in crate::mir::normal_callable_semantic_package) fn received_field_alias_producer_arguments_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    actuals: &PendingBorrowedFormalActualsV1,
    targets: &PreparedLexicalInstanceCallSourceTargetsV1,
    candidates: &[OrdinaryNewCandidate],
    classes: &OrdinaryNewResultClassClaimsV1,
    site: &OwnedExprSiteV1,
    destination: BindingRefV1,
    requested: LocalCallResultClassV1,
    fields: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    receiver: BindingRefV1,
    receiver_class: &str,
    alias_path: &crate::mir::resolved_semantics::home_new_prefix::FieldAliasPathV1,
) -> Result<Option<BorrowedCallArgumentsV1>, String> {
    let ingress = source.as_ref().map_err(Clone::clone)?;
    let original = unique_original_at_site(Some(ingress), site, "field-alias/original-not-unique")?
        .ok_or_else(|| freeze("field-alias/original-missing"))?;
    let target = original.source.require_instance()?;
    if receiver.owner() != site.owner()
        || original.callee != target.callee_owner()
        || target.call_site() != site
        || target.receiver_binding()? != receiver
        || target.target().owner() != receiver_class
        || alias_path.root.owner() != site.owner()
        || alias_path.edges.last().is_none_or(|(binding, _)| *binding != receiver)
    {
        return Err(freeze("field-alias/receiver-identity"));
    }
    received_producer_arguments_v1(
        batch,
        selected,
        source,
        contracts,
        actuals,
        targets,
        candidates,
        classes,
        site,
        destination,
        requested,
        fields,
        Some((receiver, receiver_class, alias_path)),
    )
}

fn unique_original_at_site<'a>(
    ingress: Option<&'a PreparedBorrowedFormalIngressV1>,
    site: &OwnedExprSiteV1,
    duplicate: &str,
) -> Result<Option<&'a BorrowedIncomingCallDraftV1>, String> {
    let mut originals = ingress.into_iter()
        .flat_map(|ingress| ingress.source_incoming.exact_rows_for_site_v1(site));
    let original = originals.next();
    if originals.next().is_some() {
        return Err(freeze(duplicate));
    }
    Ok(original)
}

fn prepared_at_site<'a>(
    targets: &'a PreparedLexicalInstanceCallSourceTargetsV1,
    site: &OwnedExprSiteV1,
) -> Vec<&'a super::super::LexicalInstanceCallSourceTargetV1> {
    targets.as_ref().ok().into_iter().flatten()
        .filter_map(|row| row.as_ref().ok()?.as_ref())
        .filter(|target| target.call_site() == site)
        .collect()
}

fn matches_prepared_target(
    prepared: &[&super::super::LexicalInstanceCallSourceTargetV1],
    original: &BorrowedIncomingCallDraftV1,
    target: &super::super::LexicalInstanceCallSourceTargetV1,
) -> bool {
    prepared == [target] && original.callee == target.callee_owner()
}

fn require_prepared_targets(
    targets: &PreparedLexicalInstanceCallSourceTargetsV1,
) -> Result<(), String> {
    for row in targets.as_ref().map_err(Clone::clone)? {
        row.as_ref().map_err(Clone::clone)?;
    }
    Ok(())
}
fn freeze(reason: &str) -> String {
    format!("[freeze:contract][received-producer/{reason}]")
}
