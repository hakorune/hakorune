//! Original ordinary result sources, shared by expression and Call owners.
//! Source qualification grants no executable input, result ABI or Home.
use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;
use super::static_source::{
    ordinary_text_argument_source_v1, validate_qualified_argument_sources_v1,
    validate_static_source_actuals_v1,
};
use super::*;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::result_contract::CompletedCallResultSourceV1;
use crate::mir::normal_callable_semantic_package::StaticIncomingSourceV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    BorrowedCallArgumentsV1, LocalCallResultClassV1, LocalCallResultSourceV1,
};
use std::rc::Rc;

/// Original ordinary call syntax only. Instance result meaning is supplied
/// later by completed_instance_result_v1, never by an opaque destination.
#[derive(Debug, Clone)]
pub(super) struct OrdinaryArgumentCallSourceV1 {
    source: BorrowedIncomingSourceV1,
    method: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
}
impl PartialEq for OrdinaryArgumentCallSourceV1 {
    fn eq(&self, other: &Self) -> bool {
        self.source.same_source(&other.source)
            && std::sync::Arc::ptr_eq(&self.method, &other.method)
    }
}
impl Eq for OrdinaryArgumentCallSourceV1 {}
impl OrdinaryArgumentCallSourceV1 {
    pub(super) fn call_site(&self) -> &OwnedExprSiteV1 {
        self.source.call_site()
    }
    pub(super) fn accepts_argument_formal_v1(
        &self,
        kind: &CallableParameterContractKindV1,
    ) -> bool {
        let scalar = matches!(&self.source, BorrowedIncomingSourceV1::Static(source)
            if matches!(source.source_result(), crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::ExactI64 { .. }));
        if scalar {
            matches!(kind, CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64())
        } else {
            matches!(kind, CallableParameterContractKindV1::OpaqueHandle) || kind.is_exact_text_v1()
        }
    }
    pub(super) fn method_source(
        &self,
    ) -> &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1> {
        &self.method
    }
    pub(super) fn validate_input_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        prepared: &PreparedBorrowedFormalIngressV1,
        contracts: Option<&crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1>,
    ) -> Result<(), String> {
        let reject = || freeze("borrowed-actual/text-call-source-identity");
        if input.owner() != self.call_site().owner()
            || !input
                .core()
                .method_call_source_v1(self.call_site().site())
                .is_some_and(|method| std::sync::Arc::ptr_eq(method, &self.method))
        {
            return Err(reject());
        }
        if let BorrowedIncomingSourceV1::Instance(target) = &self.source {
            let original = crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1::original_instance_input_call_v1(
                prepared, contracts.ok_or_else(reject)?, self.call_site())?.ok_or_else(reject)?;
            if !original.source.same_source(&self.source)
                || !target.matches_receiver(input, &self.method)
            {
                return Err(reject());
            }
        }
        Ok(())
    }
}
/// Preserve the Static Text contract while lending a strict Instance source
/// without classifying its result. Stored targets keep their separate owner.
pub(super) fn original_argument_call_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    site: &OwnedExprSiteV1,
) -> Result<Option<OrdinaryArgumentCallSourceV1>, String> {
    if let Some(source) = original_static_source_v1(prepared, site)? {
        if static_primitive_result_v1(source)? == Some(LocalCallResultClassV1::I64) {
            if source.call_site() != site
                || source.method_source().owner() != site.owner()
                || source.method_source().site() != site.site()
            {
                return Err(freeze("borrowed-actual/text-call-source-identity"));
            }
            return Ok(Some(OrdinaryArgumentCallSourceV1 {
                method: std::sync::Arc::clone(source.method_source()),
                source: BorrowedIncomingSourceV1::Static(Rc::clone(source)),
            }));
        }
        return Ok(
            ordinary_text_argument_source_v1(prepared, site, source.method_source())?.map(
                |source| OrdinaryArgumentCallSourceV1 {
                    method: std::sync::Arc::clone(source.method_source()),
                    source: BorrowedIncomingSourceV1::Static(source),
                },
            ),
        );
    }
    let reject = || freeze("borrowed-actual/text-call-source-identity");
    let mut rows = prepared
        .source_incoming
        .source_rows_with_method_v1()
        .filter(|(row, _)| &row.call == site);
    let Some((row, method)) = rows.next() else {
        return Ok(None);
    };
    if rows.next().is_some() {
        return Err(reject());
    }
    let BorrowedIncomingSourceV1::Instance(target) = &row.source else {
        return Ok(None);
    };
    let method = method.ok_or_else(reject)?;
    if method.owner() != site.owner()
        || method.site() != site.site()
        || target.call_site() != site
        || row.callee != target.callee_owner()
        || target.receiver_site() != method.receiver_site()
        || target.target().namespace()
            != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
        || target.target().name() != method.selector()
        || target.target().arity() != method.arity()
        || target.argument_sites().len() != method.arity() as usize
        || target
            .argument_sites()
            .iter()
            .ne(method.arguments().iter().map(|arg| arg.site()))
    {
        return Err(reject());
    }
    Ok(Some(OrdinaryArgumentCallSourceV1 {
        source: row.source.clone(),
        method: std::sync::Arc::clone(method),
    }))
}
pub(super) fn ordinary_argument_call_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    site: &OwnedExprSiteV1,
    method: &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
) -> Result<Option<OrdinaryArgumentCallSourceV1>, String> {
    let source = original_argument_call_source_v1(prepared, site)?;
    if source
        .as_ref()
        .is_some_and(|source| !std::sync::Arc::ptr_eq(source.method_source(), method))
    {
        return Err(freeze("borrowed-actual/text-call-source-identity"));
    }
    Ok(source)
}

#[derive(Debug, Clone)]
enum OrdinaryResultOriginV1 {
    Static(Rc<StaticIncomingSourceV1>),
    Instance {
        source: LexicalInstanceCallSourceTargetV1,
        completion: CompletedCallResultSourceV1,
    },
}
impl PartialEq for OrdinaryResultOriginV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Static(a), Self::Static(b)) => Rc::ptr_eq(a, b),
            (
                Self::Instance {
                    source: a,
                    completion: at,
                },
                Self::Instance {
                    source: b,
                    completion: bt,
                },
            ) => a == b && at == bt,
            _ => false,
        }
    }
}
impl Eq for OrdinaryResultOriginV1 {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OrdinaryResultSourceLoanV1 {
    source: OrdinaryResultOriginV1,
    result: LocalCallResultClassV1,
    /// The completed callee proves the value within Text, I64, Bool or null.
    finite: bool,
}
impl OrdinaryResultSourceLoanV1 {
    pub(crate) fn result(&self) -> LocalCallResultClassV1 {
        self.result
    }
    pub(crate) fn result_finite_v1(&self) -> bool {
        self.finite
    }
    /// This static carrier retains the original result and a completion loan.
    pub(in crate::mir) fn is_completed_static_carrier_v1(&self) -> bool {
        use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1;
        self.result.is_carrier() && self.static_source().is_some_and(|source| {
            matches!(source.source_result(), VerifiedCallableResultDispositionV1::Unavailable(_) | VerifiedCallableResultDispositionV1::NullableText(_))
        })
    }

    pub(crate) fn has_ordinary_static_input_v1(&self) -> bool {
        self.static_source().is_some_and(|source|
            crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1::owning_ordinary_source_input_cohort_v1(source.parameters()))
    }
    pub(crate) fn static_source(&self) -> Option<&Rc<StaticIncomingSourceV1>> {
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => Some(source),
            _ => None,
        }
    }
    pub(crate) fn instance_source(&self) -> Option<&LexicalInstanceCallSourceTargetV1> {
        match &self.source {
            OrdinaryResultOriginV1::Instance { source, .. } => Some(source),
            _ => None,
        }
    }
    pub(crate) fn call_site(&self) -> &OwnedExprSiteV1 {
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => source.call_site(),
            OrdinaryResultOriginV1::Instance { source, .. } => source.call_site(),
        }
    }
    pub(crate) fn receiver_site(&self) -> &SourceExprSiteV1 {
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => source.method_source().receiver_site(),
            OrdinaryResultOriginV1::Instance { source, .. } => source.receiver_site(),
        }
    }
    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => source.argument_sites(),
            OrdinaryResultOriginV1::Instance { source, .. } => source.argument_sites(),
        }
    }
    pub(crate) fn target(&self) -> &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1 {
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => source.target(),
            OrdinaryResultOriginV1::Instance { source, .. } => source.target(),
        }
    }
    pub(crate) fn corroborates_input_v1(&self, input: ResolvedOwnerLoweringInputV1<'_>) -> bool {
        let Some(call) = input
            .core()
            .method_call_source_v1(self.call_site().site())
        else {
            return false;
        };
        match &self.source {
            OrdinaryResultOriginV1::Static(source) => {
                std::sync::Arc::ptr_eq(call, source.method_source())
            }
            OrdinaryResultOriginV1::Instance { source, .. } => {
                source.call_site().owner() == input.owner()
                    && source.matches_receiver(input, call)
                    && source.target().name() == call.selector()
                    && source.target().arity() == call.arity()
            }
        }
    }
}

/// Select the retained source role once; a selected refusal never tries another writer.
/// Default-off (builder debug flag): why no ordinary instance Text result was lent for a call.
#[inline(never)]
fn ordinary_result_absent<T>(site: &OwnedExprSiteV1, why: &str) -> Result<Option<T>, String> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[ordinary-result] none site={site:?}: {why}");
    }
    Ok(None)
}

pub(in crate::mir::normal_callable_semantic_package) fn source_ordinary_result_arguments_v1(
    source: &Result<PreparedBorrowedFormalIngressV1, String>,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    targets: &super::super::PreparedLexicalInstanceCallSourceTargetsV1,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    completed: Option<&crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractBuilderV1>,
    expression: Option<
        &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    static_return: bool,
    checked_local_text_inputs: bool,
) -> Result<Option<BorrowedCallArgumentsV1>, String> {
    let Ok(prepared) = source else {
        return ordinary_result_absent(site, "the prepared source ingress is unavailable");
    };
    if let Some(original) = original_static_source_v1(prepared, site)? {
        // The scalar expression loan belongs to a CallArgument frame. Other
        // scalar consumers keep their existing input protocol, selected from
        // the source purpose before any protocol validation is attempted.
        let actuals = pending.get(site).and_then(|rows| rows.as_ref().ok());
        let carrier_input = actuals.is_some_and(|rows| rows.has_qualified_carrier_argument_v1(original));
        let tagged = carrier_input
            || prepared.has_tagged_static_input_v1(original.callee_owner(), original.parameters())
                && actuals.is_some_and(|row| row.source_static_snapshot_v1().is_some());
        let scalar_return = expression.is_some_and(|plan| original.is_scalar_return_source_v1(plan))
            && (carrier_input || original.has_exact_i64_inputs_v1()
                || (prepared.can_extend_static_return_v1(original) && pending.contains_key(site)));
        let completed_class = completed
            .and_then(|rows| rows.completed_static_lifecycle_class_v1(selected, original));
        let carrier_return = static_return
            && expression.is_some_and(|plan| original.is_return_root_v1(plan))
            && completed_class.is_some_and(LocalCallResultClassV1::is_carrier);
        if static_return && !scalar_return && !carrier_return {
            return ordinary_result_absent(site, "the original static Return uses a different input owner");
        }
        if original.source_scalar_result_v1().is_some()
            && !tagged
            && !expression.is_some_and(|plan| plan.owner() == site.owner()
                && (scalar_return
                    || plan.root().call_argument().is_some()
                    // Any other use site takes this result only while its
                    // actuals are still passive source rows; once another
                    // writer advanced them, that writer keeps the call.
                    || ((crate::mir::resolved_value_profile::expression_position::CallExecutorV1::at(site.site()).is_argument_frame()
                        || crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1::owning_ordinary_source_input_cohort_v1(original.parameters()))
                        && plan.nodes().iter().any(|node| node.site() == site.site()
                            && matches!(node.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall))
                        && pending.get(site).is_some_and(|rows| rows.as_ref().is_ok_and(|rows| rows.source_static_snapshot_v1().is_some())))))
        {
            return ordinary_result_absent(site, "a whole-binding scalar result belongs to its statement-level writer");
        }
        return source_static_result_arguments_v1(
            prepared, pending, contracts, site, original, selected, completed, completed_class, expression,
            checked_local_text_inputs,
        );
    }
    if static_return {
        return Ok(None);
    }
    // An original expression binds the loan. A scalar classifier can also ask
    // whether this exact source has an owned Dynamic result before choosing a writer.
    if expression.is_some_and(|expression| !expression.contains_call_site_v1(site)) {
        return ordinary_result_absent(site, "the expression does not contain the original method call");
    }
    let Some(original) = crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1::original_instance_input_call_v1(prepared, contracts, site)?
        else { return ordinary_result_absent(site, "no original instance input call for the site") };
    // Do not project SelectedStored/PendingStored into this ordinary Instance role.
    let BorrowedIncomingSourceV1::Instance(target) = original.source else {
        return ordinary_result_absent(
            site,
            "the original call is not a plain Instance source (stored or pending stored child)",
        );
    };
    let Some(rows) = completed else {
        return ordinary_result_absent(site, "no completed result contract is available yet (caller walked before its callees complete)");
    };
    let Some(row) = rows.row(target.target_batch_slot()) else {
        return ordinary_result_absent(site, "the callee has no completed result contract row yet");
    };
    let Some((completion, result)) = row.completed_instance_result_v1(selected, &target) else {
        return ordinary_result_absent(site, "no supported result in the completed instance source");
    };
    if expression.is_none() && result != LocalCallResultClassV1::OwnedDynamic {
        return ordinary_result_absent(site, "no text-purpose expression was supplied");
    }
    let reject = || freeze("borrowed-instance/source-identity");
    let retained =
        super::super::original_lexical_target_at_v1(targets, site)?.ok_or_else(reject)?;
    if retained != &target
        || original.callee != target.callee_owner()
        || target.target().namespace()
            != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
    {
        return Err(reject());
    }
    let arguments =
        project_pending_instance_arguments_by_phase_v1(source, pending, contracts, &target, None)?;
    Ok(Some(BorrowedCallArgumentsV1::SourceResult {
        loan: LocalCallResultSourceV1::Ordinary(OrdinaryResultSourceLoanV1 {
            finite: completion.result_finite_v1(),
            source: OrdinaryResultOriginV1::Instance {
                source: target,
                completion,
            },
            result,
        }),
        arguments,
    }))
}

/// Lend the original Static Text/Bool result and input tuple, never an ABI.
/// Once selected, missing/refused actuals remain terminal refusals.
fn static_primitive_result_v1(
    source: &StaticIncomingSourceV1,
) -> Result<Option<LocalCallResultClassV1>, String> {
    use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as R;
    let Some(class) = source.source_scalar_result_v1() else {
        return Ok(None);
    };
    let representation = match class {
        LocalCallResultClassV1::Bool => R::ExactBool,
        _ => R::ExactI64,
    };
    if source.call_result_evidence().is_some_and(|row| {
        row.static_target_key() != Some(source.target())
            || row.result_representation() != representation
    }) {
        return Err(freeze("borrowed-static/core-source-identity"));
    }
    Ok(Some(class))
}

fn source_static_result_arguments_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    original: &Rc<StaticIncomingSourceV1>,
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    completed: Option<&crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractBuilderV1>,
    completed_class: Option<LocalCallResultClassV1>,
    expression: Option<
        &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    checked_local_text_inputs: bool,
) -> Result<Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>, String>
{
    let catalog_text =
        ordinary_text_argument_source_v1(prepared, site, original.method_source())?.is_some();
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1 as Class;
    let result = if original.carries_owned_dynamic_result_v1() {
        let completion = completed.and_then(|rows| rows.row(original.target_batch_slot()));
        if !completion.is_some_and(|row| row.corroborates_static_carrier_v1(selected, original)) {
            return ordinary_result_absent(site, "the static callee's carrier completion is pending");
        }
        Class::OwnedDynamic
    } else if let Some(result) = static_primitive_result_v1(original)? {
        result
    } else if let Some(result) = completed_class {
        // Completion proves the callee's result. The original call owns its
        // inputs, and its established observer retains any pending refusal.
        if result.is_carrier() && !pending.get(site).is_some_and(|actuals| {
            actuals.as_ref().is_ok_and(|rows| {
                rows.source_static_snapshot_v1().is_some()
                    || (matches!(rows.phase, BorrowedCallActualEvidencePhaseV1::Executable)
                        && expression.is_some_and(|plan| original.is_return_root_v1(plan)))
            })
        }) {
            return ordinary_result_absent(site, "the original static carrier inputs are pending");
        }
        result
    } else if catalog_text {
        Class::Text
    } else {
        use crate::mir::callable_result_representation::{
            CallableResultUnavailableReasonV1, VerifiedCallableResultDispositionV1,
        };

        // A complete local Text input does not prove the callee's own result.
        // Report the missing authority only for the original ordered source.
        if checked_local_text_inputs
            && matches!(original.source_result(), VerifiedCallableResultDispositionV1::Unavailable(
                CallableResultUnavailableReasonV1::StaticCallTargetAuthorityUnavailable))
        {
            if let Some(snapshot) = pending.get(site).and_then(|rows| rows.as_ref().ok())
                .and_then(PreparedBorrowedCallActualsV1::source_static_snapshot_v1)
            {
                let identity = validate_static_source_actuals_v1(prepared, snapshot, site, original.required_i64_arguments())?;
                if Rc::ptr_eq(&identity.source, original) {
                    return Err(freeze("static-packet/callee-result-unavailable"));
                }
            }
        }
        return Ok(None);
    };
    // Each carrier branch above corroborated this same completed row.
    let finite = result.is_carrier()
        && completed.and_then(|rows| rows.row(original.target_batch_slot()))
            .is_some_and(|row| row.result_finite_v1());
    let original = Rc::clone(original);
    let reject = || freeze("borrowed-static/core-source-identity");
    let contract = contracts.unique_for_owner(original.callee_owner(), reject, reject,
    )?;
    if contract.batch_slot != original.target_batch_slot()
        || contract.mode != crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::StaticBoxMethod
        || contract.parameters.len() != original.target().arity() as usize
        || contract.parameters.len() != original.parameters().len()
        || contract.parameters.iter().zip(original.parameters()).enumerate().any(|(index, (actual, expected))|
            actual.ordinal as usize != index || actual != expected
                || actual.binding.owner() != contract.owner)
    { return Err(reject()); }
    let incoming = prepared
        .source_incoming
        .project_source_v1(&[contract.owner].into_iter().collect())
        .map_err(|issue| format!("{}: {issue:?}", reject()))?;
    let mut matching = incoming.iter().filter(|row| &row.call == site);
    let row = matching.next().ok_or_else(reject)?;
    if matching.next().is_some()
        || row.callee != contract.owner
        || !matches!(&row.source, BorrowedIncomingSourceV1::Static(retained)
            if Rc::ptr_eq(retained, &original))
    {
        return Err(reject());
    }
    let rows = pending
        .get(site)
        .ok_or_else(|| freeze("borrowed-static/source-unobserved"))?
        .as_ref()
        .map_err(Clone::clone)?;
    let arguments = if let Some(snapshot) = rows.source_static_snapshot_v1() {
        let identity = validate_static_source_actuals_v1(
            prepared,
            snapshot,
            site,
            original.required_i64_arguments(),
        )?;
        if !Rc::ptr_eq(&identity.source, &original) {
            return Err(reject());
        }
        validate_qualified_argument_sources_v1(prepared, pending, site, identity)?;
        snapshot.ordered_arguments.clone()
    } else {
        if !expression.is_some_and(|plan| {
            original.is_scalar_return_source_v1(plan)
                || result.is_carrier() && original.is_return_root_v1(plan)
        }) {
            return Err(freeze("borrowed-static/source-phase-required"));
        }
        super::static_source::checked_executable_qualified_arguments_v1(
            prepared,
            row,
            rows,
            original.required_i64_arguments(),
        )?
        .to_vec()
        .into_boxed_slice()
    };
    Ok(Some(
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1::SourceResult {
            loan:
                crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::Ordinary(
                    OrdinaryResultSourceLoanV1 {
                        source: OrdinaryResultOriginV1::Static(original),
                        result,
                        finite,
                    },
                ),
            arguments,
        },
    ))
}

impl crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1 {
    /// Reborrow the same completed result from the original Call observation.
    /// Execution still requires its independently completed input cohort.
    pub(in crate::mir::normal_callable_semantic_package) fn checked_local_instance_result_v1(
        &self,
        source: &LexicalInstanceCallSourceTargetV1,
    ) -> Result<Option<LocalCallResultClassV1>, String> {
        let Some(observation) =
            self.local_call_for_owner(source.call_site().owner(), source.call_site().site())
        else {
            return Ok(None);
        };
        let Some(LocalCallResultSourceV1::Ordinary(loan)) = observation.result_source() else {
            return Ok(None);
        };
        let OrdinaryResultOriginV1::Instance {
            source: original,
            completion: result_source,
        } = &loan.source
        else {
            return Ok(None);
        };
        let reject = || freeze("borrowed-call/result-not-corroborated");
        let class = loan.result();
        if class != LocalCallResultClassV1::Text && !class.is_carrier() {
            return Err(reject());
        }
        if original != source
            || observation.site() != source.call_site()
            || observation.owner() != source.call_site().owner()
            || observation.result() != class
        {
            return Err(freeze("borrowed-call/result-not-corroborated"));
        }
        let (selected, signatures) = self
            .original_instance_input_issuance
            .get()
            .ok_or_else(reject)?;
        let catalog = self
            .original_parameter_contracts.as_ref();
        let completion = self
            .completion_source_for_owner_v1(source.callee_owner())
            .ok_or_else(reject)?;
        let terminals = self
            .terminal_relation_index
            .get(&source.callee_owner())
            .ok_or_else(reject)?;
        if !result_source.matches_retained(completion, terminals)
            || !result_source.corroborates_instance_result(selected, source, class)
        {
            return Err(freeze("borrowed-call/result-not-corroborated"));
        }
        let prepared = self
            .borrowed_formal_source
            .as_ref()
            .ok_or_else(reject)?
            .as_ref()
            .map_err(Clone::clone)?;
        let incoming =
            Self::original_instance_input_call_v1(prepared, catalog, source.call_site())?
                .ok_or_else(reject)?;
        if incoming.callee != source.callee_owner()
            || !matches!(&incoming.source, BorrowedIncomingSourceV1::Instance(target) if target == source)
        {
            return Err(freeze("borrowed-call/result-not-corroborated"));
        }
        let signature = signatures
            .row(source.target_batch_slot())
            .ok_or_else(reject)?;
        if !signature.matches_source_shape(crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod, source.target().arity() as usize)
        { return Err(freeze("borrowed-call/result-not-corroborated")); }
        let arguments = self
            .checked_completed_original_instance_target_arguments_v1(
                source, selected, catalog, signatures,
            )?
            .ok_or_else(|| {
                format!(
                    "{}: callee={:?} call={:?} class={class:?} pending={:?}",
                    freeze("borrowed-entry/original-input-not-ready"),
                    source.callee_owner(),
                    source.call_site(),
                    self.typed_object_input_completion_diagnostic_v1(source.callee_owner())
                )
            })?;
        if arguments != observation.arguments() {
            return Err(freeze("borrowed-call/disposition-identity"));
        }
        Ok(Some(class))
    }

    pub(in crate::mir) fn corroborate_local_instance_owned_result_v1(
        &self,
        row: &LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String> {
        let checked = self.checked_local_instance_result_v1(row.source_target())?
            .and_then(LocalCallResultClassV1::invoke_result);
        if checked.is_none() || checked != row.result() {
            return Err(freeze("borrowed-call/result-not-corroborated"));
        }
        Ok(())
    }
}
