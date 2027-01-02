//! The existing Call emitter borrows its enclosing expression's live prefix.
//! No additional source call, Home, or packet inventory is created here.
use crate::mir::resolved_semantics::OperationSiteV1;
use crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1;
use crate::mir::normal_callable_semantic_package::EmittedDynamicInvocationCallProjectionV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use super::*;
use std::rc::Rc;
use crate::mir::normal_callable_semantic_package::ExpressionCallTransientPrefixV1;
use crate::mir::normal_callable_semantic_package::ExpressionCallArgumentSourceV1;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedBoolConditionFrameV1, CheckedExpressionEvaluationV1, LocalCallObservationV1,
};
use crate::mir::resolved_semantics::{OwnedExprSiteV1};
use super::super::super::expression_value::ExpressionCallEmissionV1;
use crate::mir::builder::ExpressionOwnedTemporaryV1;

use crate::mir::normal_callable_semantic_package::{CallPacketSourceV1, StaticIncomingSourceV1};
use crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1;

pub(in crate::mir::builder) trait ExpressionSourceEmissionPortV1 {
    fn issue_static_expression_v1(
        &self, builder: &mut MirBuilder, original: &Rc<StaticIncomingSourceV1>,
        frame: &CheckedExpressionEvaluationV1, call: &LocalCallObservationV1,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<CallPacketSourceV1, String>;
}

impl ExpressionSourceEmissionPortV1 for RefCell<&mut RawInvocationChildPortV1<'_, '_>> {
    fn issue_static_expression_v1(
        &self, builder: &mut MirBuilder, original: &Rc<StaticIncomingSourceV1>,
        frame: &CheckedExpressionEvaluationV1, call: &LocalCallObservationV1,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<CallPacketSourceV1, String> {
        crate::mir::builder::static_result_publication_ingress::take_expression_static_packet_v1(
            &mut self.borrow_mut(), builder, original, frame, call, ledger,
        )
    }
}

/// One expression-owned prefix for the same physical Call writer.
pub(super) struct ExpressionCallPrefixV1<'a> {
    prefix: ExpressionCallTransientPrefixV1<'a>,
    static_source: Option<&'a dyn ExpressionSourceEmissionPortV1>,
    consume_receiver: &'a dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
}
impl<'a> ExpressionCallPrefixV1<'a> {
    pub(super) fn homes_before_site_v1<'b>(&'b self, site: &OwnedExprSiteV1, fallback: &'b [LiveHomeV1]) -> Result<&'b [LiveHomeV1], String> {
        self.prefix.homes_before_site_v1(site, fallback)
    }
    pub(super) fn homes_before_entry_v1<'b>(&'b self, site: &OwnedExprSiteV1, fallback: &'b [LiveHomeV1]) -> Result<&'b [LiveHomeV1], String> {
        self.prefix.homes_before_entry_v1(site, fallback)
    }
    pub(super) fn planned_homes_after_site_v1(&self, site: &OwnedExprSiteV1) -> Result<Option<&[LiveHomeV1]>, String> {
        self.prefix.planned_homes_after_site_v1(site)
    }
    pub(super) fn original_observation_v1(&self) -> Option<&LocalCallObservationV1> {
        self.prefix.original_observation_v1()
    }
    pub(super) fn for_argument(prefix: ExpressionCallTransientPrefixV1<'a>, consume_receiver: &'a dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>, static_source: Option<&'a dyn ExpressionSourceEmissionPortV1>) -> Self {
        Self { prefix, consume_receiver, static_source }
    }
    pub(super) fn static_source(&self) -> Option<&dyn ExpressionSourceEmissionPortV1> { self.static_source }
    pub(super) fn transient(&self) -> Option<&ExpressionCallTransientPrefixV1<'_>> { Some(&self.prefix) }
    pub(super) fn consume_receiver(&self, row: &LexicalInstanceCallDispositionRowV1) -> Result<(), String> {
        (self.consume_receiver)(row)
    }
    pub(super) fn unwind(
        &self,
        site: &OwnedExprSiteV1,
        prior_homes: &[LiveHomeV1],
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        self.prefix.unwind_for_call(site, prior_homes)
    }
}

/// The enclosing source-scoped descent retains this real Call packet. No
/// standalone group overlaps the condition's source/control prefix.
pub(in crate::mir::builder) fn emit_bool(
    builder: &mut MirBuilder, state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1, frame: &CheckedBoolConditionFrameV1,
    call: &LocalCallObservationV1, bindings: &mut Vec<Binding>,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&dyn ExpressionSourceEmissionPortV1>,
) -> Result<EmittedCall, String> {
    if !frame.calls().iter().any(|original| std::ptr::eq(original, call))
        || call.prior_homes() != frame.prior_homes()
        || ledger.lexical_i64_call_source(call.site()) != Some(call)
        || state.borrow().owner() != frame.source().owner()
    { return Err(freeze("bool-condition-call/source-drift")); }
    let prefix = ExpressionCallPrefixV1 { prefix: ExpressionCallTransientPrefixV1::for_condition_v1(frame.evaluation(), call)?, consume_receiver, static_source };
    let source = match call.result_source() {
        Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::Ordinary(loan)) if loan.static_source().is_some() =>
            static_source.ok_or_else(|| freeze("bool-condition-call/static-issuer-missing"))?
                .issue_static_expression_v1(builder, loan.static_source().expect("checked Static source"), frame.evaluation(), call, ledger)?,
        _ => CallSource::instance(ledger.take_lexical_instance_call(call.owner(), call.site().site())?
            .ok_or_else(|| freeze("bool-condition-call/disposition-missing"))?),
    };
    emit_lexical_i64_call(builder, state, ledger, call.owner(), ArgumentSource::from_local(call),
        source, bindings, Some(&prefix), Some(consume_receiver), static_source)
}

/// This is the same real Call writer, returning its packet to the enclosing
/// prefix instead of publishing an overlapping standalone Call binding group.
pub(in crate::mir::builder) fn emit(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    frame: &CheckedExpressionEvaluationV1,
    call: &LocalCallObservationV1,
    acquired: &[(OperationSiteV1, ExpressionOwnedTemporaryV1)],
    values: &[Option<EvaluatedExpressionValueV1>],
    bindings: &mut Vec<Binding>,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&dyn ExpressionSourceEmissionPortV1>,
) -> Result<EmittedCall, String> {
    emit_with_prefix(builder, state, ledger, frame, call, acquired, values, bindings, consume_receiver, static_source, None, None)
}

pub(in crate::mir::builder) fn emit_with_prefix(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    frame: &CheckedExpressionEvaluationV1,
    call: &LocalCallObservationV1,
    acquired: &[(OperationSiteV1, ExpressionOwnedTemporaryV1)],
    values: &[Option<EvaluatedExpressionValueV1>],
    bindings: &mut Vec<Binding>,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&dyn ExpressionSourceEmissionPortV1>,
    inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    comparison: Option<usize>,
) -> Result<EmittedCall, String> {
    let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
    let prefix = ExpressionCallPrefixV1 { prefix:
        ExpressionCallTransientPrefixV1::from_evaluation(frame, comparison, call, acquired, values, function, inherited)?, consume_receiver, static_source };
    if !frame.calls().iter().any(|original| std::ptr::eq(original, call))
        || state.borrow().owner() != frame.source().owner() {
        return Err(freeze("expression-call/source-drift"));
    }
    let source = match call.result_source() {
        Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::Ordinary(loan)) if loan.static_source().is_some() =>
            static_source.ok_or_else(|| freeze("expression-call/disposition-missing"))?
                .issue_static_expression_v1(builder, loan.static_source().expect("checked Static source"), frame, call, ledger)?,
        _ => CallSource::instance(ledger.take_lexical_instance_call(call.owner(), call.site().site())?
            .ok_or_else(|| freeze("expression-call/disposition-missing"))?),
    };
    emit_lexical_i64_call(builder, state, ledger, call.owner(), ArgumentSource::from_local(call),
        source, bindings, Some(&prefix), Some(consume_receiver), static_source)
}

/// DynamicInvocation has its own source-bound Invoke projection. It never
/// consumes a lexical Call disposition or enters the legacy Call packet.
pub(in crate::mir::builder) fn emit_with_dynamic_and_argument_frames(
    builder: &mut MirBuilder,
    state: &RefCell<CallableSemanticLoweringState>,
    ledger: &OrdinaryNewClaimLedgerV1,
    frame: &CheckedExpressionEvaluationV1,
    call: &LocalCallObservationV1,
    acquired: &[(OperationSiteV1, ExpressionOwnedTemporaryV1)],
    values: &[Option<EvaluatedExpressionValueV1>],
    bindings: &mut Vec<Binding>,
    consume_receiver: &dyn Fn(&LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    static_source: Option<&dyn ExpressionSourceEmissionPortV1>,
    retained_argument_frames: &[std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
    inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    comparison: Option<usize>,
) -> Result<ExpressionCallEmissionV1, String> {
    if !frame.calls().iter().any(|original| std::ptr::eq(original, call))
        || state.borrow().owner() != frame.source().owner() {
        return Err(freeze("expression-call/source-drift"));
    }
    if !matches!(call.result_source(), Some(
        crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::DynamicInvocation(_))) {
        return emit_with_prefix(builder, state, ledger, frame, call, acquired, values, bindings,
            consume_receiver, static_source, inherited, comparison).map(ExpressionCallEmissionV1::Lexical);
    }

    let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
    let owned_site = OwnedExprSiteV1::new(call.owner(), call.site().site().clone());
    let prefix = ExpressionCallPrefixV1 {
        prefix: ExpressionCallTransientPrefixV1::from_evaluation(
            frame, comparison, call, acquired, values, function, inherited)?,
        consume_receiver,
        static_source,
    };
    let Some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultSourceV1::DynamicInvocation(loan)) = call.result_source() else {
        return Err(freeze("dynamic-expression/source-loan"));
    };
    let target = loan.target();
    if call.arguments().len() != loan.argument_sites().len() {
        return Err(freeze("dynamic-expression/argument-census"));
    }
    let receiver_read = state.borrow_mut().take_exact_lexical_read(
        call.owner(), target.receiver_site().node(), target.receiver_binding(),
    ).map_err(|error| error.to_string())?;
    let receiver_value = receiver_read.value_for(
        call.owner(), target.receiver_site().node(), target.receiver_binding(),
    ).map_err(|error| error.to_string())?;
    let context = CallValidationContextV1::Lowering(ledger);
    let mut argument_projections = Vec::with_capacity(call.arguments().len());
    for (position, (argument, site)) in call.arguments().iter().zip(loan.argument_sites()).enumerate() {
        let crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1::Expression {
            ordinal, site: actual_site,
        } = argument else {
            return Err(freeze("dynamic-expression/argument-purpose"));
        };
        if *ordinal as usize != position || actual_site != site {
            return Err(freeze("dynamic-expression/argument-source"));
        }
        let argument_frame = match super::super::argument_expression::retained_argument_frame_v1(
            retained_argument_frames,
            call.site(),
            *ordinal,
            site,
        )? {
            Some(frame) => frame,
            None => ledger.qualified_argument_expression_frame_v1(call.site(), *ordinal, site)?,
        };
        if !argument_frame.source_loan().preserves_original_kind() {
            return Err(freeze("dynamic-expression/argument-class"));
        }
        let argument_prefix = ExpressionCallTransientPrefixV1::for_prepared_call_argument(
            ExpressionCallArgumentSourceV1::from_local(call), position, &argument_projections,
            context, prefix.transient(),
        )?;
        let (value, projection) = super::super::argument_expression::emit_with_checked_frame(
            builder,
            state,
            ledger,
            call.site(),
            *ordinal,
            site,
            argument_frame,
            retained_argument_frames,
            consume_receiver,
            Some(&argument_prefix),
            static_source,
        )?;
        let projected = projection.dynamic_operand_v1(argument, call.site(), position, site, context)?;
        if projected.value().is_some_and(|projected| projected != value) {
            return Err(freeze("dynamic-expression/argument-value"));
        }
        for binding in projection.expression_bindings_v1() {
            if matches!(binding.1, MirInstruction::FaultFrameEnter { .. }) && bindings.contains(binding) {
                continue;
            }
            bindings.push(binding.clone());
        }
        argument_projections.push(projection);
    }
    let operation = EmittedDynamicInvocationCallProjectionV1::operation_from_source_v1(
        frame, call, &argument_projections, context,
        crate::mir::instruction::DynamicCallOperandV1::for_receiver(target, receiver_value),
    )?;
    let private = prefix.unwind(&owned_site, call.prior_homes())?;
    let prior = prefix.homes_before_entry_v1(&owned_site, call.prior_homes())?;
    let homes = ledger.prior_home_unwind_for(prior)?;
    let fault_frame = state.borrow_mut().borrow_fault_frame(builder)?;
    let shared_frame = fault_frame_binding(builder, &state.borrow(), fault_frame)?;
    if !bindings.contains(&shared_frame) { bindings.push(shared_frame); }
    let ends = crate::mir::normal_callable_semantic_package::LexicalCallArgumentProjectionV1::deferred_ends_for_arguments_v1(
        &argument_projections, context,
    )?;
    let (value, pair, cleanup_continuation) =
        super::super::super::expression_value::emit_dynamic_with_argument_cleanup_v1(
            builder, InvokeOperation::DynamicInvocation(operation.clone()), fault_frame,
            ends, private, homes, bindings,
        )?;
    let packet = EmittedDynamicInvocationCallProjectionV1::from_source_v1(
        frame, call, receiver_read, operation, argument_projections, context,
        pair[0].clone(), pair[1].clone(), cleanup_continuation,
    )?;
    if packet.value() != value { return Err(freeze("dynamic-expression/result-value")); }
    Ok(ExpressionCallEmissionV1::Dynamic(std::rc::Rc::new(packet)))
}
