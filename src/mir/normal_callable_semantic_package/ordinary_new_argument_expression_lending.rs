//! Original argument source loans and purpose-specific reads.
use super::*;

use crate::mir::resolved_semantics::home_new_prefix::CurrentScalarReadV1;

/// Use the integer read already established for this actual in the source walk.
pub(super) fn original_i64_actual_read_v1<'a>(
    transport: Option<&[StaticArgumentTransportV1]>,
    candidate: &BorrowedCallActualCandidateV1,
    read: Option<&'a CurrentScalarReadV1>,
) -> Option<&'a CurrentScalarReadV1> {
    read.filter(|read| {
        transport.and_then(|rows| rows.get(candidate.ordinal as usize))
            == Some(&StaticArgumentTransportV1::I64)
            && read.kind() == SourceScalarKind::Integer
            && read.read() == &candidate.site
            && matches!(candidate.value,
                BorrowedCallActualValueV1::Scalar(binding, SourceScalarKind::Integer)
                    if binding == read.binding())
    })
}

/// Select the evaluator's I64 result requirement from the original formal or
/// from the actual's own reaching values. The latter proves an expression
/// class only. The caller prefix and the whole callee transport still need
/// their separate existing qualification.
pub(super) fn argument_expression_requires_i64_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    formal: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1,
    candidate: &BorrowedCallActualCandidateV1,
    plan: &ExpressionSourcePlanV1,
    proven_i64_actual: bool,
) -> bool {
    use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
    use crate::mir::resolved_value_profile::{
        expression_class::ExpressionValueClassV1 as Class,
        expression_plan::ExpressionNodeSourceV1 as Node,
        expression_projection::{ExpressionLeafClassV1 as Leaf, project_expression_class_v1},
    };

    if formal.kind.is_i64_actual_v1() {
        return true;
    }
    if !matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle)
        || !matches!(candidate.value,
            BorrowedCallActualValueV1::Expression
                | BorrowedCallActualValueV1::MethodCall(_)
                | BorrowedCallActualValueV1::Binding(_)
                | BorrowedCallActualValueV1::Scalar(_, SourceScalarKind::Integer))
    {
        return false;
    }
    proven_i64_actual || prepared.source_value_sum_v1(formal.binding).is_some_and(|sum| sum.signed_only())
        || project_expression_class_v1(plan, |index| {
            let node = &plan.nodes()[index];
            let Node::Reference(ResolvedLexicalRefV1::Local(binding)) = node.source() else {
                return Leaf::Unresolved;
            };
            if binding.owner() == plan.owner()
                && prepared.lend_read_sum_v1(node.site(), *binding).is_some_and(|sum| sum.signed_only())
            {
                Leaf::Value(Class::I64)
            } else {
                Leaf::Unresolved
            }
        }) == Some(Class::I64)
}

pub(in crate::mir::normal_callable_semantic_package) fn lend_argument_expression_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    ordinal: u32,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    lend_argument_source_inner_v1(prepared, pending, Some(contracts), site, ordinal, None)
}
pub(super) fn lend_argument_source_inner_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: Option<&crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1>,
    site: &OwnedExprSiteV1,
    ordinal: u32,
    read: Option<&CurrentScalarReadV1>,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    lend_argument_source_inner_for_array_v1(prepared, pending, contracts, site, ordinal, None, &[], read)
}
fn lend_argument_source_inner_for_array_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: Option<&crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1>,
    site: &OwnedExprSiteV1,
    ordinal: u32,
    dynamic_array_carrier_append: Option<
        crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
    >,
    dynamic_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    read: Option<&CurrentScalarReadV1>,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    let rows = pending
        .get(site)
        .ok_or_else(|| freeze("borrowed-static/source-unobserved"))?
        .as_ref()
        .map_err(Clone::clone)?;
    if let Some(source) = dynamic_invocation_argument_source_v1(prepared, rows, site, ordinal)? {
        return Ok(Some(source));
    }
    let Some(identity) = argument_source_identity_v1(prepared, contracts, rows, site)? else {
        return Ok(None);
    };
    let candidate = identity
        .candidates
        .get(ordinal as usize)
        .filter(|row| row.ordinal == ordinal)
        .ok_or_else(|| freeze("borrowed-static/core-source-identity"))?;
    let plan = identity
        .slots
        .get(&ordinal)
        .ok_or_else(|| freeze("borrowed-static/core-source-identity"))?;
    let dynamic_array_carrier_append = match dynamic_array_carrier_append {
        Some(holder)
            if holder.is_dynamic_carrier_append_only_v1()
                && holder.binding().owner() == plan.owner()
                && matches!(plan.root(), ExpressionPlanRootV1::CallArgument {
                    call: original, ordinal: original_ordinal, ..
                } if *original_ordinal == ordinal
                    && holder.append_candidate(&OwnedExprSiteV1::new(plan.owner(), original.site().clone()))
                        .is_some_and(|candidate| plan.nodes().first().is_some_and(|node| node.site() == candidate.site()))) =>
        {
            Some(holder)
        }
        Some(_) => return Ok(None),
        None => None,
    };
    let calls = argument_method_sources_v1(
        prepared, plan, dynamic_array_carrier_append.is_some(), dynamic_calls,
    )?;
    if let BorrowedCallActualValueV1::MethodCall(method) = &candidate.value {
        let Some(source) = calls.get(&0) else {
            return Ok(None);
        };
        let original = match source {
            ArgumentMethodSourceV1::Core(core) => Some(core.source().source()),
            ArgumentMethodSourceV1::OrdinaryCall(row) => Some(row.method_source()),
            ArgumentMethodSourceV1::DynamicArrayCarrierAppend(_) => {
                if source
                    .dynamic_array_carrier_append()
                    .is_some_and(|dynamic| dynamic.call_site() == &candidate.site)
                {
                    None
                } else {
                    return Err(freeze("borrowed-static/dynamic-array-append-identity"));
                }
            }
        };
        if original.is_some_and(|original| !std::sync::Arc::ptr_eq(method, original)) {
            return Err(freeze("borrowed-static/core-source-identity"));
        }
    }
    let formal = identity
        .formals
        .get(ordinal as usize)
        .ok_or_else(|| freeze("borrowed-static/argument-formal"))?;
    let result = static_argument_loan_result_v1(
        prepared, identity.transport, candidate, formal, plan, read,
    )?;
    Ok(Some(ArgumentExpressionSourceLoanV1 {
        plan: Rc::clone(plan),
        result,
        calls,
        dynamic_array_carrier_append,
    }))
}

fn argument_method_sources_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    plan: &ExpressionSourcePlanV1,
    dynamic_array_carrier_append: bool,
    dynamic_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> Result<BTreeMap<usize, ArgumentMethodSourceV1>, String> {
    let mut calls = BTreeMap::new();
    let mut call_inputs: Vec<&SourceExprSiteV1> = Vec::new();
    for (node, original) in plan.nodes().iter().enumerate() {
        if call_inputs.iter().any(|call| {
            original
                .site()
                .node()
                .segments()
                .starts_with(call.node().segments())
        }) {
            continue;
        }
        if !matches!(
            original.source(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall
        ) {
            continue;
        }
        let site = OwnedExprSiteV1::new(plan.owner(), original.site().clone());
        if let Some(core) = prepared.ordinary_core_source_v1(&site) {
            calls.insert(node, ArgumentMethodSourceV1::Core(Rc::clone(core)));
        } else if node == 0 && dynamic_array_carrier_append {
            let mut matches = dynamic_calls.iter().filter(|source| {
                source.owner() == plan.owner() && source.call_site() == site.site()
            });
            if let Some(dynamic) = matches.next() {
                if matches.next().is_some() || dynamic.result_site() != site.site() {
                    return Err(freeze("borrowed-static/dynamic-array-append-source"));
                }
                calls.insert(
                    node,
                    ArgumentMethodSourceV1::DynamicArrayCarrierAppend(dynamic.clone()),
                );
            }
            call_inputs.push(original.site());
        } else {
            if let Some(source) = original_argument_call_source_v1(prepared, &site)? {
                calls.insert(node, ArgumentMethodSourceV1::OrdinaryCall(source));
            }
            call_inputs.push(original.site());
        }
    }
    Ok(calls)
}

pub(super) fn dynamic_invocation_argument_source_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    rows: &PreparedBorrowedCallActualsV1,
    site: &OwnedExprSiteV1,
    ordinal: u32,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    let Some(dynamic) = rows.dynamic_invocation_arguments.as_ref() else {
        return Ok(None);
    };
    let reject = || freeze("dynamic-argument/source-identity");
    let target = dynamic.source.target();
    if site.owner() != target.owner()
        || dynamic.source.call_site() != site
        || dynamic.candidates.len() != target.arguments().len()
        || dynamic.arguments.len() != dynamic.candidates.len()
        || rows.ordered_arguments.len() != dynamic.candidates.len()
    {
        return Err(reject());
    }
    for (index, (candidate, original)) in dynamic
        .candidates
        .iter()
        .zip(target.arguments())
        .enumerate()
    {
        let ordered = rows.ordered_arguments.get(index);
        if candidate.ordinal as usize != index
            || candidate.ordinal != original.ordinal()
            || &candidate.site != original.site()
            || dynamic.source.argument_sites().get(index) != Some(&candidate.site)
            || !matches!(ordered, Some(LocalCallArgumentV1::Expression { ordinal, site })
                if *ordinal == candidate.ordinal && site == &candidate.site)
        {
            return Err(reject());
        }
    }
    let candidate = dynamic
        .candidates
        .get(ordinal as usize)
        .filter(|candidate| candidate.ordinal == ordinal)
        .ok_or_else(reject)?;
    let slot = dynamic.arguments.get(&ordinal).ok_or_else(reject)?;
    let plan = match slot {
        ArgumentExpressionV1::Source(plan) => Rc::clone(plan),
        ArgumentExpressionV1::Qualified(frame) => Rc::clone(frame.source()),
    };
    let ExpressionPlanRootV1::CallArgument {
        statement: _,
        call,
        ordinal: source_ordinal,
    } = plan.root()
    else {
        return Err(reject());
    };
    if *source_ordinal != ordinal
        || plan.owner() != site.owner()
        || call.owner() != site.owner()
        || call.site() != site.site()
        || call.arity() != target.dispatch().arity()
        || call.arguments().len() != target.arguments().len()
        || call
            .arguments()
            .iter()
            .zip(target.arguments())
            .any(|(actual, original)| {
                actual.ordinal() != original.ordinal() || actual.site() != original.site()
            })
        || plan
            .nodes()
            .first()
            .is_none_or(|node| node.site() != &candidate.site)
    {
        return Err(reject());
    }
    let calls = argument_method_sources_v1(prepared, &plan, false, &[])?;
    if let BorrowedCallActualValueV1::MethodCall(method) = &candidate.value {
        let original = match calls.get(&0) {
            Some(ArgumentMethodSourceV1::Core(core)) => core.source().source(),
            Some(ArgumentMethodSourceV1::OrdinaryCall(row)) => row.method_source(),
            _ => return Ok(None),
        };
        if !std::sync::Arc::ptr_eq(method, original) {
            return Err(reject());
        }
    }
    Ok(Some(ArgumentExpressionSourceLoanV1 {
        plan,
        result: ArgumentExpressionResultV1::OriginalKind,
        calls,
        dynamic_array_carrier_append: None,
    }))
}

/// Lend an original plan for qualification while its actual is still a MethodCall.
pub(in crate::mir::normal_callable_semantic_package) fn prospective_computed_argument_source_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    site: &OwnedExprSiteV1,
    actual: &BorrowedCallActualCandidateV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    completed: Option<&crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractBuilderV1>,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    let BorrowedCallActualValueV1::MethodCall(method) = &actual.value else { return Ok(None) };
    let Some(target) = static_source::original_static_source_v1(prepared, site)? else { return Ok(None) };
    let index = actual.ordinal as usize;
    if input.owner() != site.owner()
        || method.owner() != site.owner()
        || method.site() != &actual.site
        || method.result_site() != &actual.site
        || target.argument_sites().get(index) != Some(&actual.site)
        || !target.parameters().get(index).is_some_and(|formal| {
            formal.ordinal == actual.ordinal && formal.kind == CallableParameterContractKindV1::OpaqueHandle
        })
    {
        return Ok(None);
    }
    let child = OwnedExprSiteV1::new(site.owner(), actual.site.clone());
    let dynamic = pending.get(&child).and_then(|row| row.as_ref().ok())
        .and_then(|row| row.dynamic_invocation_arguments.as_ref())
        .is_some_and(|row| row.source.call_site() == &child);
    let core = prepared.ordinary_core_source_v1(&child).is_some_and(|original| {
        std::sync::Arc::ptr_eq(original.source().source(), method)
            && original.is_array_dynamic_get_v1()
            && !original.proves_text_result_v1()
    });
    let ordinary = !dynamic && !core && static_source::original_static_source_v1(prepared, &child)?
        .is_some_and(|original| {
            std::sync::Arc::ptr_eq(original.method_source(), method)
                && (original.carries_owned_dynamic_result_v1()
                    || completed.is_some_and(|rows| {
                        rows.completed_static_lifecycle_class_v1(selected, &original)
                            .is_some_and(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::is_carrier)
                    }))
        });
    if !(dynamic || core || ordinary) {
        return Ok(None);
    }
    let previous = pending.get(site).and_then(|row| row.as_ref().ok())
        .and_then(|row| match &row.phase {
            BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) => identity.argument_sources.get(&actual.ordinal),
            _ => None,
        });
    let plan = if let Some(previous) = previous {
        Rc::clone(previous)
    } else {
        call_argument_expression_source_plan_v1(input, target.method_source(), actual.ordinal)
            .map_err(|_| freeze("borrowed-static/core-source-identity"))?
    };
    let calls = argument_method_sources_v1(prepared, &plan, false, &[])?;
    Ok(Some(ArgumentExpressionSourceLoanV1 {
        plan, calls,
        result: ArgumentExpressionResultV1::ComputedCarrier(std::sync::Arc::clone(method)),
        dynamic_array_carrier_append: None,
    }))
}

/// The covered observer selects original Text source roles in the same pending
/// argument product. Core results and local/reference reads keep distinct proof.
pub(in crate::mir::normal_callable_semantic_package) fn observed_argument_source_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    ordinal: u32,
    read: Option<&CurrentScalarReadV1>,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    if input.owner() != site.owner() {
        return Err(freeze("borrowed-static/core-source-identity"));
    }
    let Some(call) = input.function().method_call_source_v1(site.site()) else {
        return Ok(None);
    };
    let Some(arg) = call
        .arguments()
        .get(ordinal as usize)
        .filter(|arg| arg.ordinal() == ordinal)
    else {
        return Ok(None);
    };
    let Some(rows) = pending.get(site) else {
        return Ok(None);
    };
    let rows = rows.as_ref().map_err(Clone::clone)?;
    if rows.dynamic_invocation_arguments.is_some() {
        return dynamic_invocation_argument_source_v1(prepared, rows, site, ordinal);
    }
    if !matches!(
        rows.phase,
        BorrowedCallActualEvidencePhaseV1::SourceStatic(_)
            | BorrowedCallActualEvidencePhaseV1::SourceInstance(_)
            | BorrowedCallActualEvidencePhaseV1::SourceObject(_)
    ) {
        return Ok(None);
    }
    let Some(identity) = argument_source_identity_v1(prepared, Some(contracts), rows, site)? else {
        return Ok(None);
    };
    let Some(formal) = identity
        .formals
        .get(ordinal as usize)
        .filter(|formal| formal.ordinal == ordinal)
    else {
        return Ok(None);
    };
    let reject = || freeze("borrowed-static/core-source-identity");
    let plan = identity.slots.get(&ordinal).filter(|plan| {
        matches!(plan.root(), ExpressionPlanRootV1::CallArgument { call: original, .. }
            if std::sync::Arc::ptr_eq(original, call))
    }).ok_or_else(reject)?;
    let candidate = identity.candidates.get(ordinal as usize)
        .filter(|candidate| candidate.ordinal == ordinal && &candidate.site == arg.site())
        .ok_or_else(reject)?;
    // This exact child Call is already retained by the enclosing Static observation.
    if let BorrowedCallActualValueV1::BorrowedCarrier(BorrowedCarrierOriginV1::ComputedRoot(method)) = &candidate.value {
        if formal.kind != CallableParameterContractKindV1::OpaqueHandle
            || !input.function().method_call_source_v1(arg.site()).is_some_and(|row| std::sync::Arc::ptr_eq(row, method))
        {
            return Err(reject());
        }
        return lend_argument_source_inner_v1(prepared, pending, Some(contracts), site, ordinal, read);
    }
    // Lend the same original plan only; field/lifetime/ABI remain separate.
    if formal.kind.is_ordinary_borrowed_handle()
        && matches!(candidate.value, BorrowedCallActualValueV1::FieldAccess)
        && prepared.original_map_field_actual_source_v1(site, ordinal, arg.site())?.is_some()
    {
        return lend_argument_expression_source_v1(prepared, pending, contracts, site, ordinal);
    }
    let result = static_argument_loan_result_v1(
        prepared, identity.transport, candidate, formal, plan, read,
    )?;
    let i64_result = matches!(result, ArgumentExpressionResultV1::I64(_));
    if i64_result {
        let eligible = match crate::mir::resolved_semantics::home_new_prefix::borrowed_actual_source_atom_v1(input, arg.site()) {
            Some(BorrowedCallActualValueV1::Expression) => true,
            Some(BorrowedCallActualValueV1::Binding(_)) => matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle),
            Some(BorrowedCallActualValueV1::MethodCall(method)) => {
                let argument = OwnedExprSiteV1::new(input.owner(), arg.site().clone());
                if let Some(original) = ordinary_argument_call_source_v1(prepared, &argument, &method)? {
                    original.accepts_argument_formal_v1(&formal.kind)
                } else {
                    prepared.ordinary_core_source_v1(&argument).is_some_and(|core|
                        std::sync::Arc::ptr_eq(&method, core.source().source())
                            && core.source().target().result() == crate::mir::resolved_semantics::CoreMethodHomeResultRelationV1::I64ToCaller)
                }
            },
            _ => false,
        };
        if !eligible {
            return Ok(None);
        }
        return lend_argument_source_inner_v1(prepared, pending, Some(contracts), site, ordinal, read);
    }
    if let Some(core) =
        prepared.ordinary_core_source_v1(&OwnedExprSiteV1::new(site.owner(), arg.site().clone()))
    {
        if core.source().target().result()
            != crate::mir::resolved_semantics::CoreMethodHomeResultRelationV1::TextToCaller
            && !(core.is_array_dynamic_get_v1() && core.proves_text_result_v1())
        {
            return Ok(None);
        }
        if !input
            .function()
            .method_call_source_v1(arg.site())
            .is_some_and(|method| std::sync::Arc::ptr_eq(method, core.source().source()))
        {
            return Err(freeze("borrowed-static/core-source-identity"));
        }
    } else {
        match crate::mir::resolved_semantics::home_new_prefix::borrowed_actual_source_atom_v1(
            input,
            arg.site(),
        ) {
            Some(BorrowedCallActualValueV1::MethodCall(method)) => {
                if ordinary_argument_call_source_v1(
                    prepared,
                    &OwnedExprSiteV1::new(input.owner(), arg.site().clone()),
                    &method,
                )?
                .is_none()
                {
                    return Ok(None);
                }
            }
            Some(BorrowedCallActualValueV1::String(_) | BorrowedCallActualValueV1::Binding(_)) => {}
            _ if plan
                .nodes()
                .first()
                .and_then(|node| node.binary())
                .is_some_and(|binary| {
                    binary.operator()
                        == crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                }) => {}
            _ => return Ok(None),
        }
    }
    if let Some(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) =
        input.function().variable_ref(arg.site())
    {
        if let Some(flow) = input.function().expression_source().value_flow() {
            if let Some(root) = flow.read(arg.site(), binding).and_then(|value| {
                flow.alias_entry_origin(value, |site| input.function().variable_ref(site))
            }) {
                if !prepared.source_value_sum_v1(root).is_some_and(|sum| sum.alternatives().len() == 1
                    && sum.alternatives().contains(&super::super::super::super::borrowed_formal_source::SourceValueAlternativeV1::Text)) { return Ok(None); }
            }
        }
    }
    if !matches!(formal.kind, CallableParameterContractKindV1::OpaqueHandle) {
        return Ok(None);
    }
    lend_argument_expression_source_v1(prepared, pending, contracts, site, ordinal)
}

pub(in crate::mir::normal_callable_semantic_package) fn observed_carrier_array_append_argument_source_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    ordinal: u32,
    holder: &crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
    dynamic_calls: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    retained: Option<&ArgumentExpressionSourceLoanV1>,
) -> Result<Option<ArgumentExpressionSourceLoanV1>, String> {
    if input.owner() != site.owner()
        || holder.binding().owner() != site.owner()
        || !holder.is_dynamic_carrier_append_only_v1()
    {
        return Ok(None);
    }
    let Some(call) = input.function().method_call_source_v1(site.site()) else {
        return Ok(None);
    };
    let Some(actual) = call
        .arguments()
        .get(ordinal as usize)
        .filter(|actual| actual.ordinal() == ordinal)
    else {
        return Ok(None);
    };
    if !holder
        .append_candidate(site)
        .is_some_and(|candidate| candidate.site() == actual.site())
    {
        return Ok(None);
    }
    let observed_plan = call_argument_expression_source_plan_v1(input, &call, ordinal)
        .map_err(|_| freeze("array-append/dynamic-expression-plan"))?;
    let plan = if let Some(retained) = retained {
        if observed_plan.as_ref() != retained.plan().as_ref() {
            return Err(freeze("array-append/dynamic-expression-source-drift"));
        }
        Rc::clone(retained.plan())
    } else {
        observed_plan
    };
    let Some(root) = plan.nodes().first() else {
        return Ok(None);
    };
    if root.site() != actual.site()
        || !matches!(
            root.source(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall
        )
    {
        return Ok(None);
    }
    let Some(method) = input.function().method_call_source_v1(root.site()) else {
        return Ok(None);
    };
    let mut targets = dynamic_calls
        .iter()
        .filter(|target| target.owner() == input.owner() && target.call_site() == root.site());
    let Some(target) = targets.next() else {
        return Ok(None);
    };
    if targets.next().is_some()
        || target.result_site() != root.site()
        || target.receiver_site() != method.receiver_site()
        || target.dispatch().selector() != method.selector()
        || target.dispatch().arity() != method.arity()
        || target.arguments().len() != method.arguments().len()
        || target
            .arguments()
            .iter()
            .zip(method.arguments())
            .any(|(source, original)| {
                source.ordinal() != original.ordinal() || source.site() != original.site()
            })
    {
        return Err(freeze("array-append/dynamic-expression-target"));
    }
    let source = ArgumentExpressionSourceLoanV1 {
        plan,
        result: ArgumentExpressionResultV1::Text,
        calls: BTreeMap::from([(
            0,
            ArgumentMethodSourceV1::DynamicArrayCarrierAppend(target.clone()),
        )]),
        dynamic_array_carrier_append: Some(holder.clone()),
    };
    let accepted = source.dynamic_array_carrier_append_root_v1()
        && source.dynamic_array_carrier_call_is_v1(actual.site());
    if !accepted {
        return Ok(None);
    }
    if retained.is_some_and(|retained| retained != &source) {
        return Err(freeze("array-append/dynamic-source-current-drift"));
    }
    Ok(Some(source))
}

pub(in crate::mir::normal_callable_semantic_package) fn lend_text_entry_read_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    pending: &PendingBorrowedFormalActualsV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    loan: &ArgumentExpressionSourceLoanV1,
    read: &crate::mir::resolved_semantics::SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
) -> Result<crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1, String>
{
    let ExpressionPlanRootV1::CallArgument { ordinal, call, .. } = loan.plan().root() else {
        return Err(freeze("borrowed-text-entry/source-identity"));
    };
    if !loan.text_operand_is(read)
        || call.site() != site.site()
        || loan.plan().owner() != site.owner()
        || if loan.computed_carrier_root_v1().is_some() {
            !static_source::original_static_source_v1(prepared, site)?.is_some_and(|original| {
                std::sync::Arc::ptr_eq(original.method_source(), call)
                    && original.parameters().get(*ordinal as usize).is_some_and(|formal|
                        formal.ordinal == *ordinal && formal.kind == CallableParameterContractKindV1::OpaqueHandle)
            })
        } else {
            lend_argument_expression_source_v1(prepared, pending, contracts, site, *ordinal)?
                .as_ref()
                != Some(loan)
        }
    {
        return Err(freeze("borrowed-text-entry/source-identity"));
    }
    if loan.resolver_source().is_none()
        && !prepared.source_value_sum_v1(root).is_some_and(|sum| {
            sum.alternatives().len() == 1
                && sum.alternatives().contains(
                    &super::super::super::super::borrowed_formal_source::SourceValueAlternativeV1::Text,
                )
        })
    {
        return Err(freeze("borrowed-text-entry/source-domain-unclosed"));
    }
    super::super::super::super::borrowed_formal_entry::issue_text_entry_read_requirement_v1(
        contracts,
        loan.plan(),
        read,
        binding,
        root,
        prepared.original_formal_read_v1(site.owner(), read, binding, root)?,
    )
}

pub(in crate::mir::normal_callable_semantic_package) fn lend_field_array_text_entry_read_v1(
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    source: &crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    read: &crate::mir::resolved_semantics::SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
) -> Result<crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1, String>
{
    let reject = || freeze("borrowed-text-entry/source-identity");
    let Some(method) = source.append_method() else {
        return Err(reject());
    };
    if !source.matches_original_call_v1(input)
        || source.call() != site
        || input.owner() != site.owner()
        || plan.owner() != input.owner()
        || method.owner() != input.owner()
        || !matches!(
            plan.root(),
            ExpressionPlanRootV1::CallArgument {
                call,
                ordinal: 0,
                ..
            } if std::sync::Arc::ptr_eq(call, method)
        )
        || !plan.nodes().iter().any(|node| {
            node.site() == read
                && matches!(
                    node.source(),
                    crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(
                        crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(actual)
                    ) if *actual == binding
                )
        })
        || !prepared.source_value_sum_v1(root).is_some_and(|sum| {
            sum.alternatives().len() == 1
                && sum.alternatives().contains(
                    &super::super::super::super::borrowed_formal_source::SourceValueAlternativeV1::Text,
                )
        })
    {
        return Err(reject());
    }
    super::super::super::super::borrowed_formal_entry::issue_text_entry_read_requirement_v1(
        contracts,
        plan,
        read,
        binding,
        root,
        prepared.original_formal_read_v1(input.owner(), read, binding, root)?,
    )
}

/// Retain qualification in the SAME pending ordinal as its original source.
/// Repeated completion within one observation reuses the exact current frame.
pub(in crate::mir::normal_callable_semantic_package) fn lend_expression_core_source_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    site: &OwnedExprSiteV1,
) -> Result<Option<crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>, String>
{
    if site.owner() != input.owner() || plan.owner() != input.owner() {
        return Err(freeze("expression-core/source-identity"));
    }
    let Some(core) = prepared.ordinary_core_source_v1(site) else {
        return Ok(None);
    };
    let node = plan
        .nodes()
        .iter()
        .position(|node| node.site() == site.site())
        .ok_or_else(|| freeze("expression-core/source-identity"))?;
    let receiver_read =
        lend_core_text_entry_receiver_read_v1(input, prepared, contracts, plan, core)?;
    crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1::lend(
        input, plan, node, core,
    )?
    .with_text_entry_receiver_read_v1(receiver_read)
    .map(Some)
}

fn lend_core_text_entry_receiver_read_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    core: &Rc<
        crate::mir::normal_callable_semantic_package::core_method_source::OrdinaryCoreSourceCallV1,
    >,
) -> Result<
    Option<crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1>,
    String,
> {
    use crate::mir::resolved_semantics::{
        ResolvedLexicalRefV1, ResolvedMethodCallReceiverSourceV1,
    };
    let source = core.source().source();
    let debug = crate::config::env::builder_debug_enabled();
    if core.source().target().checked_code_point_law_v1().is_none() {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} no checked code-point law",
                source.site()
            );
        }
        return Ok(None);
    }
    let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
        source.receiver()
    else {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} receiver is not a lexical local",
                source.site()
            );
        }
        return Ok(None);
    };
    let Some(flow) = input.function().expression_source().value_flow() else {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} source value flow unavailable",
                source.site()
            );
        }
        return Ok(None);
    };
    let Some(root) = flow
        .read(source.receiver_site(), binding)
        .and_then(|value| {
            flow.alias_entry_origin(value, |site| input.function().variable_ref(site))
        })
    else {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} receiver entry origin unavailable",
                source.site()
            );
        }
        return Ok(None);
    };
    let Some(expression_site) = plan.root().expression_site() else {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} expression root unavailable",
                source.site()
            );
        }
        return Ok(None);
    };
    let expression_root = OwnedExprSiteV1::new(input.owner(), expression_site.clone());
    let Some(read) = lend_finite_entry_read_v1(
        input,
        prepared,
        contracts,
        &expression_root,
        plan,
        source.receiver_site(),
        binding,
        root,
    )?
    else {
        if debug {
            eprintln!(
                "[core-entry-read] site={:?} canonical finite entry read unavailable",
                source.site()
            );
        }
        return Ok(None);
    };
    let requirement = read.requirement().clone();
    if debug {
        eprintln!(
            "[core-entry-read] site={:?} receiver={binding:?} root={root:?} requirement retained",
            source.site()
        );
    }
    Ok(Some(requirement))
}
