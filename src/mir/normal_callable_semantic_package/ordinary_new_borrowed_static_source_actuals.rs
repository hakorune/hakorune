//! Static source and executable projections share the original incoming inventory.
//! SourceStatic itself owns no opaque actual and never activates an entry or ABI.
use super::*;
use crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1;
use std::rc::Rc;
use crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1;
use super::call_result_source::ordinary_argument_call_source_v1;
use crate::mir::normal_callable_semantic_package::{
    result_contract::VerifiedCallableResultContractBuilderV1,
    selected_mapping::VerifiedSelectedCallableBatchMapV1,
};

#[path = "ordinary_new_borrowed_static_argument_source.rs"]
mod argument_source;
pub(crate) use argument_source::ArgumentExpressionSourceLoanV1;
pub(in crate::mir::normal_callable_semantic_package) use argument_source::{
    bind_argument_sources_v1, bind_computed_argument_plans_v1, lend_argument_expression_source_v1, lend_expression_core_source_v1,
    lend_field_array_text_entry_read_v1, lend_text_entry_read_v1, observed_argument_source_v1,
    prospective_computed_argument_source_v1,
};
pub(in crate::mir::normal_callable_semantic_package) use argument_source::{
    complete_argument_expression_v1, stage_observed_call_actuals_v1,
};
pub(super) use argument_source::{
    validate_qualified_argument_sources_v1, validate_static_source_actuals_v1,
};

#[path = "ordinary_new_borrowed_initializer_text_source.rs"]
mod initializer_source;
pub(crate) use initializer_source::DynamicEntryReadV1;
pub(crate) use initializer_source::FiniteEntryReadV1;
pub(in crate::mir::normal_callable_semantic_package) use initializer_source::{
    lend_dynamic_entry_read_v1, lend_finite_entry_read_v1,
};

#[derive(Debug, Clone)]
pub(super) struct StaticSourceActualIdentityV1 {
    pub(super) source: Rc<StaticIncomingSourceV1>,
    pub(super) candidates: Box<[BorrowedCallActualCandidateV1]>,
    pub(super) argument_transport: Box<[StaticArgumentTransportV1]>,
    pub(super) argument_decisions: Box<[StaticArgumentDecisionV1]>,
    pub(super) argument_sources: BTreeMap<u32, ArgumentExpressionV1>,
    pub(super) core_arguments: BTreeMap<u32, Rc<crate::mir::normal_callable_semantic_package::core_method_source::OrdinaryCoreSourceCallV1>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StaticArgumentDecisionV1 {
    // A finite scalar can need a source frame for qualification and still
    // travel as a direct value on the call's executable argument edge.
    pub(super) requires_frame: bool,
    pub(super) takes_home: bool,
    pub(super) projection: StaticArgumentProjectionV1,
    ordered_argument: LocalCallArgumentV1,
}

impl StaticArgumentDecisionV1 {
    pub(super) fn matches_ordered_argument(&self, argument: &LocalCallArgumentV1) -> bool {
        self.ordered_argument == *argument
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum StaticArgumentProjectionV1 {
    Plain,
    PlainExpression,
    Value(BorrowedFormalActualSourceV1),
    Home,
    FreshTakenHome,
    RetainedForward,
    Frame,
}

impl PartialEq for StaticSourceActualIdentityV1 {
    fn eq(&self, other: &Self) -> bool {
        self.same_original_source_v1(other) && self.argument_sources == other.argument_sources
    }
}
impl StaticSourceActualIdentityV1 {
    fn same_original_source_v1(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.source, &other.source)
            && self.candidates == other.candidates
            && self.argument_transport == other.argument_transport
            && self.argument_decisions == other.argument_decisions
            && self.argument_sources.len() == other.argument_sources.len()
            && self.argument_sources.iter().all(|(ordinal, plan)| {
                other
                    .argument_sources
                    .get(ordinal)
                    .is_some_and(|other| Rc::ptr_eq(plan, other))
            })
            && self.core_arguments.len() == other.core_arguments.len()
            && self.core_arguments.iter().all(|(ordinal, receipt)| {
                other
                    .core_arguments
                    .get(ordinal)
                    .is_some_and(|other| Rc::ptr_eq(receipt, other))
            })
    }
}
impl Eq for StaticSourceActualIdentityV1 {}

impl StaticIncomingSourceV1 {
    /// Match the selected declaration with the original retained target.
    pub(super) fn matches_static_input_contract_v1(
        &self,
        selected: &VerifiedSelectedCallableBatchMapV1,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> bool {
        contract.mode == CallableParameterDeclarationModeV1::StaticBoxMethod
            && contract.batch_slot == self.target_batch_slot()
            && matches!(selected.key_for_batch_slot(contract.batch_slot),
                Some(SelectedNormalCallableKeyV1::Cataloged(key)) if key == self.target())
            && contract.parameters.len() == self.parameters().len()
            && contract
                .parameters
                .iter()
                .zip(self.parameters())
                .enumerate()
                .all(|(ordinal, (parameter, original))| {
                    parameter.ordinal as usize == ordinal
                        && parameter.binding == original.binding
                        && parameter.kind == original.kind
                        && (parameter.kind.is_ordinary_borrowed_handle() || parameter.kind.is_exact_text_v1())
                })
    }
}

/// Read the retained call's borrowed argument coordinates in declaration order.
pub(super) fn matches_original_static_incoming_v1(
    row: &super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1,
    original: &StaticIncomingSourceV1,
) -> bool {
    row.callee == original.callee_owner()
        && &row.call == original.call_site()
        && original.argument_sites().len() == original.parameters().len()
        && row
            .arguments
            .iter()
            .map(|(ordinal, site, binding)| (*ordinal, site, *binding))
            .eq(original
                .parameters()
                .iter()
                .zip(original.argument_sites())
                .filter(|(formal, _)| formal.kind.is_ordinary_borrowed_handle() || formal.kind.is_exact_text_v1())
                .map(|(formal, site)| (formal.ordinal, site, formal.binding)))
}

/// Match the retained call, formal, source operand and physical argument ordinal.
pub(super) fn original_static_borrowed_argument_v1<'a>(
    original: &'a Rc<StaticIncomingSourceV1>,
    identity: &'a StaticSourceActualIdentityV1,
    rows: &PreparedBorrowedCallActualsV1,
    ordinal: u32,
) -> Option<(
    &'a crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1,
    &'a BorrowedCallActualCandidateV1,
)> {
    let index = ordinal as usize;
    let parameter = original.parameters().get(index)?;
    let candidate = identity.candidates.get(index)?;
    (Rc::ptr_eq(&identity.source, original)
        && original.parameters().len() == identity.candidates.len()
        && original.argument_sites().len() == original.parameters().len()
        && rows.ordered_arguments.len() == original.parameters().len()
        && parameter.ordinal == ordinal
        && parameter.binding.owner() == original.callee_owner()
        && candidate.ordinal == ordinal
        && original.argument_sites().get(index) == Some(&candidate.site)
        && matches!(rows.ordered_arguments.get(index),
            Some(LocalCallArgumentV1::BorrowedActual { ordinal: observed, site })
                if *observed == ordinal && site == &candidate.site))
    .then_some((parameter, candidate))
}

/// Integer evidence is supplied by the original source issuer.
pub(super) fn has_original_integer_static_input_v1(
    original: &Rc<StaticIncomingSourceV1>,
    identity: &StaticSourceActualIdentityV1,
    staged: &PreparedBorrowedCallActualsV1,
    ordinal: u32,
) -> bool {
    identity.argument_transport.len() == identity.candidates.len()
        && identity.argument_transport.get(ordinal as usize) == Some(&StaticArgumentTransportV1::I64)
        && staged.opaque_actuals.is_empty()
        && original_static_borrowed_argument_v1(original, identity, staged, ordinal).is_some()
}

/// Passive argument plans borrow the complete original source census. They must
/// not insert omitted callers into the legacy static-observation projection.
pub(in crate::mir::normal_callable_semantic_package) fn original_static_source_v1<'a>(
    prepared: &'a PreparedBorrowedFormalIngressV1,
    call: &OwnedExprSiteV1,
) -> Result<Option<&'a Rc<StaticIncomingSourceV1>>, String> {
    let mut rows = prepared
        .source_incoming
        .source_rows_v1()
        .filter(|row| &row.call == call);
    let Some(row) = rows.next() else {
        return Ok(None);
    };
    if rows.next().is_some() {
        return Err(freeze("borrowed-static/core-source-identity"));
    }
    let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(source) = &row.source
    else {
        return Ok(None);
    };
    if let Some(legacy) = prepared.source_incoming.static_observations().get(call) {
        if !Rc::ptr_eq(legacy.as_ref().map_err(Clone::clone)?, source) {
            return Err(freeze("borrowed-static/core-source-identity"));
        }
    }
    Ok(Some(source))
}

impl PreparedBorrowedFormalIngressV1 {
    /// Retain the original target and its input choice before any result
    /// consumer asks for ordered arguments.
    pub(in crate::mir::normal_callable_semantic_package) fn has_tagged_static_source_call_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<bool, String> {
        Ok(original_static_source_v1(self, site)?
            .is_some_and(|original| self.has_tagged_static_input_v1(
                original.callee_owner(), original.parameters(),
            )))
    }

    /// Every call of a callee whose formals can hold Text is one source
    /// cohort, so a literal sibling keeps the same input at any position.
    pub(in crate::mir::normal_callable_semantic_package) fn has_finite_text_source_cohort_v1(
        &self,
        source: &StaticIncomingSourceV1,
    ) -> bool {
        self.original_finite_forward_input_request_v1(source.callee_owner())
            || source.parameters().iter().any(|formal| {
                matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle)
                    && self.source_value_sum_v1(formal.binding).is_some_and(|sum| {
                        sum.alternatives().contains(
                            &super::super::borrowed_formal_source::SourceValueAlternativeV1::Text)
                    })
            })
    }

    /// Source projection uses the same original destination purpose as admission.
    pub(in crate::mir::normal_callable_semantic_package) fn has_finite_forward_source_call_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<bool, String> {
        Ok(
            original_static_source_v1(self, site)?.is_some_and(|source| {
                self.original_finite_forward_input_request_v1(source.callee_owner())
            }),
        )
    }
}

/// The SAME original ordinary Text call source; classification only, never an
/// executable result/ABI grant. A genuine method is selected before Array/Core.
pub(super) fn ordinary_text_argument_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    site: &OwnedExprSiteV1,
    method: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
) -> Result<Option<Rc<StaticIncomingSourceV1>>, String> {
    let Some(source) = original_static_source_v1(prepared, site)? else {
        return Ok(None);
    };
    if !matches!(source.source_result(), crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::ExactString) {
        return Ok(None);
    }
    if method.owner() != site.owner() || method.site() != site.site()
        || !std::sync::Arc::ptr_eq(source.method_source(), method)
        || source.call_site() != site
        || source.call_result_evidence().is_some_and(|row| row.static_target_key() != Some(source.target())
            || row.result_representation() != crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1::ExactString)
    { return Err(freeze("borrowed-actual/text-call-source-identity")); }
    Ok(Some(Rc::clone(source)))
}

/// Shared original Core argument identity; source admission grants no frame,
/// input or executable result. Both Static and Instance bind that same frame later.
pub(super) fn core_argument_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1, site: &OwnedExprSiteV1,
    method: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    formal: &CallableParameterContractKindV1,
) -> Result<Option<Rc<crate::mir::normal_callable_semantic_package::core_method_source::OrdinaryCoreSourceCallV1>>, String>{
    let Some(receipt) = prepared.ordinary_core_source_v1(site) else {
        return Ok(None);
    };
    if !receipt.matches_original_argument_v1(site, method, formal) {
        return Err(freeze("borrowed-static/core-source-identity"));
    }
    Ok(Some(Rc::clone(receipt)))
}

impl OrdinaryNewClaimLedgerV1 {
    /// Original constructor provider arguments use the same ordinary actual
    /// issuer. No Home observation, terminal membership or input finish is made.
    pub(in crate::mir::normal_callable_semantic_package) fn stage_provider_static_actuals_v1(
        &mut self,
        constructors: &crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1,
        claims: &crate::mir::normal_callable_semantic_package::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        contracts: &OwnedCallableParameterContractsV1,
    ) -> Result<(), String> {
        let sources = constructors.provider_static_sources_v1(claims, selected)?;
        for provider in sources {
            let (caller, site, target, literals) = provider
                .original_call_v1()
                .ok_or_else(|| freeze("provider-static/call-source-missing"))?;
            let Some(prepared) = self.borrowed_formal_source.as_ref() else {
                continue;
            };
            let source = prepared.as_ref().map_err(Clone::clone)?;
            // Eligibility selects only the original whole-input family. An
            // unrelated provider keeps its existing source owner and refusal.
            if source.scalar_qualified_source_call_v1(&site)?.is_none() {
                continue;
            }
            let original = source
                .source_incoming
                .static_observations()
                .get(&site)
                .ok_or_else(|| freeze("provider-static/incoming-missing"))?
                .as_ref()
                .map_err(Clone::clone)?;
            if original.caller() != caller
                || original.call_site() != &site
                || original.target() != target
                || original.qualified_scalar_result_v1().is_none()
                || !original.catalog_brand().is_same(claims.catalog_brand())
                || original.argument_sites().len() != literals.len()
                || literals.len() != target.arity() as usize
            {
                return Err(freeze("provider-static/incoming-source-drift"));
            }
            let candidates: Vec<_> = original.argument_sites().iter().zip(literals).enumerate()
                .map(|(ordinal, (site, literal))| BorrowedCallActualCandidateV1 {
                    ordinal: ordinal as u32,
                    site: site.clone(),
                    value: match literal {
                        crate::mir::normal_callable_semantic_package::QualifiedStaticCallArgumentKindV1::Integer(value) => BorrowedCallActualValueV1::Integer(*value),
                        crate::mir::normal_callable_semantic_package::QualifiedStaticCallArgumentKindV1::Bool(value) => BorrowedCallActualValueV1::Bool(*value),
                    },
                }).collect();
            let rows = prepare_borrowed_call_actuals_v1(
                prepared,
                contracts,
                &site,
                &candidates,
                &[],
                None,
                &mut |_| None,
            )?;
            if rows.is_none() {
                return Err(freeze("provider-static/actuals-missing"));
            }
            stage_borrowed_call_actuals_v1(&mut self.borrowed_formal_actuals, &site, Ok(rows));
            self.borrowed_formal_actuals
                .get(&site)
                .ok_or_else(|| freeze("provider-static/actuals-unstaged"))?
                .as_ref()
                .map_err(Clone::clone)?;
        }
        Ok(())
    }
}

/// Select passive expression inputs before the primitive executable issuer.
/// Original source membership and Core identity, never a failed-issuer retry.
pub(super) fn selects_static_expression_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    call: &OwnedExprSiteV1,
    actuals: &[BorrowedCallActualCandidateV1],
    original: Option<&Rc<StaticIncomingSourceV1>>,
) -> Result<bool, String> {
    let mut core_source = false;
    for actual in actuals {
        let BorrowedCallActualValueV1::MethodCall(method) = &actual.value else {
            continue;
        };
        let site = OwnedExprSiteV1::new(call.owner(), actual.site.clone());
        core_source |= prepared
            .ordinary_core_source_v1(&site)
            .is_some_and(|receipt| std::sync::Arc::ptr_eq(method, receipt.source().source()))
            || ordinary_argument_call_source_v1(prepared, &site, method)?.is_some_and(|source|
                original.is_some_and(|outer| outer.parameters()
                    .get(actual.ordinal as usize).is_some_and(|formal|
                        source.accepts_argument_formal_v1(&formal.kind))));
    }
    let tagged_forward = original.is_some_and(|source|
        prepared.has_tagged_static_input_v1(source.callee_owner(), source.parameters()));
    let source_expression = actuals.iter().any(|actual| match actual.value {
        BorrowedCallActualValueV1::Expression
        | BorrowedCallActualValueV1::String(_)
        | BorrowedCallActualValueV1::Binding(_) => true,
        BorrowedCallActualValueV1::SelfRooted { root, .. } => prepared.source_value_sum_v1(root).is_some_and(|sum| sum.text_only()),
        _ => false,
    });
    let finite_cohort = original.is_some_and(|source| prepared.has_finite_text_source_cohort_v1(source));
    let sibling_source = finite_cohort
        && actuals.iter().all(|actual| {
            !matches!(actual.value, BorrowedCallActualValueV1::MethodCall(_))
                || prepared
                    .ordinary_core_source_v1(&OwnedExprSiteV1::new(
                        call.owner(),
                        actual.site.clone(),
                    ))
                    .is_some()
        });
    // Input observation retains the original target and input demand only.
    // Result meaning is issued separately from the same completed Return owner.
    let ordinary_input_source = original.is_some_and(|source|
        source.carries_owned_dynamic_result_v1()
            || (source.qualified_scalar_result_v1().is_some()
                && crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1::owning_ordinary_source_input_cohort_v1(source.parameters())));
    let signed_expression_cohort = original.is_some_and(|source|
        prepared.has_signed_static_expression_input_v1(source.callee_owner()));
    let declared_text_input = original.is_some_and(|source|
        source.parameters().iter().any(|formal| formal.kind.is_exact_text_v1()));
    let carrier_source = actuals.iter().any(|actual|
        matches!(actual.value, BorrowedCallActualValueV1::BorrowedCarrier(_)));
    Ok(original.is_some()
        && (carrier_source || core_source || source_expression || sibling_source || ordinary_input_source
            || tagged_forward || signed_expression_cohort || declared_text_input))
}

pub(super) fn prepare_static_source_actuals_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &OwnedCallableParameterContractsV1,
    call: &OwnedExprSiteV1,
    actuals: &[BorrowedCallActualCandidateV1],
) -> Result<Option<PreparedBorrowedCallActualsV1>, String> {
    let original = original_static_source_v1(prepared, call)?;
    let source_expression = selects_static_expression_source_v1(prepared, call, actuals, original)?;
    prepare_selected_static_source_actuals_v1(prepared, contracts, call, actuals, original, source_expression)
}

pub(super) fn prepare_selected_static_source_actuals_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &OwnedCallableParameterContractsV1,
    call: &OwnedExprSiteV1,
    actuals: &[BorrowedCallActualCandidateV1],
    original: Option<&Rc<StaticIncomingSourceV1>>,
    source_expression: bool,
) -> Result<Option<PreparedBorrowedCallActualsV1>, String> {
    // A zero-input CurrentOwner call retains the SAME original source without
    // inventing an opaque-argument fact. It is still SourceStatic, not Ready.
    let opaque_source = prepared
        .static_arguments
        .keys()
        .any(|(site, _)| site == call);
    let original_source = original
        .is_some_and(|source| {
            source.is_zeroarg_i64_v1()
                || (source.qualified_scalar_result_v1().is_some() && crate::mir::resolved_value_profile::expression_position::CallExecutorV1::at(call.site()).is_argument_frame())
                || source.is_current_owner_i64_source_v1()
                || source.is_current_owner_bool_source_v1()
                || prepared.is_static_terminal_source_v1(source)
                || source_expression
                || matches!(source.source_result(), crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::ExactString)
        });
    if !opaque_source && !original_source {
        return Ok(None);
    }
    let source = original.ok_or_else(|| freeze("borrowed-static/source-observation-missing"))?;
    prepare_original_static_source_actuals_v1(
        prepared, contracts, call, actuals, source, source_expression,
    )
}

/// Stage the original input from a callee completion that proves Text exits.
pub(in crate::mir::normal_callable_semantic_package) fn prepare_completed_static_lifecycle_actuals_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &OwnedCallableParameterContractsV1,
    call: &OwnedExprSiteV1,
    actuals: &[BorrowedCallActualCandidateV1],
    selected: &VerifiedSelectedCallableBatchMapV1,
    completed: &VerifiedCallableResultContractBuilderV1,
) -> Result<Option<PreparedBorrowedCallActualsV1>, String> {
    use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1;

    let Some(original) = original_static_source_v1(prepared, call)? else {
        return Ok(None);
    };
    if !matches!(
        original.source_result(),
        VerifiedCallableResultDispositionV1::Unavailable(_) | VerifiedCallableResultDispositionV1::NullableText(_)
    ) || !original.has_exact_i64_inputs_v1()
        || completed.completed_static_lifecycle_class_v1(selected, original).is_none()
    {
        return Ok(None);
    }
    let source_expression = selects_static_expression_source_v1(prepared, call, actuals, Some(original))?;
    prepare_original_static_source_actuals_v1(
        prepared,
        contracts,
        call,
        actuals,
        original,
        source_expression,
    )
}

fn prepare_original_static_source_actuals_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &OwnedCallableParameterContractsV1,
    call: &OwnedExprSiteV1,
    actuals: &[BorrowedCallActualCandidateV1],
    source: &Rc<StaticIncomingSourceV1>,
    source_expression: bool,
) -> Result<Option<PreparedBorrowedCallActualsV1>, String> {
    let reject = || freeze("borrowed-static/source-actual-identity");
    let contract = source.retained_contract_v1().require_from_v1(
        contracts, || freeze("borrowed-static/target-contract"), reject, reject,
    )?;
    if source.call_site() != call || actuals.len() != contract.parameters.len() {
        return Err(reject());
    }
    use BorrowedFormalActualSourceV1 as Source;
    use StaticArgumentTransportV1 as Transport;
    let mut arguments = Vec::with_capacity(actuals.len());
    let mut argument_transport = Vec::with_capacity(actuals.len());
    let mut core_arguments = BTreeMap::new();
    let mut argument_decisions = Vec::with_capacity(actuals.len());
    use StaticArgumentProjectionV1 as Projection;
    for (index, (formal, actual)) in contract.parameters.iter().zip(actuals).enumerate() {
        if actual.ordinal != formal.ordinal || source.argument_sites().get(index) != Some(&actual.site) {
            return Err(reject());
        }
        if let Some(fact) = prepared
            .static_arguments
            .get(&(call.clone(), actual.ordinal))
        {
            if !Rc::ptr_eq(fact.retained_call_source(), source)
                || fact.call() != call
                || fact.ordinal() != actual.ordinal
                || fact.use_site().site() != &actual.site
                || fact.target_formal() != formal.binding
                || source.method_source().arguments()[index].entry_read()
                    != Some((fact.binding(), Some(fact.formal())))
                || !actual.corroborates_entry_read(fact.binding(), fact.formal())
            {
                return Err(freeze("borrowed-static/forward-source-identity"));
            }
        }
        let unavailable = || {
            if crate::config::env::builder_debug_enabled() {
                eprintln!(
                    "[static-actual/source] call={call:?} ordinal={} formal={:?} value={:?}",
                    actual.ordinal, formal.kind, actual.value
                );
            }
            freeze("borrowed-static/source-actual-unavailable")
        };
        let tagged_checked_input = formal.kind == CallableParameterContractKindV1::OpaqueHandle
            && source.required_i64_arguments().contains(&actual.ordinal)
            && prepared.has_tagged_static_input_v1(source.callee_owner(), source.parameters());
        // Literal types and newly constructed objects have static source types.
        // A Dynamic read is resolved and checked by the original argument frame.
        if formal.kind.is_exact_text_v1() && matches!(&actual.value,
            BorrowedCallActualValueV1::Integer(_) | BorrowedCallActualValueV1::Bool(_)
                | BorrowedCallActualValueV1::Null | BorrowedCallActualValueV1::FreshConstruction(_))
        {
            return Err(freeze("borrowed-static/text-formal-domain"));
        }
        let forwarded = super::static_selected_actual::original_tagged_forward_source_v1(
            prepared, source, actual,
        );
        let retained_forward = prepared.static_arguments.contains_key(&(call.clone(), actual.ordinal));
        let takes_home = formal.demand == crate::mir::resolved_semantics::HomeDemandV1::Home;
        let borrowed_formal = formal.kind.is_ordinary_borrowed_handle() || formal.kind.is_exact_text_v1();
        let finite_integer = matches!(actual.value,
            BorrowedCallActualValueV1::Scalar(_, SourceScalarKind::Integer))
            && formal.kind == CallableParameterContractKindV1::OpaqueHandle
            && prepared.source_value_sum_v1(formal.binding).is_some_and(|sum| sum.signed_only());
        let mut requires_frame = forwarded.is_none() && (finite_integer
            || matches!(actual.value,
                BorrowedCallActualValueV1::Expression | BorrowedCallActualValueV1::String(_)
                | BorrowedCallActualValueV1::Binding(_) | BorrowedCallActualValueV1::BorrowedCarrier(_))
            || matches!(actual.value, BorrowedCallActualValueV1::SelfRooted { .. }) && !retained_forward);
        let transport = match &actual.value {
            BorrowedCallActualValueV1::String(_)
            | BorrowedCallActualValueV1::SelfRooted { .. }
            | BorrowedCallActualValueV1::Binding(_)
            | BorrowedCallActualValueV1::Expression
                if formal.kind.is_exact_text_v1() => Transport::Unproved,
            BorrowedCallActualValueV1::Integer(value) => {
                Transport::project_original_v1(prepared, &Source::Integer(*value))
            }
            BorrowedCallActualValueV1::FreshConstruction(construction)
                if prepared.has_original_fresh_take_v1(call, actual.ordinal, construction, contracts)? => Transport::Unproved,
            BorrowedCallActualValueV1::Home { binding, root, acquisition, moved }
                if binding.owner() == call.owner()
                    && root.owner() == call.owner()
                    && acquisition.owner() == call.owner()
                    && match moved {
                        Some(moved) => {
                            takes_home && moved.site() == &actual.site
                                && moved.is_move()
                        }
                        None => {
                            formal.demand == crate::mir::resolved_semantics::HomeDemandV1::Handle
                                && formal.kind.is_ordinary_borrowed_handle()
                        }
                    } =>
            {
                // Retain the original read. The common actual constructor
                // proves its acquisition and keeps the caller's Home for a borrow.
                Transport::Unproved
            }
            BorrowedCallActualValueV1::Expression
                if matches!(&formal.kind,
                CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64()) =>
            {
                Transport::Unproved
            }
            BorrowedCallActualValueV1::Expression
                if source_expression
                    && matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle) =>
            {
                Transport::Unproved
            }
            BorrowedCallActualValueV1::Bool(_) | BorrowedCallActualValueV1::Null
                if tagged_checked_input => Transport::CheckedTaggedBorrow,
            BorrowedCallActualValueV1::Bool(_) | BorrowedCallActualValueV1::Null => Transport::Unproved,
            BorrowedCallActualValueV1::String(_) if formal.kind.is_ordinary_borrowed_handle() => {
                Transport::Unproved
            }
            BorrowedCallActualValueV1::BorrowedCarrier(BorrowedCarrierOriginV1::Local(read))
                if read.binding().owner() == call.owner()
                    && (formal.kind == CallableParameterContractKindV1::OpaqueHandle
                        || formal.kind.is_exact_text_v1()) =>
            {
                Transport::BorrowedCarrier
            }
            BorrowedCallActualValueV1::BorrowedCarrier(BorrowedCarrierOriginV1::ComputedRoot(frame))
                if frame.matches_argument_site_v1(call, actual.ordinal, &actual.site)
                    && (formal.kind == CallableParameterContractKindV1::OpaqueHandle
                        || formal.kind.is_exact_text_v1()) =>
            {
                Transport::BorrowedCarrier
            }
            BorrowedCallActualValueV1::Binding(binding)
                if binding.owner() == call.owner() && formal.kind.is_ordinary_borrowed_handle() =>
            {
                Transport::Unproved
            }
            BorrowedCallActualValueV1::Scalar(binding, kind) if binding.owner() == call.owner() => {
                Transport::project_original_v1(
                    prepared, &Source::Scalar { binding: *binding, kind: *kind },
                )
            }
            BorrowedCallActualValueV1::SelfRooted { binding, root } => {
                let tagged_input = forwarded.is_some();
                let transport = if retained_forward {
                    Transport::project_original_v1(
                        prepared, &Source::Forwarded { binding: *binding, formal: *root },
                    )
                } else if tagged_input {
                    Transport::TaggedBorrow
                } else if binding.owner() == call.owner()
                    && root.owner() == call.owner()
                    && formal.kind.is_ordinary_borrowed_handle()
                    && prepared.source_value_sum_v1(*root).is_some_and(|sum| sum.text_only())
                {
                    // Text source stays passive and supplies no Integer proof.
                    Transport::Unproved
                } else {
                    return Err(freeze("borrowed-static/forward-source-missing"));
                };
                if transport != Transport::I64
                    && ((tagged_input && tagged_checked_input)
                        || (source.is_current_owner_i64_source_v1()
                            && formal.kind.is_ordinary_borrowed_handle()
                            && prepared.checked_static_input(formal.binding)))
                {
                    Transport::CheckedTaggedBorrow
                } else {
                    transport
                }
            }
            BorrowedCallActualValueV1::MethodCall(method) => {
                let site = OwnedExprSiteV1::new(call.owner(), actual.site.clone());
                if let Some(original) = ordinary_argument_call_source_v1(prepared, &site, method)? {
                    if !original.accepts_argument_formal_v1(&formal.kind) {
                        return Err(freeze("borrowed-static/text-formal-domain"));
                    }
                } else {
                    let receipt = core_argument_source_v1(prepared, &site, method, &formal.kind)?
                        .ok_or_else(unavailable)?;
                    core_arguments.insert(actual.ordinal, receipt);
                }
                requires_frame = true;
                Transport::Unproved
            }
            _ => return Err(unavailable()),
        };
        let argument = match &formal.kind {
            kind if kind.is_ordinary_borrowed_handle()
                && matches!(actual.value, BorrowedCallActualValueV1::Expression)
                && source_expression
                && prepared
                    .source_value_sum_v1(formal.binding)
                    .is_some_and(|sum| sum.signed_only()) =>
            {
                LocalCallArgumentV1::Expression {
                    ordinal: actual.ordinal,
                    site: actual.site.clone(),
                }
            }
            kind if kind.is_ordinary_borrowed_handle() || kind.is_exact_text_v1() => LocalCallArgumentV1::BorrowedActual {
                ordinal: actual.ordinal,
                site: actual.site.clone(),
            },
            CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64() => {
                match actual.value {
                    BorrowedCallActualValueV1::Integer(value) => {
                        LocalCallArgumentV1::Integer(value)
                    }
                    BorrowedCallActualValueV1::Scalar(binding, SourceScalarKind::Integer)
                        if binding.owner() == call.owner() =>
                    {
                        LocalCallArgumentV1::Scalar(binding)
                    }
                    BorrowedCallActualValueV1::Expression
                    | BorrowedCallActualValueV1::MethodCall(_) => LocalCallArgumentV1::Expression {
                        ordinal: actual.ordinal,
                        site: actual.site.clone(),
                    },
                    _ if source.is_current_owner_i64_source_v1()
                        && !matches!(
                            &actual.value,
                            BorrowedCallActualValueV1::Bool(_)
                                | BorrowedCallActualValueV1::Null
                                | BorrowedCallActualValueV1::Scalar(_, SourceScalarKind::Bool)
                        ) =>
                    {
                        // No I64 source proof yet. Keep the original incoming
                        // inventory passive without staging a selected call.
                        return Ok(None);
                    }
                    _ => return Err(freeze("borrowed-static/nonopaque-integer-unproved")),
                }
            }
            _ => return Err(freeze("borrowed-static/input-contract-unsupported")),
        };
        let projection = if !borrowed_formal {
            match argument {
                LocalCallArgumentV1::Expression { .. } => Projection::PlainExpression,
                _ => Projection::Plain,
            }
        } else if let Some(value) = forwarded {
            Projection::Value(value)
        } else {
            match &actual.value {
                BorrowedCallActualValueV1::FreshConstruction(_) => Projection::FreshTakenHome,
                BorrowedCallActualValueV1::Home { .. } => Projection::Home,
                BorrowedCallActualValueV1::Integer(value) => Projection::Value(Source::Integer(*value)),
                BorrowedCallActualValueV1::Bool(value) => Projection::Value(Source::Bool(*value)),
                BorrowedCallActualValueV1::Null => Projection::Value(Source::Null),
                BorrowedCallActualValueV1::Scalar(binding, kind) => Projection::Value(Source::Scalar {
                    binding: *binding,
                    kind: *kind,
                }),
                BorrowedCallActualValueV1::SelfRooted { .. }
                    if !formal.kind.is_exact_text_v1() && retained_forward => Projection::RetainedForward,
                _ => Projection::Frame,
            }
        };
        argument_decisions.push(StaticArgumentDecisionV1 {
            requires_frame, takes_home, projection, ordered_argument: argument.clone(),
        });
        arguments.push(argument);
        argument_transport.push(transport);
    }
    Ok(Some(PreparedBorrowedCallActualsV1 {
        opaque_actuals: Box::new([]),
        ordered_arguments: arguments.into_boxed_slice(),
        static_executable_arguments: Box::new([]),
        dynamic_invocation_arguments: None,
        phase: BorrowedCallActualEvidencePhaseV1::SourceStatic(StaticSourceActualIdentityV1 {
            source: Rc::clone(source),
            candidates: actuals.to_vec().into_boxed_slice(),
            argument_transport: argument_transport.into_boxed_slice(),
            argument_decisions: argument_decisions.into_boxed_slice(),
            core_arguments,
            argument_sources: BTreeMap::new(),
        }),
    }))
}











#[cfg(test)]
#[path = "ordinary_new_borrowed_static_source_actual_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ordinary_new_borrowed_static_selected_actual_tests.rs"]
mod selected_actual_tests;

#[cfg(test)]
#[path = "ordinary_new_borrowed_static_local_issuer_tests.rs"]
mod local_issuer_tests;

pub(in crate::mir::normal_callable_semantic_package) use super::static_argument_projection::{
    project_pending_static_source_arguments_v1, project_pending_current_owner_static_source_arguments_v1,
    project_pending_static_source_arguments_for_route_v1,
};
pub(super) use super::static_argument_projection::checked_executable_qualified_arguments_v1;
