//! Invocation-scoped observations of the existing recursive expression writers.
//! No alternate evaluator, source tree, Call registry or cleanup algorithm.
use super::*;
use crate::mir::normal_callable_semantic_package::{
    BoolConditionCursorV1 as Cursor, BoolConditionNodeProjectionV1 as Node,
    BoolConditionValueProofV1 as Proof, BoolConditionSealV1, EmittedBoolConditionProjectionV1,
};
use crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1;
use crate::mir::resolved_semantics::SourceExprSiteV1;
use crate::mir::builder::if_form::{IfConditionMaterializationV1, IfFormPhysicalObserverV1};
use std::collections::BTreeMap;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

pub(in crate::mir::builder) struct BoolConditionEmissionV1 {
    pub(in crate::mir::builder) frame: Rc<CheckedBoolConditionFrameV1>,
    pub(in crate::mir::builder) retained_argument_frames: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>>,
    pub(in crate::mir::builder) nodes: Vec<Node>,
    pub(in crate::mir::builder) binary: BTreeMap<SourceExprSiteV1, Binding>,
    pub(in crate::mir::builder) logical: BTreeMap<SourceExprSiteV1, crate::mir::builder::ops::CompletedLogicalShortCircuitV1>,
    /// Direct array receiver reads: proofs of transferred nodes, consumed by their Count node.
    pub(in crate::mir::builder) receiver_reads: Vec<Binding>,
    entry: Binding,
}
impl BoolConditionEmissionV1 {
    pub(in crate::mir::builder) fn begin(
        builder: &mut MirBuilder,
        frame: Rc<CheckedBoolConditionFrameV1>,
        retained_argument_frames: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>>,
    ) -> Result<Self, String> {
        let from = builder.function_state.current_block.ok_or_else(|| freeze("bool-condition/no-entry"))?;
        let entry = builder.next_block_id();
        crate::mir::builder::emission::branch::emit_jump(builder, entry)?;
        let binding = (from, builder.function_state.current_function.as_ref().and_then(|function|
            function.blocks.get(&from)).and_then(|block| block.terminator.clone())
            .ok_or_else(|| freeze("bool-condition/entry-not-emitted"))?);
        builder.start_new_block(entry)?;
        Ok(Self { frame, retained_argument_frames, nodes: Vec::new(), binary: BTreeMap::new(), logical: BTreeMap::new(), receiver_reads: Vec::new(), entry: binding })
    }
    pub(in crate::mir::builder) fn value_at(&self, site: &SourceExprSiteV1) -> Result<ValueId, String> {
        let index = self.frame.source().nodes().iter().position(|node| node.site() == site)
            .ok_or_else(|| freeze("bool-condition/child-source"))?;
        self.nodes.iter().find(|node| node.node == index).map(|node| node.value)
            .ok_or_else(|| freeze("bool-condition/child-not-emitted"))
    }
    pub(in crate::mir::builder) fn finish(self, value: ValueId, ledger: Rc<OrdinaryNewClaimLedgerV1>) -> Result<LoweredBoolConditionV1, String> {
        if !self.binary.is_empty() || !self.logical.is_empty() { return Err(freeze("bool-condition/unconsumed-writer-observation")); }
        Ok(LoweredBoolConditionV1 { value, ledger, frame: self.frame,
            nodes: Some(self.nodes), entry: self.entry, seal: None, source_loop: None, observed_if: None })
    }
}

pub(in crate::mir::builder) struct LoweredBoolConditionV1 {
    value: ValueId,
    ledger: Rc<OrdinaryNewClaimLedgerV1>,
    frame: Rc<CheckedBoolConditionFrameV1>,
    nodes: Option<Vec<Node>>,
    entry: Binding,
    seal: Option<BoolConditionSealV1>,
    source_loop: Option<(Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>, usize)>,
    observed_if: Option<Rc<IfConditionMaterializationV1>>,
}
impl LoweredBoolConditionV1 {
    pub(in crate::mir::builder) fn value(&self) -> ValueId { self.value }
    pub(in crate::mir::builder) fn observer(&mut self) -> &mut dyn IfFormPhysicalObserverV1 { self }
    pub(in crate::mir::builder) fn observe_source_loop_v2(&mut self,
        product: Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>, index: usize,
    ) -> &mut dyn IfFormPhysicalObserverV1 {
        self.source_loop = Some((product, index));
        self
    }
    pub(in crate::mir::builder) fn into_observed_if(self) -> Option<Rc<IfConditionMaterializationV1>> {
        self.observed_if
    }
}
impl LoweredBoolConditionV1 {
    fn take_projection_v2(&mut self, function: &MirFunction,
        physical: &crate::mir::builder::ConditionMaterializationV1,
        expected_product: Option<&Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>>,
    ) -> Result<(Vec<Node>, Vec<Binding>), String> {
        let nodes = self.nodes.take().ok_or_else(|| freeze("bool-condition/duplicate-condition-materialization"))?;
        let mut prefix = vec![self.entry.clone()];
        for node in &nodes {
            match &node.proof {
                Proof::Literal(binding) => prefix.push(binding.clone()),
                Proof::Copy { append, operand } => { prefix.push(append.clone()); operand.append_observed_bindings_v1(&mut prefix); }
                Proof::Field(binding) => {
                    let source = self.frame.source().nodes().get(node.node)
                        .ok_or_else(|| freeze("bool-condition/field-node"))?;
                    let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                        self.frame.source().owner(), source.site().clone());
                    if let Some(pair) = self.ledger.checked_field_pair_v1(&site,
                        crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(&self.ledger))? {
                        let rows = self.ledger.checked_field_normal_prefix_v1(&site)?.into_iter()
                            .chain(pair)
                            .chain(self.ledger.checked_field_cleanup_bindings_v1(&site)?);
                        for row in rows { if !prefix.contains(&row) { prefix.push(row); } }
                    } else {
                        prefix.push(binding.clone());
                    }
                }
                Proof::LocalArrayCount { receiver, read } => {
                    prefix.extend(receiver.original_copy_dependencies_v1()?.iter().cloned());
                    prefix.push(read.clone());
                }
                Proof::FieldArrayCount { field, read } => { prefix.push(field.clone()); prefix.push(read.clone()); }
                Proof::Reference { producer, .. } => prefix.extend(producer.iter().cloned()),
                // Retain the shared producer/Copy dependency census without reissuing it.
                Proof::OriginalReference(read) => prefix.extend(read.dependencies()?),
                Proof::Call { packet, bindings } => {
                    prefix.extend(bindings.iter().cloned());
                    let MirInstruction::Invoke { fault_frame, .. } = packet.invoke_binding().1
                        else { return Err(freeze("bool-condition/call-frame")) };
                    prefix.push(definition(function, fault_frame)?.ok_or_else(|| freeze("bool-condition/frame-definition"))?);
                },
                // The enclosing source Loop emitted this CallSlot before the
                // condition frame. Keep the packet as a value proof without
                // importing its effect bindings into the condition prefix.
                Proof::ScheduledSourceLoopCall { .. } => {},
                Proof::Binary { append, operands } => {
                    prefix.push(append.clone());
                    if let Some(comparison) = crate::mir::function::integer_comparison_record::ComparisonBinding::for_result(function, node.value) {
                        prefix.extend(comparison.support.iter().cloned());
                    }
                    for relation in operands { relation.append_observed_bindings_v1(&mut prefix); }
                },
                Proof::ScalarInvocation { bindings, .. } => prefix.extend_from_slice(bindings),
                Proof::Logical { completed, conditions } => {
                    prefix.extend_from_slice(completed.bindings());
                    for relation in conditions { relation.append_observed_bindings_v1(&mut prefix); }
                },
            }
        }
        prefix.extend_from_slice(physical.bindings());
        physical.relation().append_observed_bindings_v1(&mut prefix);
        let borrowed_reads: Vec<_> = nodes.iter().flat_map(|node| match &node.proof {
            Proof::OriginalReference(read) => vec![read],
            Proof::ScalarInvocation { input_reads, .. } => input_reads.values().collect(),
            _ => Vec::new(),
        }).collect();
        let borrowed_loop_phis = crate::mir::normal_callable_semantic_package::borrowed_source_loop_phi_relations_v2(
            &self.frame, &nodes,
            crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(&self.ledger),
            expected_product)?;
        let prefix = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::without_borrowed_phis_v2(
            prefix, borrowed_reads.into_iter())?;
        let prefix = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::without_borrowed_source_loop_phis_v2(
            prefix, &borrowed_loop_phis)?;
        let mut unique = Vec::new();
        for binding in prefix { if !unique.contains(&binding) { unique.push(binding); } }
        Ok((nodes, unique))
    }
    fn publish_projection_v2(&mut self, packet: Rc<EmittedBoolConditionProjectionV1>, seal: BoolConditionSealV1) -> Result<(), String> {
        self.ledger.prepare_bool_condition_bindings_v1(packet)?.commit()?;
        self.seal = Some(seal);
        Ok(())
    }
    pub(in crate::mir::builder) fn prepare_source_loop_branch_v2(&mut self, function: &MirFunction,
        product: Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>, index: usize,
        materialization: Rc<crate::mir::builder::ConditionMaterializationV1>, targets: (BasicBlockId, BasicBlockId),
    ) -> Result<(), String> {
        let (nodes, prefix) = self.take_projection_v2(function, &materialization, Some(&product))?;
        let (packet, seal) = EmittedBoolConditionProjectionV1::prepare_source_loop_v2(Rc::clone(&self.frame), nodes,
            self.entry.clone(), prefix, materialization, product, index, targets, &self.ledger, function)?;
        self.publish_projection_v2(packet, seal)
    }
    pub(in crate::mir::builder) fn seal_source_loop_branch_v2(&mut self, function: &MirFunction,
        materialization: &Rc<crate::mir::builder::ConditionMaterializationV1>, branch: Binding,
    ) -> Result<(), String> {
        self.seal.take().ok_or_else(|| freeze("bool-condition/outer-writer-lease-missing"))?
            .seal_source_loop_v2(function, materialization, branch)
    }
}
impl IfFormPhysicalObserverV1 for LoweredBoolConditionV1 {
    fn before_branches(&mut self, function: &MirFunction, pending: Rc<IfConditionMaterializationV1>) -> Result<(), String> {
        if let Some((product, index)) = self.source_loop.as_ref() {
            return self.prepare_source_loop_branch_v2(function, Rc::clone(product), *index,
                Rc::clone(pending.materialization()), pending.arms());
        }
        let (nodes, prefix) = self.take_projection_v2(function, pending.materialization(), None)?;
        let (packet, seal) = EmittedBoolConditionProjectionV1::prepare(Rc::clone(&self.frame), nodes,
            self.entry.clone(), prefix, pending, &self.ledger, function)?;
        self.publish_projection_v2(packet, seal)
    }
    fn emitted_branch(&mut self, function: &MirFunction, pending: &Rc<IfConditionMaterializationV1>, branch: Binding) -> Result<(), String> {
        if self.source_loop.is_some() {
            self.seal_source_loop_branch_v2(function, pending.materialization(), branch)?;
            self.observed_if = Some(Rc::clone(pending));
            return Ok(());
        }
        self.seal.take().ok_or_else(|| freeze("bool-condition/outer-writer-lease-missing"))?
            .seal(function, pending, branch)
    }
}

pub(in crate::mir::builder) fn cursor(builder: &MirBuilder) -> Result<Cursor, String> {
    let block = builder.function_state.current_block.ok_or_else(|| freeze("bool-condition/no-block"))?;
    let body = builder.function_state.current_function.as_ref().and_then(|function| function.blocks.get(&block))
        .ok_or_else(|| freeze("bool-condition/no-function"))?;
    if body.terminator.is_some() { return Err(freeze("bool-condition/closed-expression-block")); }
    Ok(Cursor { block, instruction: body.instructions.len() })
}

/// The SAME scoped scalar terminal writer serves Text comparison and field
/// presence. Source reach determines when inputs run; cleanup remains shared.
pub(in crate::mir::builder) fn emit_scalar_condition_v1(
    builder: &mut MirBuilder, state: &mut CallableSemanticLoweringState,
    ledger: &OrdinaryNewClaimLedgerV1, frame: &CheckedBoolConditionFrameV1, node: usize,
    consume_receiver: &dyn Fn(&crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1) -> Result<(), String>,
    retained_argument_frames: &[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1>],
    source_loop: Option<&Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>>,
) -> Result<(ValueId, Proof), String> {
    use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
    let receiver = if let Some(field) = frame.evaluation().cores().get(&node).and_then(|core| core.field_map()) {
        let read = state.take_exact_lexical_read(frame.source().owner(), field.receiver_site().node(), field.receiver())
            .map_err(|error| error.to_string())?;
        field.require_receiver_v1(CallValidationContextV1::Lowering(ledger),
            builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?, &read)?;
        Some(read)
    } else { None };
    let carrier_reads = source_loop.map(|product| {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
        let carriers = product.expression_carrier_fault_producers_v2(frame.source())?;
        if !carriers.iter().any(|(_, producer)| matches!(producer, Producer::Dynamic(_))) {
            return Ok(None);
        }
        carriers.iter().map(|(binding, _)| state.observe_binding_value_v2(*binding)
            .map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, String>>().map(Some)
    }).transpose()?.flatten();
    let unwind = source_loop.zip(carrier_reads.as_deref()).map(|(product, reads)| {
        let function = builder.function_state.current_function.as_ref()
            .ok_or_else(|| freeze("no-function"))?;
        ledger.prepare_loop_expression_carrier_unwind_v2(frame.evaluation(), product, reads, function)
    }).transpose()?;
    let mut body = super::expression_value::emit_comparison_inputs_v1(
        builder, state, ledger, frame.evaluation(), node, consume_receiver, retained_argument_frames,
        unwind.as_deref(),
    )?;
    let normal_temporaries = super::expression_value::bool_condition_temporary_operations_v1(
        frame.evaluation(), node, &body,
    )?;
    let pending = super::FaultCleanupPlanV1::unwind(normal_temporaries.iter().cloned()
        .chain(body.homes.iter().cloned()).collect());
    let value = super::expression_value::emit_checked_scalar_condition_v1(builder,
        frame.evaluation(), node, &body.values, receiver.as_ref(), body.fault_frame, &pending, None, &mut body.bindings)?;
    if let Some(receiver) = &receiver { body.bindings.extend(receiver.original_copy_dependencies_v1()?.iter().cloned()); }
    let (terminal, continuation) = super::expression_value::finish_bool_condition_continuation_v1(
        builder, &mut body, normal_temporaries,
    )?;
    body.complete_inline_range_v1(builder)?;
    Ok((value, Proof::ScalarInvocation { receiver,
        input_values: body.values.into_boxed_slice(), calls: body.calls.into_boxed_slice(), dynamic_calls: body.dynamic_calls.into_boxed_slice(),
        input_reads: body.reference_reads, path_reads: body.path_reads.into_boxed_slice(),
        carrier_reads,
        entry: body.entry, inline_range: body.inline_range,
        terminal, continuation, bindings: body.bindings.into_boxed_slice() }))
}
pub(in crate::mir::builder) fn definition(function: &MirFunction, value: ValueId) -> Result<Option<Binding>, String> {
    let mut definitions = function.blocks.iter().flat_map(|(id, block)| block.all_instructions()
        .filter(move |row| row.dst_value() == Some(value)).map(move |row| (*id, row.clone())));
    let definition = definitions.next();
    if definitions.next().is_some() { return Err(freeze("bool-condition/duplicate-value-definition")); }
    Ok(definition)
}
