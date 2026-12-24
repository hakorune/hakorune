//! Project the same pending/executable source arguments without issuing new facts.
use super::*;
use super::static_source::{original_static_source_v1, validate_static_source_actuals_v1, validate_qualified_argument_sources_v1};
use crate::mir::resolved_semantics::home_new_prefix::{QualifiedStaticCallClaimV1, StaticScalarCallClaimV1};
use crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1;
use std::rc::Rc;

/// Transport evidence for one original static argument. A tagged read is
/// separate from a proof that the payload is an integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StaticArgumentTransportV1 {
    I64,
    TaggedBorrow,
    CheckedTaggedBorrow,
    BorrowedCarrier,
    Unproved,
}

impl StaticArgumentTransportV1 {
    pub(super) fn project_original_v1(
        ingress: &PreparedBorrowedFormalIngressV1,
        source: &BorrowedFormalActualSourceV1,
    ) -> Self {
        use BorrowedFormalActualSourceV1 as Source;
        match source {
            Source::Integer(_) | Source::Scalar { kind: SourceScalarKind::Integer, .. } => Self::I64,
            Source::Forwarded { formal, .. } => Self::forward(ingress, *formal),
            _ => Self::Unproved,
        }
    }

    fn forward(
        ingress: &PreparedBorrowedFormalIngressV1,
        root: BindingRefV1,
    ) -> Self {
        if ingress.source_value_sum_v1(root).is_some_and(|sum| sum.signed_only()) {
            Self::I64
        } else {
            Self::TaggedBorrow
        }
    }
}

pub(in crate::mir::normal_callable_semantic_package) fn project_pending_static_source_arguments_v1(
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    pending: &PendingBorrowedFormalActualsV1,
    site: &OwnedExprSiteV1,
    claim: &QualifiedStaticCallClaimV1,
) -> Result<Option<Box<[LocalCallArgumentV1]>>, String> {
    project_pending_static_source_arguments_for_route_v1(
        source.as_ref().map_err(Clone::clone)?,
        pending,
        site,
        claim.required_i64_arguments(),
        false,
    )
}

pub(in crate::mir::normal_callable_semantic_package) fn project_pending_current_owner_static_source_arguments_v1(
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    pending: &PendingBorrowedFormalActualsV1,
    site: &OwnedExprSiteV1,
    claim: &StaticScalarCallClaimV1,
) -> Result<Option<Box<[LocalCallArgumentV1]>>, String> {
    let required = claim
        .current_owner_source_required_i64_arguments()
        .ok_or_else(|| freeze("borrowed-static/current-owner-claim-required"))?;
    let prepared = source.as_ref().map_err(Clone::clone)?;
    let original = prepared
        .source_incoming
        .static_observations()
        .get(site)
        .ok_or_else(|| freeze("borrowed-static/source-observation-missing"))?
        .as_ref()
        .map_err(Clone::clone)?;
    if !claim.corroborates_source(
        site,
        ResolvedMethodCallReceiverSourceV1::CurrentOwner,
        original.argument_sites().len() as u32,
    ) {
        return Err(freeze("borrowed-static/current-owner-claim-identity"));
    }
    if !pending.contains_key(site) {
        return Ok(None);
    }
    project_pending_static_source_arguments_for_route_v1(prepared, pending, site, required, true)
}

/// Shared argument proof for one already-issued Qualified row. Membership is
/// lent separately by the unchanged transport or the whole original cohort.
pub(super) fn checked_executable_qualified_arguments_v1<'a>(
    prepared: &PreparedBorrowedFormalIngressV1,
    call: &super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    rows: &'a PreparedBorrowedCallActualsV1,
    required_i64_arguments: &[u32],
) -> Result<&'a [LocalCallArgumentV1], String> {
    if !matches!(rows.phase, BorrowedCallActualEvidencePhaseV1::Executable) {
        return Err(freeze("borrowed-static/executable-phase-required"));
    }
    let site = &call.call;
    let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) =
        &call.source
    else {
        return Err(freeze("borrowed-static/executable-source-kind"));
    };
    original.require_qualified_scalar_source_v1()?;
    let retained = prepared
        .source_incoming
        .static_observations()
        .get(site)
        .ok_or_else(|| freeze("borrowed-static/source-observation-missing"))?
        .as_ref()
        .map_err(Clone::clone)?;
    if !Rc::ptr_eq(original, retained)
        || original.call_site() != site
        || original.callee_owner() != call.callee
        || required_i64_arguments != original.required_i64_arguments()
    {
        return Err(freeze("borrowed-static/executable-source-identity"));
    }
    let arguments = rows.ordered_arguments_for_v1(call)?;
    for ordinal in required_i64_arguments {
        let opaque = rows.opaque_actuals.iter().find(|actual| actual.ordinal == *ordinal);
        if !rows.static_executable_arguments.get(*ordinal as usize)
            .zip(arguments.get(*ordinal as usize))
            .is_some_and(|(evidence, argument)| evidence.corroborates_i64(
                argument, opaque.map(|actual| &actual.source),
            ))
        {
            return Err(freeze("borrowed-static/required-integer-source-unproved"));
        }
    }
    Ok(arguments)
}

pub(in crate::mir::normal_callable_semantic_package) fn project_pending_static_source_arguments_for_route_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    site: &OwnedExprSiteV1,
    required_i64_arguments: &[u32],
    current_owner: bool,
) -> Result<Option<Box<[LocalCallArgumentV1]>>, String> {
    let source_qualified = if current_owner {
        None
    } else {
        prepared.scalar_qualified_source_call_v1(site)?
    };
    let has_source_fact = prepared
        .static_arguments
        .keys()
        .any(|(call, _)| call == site);
    let has_final_static = prepared.incoming.iter().any(|row| {
        &row.call == site
            && matches!(
                row.source,
                super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(ref original) if original.qualified_scalar_result_v1().is_some()
            )
    });
    let has_expression_source = pending.get(site).is_some_and(|rows| matches!(rows,
        Ok(rows) if matches!(&rows.phase, BorrowedCallActualEvidencePhaseV1::SourceStatic(identity)
            if prepared.has_signed_static_expression_input_v1(identity.source.callee_owner())
                || prepared.has_finite_text_source_cohort_v1(&identity.source)
                || !identity.core_arguments.is_empty()
                || rows.has_qualified_static_argument_source_v1()
                || identity.candidates.iter().any(|actual| matches!(&actual.value, BorrowedCallActualValueV1::MethodCall(_) | BorrowedCallActualValueV1::String(_) | BorrowedCallActualValueV1::Binding(_))))));
    let retained = original_static_source_v1(prepared, site)?;
    let has_finite_forward_source = prepared.has_finite_forward_source_call_v1(site)?;
    let has_tagged_source = prepared.has_tagged_static_source_call_v1(site)?;
    let has_current_owner_source =
        current_owner && retained.is_some_and(|row| row.is_current_owner_i64_source_v1());
    let has_static_terminal_source =
        !current_owner && retained.is_some_and(|row| prepared.is_static_terminal_source_v1(row));
    if !has_source_fact
        && !has_tagged_source
        && !has_final_static
        && !has_finite_forward_source
        && !has_static_terminal_source
        && source_qualified.is_none()
        && !has_expression_source
        && !has_current_owner_source
    {
        return Ok(None);
    }
    if !(has_current_owner_source
        || !current_owner && retained.is_some_and(|row| row.qualified_scalar_result_v1().is_some()))
    {
        return Err(freeze("borrowed-static/source-route-identity"));
    }
    let rows = pending
        .get(site)
        .ok_or_else(|| freeze("borrowed-static/source-unobserved"))?
        .as_ref()
        .map_err(Clone::clone)?;
    if matches!(rows.phase, BorrowedCallActualEvidencePhaseV1::Executable) {
        if current_owner {
            return Err(freeze(
                "borrowed-static/current-owner-source-phase-required",
            ));
        }
        let mut incoming = prepared.incoming_for_site_v1(site);
        let call = incoming
            .next()
            .or(source_qualified)
            .ok_or_else(|| freeze("borrowed-static/executable-incoming-missing"))?;
        if incoming.next().is_some() {
            return Err(freeze("borrowed-static/executable-source-identity"));
        }
        return checked_executable_qualified_arguments_v1(
            prepared,
            call,
            rows,
            required_i64_arguments,
        )
        .map(|arguments| Some(arguments.into()));
    }
    if !has_source_fact
        && !has_tagged_source
        && !current_owner
        && !has_static_terminal_source
        && source_qualified.is_none()
        && !has_expression_source
        && !has_finite_forward_source
    {
        return Err(freeze("borrowed-static/source-fact-required"));
    }
    if let (Some(original), BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(finish)) =
        (retained, &rows.phase)
    {
        if let Some(snapshot) = finish.source_snapshot_v1()
            .filter(|_| prepared.uses_checked_forward_inputs_v1(original.callee_owner()))
        {
            if !current_owner {
                return Err(freeze("borrowed-static/executable-current-owner-required"));
            }
            if required_i64_arguments != original.required_i64_arguments()
                || !finish.corroborates_snapshot_v1(original, &finish.completion, snapshot, rows)
            {
                return Err(freeze("borrowed-static/executable-source-drift"));
            }
            let incoming = prepared.static_input_rows_v1(original.callee_owner())?;
            let mut arguments = None;
            for call in &incoming {
                let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(source) = &call.source
                else { return Err(freeze("borrowed-static/executable-incoming-missing")); };
                let ready = pending.get(source.call_site())
                    .ok_or_else(|| freeze("borrowed-static/executable-sibling-missing"))?
                    .as_ref().map_err(Clone::clone)?;
                let BorrowedCallActualEvidencePhaseV1::ExecutableStaticInput(proof) = &ready.phase
                else { return Err(freeze("borrowed-static/executable-sibling-unfinished")); };
                if !proof.source_snapshot_v1().is_some_and(|snapshot|
                    proof.corroborates_snapshot_v1(source, &finish.completion, snapshot, ready))
                {
                    return Err(freeze("borrowed-static/executable-sibling-drift"));
                }
                let ordered = ready.ordered_arguments_for_v1(call)?;
                if &call.call == site {
                    arguments = Some(ordered.into());
                }
            }
            return arguments.map(Some)
                .ok_or_else(|| freeze("borrowed-static/executable-incoming-missing"));
        }
    }
    if let Some((finish, _)) = rows.numeric_static_finish_v1() {
        if !current_owner && !has_static_terminal_source && source_qualified.is_none() {
            return Err(freeze("borrowed-static/scalar-source-required"));
        }
        let original =
            retained.ok_or_else(|| freeze("borrowed-static/source-observation-missing"))?;
        if required_i64_arguments != original.required_i64_arguments()
            || !(required_i64_arguments == [0] || required_i64_arguments.is_empty())
        {
            return Err(freeze("borrowed-static/scalar-required-integer-drift"));
        }
        let cohort = super::static_numeric_evidence::checked_ready_scalar_rows_v1(
            prepared,
            pending,
            original,
            &finish.completion,
        )?
        .ok_or_else(|| freeze("borrowed-static/scalar-sibling-unfinished"))?;
        let call = cohort
            .iter()
            .copied()
            .find(|row| row.call == *site)
            .ok_or_else(|| freeze("borrowed-static/scalar-incoming-missing"))?;
        return rows.ordered_arguments_for_v1(call).map(|args| Some(args.into()));
    }
    let identity = validate_static_source_actuals_v1(
        prepared,
        rows,
        site,
        required_i64_arguments,
    )?;
    // Current qualified frames lend passive source arguments during Home scanning.
    // SourceStatic still owns no executable payload or physical permission.
    validate_qualified_argument_sources_v1(prepared, pending, site, identity)?;
    if required_i64_arguments.iter().any(|ordinal| {
        !matches!(
            identity.argument_transport.get(*ordinal as usize),
            Some(StaticArgumentTransportV1::I64 | StaticArgumentTransportV1::CheckedTaggedBorrow)
        )
            && !identity.argument_sources.get(ordinal).is_some_and(|slot| {
                matches!(slot, ArgumentExpressionV1::Qualified(frame) if frame.is_i64()
                    || frame.is_borrowed_carrier_v1()
                        && identity.source.parameters().get(*ordinal as usize).is_some_and(|formal|
                            prepared.requires_carrier_integer_check_v1(formal.binding)))
            })
    }) {
        if current_owner {
            return Ok(None);
        }
        return Err(freeze("borrowed-static/required-integer-source-unproved"));
    }
    Ok(Some(rows.ordered_arguments.clone()))
}
