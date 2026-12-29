//! Source execution/lifecycle obligations of the SAME checked Loop tree.
//! These are analysis templates, never runtime acquisitions or physical grants.
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, CheckedExpressionOperationLoanV1,
    ComparisonExecutionKindV1 as ComparisonKind, LiveHomeV1, LocalCallObservationV1,
    LocalCallResultClassV1, LocalCallResultSourceV1,
};
use super::source_loop_v2::{reject, Summary, Body, Statement, Evaluation, Source, SourceProducer, TextProducer};
#[path = "source_loop_carrier_state.rs"]
mod carrier_state;
pub(crate) use carrier_state::{
    SourceLoopCarrierStateV2, SourceLoopCarrierTransitionV2, SourceLoopOldResidenceV2,
};
use carrier_state::{initial_carrier_state, transition_rebind};
use crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1 as DynamicProducer;
use std::{rc::Rc, collections::{BTreeMap, BTreeSet}};
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::{BindingRefV1, OwnedExprSiteV1,
    CoreMethodHomeParameterRelationV1 as Parameter, CoreMethodHomeResultRelationV1 as ResultKind};
use crate::mir::resolved_value_profile::{expression_projection::ExpressionLeafClassV1 as Leaf,
    expression_class::ExpressionValueClassV1 as Class};

#[derive(Debug)]
pub(crate) struct SourceLoopFaultV2 {
    pub(crate) node: usize,
    pub(crate) continuation: crate::mir::resolved_control_flow::LoopExpressionFaultContinuationV1,
    /// Only acquisitions whose Normal already occurred before this operation.
    pub(crate) prior_acquisitions: Box<[usize]>,
    /// Text carrier state at this Fault point. A failed RHS keeps the old
    /// Header/Residence; it never publishes the not-yet-created result.
    pub(crate) carriers: Box<[SourceLoopCarrierStateV2]>,
}
#[derive(Debug)]
pub(crate) struct SourceLoopEvaluationLifecycleV2 {
    pub(crate) source: Rc<Source>,
    pub(crate) normal_temporary_ends: Box<[usize]>,
    pub(crate) faults: Box<[SourceLoopFaultV2]>,
    /// Whole-evaluation entry state. Bool's own receipt owns conditional Fault
    /// reach; this snapshot grants no eager operation or acquisition.
    pub(crate) carriers: Box<[SourceLoopCarrierStateV2]>,
    pub(crate) carrier_transition: Option<SourceLoopCarrierTransitionV2>,
}
fn call_at_node<'a>(frame: &'a Evaluation, node: usize) -> Result<Option<&'a LocalCallObservationV1>, String> {
    let original = frame.source().nodes().get(node).ok_or_else(|| reject("execution-call-node"))?;
    if !matches!(original.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall) {
        return Ok(None);
    }
    let mut calls = frame.calls().iter().filter(|call|
        call.site().owner() == frame.source().owner() && call.site().site() == original.site());
    let call = calls.next();
    if calls.next().is_some() {
        return Err(reject("execution-call-duplicate"));
    }
    Ok(call)
}
fn call_result_class(result: LocalCallResultClassV1) -> Option<Class> {
    Some(match result {
        LocalCallResultClassV1::Dynamic | LocalCallResultClassV1::OwnedDynamic => Class::Dynamic,
        LocalCallResultClassV1::I64 => Class::I64,
        LocalCallResultClassV1::Bool => Class::Bool,
        LocalCallResultClassV1::Text => Class::String,
        _ => return None,
    })
}
fn transferred_by_expression_call(frame: &Evaluation, node: usize) -> bool {
    let Some(original) = frame.source().nodes().get(node) else { return false; };
    frame.calls().iter().any(|call| call.result_source().is_some_and(|loan| {
        std::iter::once(loan.receiver_site()).chain(loan.argument_sites().iter()).any(|input| {
            original.site().node().segments().starts_with(input.node().segments())
        })
    }))
}
fn transferred_by_array_core(frame: &Evaluation, node: usize) -> bool {
    let Some(original) = frame.source().nodes().get(node) else { return false; };
    frame.cores().values().any(|core| {
        let receiver = core.source().source().receiver_site();
        core.is_array_dynamic_get_v1()
            && core.matches_plan(frame.source(), core.node())
            && original.site().node().segments().starts_with(receiver.node().segments())
    })
}
fn fault(input: ResolvedOwnerLoweringInputV1<'_>, source: &Summary, frame: &Evaluation,
    node: usize, prior_acquisitions: &[usize],
    carriers: &BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
) -> Result<SourceLoopFaultV2, String> {
    let site = OwnedExprSiteV1::new(input.owner(), frame.source().nodes()[node].site().clone());
    let continuation = crate::mir::resolved_control_flow::issue_loop_expression_fault_continuation_v1(
        input, source.source.site(), source.source.frame(), &site).map_err(reject)?;
    Ok(SourceLoopFaultV2 { node, continuation, prior_acquisitions: prior_acquisitions.to_vec().into_boxed_slice(),
        carriers: carriers.values().cloned().collect() })
}
fn evaluation(input: ResolvedOwnerLoweringInputV1<'_>, source: &Summary, frame: &Evaluation,
    homes: &[LiveHomeV1], retain_root: bool,
    carriers: &BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
) -> Result<SourceLoopEvaluationLifecycleV2, String> {
    if frame.prior_homes() != homes { return Err(reject("execution-prior-homes")); }
    let mut acquisitions = Vec::new();
    let mut faults = Vec::new();
    let mut cores = 0;
    let mut text_comparisons = 0;
    let mut comparison_cores = 0;
    let mut owned_string_operations = 0;
    let mut dynamic_operator_faults = 0;
    let mut calls = 0;
    let mut normal_temporary_ends = Vec::new();
    for &node in frame.ordered_nodes() {
        if frame.transfers_node(node) {
            if !transferred_by_expression_call(frame, node)
                && !transferred_by_array_core(frame, node)
            {
                return Err(reject("execution-transferred-source"));
            }
            continue;
        }
        if frame.node_is_identity(node) {
            return Err(reject("execution-identity-node"));
        }
        let call = call_at_node(frame, node)?;
        if let Some(core) = frame.cores().get(&node) {
            if call.is_some() { return Err(reject("execution-call-core-collision")); }
            let target = core.source().target();
            if !core.matches_plan(frame.source(), node)
                || (target.checked_code_point_law_v1().is_none()
                    && !core.is_array_dynamic_get_v1())
            {
                return Err(reject("execution-core-policy"));
            }
            let original = core.source().source();
            let leaf = |site| frame.source().nodes().iter().position(|row| row.site() == site)
                .and_then(|node| frame.class(node));
            let expected_receiver = if core.field_map().is_some()
                || core.field_array_access_v1().is_some()
                || core.local_array_v1().is_some()
            {
                Leaf::Identity
            } else {
                Leaf::Value(Class::String)
            };
            if leaf(original.receiver_site()) != Some(expected_receiver)
                || target.parameters().len() != original.arguments().len()
                || target.parameters().iter().zip(original.arguments()).any(|(parameter, argument)| {
                    if core.local_array_v1().is_some() && core.is_array_dynamic_get_v1() {
                        use crate::mir::resolved_value_profile::expression_class::require_integer_index;
                        return !matches!(leaf(argument.site()), Some(Leaf::Value(class)) if require_integer_index(class).is_ok());
                    }
                    let expected = match parameter {
                        Parameter::I64Parameter if core.dynamic_i64_operand_contains(argument.site()) => Class::Dynamic,
                        Parameter::I64Parameter => Class::I64,
                        Parameter::TextParameter => Class::String,
                        Parameter::TextRetainedByReceiver
                        | Parameter::ValueRetainedByReceiver => return true,
                    };
                    leaf(argument.site()) != Some(Leaf::Value(expected))
                }) {
                return Err(reject("execution-core-operands"));
            }
            let result = match target.result() {
                ResultKind::I64ToCaller => Class::I64,
                ResultKind::TextToCaller => Class::String,
                // The plan class of a Text-proven element read is String; the physical result stays
                // an owned carrier, ended through `owns_result` (checked below).
                ResultKind::DynamicToCaller if core.is_array_dynamic_get_v1() && core.proves_text_result_v1() => Class::String,
                ResultKind::DynamicToCaller if core.is_array_dynamic_get_v1() => Class::Dynamic,
                _ => return Err(reject("execution-core-result")),
            };
            if frame.class(node) != Some(Leaf::Value(result))
                || core.owns_result() != frame.owned_result_nodes().contains(&node) {
                return Err(reject("execution-core-ownership"));
            }
            faults.push(fault(input, source, frame, node, &acquisitions, carriers)?);
            cores += 1;
        } else if let Some(call) = call {
            let node_class = match frame.class(node) {
                Some(Leaf::Value(class)) => Some(class),
                _ => None,
            };
            let source_call = call.result_source().is_some()
                && call.owner() == frame.source().owner()
                && call.statement() == frame.source().root().statement()
                && call.is_expression_value()
                && call_result_class(call.result()) == node_class;
            if !source_call {
                return Err(reject("execution-call-source"));
            }
            faults.push(fault(input, source, frame, node, &acquisitions, carriers)?);
            calls += 1;
        } else if frame.operations().iter().any(|loan| {
            loan.node() == node && is_source_loop_dynamic_operator_v1(frame, loan)
        }) {
            let loan = frame.operations().iter().find(|loan| loan.node() == node)
                .ok_or_else(|| reject("execution-dynamic-operation-loan"))?;
            let envelope = loan.single_envelope()
                .ok_or_else(|| reject("execution-dynamic-operation-envelope"))?;
            let owns_result = frame.owned_result_nodes().contains(&node);
            let valid = if is_checked_comparison(frame, node) {
                frame.class(node) == Some(Leaf::Value(Class::Bool)) && !owns_result
            } else {
                use crate::mir::dynamic_operator_contract::DynamicOperatorFamilyV1 as Family;
                frame.class(node) == Some(Leaf::Value(Class::Dynamic))
                    && matches!(dynamic_i64_arithmetic(envelope), Some(Family::Add | Family::Sub))
                    && owns_result
            };
            if !valid {
                return Err(reject("execution-dynamic-operation-domain"));
            }
            faults.push(fault(input, source, frame, node, &acquisitions, carriers)?);
            dynamic_operator_faults += 1;
        } else if comparison_kind(frame, node) == Some(ComparisonKind::Text) {
            // The same closed Bool source projector already seals exact family,
            // domain and conditional reach. Its comparisons acquire no owner.
            if frame.class(node) != Some(Leaf::Value(Class::Bool)) || frame.owned_result_nodes().contains(&node) {
                return Err(reject("execution-comparison-result"));
            }
            let inputs = frame.text_comparison_input_order_v1(node).ok_or_else(|| reject("execution-operation-census"))?;
            let expected: Vec<_> = inputs.iter().copied().filter(|node| frame.owned_result_nodes().contains(node)).collect();
            if acquisitions != expected { return Err(reject("execution-operation-census")); }
            comparison_cores += inputs.iter().filter(|node| frame.cores().contains_key(node)).count();
            faults.push(fault(input, source, frame, node, &acquisitions, carriers)?);
            // Each comparison closes before the logical merge. Its acquired
            // prefix must never enter a later or skipped RHS Fault scope.
            normal_temporary_ends.extend(acquisitions.drain(..).rev());
            text_comparisons += 1;
        } else if frame.operations().iter().any(|loan| loan.node() == node
            && loan.normal_result_v1() == Some(crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::OwnedStringValue)) {
            if frame.class(node) != Some(Leaf::Value(Class::String)) || !frame.owned_result_nodes().contains(&node) {
                return Err(reject("execution-operation-ownership"));
            }
            // Dynamic String Add can Fault before an owned result exists. Its
            // same original operation loan owns both the Fault boundary and
            // the Normal acquisition; no call/core source is synthesized.
            faults.push(fault(input, source, frame, node, &acquisitions, carriers)?);
            owned_string_operations += 1;
        }
        if frame.owned_result_nodes().contains(&node) {
            let core_owns = frame.cores().get(&node).is_some_and(|core| core.owns_result());
            let operation_owns = frame.operations().iter().any(|loan| {
                if loan.node() != node {
                    return false;
                }
                if loan.normal_result_v1()
                    == Some(crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::OwnedStringValue)
                {
                    return true;
                }
                use crate::mir::dynamic_operator_contract::{DynamicOperatorFamilyV1 as Family,
                    DynamicOperatorNormalResultV1 as Normal, DynamicOperatorValueClassV1 as Value};
                loan.normal_result_v1() == Some(Normal::SelfContainedNonAliasingDynamicCarrier)
                    && loan.single_envelope().is_some_and(|envelope| {
                        let domain = envelope.domain();
                        matches!(domain.family(), Family::Add | Family::Sub)
                            && domain.left() == Value::Dynamic
                            && domain.right() == Value::I64
                    })
            });
            let call_owns = frame.calls().iter().any(|call| {
                let ordinary_text_result = match call.result_source() {
                    Some(LocalCallResultSourceV1::Ordinary(loan)) => {
                        call.result() == LocalCallResultClassV1::Text
                            && loan.result() == LocalCallResultClassV1::Text
                    }
                    _ => false,
                };
                call.site().owner() == frame.source().owner()
                    && frame.source().nodes().get(node).is_some_and(|original|
                        call.site().site() == original.site())
                    && (ordinary_text_result || call.dynamic_invocation_result_lifecycle_v1().is_some())
            });
            if usize::from(core_owns) + usize::from(operation_owns) + usize::from(call_owns) != 1 {
                if crate::config::env::builder_debug_enabled() {
                    let results: Vec<_> = frame.operations().iter().filter(|loan| loan.node() == node)
                        .map(|loan| loan.normal_result_v1()).collect();
                    eprintln!("[source-loop-acquisition] owner={:?} site={:?} node={node} source={:?} class={:?} core_owns={core_owns} operation_owns={operation_owns} call_owns={call_owns} operation_results={results:?}",
                        input.owner(), frame.source().nodes().get(node).map(|source| source.site()),
                        frame.source().nodes().get(node).map(|source| source.source()), frame.class(node));
                }
                return Err(reject("execution-acquisition-family"));
            }
            acquisitions.push(node);
        }
    }
    let expected_dynamic_faults = frame.operations().iter()
        .filter(|loan| is_source_loop_dynamic_operator_v1(frame, loan)).count();
    if calls != frame.calls().len() || cores != frame.cores().len() || dynamic_operator_faults != expected_dynamic_faults
        || owned_string_operations != frame.operations().iter()
        .filter(|loan| loan.normal_result_v1() == Some(crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::OwnedStringValue)).count()
        || (text_comparisons != 0 && (comparison_cores != cores || !acquisitions.is_empty())) {
        return Err(reject("execution-operation-census"));
    }
    normal_temporary_ends.extend(acquisitions.into_iter().rev().filter(|node| !(retain_root && *node == 0)));
    Ok(SourceLoopEvaluationLifecycleV2 { source: Rc::clone(frame.source()),
        normal_temporary_ends: normal_temporary_ends.into_boxed_slice(), faults: faults.into_boxed_slice(),
        carriers: carriers.values().cloned().collect(),
        carrier_transition: None })
}

fn record_call_carriers(
    call: &LocalCallObservationV1,
    homes: &[LiveHomeV1],
    carriers: &BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
    points: &mut SourceLoopReturnCarriersV2,
) -> Result<(), String> {
    if call.prior_homes() != homes {
        return Err(reject("execution-prior-homes"));
    }
    points.push((SourceLoopCarrierPointV2::Call(call.site().clone()), carriers.values().cloned().collect()));
    Ok(())
}

/// A checked BoolCondition is the source owner for effect nodes retained inside
/// its Bool tree. Its physical projection owns call Invoke, branch reach, and
/// per-arm Normal/Fault End. Direct root CallSlots keep their separate Call
/// owner. Keep this outer inventory record effect-free so a skipped RHS is
/// never described as an acquisition.
fn bool_condition_execution(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &Summary,
    frame: &Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1>,
    homes: &[LiveHomeV1],
    carriers: &BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
    points: &mut SourceLoopReturnCarriersV2,
) -> Result<SourceLoopEvaluationLifecycleV2, String> {
    if frame.source().owner() != input.owner() || frame.prior_homes() != homes
        || !frame.evaluation().reference_coverage_is_exact() {
        return Err(reject("execution-bool-condition-source"));
    }
    let projection = super::source_loop_v2::bool_projection(source, frame)?;
    if let Some((call, _)) = projection.root_call() {
        record_call_carriers(call, homes, carriers, points)?;
    }
    Ok(SourceLoopEvaluationLifecycleV2 {
        source: Rc::clone(frame.source()),
        normal_temporary_ends: Box::new([]),
        faults: Box::new([]),
        carriers: carriers.values().cloned().collect(),
        carrier_transition: None,
    })
}

fn comparison_kind(frame: &CheckedExpressionEvaluationV1, node: usize) -> Option<ComparisonKind> {
    frame.comparison_plan_v1(node).ok().flatten().map(|plan| plan.kind())
}

fn is_checked_comparison(frame: &CheckedExpressionEvaluationV1, node: usize) -> bool {
    matches!(comparison_kind(frame, node), Some(ComparisonKind::Checked { .. }))
}

fn is_source_loop_dynamic_operator_v1(
    frame: &CheckedExpressionEvaluationV1,
    loan: &CheckedExpressionOperationLoanV1,
) -> bool {
    is_checked_comparison(frame, loan.node())
        || loan.single_envelope().and_then(dynamic_i64_arithmetic).is_some()
}

fn dynamic_i64_arithmetic(
    envelope: &crate::mir::dynamic_operator_contract::VerifiedDynamicOperatorExecutionEnvelopeV1,
) -> Option<crate::mir::dynamic_operator_contract::DynamicOperatorFamilyV1> {
    use crate::mir::dynamic_operator_contract::{
        DynamicOperatorFamilyV1 as Family, DynamicOperatorNormalResultV1 as ResultKind,
        DynamicOperatorValueClassV1 as Value,
    };
    let domain = envelope.domain();
    match (domain.family(), domain.left(), domain.right(), envelope.normal_result()) {
        (family @ (Family::Add | Family::Sub), Value::Dynamic, Value::I64,
            ResultKind::SelfContainedNonAliasingDynamicCarrier) => Some(family),
        _ => None,
    }
}

#[path = "source_loop_exit_execution.rs"]
mod exit_execution;
use exit_execution::{lexical_fault_carriers_covered, normal_port};

fn branch_text_carrier_join(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    binding: BindingRefV1,
    then_state: &SourceLoopCarrierStateV2,
    else_state: &SourceLoopCarrierStateV2,
) -> Result<SourceLoopCarrierStateV2, String> {
    use crate::mir::resolved_semantics::home_new_prefix::{
        BranchNormalTextSourceV1, TextBranchJoinFailureV1 as Failure,
    };
    if !Rc::ptr_eq(&then_state.basis, &else_state.basis)
        || then_state.basis.binding() != binding {
        return Err(reject("execution-text-branch-basis"));
    }
    let flow = input.core().expression_source().value_flow()
        .ok_or_else(|| reject("execution-text-branch-flow"))?;
    let (SourceProducer::Text(then_producer), SourceProducer::Text(else_producer)) =
        (&then_state.producer, &else_state.producer)
    else {
        return Err(reject("execution-text-branch-producer"));
    };
    let joined = BranchNormalTextSourceV1::prepare(
        flow, input.owner(), binding, site,
        |_| Some(then_producer.clone()),
        |_| Some(else_producer.clone()),
    ).map_err(|error| reject(match error {
        Failure::Owner => "execution-text-branch-owner",
        Failure::Missing => "execution-text-branch-source",
        Failure::Arms(_) => "execution-text-branch-arms",
        Failure::Order(_, _) => "execution-text-branch-order",
        Failure::ThenProducer | Failure::ElseProducer | Failure::Witness => "execution-text-branch-producer",
    }))?;
    Ok(SourceLoopCarrierStateV2 {
        basis: Rc::clone(&then_state.basis),
        producer: SourceProducer::Text(TextProducer::BranchNormal(joined)),
    })
}

fn merge_text_carrier_branches(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    mut then_carriers: BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
    else_carriers: &BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
) -> Result<BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>, String> {
    if then_carriers.keys().ne(else_carriers.keys()) {
        return Err(reject("execution-text-branch-membership"));
    }
    for (binding, then_state) in &mut then_carriers {
        let else_state = else_carriers.get(binding)
            .ok_or_else(|| reject("execution-text-branch-membership"))?;
        if !Rc::ptr_eq(&then_state.basis, &else_state.basis) {
            return Err(reject("execution-text-branch-basis"));
        }
        if then_state.producer != else_state.producer {
            *then_state = branch_text_carrier_join(input, site, *binding, then_state, else_state)?;
        }
    }
    Ok(then_carriers)
}

fn body(input: ResolvedOwnerLoweringInputV1<'_>, source: &Summary, tree: &Body,
    mut homes: Vec<LiveHomeV1>, mut carriers: BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>,
    output: &mut Vec<SourceLoopEvaluationLifecycleV2>, returns: &mut SourceLoopReturnCarriersV2,
) -> Result<Option<(Vec<LiveHomeV1>, BTreeMap<BindingRefV1, SourceLoopCarrierStateV2>)>, String> {
    for statement in tree.statements.iter() {
        match statement {
            Statement::Return(source) => {
                if !source.corroborates(input) || source.homes.homes().iter().ne(homes.iter().rev()) {
                    return Err(reject("execution-normal-home-closure"));
                }
                returns.push((SourceLoopCarrierPointV2::Return(Rc::clone(source)), carriers.values().cloned().collect()));
                return Ok(None);
            }
            Statement::Call { observation, .. } => {
                record_call_carriers(observation, &homes, &carriers, returns)?;
                if matches!(observation.result(), LocalCallResultClassV1::Handle | LocalCallResultClassV1::Nullable) {
                    let (_, binding) = observation.local_binding()
                        .ok_or_else(|| reject("execution-initializer-owned-result"))?;
                    if homes.iter().any(|home| home.binding() == binding) {
                        return Err(reject("execution-home-reacquisition"));
                    }
                    // Acquisition happens only after the SAME Call's Normal.
                    // Its installed CallReceived retains End and Fault duties.
                    homes.push(LiveHomeV1::Stable(binding));
                }
            }
            Statement::Loop { product, .. } => {
                // A child Loop runs under the SAME Homes and acquires none;
                // its Return/Fault exits are not composed with this parent yet.
                if product.source.entry_homes.as_ref() != homes.as_slice()
                    || product.schedule().returns_v2().next().is_some() {
                    return Err(reject("execution-child-loop-boundary"));
                }
            }
            Statement::MapStore { store, .. } => {
                if store.homes() != homes.as_slice() || !homes.contains(store.support())
                    || !store.entry().counted_share().is_some_and(|child| homes.contains(child))
                {
                    return Err(reject("execution-map-store-homes"));
                }
            }
            Statement::ArrayAppend { observation, .. } => {
                if let crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::FieldIntegerAppend { call, evaluation, .. } = observation {
                    if evaluation.prior_homes() != homes.as_slice() {
                        return Err(reject("execution-array-homes"));
                    }
                    returns.push((SourceLoopCarrierPointV2::Call(call.clone()), carriers.values().cloned().collect()));
                    continue;
                }
                let crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::Append {
                    source: holder, availability, prior_homes, ..
                } = observation else { return Err(reject("execution-array-observation")); };
                if availability.is_err() || prior_homes.as_ref() != homes.as_slice()
                    || homes.iter().filter(|home| home.binding() == holder.binding()).count() != 1 {
                    return Err(reject("execution-array-homes"));
                }
                // The same holder survives Normal and backedge. Candidate
                // acquisition/cancellation belongs to the existing Append
                // packet, never a speculative source-loop acquisition.
            }
            Statement::Expression { frame, .. } => {
                if let Some((_, effect, prior)) = frame.counted_binding_v1() {
                    if prior != homes.as_slice() || homes.iter().any(|home| home.binding() == effect.destination) {
                        return Err(reject("execution-binding-homes"));
                    }
                    homes.push(LiveHomeV1::Acquired {
                        binding: effect.destination, site: effect.site.clone(),
                    });
                } else if let Some(initializer) = frame.initializer_frame() {
                    output.push(evaluation(input, source, initializer.evaluation(), &homes, initializer.owns_root(), &carriers)?);
                    if initializer.is_text_residence() {
                        if homes.iter().any(|home| home.binding() == initializer.binding()) { return Err(reject("execution-home-reacquisition")); }
                        homes.push(LiveHomeV1::Text(initializer.text_acquisition_v1()));
                    } else if initializer.owns_dynamic_result_v1() {
                        if homes.iter().any(|home| home.binding() == initializer.binding()) {
                            return Err(reject("execution-home-reacquisition"));
                        }
                        // The checked Dynamic initializer owns the carrier
                        // after Normal. Keep that exact local in the loop's
                        // existing Home state so later Fault and exit/port
                        // cleanup reuse its LocalCommit End plan.
                        homes.push(LiveHomeV1::Stable(initializer.binding()));
                    } else if initializer.owns_root() {
                        return Err(reject("execution-initializer-owned-result"));
                    }
                } else if let Some(rebind) = frame.rebind_frame() {
                    let mut lifecycle = evaluation(input, source, rebind.evaluation(), &homes,
                        rebind.is_text_residence() || rebind.is_dynamic_rebind_v1(), &carriers)?;
                    lifecycle.carrier_transition = transition_rebind(rebind, &mut carriers)?;
                    if rebind.is_text_residence() {
                        use crate::mir::resolved_semantics::home_new_prefix::HomesV1;
                        let mut reaching = HomesV1::entry(std::mem::take(&mut homes));
                        reaching.commit_text_rebind_v1(rebind);
                        homes = reaching.into_boxed_slice().into_vec();
                    } else if rebind.is_lexical_dynamic_rebind_v1() || rebind.owned_dynamic_loop_carrier_v2().is_some() {
                        use crate::mir::resolved_semantics::home_new_prefix::HomesV1;
                        let mut reaching = HomesV1::entry(std::mem::take(&mut homes));
                        if !reaching.commit_dynamic_rebind_v1(rebind) {
                            return Err(reject("execution-dynamic-rebind-homes"));
                        }
                        homes = reaching.into_boxed_slice().into_vec();
                    }
                    output.push(lifecycle);
                } else if let Some(print) = frame.print_frame().filter(|print| !print.is_discard()) {
                    // Print only borrows: every acquisition ends with it.
                    output.push(evaluation(input, source, print.evaluation(), &homes, false, &carriers)?);
                } else { return Err(reject("execution-root-purpose")); }
            }
            Statement::Program { body: child, normal_end, .. } => {
                let result = body(input, source, child, homes, carriers, output, returns)?;
                let Some((mut outgoing, outgoing_carriers)) = result else {
                    if normal_end.is_some() {
                        return Err(reject("execution-lexical-outcome"));
                    }
                    return Ok(None);
                };
                let end = normal_end.as_ref().ok_or_else(|| reject("execution-lexical-end"))?;
                let crossed = input.core().program_body_scope(&child.site.root())
                    .ok_or_else(|| reject("execution-lexical-scope"))?;
                if end.scope() != crossed || !outgoing.iter().rev().eq(end.homes().iter()) {
                    return Err(reject("execution-lexical-homes"));
                }
                let mut actual = Vec::new();
                for home in outgoing.iter().rev() {
                    let binding = input.core().binding(home.binding())
                        .ok_or_else(|| reject("execution-home-binding"))?;
                    if binding.owner_scope() == crossed {
                        actual.push(home);
                    }
                }
                if !actual.iter().copied().eq(end.normal_homes()) {
                    return Err(reject("execution-lexical-home-closure"));
                }
                if !actual.is_empty() && !lexical_fault_carriers_covered(&outgoing_carriers, &outgoing) {
                    return Err(reject("execution-lexical-fault-carrier"));
                }
                outgoing.retain(|home| !end.normal_homes().any(|ended| ended == home));
                homes = outgoing;
                carriers = outgoing_carriers;
            }
            Statement::If { site, condition, then_body, else_body, dynamic_joins, .. } => {
                output.push(bool_condition_execution(input, source, condition, &homes, &carriers, returns)?);
                let then_homes = body(input, source, then_body, homes.clone(), carriers.clone(), output, returns)?;
                let else_homes = match else_body {
                    Some(branch) => body(input, source, branch, homes.clone(), carriers.clone(), output, returns)?,
                    None => Some((homes.clone(), carriers.clone())),
                };
                let (joined_homes, joined_carriers) = match (then_homes, else_homes) {
                    (None, None) => return Ok(None),
                    (Some(state), None) | (None, Some(state)) => state,
                    (Some((a_homes, a_carriers)), Some((b_homes, b_carriers))) => {
                        use crate::mir::resolved_semantics::home_new_prefix::{DynamicBranchInputV1, HomesV1};
                        for branch in dynamic_joins {
                            for (arm, carriers) in [&a_carriers, &b_carriers].into_iter().enumerate() {
                                if let DynamicBranchInputV1::Acquire { loop_body, .. } = &branch.incoming()[arm].2 {
                                    if !loop_body {
                                        return Err(reject("execution-branch-home-join"));
                                    }
                                    returns.push((SourceLoopCarrierPointV2::BranchAcquire {
                                        branch: Rc::clone(branch), arm,
                                    }, carriers.values().cloned().collect()));
                                }
                            }
                        }
                        let carriers = merge_text_carrier_branches(input, site, a_carriers, &b_carriers)?;
                        let text = carriers.values().filter_map(|state| match &state.producer {
                            SourceProducer::Text(TextProducer::BranchNormal(source)) if source.site() == site =>
                                Some(Rc::clone(source)),
                            _ => None,
                        }).collect::<Vec<_>>();
                        let joined = HomesV1::join_branch_v1(
                            &HomesV1::entry(a_homes), &HomesV1::entry(b_homes), &text, dynamic_joins,
                        ).ok_or_else(|| reject("execution-branch-home-join"))?;
                        (joined.into_boxed_slice().into_vec(), carriers)
                    }
                };
                homes = joined_homes;
                carriers = joined_carriers;
            }
            Statement::Exit { port, .. } => { normal_port(input, source, *port, &homes, &carriers)?; return Ok(None); }
        }
    }
    Ok(Some((homes, carriers)))
}
/// Text carrier state at each in-loop `return`, in source order.
pub(crate) type SourceLoopReturnCarriersV2 = Vec<(SourceLoopCarrierPointV2, Vec<SourceLoopCarrierStateV2>)>;
#[derive(Debug, Clone)]
pub(crate) enum SourceLoopCarrierPointV2 {
    Return(Rc<crate::mir::resolved_semantics::home_new_prefix::SourceLoopReturnV1>),
    Call(crate::mir::resolved_semantics::OwnedExprSiteV1),
    BranchAcquire {
        branch: Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
    },
}
pub(super) fn verify(input: ResolvedOwnerLoweringInputV1<'_>, source: &Summary)
    -> Result<(Box<[SourceLoopEvaluationLifecycleV2]>, SourceLoopReturnCarriersV2), String> {
    let carriers = initial_carrier_state(source)?;
    let mut returns = Vec::new();
    let mut output = vec![bool_condition_execution(input, source, &source.condition, source.condition.prior_homes(), &carriers, &mut returns)?];
    let normal = body(input, source, source.control.as_ref().map_err(|reason| reject(reason))?,
        source.condition.prior_homes().to_vec(), carriers, &mut output, &mut returns)?;
    if let Some((homes, carriers)) = normal {
        let mut ports = source.ports.iter().enumerate().filter(|(_, port)|
            matches!(port.kind, crate::mir::resolved_semantics::home_new_prefix::SourceLoopPortKindV1::Backedge));
        let (index, _) = ports.next().ok_or_else(|| reject("execution-backedge-missing"))?;
        if ports.next().is_some() { return Err(reject("execution-backedge-duplicate")); }
        normal_port(input, source, index, &homes, &carriers)?;
    }
    Ok((output.into_boxed_slice(), returns))
}

impl super::source_loop_v2::VerifiedSourceLoopRecipeProductV2 {
    pub(crate) fn has_owned_dynamic_carrier_v2(
        &self, binding: BindingRefV1,
    ) -> bool {
        self.execution.first().is_some_and(|entry| entry.carriers.iter().any(|state|
            state.basis.binding() == binding && matches!(state.producer, SourceProducer::Dynamic(_))))
    }
}

impl super::source_loop_v2::VerifiedSourceLoopRecipeProductV2 {
    pub(crate) fn port_dynamic_carrier_fault_producers_v2(
        &self, port: usize,
    ) -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        let port = self.source.ports.get(port).ok_or_else(|| reject("execution-normal-port"))?;
        if port.normal_ends().is_empty() {
            return Ok(Vec::new());
        }
        let edge = port.kind.edge_v1();
        let incoming = self.source.incoming_rows().map_err(reject)?;
        incoming.iter().filter(|carrier| self.has_owned_dynamic_carrier_v2(carrier.basis.binding()))
            .map(|carrier| {
                let mut rows = carrier.incoming_at_v1(&edge);
                let row = rows.next().ok_or_else(|| reject("execution-carrier-edge-missing"))?;
                if rows.next().is_some() {
                    return Err(reject("execution-carrier-edge-duplicate"));
                }
                // An unchanged source alias still denotes the current Header
                // on this physical edge, as in the original port verifier.
                let producer = if row.producer == *carrier.basis.entry_producer() {
                    SourceProducer::Dynamic(DynamicProducer::Header(Rc::clone(&carrier.basis)))
                } else {
                    row.producer.clone()
                };
                Ok((carrier.basis.binding(), producer))
            }).collect()
    }
    /// A carrier with its own Entry Home replaces that exact lexical End.
    /// Borrowed Entry carriers add an End alongside the original support.
    pub(crate) fn displaced_dynamic_entry_home_v2(&self, binding: BindingRefV1) -> Option<LiveHomeV1> {
        self.source.headers.get(&binding)?.owned_dynamic_entry_home_v2()
    }

    /// Complete port Fault responsibility with genuine acquired Text roots
    /// forwarded on Normal. Their acquisition order comes from the SAME
    /// verified execution walk, not binding-map order or physical SSA IDs.
    pub(crate) fn port_fault_homes_v2(&self, port: usize)
        -> Result<Vec<crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1>, String> {
        let port = self.source.ports.get(port).ok_or_else(|| reject("execution-normal-port"))?;
        let edge = port.kind.edge_v1();
        let incoming = self.source.incoming_rows().map_err(reject)?;
        let mut selected = Vec::new();
        for carrier in incoming.iter() {
            let mut rows = carrier.incoming_at_v1(&edge);
            let row = rows.next().ok_or_else(|| reject("execution-text-edge-missing"))?;
            if rows.next().is_some() { return Err(reject("execution-text-edge-duplicate")); }
            if let SourceProducer::Text(TextProducer::Residence(acquisition)) = &row.producer {
                let home = LiveHomeV1::Text(acquisition.clone());
                if !port.homes().contains(&home) { selected.push(acquisition.clone()); }
            }
        }
        let mut homes = port.homes().to_vec();
        let loop_prior = self.source.condition.prior_homes().iter()
            .filter(|home| !selected.iter().any(|fresh| fresh.binding() == home.binding())).count();
        let mut inserted = 0;
        let mut prior_len = 0;
        for lifecycle in self.execution.iter() {
            let Some(transition) = &lifecycle.carrier_transition else { continue; };
            let SourceProducer::Text(TextProducer::Residence(acquisition)) = &transition.after else { continue; };
            if !selected.iter().any(|original| original.same_source(acquisition)) { continue; }
            let frame = acquisition.rebind_origin_v1().ok_or_else(|| reject("execution-text-rebind-basis"))?;
            // Successful carrier rebinds already consumed the previous target
            // Homes. Keep all other prior Homes and compare the surviving
            // prefix, rather than counting a displaced entry generation.
            let prior: Vec<_> = frame.evaluation().prior_homes().iter().filter(|home|
                !selected.iter().any(|fresh| fresh.binding() == home.binding())).cloned().collect();
            if !Rc::ptr_eq(frame.source(), &lifecycle.source)
                || !port.homes().starts_with(&prior) || prior.len() < prior_len
                || selected.iter().filter(|other| other.same_source(acquisition)).count() != 1 {
                return Err(reject("execution-prior-homes"));
            }
            // Each actual rebind root is already installed and retains its
            // own original LocalCommit. It has not transferred into the Phi
            // until the Normal port edge, so Fault still owes its exact End.
            // The replacement holds the displaced carrier's slot: older than this
            // iteration's Homes, younger than the Homes live at loop entry.
            let at = (loop_prior + inserted).min(homes.len());
            homes.insert(at, LiveHomeV1::Text(acquisition.clone()));
            inserted += 1;
            prior_len = prior.len();
        }
        if inserted != selected.len() { return Err(reject("execution-text-edge-producer")); }
        Ok(homes)
    }

}

impl super::source_loop_v2::VerifiedSourceLoopRecipeProductV2 {
    fn carrier_producers_v2(
        &self,
        matches: impl Fn(&SourceLoopCarrierPointV2) -> bool,
        missing: &'static str,
        duplicate: &'static str,
    ) -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        let mut rows = self.returns.iter().filter(|(point, _)| matches(point));
        let (_, carriers) = rows.next().ok_or_else(|| reject(missing))?;
        if rows.next().is_some() { return Err(reject(duplicate)); }
        Ok(carriers.iter().map(|state| (state.basis.binding(), state.producer.clone())).collect())
    }

    /// Carriers and their producers at this exact in-loop `return`.
    pub(crate) fn return_carriers_v2(
        &self, returned: &Rc<crate::mir::resolved_semantics::home_new_prefix::SourceLoopReturnV1>,
    ) -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        self.carrier_producers_v2(
            |point| matches!(point, SourceLoopCarrierPointV2::Return(row) if Rc::ptr_eq(row, returned)),
            "execution-return-carriers-missing", "execution-return-carriers-duplicate",
        )
    }

    /// Carriers and their producers when this Call's Fault can occur.
    pub(crate) fn call_carriers_v2(
        &self, site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        self.carrier_producers_v2(
            |point| matches!(point, SourceLoopCarrierPointV2::Call(row) if row == site),
            "execution-call-carriers-missing", "execution-call-carriers-duplicate",
        )
    }

    pub(crate) fn branch_acquisition_fault_producers_v2(
        &self,
        branch: &Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
    ) -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        self.carrier_producers_v2(
            |point| matches!(point, SourceLoopCarrierPointV2::BranchAcquire { branch: original, arm: side }
                if *side == arm && Rc::ptr_eq(branch, original)),
            "execution-branch-home-join", "execution-branch-home-join",
        )
    }

    pub(crate) fn expression_carrier_fault_producers_v2(&self, source: &Rc<Source>)
        -> Result<Vec<(BindingRefV1, SourceProducer)>, String> {
        let mut rows = self.schedule().frames().iter().zip(self.execution.iter())
            .filter(|(frame, _)| Rc::ptr_eq(frame.source(), source));
        let (_, lifecycle) = rows.next().ok_or_else(|| reject("schedule-original-frame"))?;
        if rows.next().is_some() || !Rc::ptr_eq(&lifecycle.source, source)
            || lifecycle.faults.iter().any(|fault| fault.carriers != lifecycle.carriers) {
            return Err(reject("schedule-original-frame"));
        }
        Ok(lifecycle.carriers.iter().map(|state|
            (state.basis.binding(), state.producer.clone())
        ).collect())
    }

    pub(crate) fn dynamic_expression_carrier_fault_producers_v2(&self, source: &Rc<Source>)
        -> Result<Option<Vec<(BindingRefV1, SourceProducer)>>, String> {
        let carriers = self.expression_carrier_fault_producers_v2(source)?;
        Ok(carriers.iter().any(|(_, producer)| matches!(producer, SourceProducer::Dynamic(_)))
            .then_some(carriers))
    }
}
