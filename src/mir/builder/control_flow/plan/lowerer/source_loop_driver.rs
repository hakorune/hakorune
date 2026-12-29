//! Execute the original verified schedule with the invocation's existing writers.
//! This physical graph is not completion: source closure and both final consumers
//! must accept it before the production fences can be removed.
use std::{cell::RefCell, collections::{BTreeMap, BTreeSet}, rc::Rc};
use crate::mir::builder::{MirBuilder, BindingValueObservationV2, LocalSsaPhysicalRelationV1, ConditionMaterializationV1};
use crate::mir::builder::normal_callable_loop_source_facts::SourceLoopCondPhysicalInputV1;
use crate::mir::builder::normal_callable_semantic_lowering_state::{CallableSemanticLoweringState, MaterializedValuesV1};
use crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1;
use crate::mir::builder::ordinary_new_admission::selected::source_loop_cleanup::{self, EmittedSourceLoopCleanupV2};
use crate::mir::builder::vars::lexical_scope::{try_with_lexical_scope_with_receipt_v2, LocalBindingStateSnapshot, LexicalScopeCloseReceiptV2};
use crate::mir::loop_recipe_contract::{VerifiedSourceLoopRecipeProductV2 as Product,
    SourceLoopScheduledStepV2 as Step, SourceLoopBranchPhiV2, LoopBlockKeyV1};
use crate::mir::resolved_semantics::{BindingRefV1, home_new_prefix::{LifecyclePrefixSourceV1 as Prefix,
    SourceLoopPortKindV1 as PortKind}};
use crate::mir::resolved_semantics::source_value_flow::{SourceValueEdgeV1 as Edge, SourceValueRefV1};
use crate::mir::{BasicBlockId, ValueId, MirInstruction, MirFunction};

pub(in crate::mir) struct EmittedLoopIncomingV2 {
    pub(in crate::mir) binding: BindingRefV1,
    pub(in crate::mir) original_value: SourceValueRefV1,
    pub(in crate::mir) observation: BindingValueObservationV2,
    pub(in crate::mir) dependencies: Vec<(BasicBlockId, MirInstruction)>,
    pub(in crate::mir) joins: Vec<Rc<LocalSsaPhysicalRelationV1>>,
    pub(in crate::mir) localized: Rc<LocalSsaPhysicalRelationV1>,
    pub(in crate::mir) entry_phi: Option<(BasicBlockId, MirInstruction)>,
}
impl EmittedLoopIncomingV2 {
    pub(in crate::mir) fn edge_value(&self) -> ValueId {
        self.entry_phi.as_ref().map_or(self.localized.values().1,
            |(_, row)| row.dst_value().expect("recorded entry Phi"))
    }
}
pub(in crate::mir) struct EmittedLoopEdgeV2 {
    pub(in crate::mir) source: Edge,
    pub(in crate::mir) from: BasicBlockId,
    pub(in crate::mir) predecessor: BasicBlockId,
    pub(in crate::mir) target: BasicBlockId,
    pub(in crate::mir) cleanup: Option<EmittedSourceLoopCleanupV2>,
    pub(in crate::mir) values: Vec<EmittedLoopIncomingV2>,
}
pub(in crate::mir) struct EmittedLoopFrameV2 {
    pub(in crate::mir) index: usize,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) end: BasicBlockId,
    pub(in crate::mir) value: ValueId,
    pub(in crate::mir) canonical: Rc<LocalSsaPhysicalRelationV1>,
    pub(in crate::mir) condition: Option<Rc<ConditionMaterializationV1>>,
    pub(in crate::mir) targets: Option<(BasicBlockId, BasicBlockId)>,
}
/// The original scheduled fork and the physical exits emitted by the common if.
/// These records corroborate source control; they do not classify a new If.
pub(in crate::mir) struct EmittedLoopForkV2 {
    pub(in crate::mir) condition: usize,
    pub(in crate::mir) yes: LoopBlockKeyV1,
    pub(in crate::mir) no: Option<LoopBlockKeyV1>,
    pub(in crate::mir) starts: (BasicBlockId, BasicBlockId),
    pub(in crate::mir) ends: (Option<BasicBlockId>, Option<BasicBlockId>),
    pub(in crate::mir) normal: (bool, bool),
    pub(in crate::mir) join: Option<BasicBlockId>,
    pub(in crate::mir) condition_materialization: Rc<crate::mir::builder::IfConditionMaterializationV1>,
    pub(in crate::mir) binding_joins: Vec<crate::mir::builder::BranchBindingPhiV1>,
    pub(in crate::mir) joins: Vec<Rc<crate::mir::normal_callable_semantic_package::BranchScalarPhiObservationV1>>,
    pub(in crate::mir) text_joins: Vec<Rc<crate::mir::normal_callable_semantic_package::BranchTextPhiObservationV1>>,
    pub(in crate::mir) dynamic_joins: Vec<Rc<crate::mir::normal_callable_semantic_package::BranchDynamicPhiObservationV1>>,
}
impl EmittedLoopForkV2 {
    pub(in crate::mir) fn normal_jumps(&self) -> impl Iterator<Item = (BasicBlockId, MirInstruction)> + '_ {
        [(self.ends.0, self.normal.0), (self.ends.1, self.normal.1)]
            .into_iter()
            .filter_map(|(end, normal)| {
                let target = self.join.filter(|_| normal)?;
                Some((end?, MirInstruction::Jump {
                    target,
                    edge_args: Some(crate::mir::EdgeArgs {
                        layout: crate::mir::edge_args::JumpArgsLayout::CarriersOnly,
                        values: Vec::new(),
                    }),
                }))
            })
    }
}
pub(in crate::mir) struct EmittedLoopBlockV2 {
    pub(in crate::mir) key: LoopBlockKeyV1,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) end: Option<BasicBlockId>,
    pub(in crate::mir) normal: bool,
    pub(in crate::mir) scope_close: LexicalScopeCloseReceiptV2,
}
pub(in crate::mir) struct EmittedLoopProgramV2 {
    pub(in crate::mir) site: crate::mir::resolved_semantics::SourceStmtSiteV1,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) before_close: Option<BasicBlockId>,
    pub(in crate::mir) cleanup: Option<Rc<crate::mir::builder::EmittedSourceCleanupV2<
        crate::mir::resolved_semantics::SourceNodeSiteV1>>>,
    pub(in crate::mir) continuation: Option<BasicBlockId>,
    pub(in crate::mir) normal: bool,
    pub(in crate::mir) scope_close: LexicalScopeCloseReceiptV2,
}
pub(in crate::mir) struct EmittedLoopEffectV2 {
    pub(in crate::mir) site: crate::mir::resolved_semantics::SourceStmtSiteV1,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) end: BasicBlockId,
    pub(in crate::mir) packet: Option<crate::mir::normal_callable_semantic_package::RootLifecyclePrefixBindingGroupV1>,
    pub(in crate::mir) result: Option<Rc<LocalSsaPhysicalRelationV1>>,
}
/// One child source Loop lowered by its own product between `entry` and the
/// child's After block `end`; values stay in the shared ledger.
pub(in crate::mir) struct EmittedLoopChildV2 {
    pub(in crate::mir) site: crate::mir::resolved_semantics::SourceStmtSiteV1,
    pub(in crate::mir) product: Rc<Product>,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) end: BasicBlockId,
}
pub(in crate::mir) struct EmittedLoopReturnV2 {
    pub(in crate::mir) source: Rc<crate::mir::resolved_semantics::home_new_prefix::SourceLoopReturnV1>,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) end: BasicBlockId,
    pub(in crate::mir) value: ValueId,
    pub(in crate::mir) terminal: (BasicBlockId, MirInstruction),
    pub(in crate::mir) read: Option<crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1>,
    pub(in crate::mir) bindings: Vec<(BasicBlockId, MirInstruction)>,
}
#[derive(Debug)]
pub(in crate::mir) struct EmittedLoopAfterV2 {
    pub(in crate::mir) block: BasicBlockId,
    pub(in crate::mir) result: crate::mir::builder::CompletedConstV1,
}
pub(in crate::mir) struct EmittedSourceLoopGraphV2 {
    pub(in crate::mir) product: Rc<Product>,
    pub(in crate::mir) header: BasicBlockId,
    pub(in crate::mir) after: Option<EmittedLoopAfterV2>,
    pub(in crate::mir) returns: Vec<EmittedLoopReturnV2>,
    pub(in crate::mir) edges: Vec<EmittedLoopEdgeV2>,
    pub(in crate::mir) frames: Vec<EmittedLoopFrameV2>,
    pub(in crate::mir) effects: Vec<EmittedLoopEffectV2>,
    pub(in crate::mir) forks: Vec<EmittedLoopForkV2>,
    pub(in crate::mir) blocks: Vec<EmittedLoopBlockV2>,
    pub(in crate::mir) children: Vec<EmittedLoopChildV2>,
    pub(in crate::mir) programs: Vec<EmittedLoopProgramV2>,
    pub(in crate::mir) carrier_constants: Vec<(BasicBlockId, MirInstruction)>,
    before: BTreeMap<BasicBlockId, (Vec<MirInstruction>, Option<MirInstruction>)>,
    before_frame: Option<(BasicBlockId, MirInstruction)>,
    after_frame: Option<(BasicBlockId, MirInstruction)>,
}
pub(super) struct SourceLoopEntryStateV2 {
    values: MaterializedValuesV1,
    cache: LocalBindingStateSnapshot,
}
impl SourceLoopEntryStateV2 {
    fn capture(builder: &MirBuilder, ledger: &CallableSemanticLoweringState) -> Self {
        Self { values: ledger.source_values_snapshot(), cache: builder.snapshot_local_binding_state() }
    }

    pub(super) fn restore(self, builder: &mut MirBuilder, ledger: &mut CallableSemanticLoweringState) {
        ledger.restore_source_values(self.values);
        builder.restore_local_binding_state(self.cache);
    }
}
impl std::fmt::Debug for EmittedSourceLoopGraphV2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmittedSourceLoopGraphV2").field("header", &self.header).field("after", &self.after).finish_non_exhaustive()
    }
}
impl EmittedSourceLoopGraphV2 {
    pub(in crate::mir) fn after_block(&self) -> Option<BasicBlockId> {
        self.after.as_ref().map(|after| after.block)
    }

    pub(in crate::mir) fn prepare_phi_completion_v2<'session>(&self, builder: &mut MirBuilder,
        source: &'session SourceLoopCondPhysicalInputV1<'_, '_>, state: &CallableSemanticLoweringState,
    ) -> Result<crate::mir::builder::normal_callable_loop_source_facts::PreparedSourceLoopPhiCompletionV2<'session>, String> {
        let result = (|| {
            if source.checked_source_recipe_v2().is_none_or(|product| !Rc::ptr_eq(product, &self.product)) {
                return Err(reject("finish-source-product"));
            }
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
            let claims = state.ordinary_new_claim_ledger().ok_or_else(|| reject("claims-missing"))?;
            self.verify_control_v2(function)?;
            for packet in self.effects.iter().filter_map(|effect| effect.packet.as_ref()) { packet.check_raw_effect_v2(
                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims), function)?; }
            let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
            for edge in &self.edges {
                if let Some(cleanup) = &edge.cleanup { cleanup.plan.validate_original_emitted_v2(cleanup, context, function)?; }
            }
            let inputs = self.verify_source_edges_v2(builder, state, source.phi_session_v1())?;
            source.phi_session_v1().prepare_checked_completion_v2(builder, inputs)
        })();
        result.map_err(|error| source.phi_session_v1().abort_error(builder, error))
    }

    pub(in crate::mir) fn is_prior_binding_v2(&self, row: &(BasicBlockId, MirInstruction)) -> bool {
        self.before.get(&row.0).is_some_and(|(instructions, terminal)| instructions.contains(&row.1) || terminal.as_ref() == Some(&row.1))
    }

    /// Observe appended writes only; source meaning is corroborated separately
    /// by frames/edges and the existing child packets, never by MIR discovery.
    pub(in crate::mir) fn observed_frame(&self) -> Option<&(BasicBlockId, MirInstruction)> {
        self.after_frame.as_ref()
    }

    pub(in crate::mir) fn completed_write_positions_v2(&self, function: &MirFunction)
        -> Result<Vec<(BasicBlockId, Option<usize>)>, String> {
        let after_frame = self.after_frame.clone();
        let frames = function.blocks.values().flat_map(|block| block.all_instructions())
            .filter(|row| matches!(row, MirInstruction::FaultFrameEnter { .. })).count();
        if frames != usize::from(after_frame.is_some()) || after_frame.as_ref().is_some_and(|(id, expected)|
            function.blocks.get(id).is_none_or(|block| !block.instructions.contains(expected))) {
            return Err(reject("observed-frame-mutated"));
        }
        let new_frame = match (&self.before_frame, after_frame) {
            (None, after) => after,
            (Some(before), Some(after)) if before == &after => None,
            _ => return Err(reject("original-frame-mutated")),
        };
        let mut output = Vec::new();
        for (id, block) in &function.blocks {
            let (frame, instructions): (Vec<_>, Vec<_>) =
                block.instructions.iter().enumerate().partition(|(_, row)|
                    new_frame.as_ref().is_some_and(|(frame_block, frame)| frame_block == id && *row == frame));
            let start = if let Some((before, terminator)) = self.before.get(id) {
                if instructions.len() < before.len() || instructions[..before.len()].iter().map(|(_, row)| *row).ne(before.iter())
                    || terminator.as_ref().is_some_and(|old| block.terminator.as_ref() != Some(old)) {
                    return Err(reject("original-prefix-mutated"));
                }
                before.len()
            } else { 0 };
            output.extend(frame.iter().chain(&instructions[start..]).map(|(index, _)| (*id, Some(*index))));
            if block.terminator.is_some() && self.before.get(id).is_none_or(|row| row.1.is_none()) {
                output.push((*id, None));
            }
        }
        if self.before.keys().any(|id| !function.blocks.contains_key(id)) { return Err(reject("original-block-missing")); }
        Ok(output)
    }
}

pub(in crate::mir) fn emit(builder: &mut MirBuilder, port: &mut RawInvocationChildPortV1<'_, '_>,
    source: &SourceLoopCondPhysicalInputV1<'_, '_>,
) -> Result<(EmittedSourceLoopGraphV2, SourceLoopEntryStateV2), String> {
    source.validate_for_source_port()?;
    let product = Rc::clone(source.checked_source_recipe_v2().ok_or_else(|| reject("source-product-missing"))?);
    super::source_loop_frames::input(port, &product)?;
    let ledger = port.source_ledger.callable().cloned().ok_or_else(|| reject("state-missing"))?;
    let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
    let before_frame = ledger.borrow().observed_fault_frame_binding_v2(function)?;
    let before = function.blocks.iter().map(|(id, block)| (*id, (block.instructions.clone(), block.terminator.clone()))).collect();
    let entry = SourceLoopEntryStateV2::capture(builder, &ledger.borrow());
    let header = builder.next_block_id();
    let body = builder.next_block_id();
    let false_exit = builder.next_block_id();
    let after = builder.next_block_id();
    source.prepare_checked_phis_v2(builder, header, after)?;
    let recipe = product.recipe.as_recipe();
    let body_key = recipe.loops.first().ok_or_else(|| reject("root-loop-missing"))?.body;
    let mut driver = Driver { port, source, product: Rc::clone(&product), ledger, header, after,
        returns: Vec::new(), edges: Vec::new(), frames: Vec::new(), effects: Vec::new(), forks: Vec::new(), blocks: Vec::new(), children: Vec::new(), programs: Vec::new() };
    driver.edge(builder, Edge::LoopEntry, None)?;
    let mut header_values = std::collections::BTreeMap::new();
    for &binding in product.source.headers.keys() {
        let name = driver.ledger.borrow().source_loop_binding_name(binding,
            &builder.function_state.variable_ctx.variable_map)?.to_owned();
        let point = source.checked_header_point_v2(binding)?;
        driver.ledger.borrow_mut().publish_source_loop_point_v2(builder, &point)?;
        let value = driver.ledger.borrow().value_for_exact_binding(source.owner(), binding).map_err(|error| error.to_string())?;
        header_values.insert(binding, (value, point.ownership()));
        builder.function_state.variable_ctx.variable_map.insert(name, value);
    }
    driver.port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| reject("claim-ledger-missing"))?
        .record_source_loop_header_values_v2(&product, header_values)?;
    builder.start_new_block(header)?;
    driver.condition(builder, 0, (body, false_exit))?;
    let header_state = SourceLoopEntryStateV2::capture(builder, &driver.ledger.borrow());
    builder.start_new_block(false_exit)?;
    driver.edge(builder, Edge::ConditionFalse, None)?;
    header_state.restore(builder, &mut driver.ledger.borrow_mut());
    builder.start_new_block(body)?;
    let normal = driver.scoped_body(builder, body_key)?;
    let mut backedges = product.source.ports.iter().enumerate().filter(|(_, port)| matches!(port.kind, PortKind::Backedge));
    match (normal, backedges.next(), backedges.next()) {
        (true, Some((index, _)), None) => driver.edge(builder, Edge::Backedge, Some(index))?,
        (false, None, None) => {},
        _ => return Err(reject("backedge-coverage")),
    }
    if driver.frames.len() != product.schedule().frames().len()
        || driver.frames.iter().enumerate().any(|(index, row)| row.index != index)
        || driver.edges.iter().filter(|edge| edge.cleanup.is_some()).count() != product.source.ports.len() {
        return Err(reject("schedule-or-port-coverage"));
    }
    builder.start_new_block(after)?;
    let result = crate::mir::builder::emission::constant::emit_void_recorded(builder)?;
    let after_frame = driver.ledger.borrow().observed_fault_frame_binding_v2(
        builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?)?;
    Ok((EmittedSourceLoopGraphV2 { product, header, after: Some(EmittedLoopAfterV2 { block: after, result }), returns: driver.returns, edges: driver.edges, frames: driver.frames, effects: driver.effects,
        forks: driver.forks, blocks: driver.blocks, children: driver.children, programs: driver.programs,
        carrier_constants: source.phi_session_v1().ownership_constants_v2(), before, before_frame, after_frame },
        entry))
}

struct Driver<'a, 'port, 'collector, 'input, 'ledger> {
    port: &'a mut RawInvocationChildPortV1<'port, 'collector>,
    source: &'a SourceLoopCondPhysicalInputV1<'input, 'ledger>,
    product: Rc<Product>,
    ledger: Rc<RefCell<CallableSemanticLoweringState>>,
    header: BasicBlockId,
    after: BasicBlockId,
    returns: Vec<EmittedLoopReturnV2>,
    edges: Vec<EmittedLoopEdgeV2>,
    frames: Vec<EmittedLoopFrameV2>,
    effects: Vec<EmittedLoopEffectV2>,
    forks: Vec<EmittedLoopForkV2>,
    blocks: Vec<EmittedLoopBlockV2>,
    children: Vec<EmittedLoopChildV2>,
    programs: Vec<EmittedLoopProgramV2>,
}
impl Driver<'_, '_, '_, '_, '_> {
    fn frame(&mut self, builder: &mut MirBuilder, index: usize, entry: BasicBlockId, value: ValueId,
        condition: Option<Rc<ConditionMaterializationV1>>, targets: Option<(BasicBlockId, BasicBlockId)>,
    ) -> Result<(), String> {
        if self.frames.len() != index { return Err(reject("frame-order")); }
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
        let relation = builder.function_state.local_ssa_correspondence.loan(function, value, value)
            .ok_or_else(|| reject("frame-alias-correspondence"))?;
        relation.verify(function)?;
        let end = builder.function_state.current_block.ok_or_else(|| reject("frame-end"))?;
        self.frames.push(EmittedLoopFrameV2 { index, entry, end, value, canonical: relation, condition, targets });
        Ok(())
    }
    fn condition(&mut self, builder: &mut MirBuilder, index: usize, targets: (BasicBlockId, BasicBlockId)) -> Result<(), String> {
        let entry = builder.function_state.current_block.ok_or_else(|| reject("condition-entry"))?;
        let materialization = super::source_loop_frames::emit_condition(builder, self.port, &self.product, index, targets)?;
        self.frame(builder, index, entry, materialization.values().0, Some(materialization), Some(targets))
    }
    fn scoped_body(&mut self, builder: &mut MirBuilder, key: LoopBlockKeyV1) -> Result<bool, String> {
        if self.blocks.iter().any(|row| row.key == key) { return Err(reject("schedule-block-repeat")); }
        let entry = builder.function_state.current_block.ok_or_else(|| reject("body-entry"))?;
        let (normal, scope_close) = try_with_lexical_scope_with_receipt_v2(builder, |builder| self.body(builder, key)).map_err(|error| error.to_string())?;
        let end = builder.function_state.current_block;
        self.blocks.push(EmittedLoopBlockV2 { key, entry, end, normal, scope_close });
        Ok(normal)
    }
    fn body(&mut self, builder: &mut MirBuilder, key: LoopBlockKeyV1) -> Result<bool, String> {
        let steps = self.product.schedule().block(key).ok_or_else(|| reject("schedule-block"))?.to_vec();
        self.body_steps(builder, &steps, 0, steps.len())
    }
    fn body_steps(
        &mut self, builder: &mut MirBuilder, steps: &[Step], mut position: usize, limit: usize,
    ) -> Result<bool, String> {
        while position < limit {
            match &steps[position] {
                Step::Program { site, body, end, normal } => {
                    if *end <= position || *end > limit {
                        return Err(reject("lexical-range"));
                    }
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("lexical-entry"))?;
                    let ((completed, before_close, cleanup), scope_close) =
                        try_with_lexical_scope_with_receipt_v2(builder, |builder| {
                            let completed = self.body_steps(builder, steps, position + 1, *end)?;
                            if completed != *normal { return Err(reject("lexical-outcome")); }
                            let before_close = builder.function_state.current_block;
                            let cleanup = if completed {
                                self.port.finish_program_body_v1(builder, &body.root())?
                            } else {
                                None
                            };
                            Ok((completed, before_close, cleanup))
                        }).map_err(|error| error.to_string())?;
                    let continuation = builder.function_state.current_block;
                    self.programs.push(EmittedLoopProgramV2 {
                        site: site.clone(), entry, before_close, cleanup, continuation, normal: completed, scope_close,
                    });
                    position = *end;
                    if !completed {
                        if position != limit { return Err(reject("schedule-after-lexical-exit")); }
                        return Ok(false);
                    }
                }
                Step::Call { site, observation, result, .. } => {
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("call-entry"))?;
                    let (packet, actual) = super::source_loop_frames::emit_call(builder, self.port, &self.product, site, observation)?;
                    let result = match (result.is_some(), actual) {
                        (true, Some((value, local))) => {
                            // Later source reads name the Local writer's result;
                            // retain initializer -> local separately as evidence.
                            let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
                            let relation = builder.function_state.local_ssa_correspondence.loan(function, value, local)
                                .ok_or_else(|| reject("call-local-correspondence"))?;
                            relation.verify(function)?;
                            Some(relation)
                        }
                        (false, Some((value, local))) if matches!(observation.result(),
                            crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Handle
                            | crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Nullable) => {
                            let claims = self.port.ordinary_new_claim_ledger.as_ref()
                                .ok_or_else(|| reject("claim-ledger-missing"))?;
                            if value != local || claims.source_loop_received_call_value_v2(observation, &packet,
                                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims))? != local {
                                return Err(reject("call-local-correspondence"));
                            }
                            None
                        }
                        (false, None) => None,
                        _ => return Err(reject("call-result-source")),
                    };
                    let end = builder.function_state.current_block.ok_or_else(|| reject("call-end"))?;
                    self.effects.push(EmittedLoopEffectV2 { site: site.clone(), entry, end, packet: Some(packet), result });
                    position += 1;
                }
                Step::ArrayAppend { site, observation, .. } => {
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("array-append-entry"))?;
                    let packet = super::source_loop_frames::emit_array_append(builder, self.port, &self.product, site, observation)?;
                    let end = builder.function_state.current_block.ok_or_else(|| reject("array-append-end"))?;
                    self.effects.push(EmittedLoopEffectV2 { site: site.clone(), entry, end, packet: Some(packet), result: None });
                    position += 1;
                }
                Step::MapStore { site, store, .. } => {
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("map-store-entry"))?;
                    super::source_loop_frames::emit_map_store(builder, self.port, &self.product, site, store)?;
                    let end = builder.function_state.current_block.ok_or_else(|| reject("map-store-end"))?;
                    self.effects.push(EmittedLoopEffectV2 { site: site.clone(), entry, end, packet: None, result: None });
                    position += 1;
                }
                Step::BindingEffect { site, source, .. } => {
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("binding-entry"))?;
                    super::source_loop_frames::emit_binding_effect(builder, self.port, &self.product, source)?;
                    let end = builder.function_state.current_block.ok_or_else(|| reject("binding-end"))?;
                    self.effects.push(EmittedLoopEffectV2 { site: site.clone(), entry, end, packet: None, result: None });
                    position += 1;
                }
                Step::Frame(index) => {
                    let prefix = self.product.schedule().frames()[*index].prefix();
                    if matches!(prefix, Prefix::BoolCondition { .. }) {
                        let Some(Step::If { condition, then_block, else_block, joins, text_joins, dynamic_joins, .. }) = steps.get(position + 1) else {
                            return Err(reject("condition-without-original-if"));
                        };
                        if condition != index { return Err(reject("if-condition-frame")); }
                        if !self.branch(builder, *index, *then_block, *else_block, joins, text_joins, dynamic_joins)? {
                            if position + 2 != limit { return Err(reject("schedule-after-closed-if")); }
                            return Ok(false);
                        }
                        position += 2;
                    } else {
                        let entry = builder.function_state.current_block.ok_or_else(|| reject("binding-entry"))?;
                        let value = super::source_loop_frames::emit_binding(builder, self.port, &self.product, *index)?;
                        self.frame(builder, *index, entry, value, None, None)?;
                        position += 1;
                    }
                }
                Step::Return { source, .. } => {
                    if position + 1 != limit { return Err(reject("schedule-after-exit")); }
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("body-entry"))?;
                    let (value, read, bindings) = super::source_loop_frames::emit_return(builder, self.port, &self.product, source)?;
                    let end = builder.function_state.current_block.ok_or_else(|| reject("exit-cursor"))?;
                    let mut terminals = bindings.iter().filter(|(_, row)| matches!(row, MirInstruction::Return { .. }));
                    let terminal = terminals.next().cloned().ok_or_else(|| reject("exit-cursor"))?;
                    if terminals.next().is_some() || terminal.1 != (MirInstruction::Return { value: Some(value) }) {
                        return Err(reject("exit-source-role"));
                    }
                    self.returns.push(EmittedLoopReturnV2 { source: Rc::clone(source), entry, end, value, terminal, read, bindings });
                    return Ok(false);
                }
                Step::Exit { port, site, .. } => {
                    let original = self.product.source.ports.get(*port).ok_or_else(|| reject("exit-port"))?;
                    let edge = match &original.kind {
                        PortKind::Break(original) if original == site => Edge::Break(site.clone()),
                        PortKind::Continue(original) if original == site => Edge::Continue(site.clone()),
                        _ => return Err(reject("exit-source-role")),
                    };
                    if position + 1 != limit { return Err(reject("schedule-after-exit")); }
                    self.edge(builder, edge, Some(*port))?;
                    return Ok(false);
                }
                Step::If { .. } => return Err(reject("if-without-condition-frame")),
                Step::ChildLoop { site, product, .. } => {
                    let entry = builder.function_state.current_block.ok_or_else(|| reject("child-loop-entry"))?;
                    // This Loop's Header/After Phis are still pending while the
                    // child completes; lend them as ancestor obligations only.
                    let pending: Vec<_> = {
                        let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
                        [self.header, self.after].iter().filter_map(|block| function.blocks.get(block))
                            .flat_map(|block| block.all_instructions())
                            .filter_map(|row| match row { MirInstruction::Phi { dst, .. } => Some(*dst), _ => None })
                            .collect()
                    };
                    let obligations = builder.function_state.local_ssa_correspondence.open_ancestor_phi_obligations_v1(&pending)?;
                    let lowered = super::source_loop_frames::emit_child_loop(builder, self.port, &self.product, site);
                    obligations.close()?;
                    lowered?;
                    let end = builder.function_state.current_block.ok_or_else(|| reject("child-loop-end"))?;
                    self.children.push(EmittedLoopChildV2 { site: site.clone(), product: Rc::clone(product), entry, end });
                    position += 1;
                }
            }
        }
        Ok(true)
    }
    fn branch(&mut self, builder: &mut MirBuilder, condition: usize, yes: LoopBlockKeyV1, no: Option<LoopBlockKeyV1>,
        source_joins: &[SourceLoopBranchPhiV2], source_text_joins: &[crate::mir::loop_recipe_contract::SourceLoopTextBranchPhiV2],
        source_dynamic_joins: &[crate::mir::loop_recipe_contract::SourceLoopDynamicBranchPhiV2],
    )
        -> Result<bool, String> {
        use crate::mir::builder::if_form::IfBranchKindV1;
        use crate::mir::builder::stmts::if_statement_descent::IfObserversV1;

        let entry = builder.function_state.current_block.ok_or_else(|| reject("condition-entry"))?;
        let mut lowered = super::source_loop_frames::lower_condition(builder, self.port, &self.product, condition)?;
        let condition_value = lowered.value();
        self.frame(builder, condition, entry, condition_value, None, None)?;

        let state = super::source_loop_frames::prepare_if_observer(self.port, &self.product, condition, entry)?;
        let mut binding_joins = Vec::new();
        let continuation = {
            let mut observers = IfObserversV1 {
                binding_joins: Some(&mut binding_joins),
                state,
                condition: Some(lowered.observe_source_loop_v2(Rc::clone(&self.product), condition)),
            };
            builder.lower_if_form_for_effects_v1(condition_value, None, no.is_some(),
                |builder, branch| {
                    let key = match branch {
                        IfBranchKindV1::Then => yes,
                        IfBranchKindV1::Else => {
                            no.ok_or_else(|| reject("else-end"))?
                        }
                    };
                    self.scoped_body(builder, key)?;
                    Ok(())
                }, Some(&mut observers),
            )?
        };
        let pending = lowered.into_observed_if().ok_or_else(|| reject("condition-entry"))?;
        let (yes_bb, no_bb) = pending.arms();
        let join = continuation.map(|()| pending.merge());
        self.frames[condition].condition = Some(Rc::clone(pending.materialization()));
        self.frames[condition].targets = Some((yes_bb, no_bb));
        let arm = |key| self.blocks.iter().find(|row| row.key == key).map(|row| (row.end, row.normal));
        let (yes_end, yes_normal) = arm(yes).ok_or_else(|| reject("then-end"))?;
        let (no_end, no_normal) = match no {
            Some(key) => arm(key).ok_or_else(|| reject("else-end"))?,
            None => (Some(no_bb), true),
        };
        if (yes_normal || no_normal) != join.is_some() {
            return Err(reject("if-outcome"));
        }
        let mut joins = Vec::new();
        let mut text_joins: Vec<Rc<crate::mir::normal_callable_semantic_package::BranchTextPhiObservationV1>> = Vec::new();
        let mut dynamic_joins = Vec::new();
        if yes_normal || no_normal {
            let claims = self.port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| reject("claims-missing"))?;
            let site = self.product.schedule().frames()[condition].prefix().statement();
            for source in claims.branch_scalar_sources_v1(self.source.owner(), site)? {
                let state = self.ledger.borrow();
                let observation = state.observe_binding_value_v2(source.binding()).map_err(|error| error.to_string())?;
                let point = observation.loan_scalar_join_v1(&crate::mir::resolved_semantics::home_new_prefix::CurrentScalarProducerV1::BranchNormal(source))?;
                let branch = match point.branch() {
                    Some(branch) => branch,
                    None => {
                        if crate::config::env::builder_debug_local_calls() {
                            eprintln!("[loop-join-debug] branch-point-missing binding={:?} value={:?} normal=({}, {})",
                                point.binding(), point.value(), yes_normal, no_normal);
                        }
                        return Err(reject("if-logical-join-not-canonical"));
                    }
                };
                if !joins.iter().any(|old| Rc::ptr_eq(old, branch)) { joins.push(Rc::clone(branch)); }
            }
            for scheduled in source_text_joins {
                let state = self.ledger.borrow();
                let observation = state.observe_binding_value_v2(scheduled.source.binding()).map_err(|error| error.to_string())?;
                let source = crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1::BranchNormal(
                    Rc::clone(&scheduled.source));
                let branch = observation.loan_text_branch_v1(&source)?;
                if !text_joins.iter().any(|old| Rc::ptr_eq(old, branch)) {
                    text_joins.push(Rc::clone(branch));
                }
            }
            for scheduled in source_dynamic_joins {
                let state = self.ledger.borrow();
                let observation = state.observe_binding_value_v2(scheduled.phi.source.binding()).map_err(|error| error.to_string())?;
                let source = crate::mir::resolved_semantics::home_new_prefix::SourceLoopDynamicProducerV1::BranchNormal(
                    Rc::clone(&scheduled.phi.source));
                let point = observation.loan_dynamic_join_v1(&source)?;
                dynamic_joins.push(Rc::clone(point.branch().ok_or_else(|| reject("if-logical-join-not-canonical"))?));
            }
            if yes_normal && no_normal {
                Self::verify_join_sources(
                    builder,
                    source_joins
                        .iter()
                        .map(|row| &row.source),
                    joins.iter().map(|row| (row.source(), row.relation())),
                    "if-logical-join-not-canonical",
                )?;
                let consumed_text = Self::verify_join_sources(
                    builder,
                    source_text_joins
                        .iter()
                        .map(|row| &row.source),
                    text_joins.iter().map(|row| (row.source(), row.relation())),
                    "if-text-join-not-canonical",
                )?;
                if consumed_text != text_joins.len() || text_joins.len() != source_text_joins.len()
                {
                    return Err(reject("if-text-join-not-canonical"));
                }
                Self::verify_join_sources(
                    builder, source_dynamic_joins.iter().map(|row| &row.phi.source),
                    dynamic_joins.iter().map(|row| (row.source(), row.relation())),
                    "if-logical-join-not-canonical",
                )?;
            } else if !source_joins.is_empty() {
                if crate::config::env::builder_debug_local_calls() {
                    eprintln!("[loop-join-debug] joins-with-closed-arm normal=({}, {}) scheduled={}", yes_normal, no_normal, source_joins.len());
                }
                return Err(reject("if-logical-join-not-canonical"));
            }
            if !(yes_normal && no_normal) && (!source_text_joins.is_empty() || !source_dynamic_joins.is_empty()) {
                return Err(reject("if-text-join-not-canonical"));
            }
        }
        let ends = dynamic_joins.first().map(|point| point.normal_exits().map(Some))
            .unwrap_or([yes_end, no_end]);
        self.forks.push(EmittedLoopForkV2 { condition, yes, no, starts: (yes_bb, no_bb), ends: (ends[0], ends[1]),
            normal: (yes_normal, no_normal), join,
            condition_materialization: pending, binding_joins, joins, text_joins, dynamic_joins });
        Ok(join.is_some())
    }
    /// Scalar and Text keep distinct typed source identities; their physical
    /// join correspondence uses the same physical proof.
    fn verify_join_sources<'a, T: 'a>(
        builder: &MirBuilder,
        scheduled: impl Iterator<Item = &'a Rc<T>>,
        observed: impl Iterator<Item = (&'a Rc<T>, &'a Rc<LocalSsaPhysicalRelationV1>)>,
        reason: &str,
    ) -> Result<usize, String> {
        let observed: Vec<_> = observed.collect();
        let mut consumed = BTreeSet::new();
        for source in scheduled {
            let mut matching = observed
                .iter()
                .enumerate()
                .filter(|(_, (candidate, _))| Rc::ptr_eq(candidate, source));
            let (index, (_, relation)) = matching.next().ok_or_else(|| reject(reason))?;
            if matching.next().is_some() || !consumed.insert(index) {
                return Err(reject(reason));
            }
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| reject("function-missing"))?;
            relation.verify(function)?;
        }
        Ok(consumed.len())
    }
    fn edge(&mut self, builder: &mut MirBuilder, source: Edge, port: Option<usize>) -> Result<(), String> {
        if self.edges.iter().any(|row| row.source == source) { return Err(reject("source-edge-repeat")); }
        let target = match source { Edge::LoopEntry | Edge::Continue(_) | Edge::Backedge => self.header,
            Edge::ConditionFalse | Edge::Break(_) => self.after, _ => return Err(reject("source-edge-role")) };
        let cleanup = if let Some(index) = port {
            let claims = self.port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| reject("claims-missing"))?;
            let reads = self.product.port_dynamic_carrier_fault_producers_v2(index)?.iter()
                .map(|(binding, _)| self.ledger.borrow().observe_binding_value_v2(*binding)
                    .map_err(|error| error.to_string()))
                .collect::<Result<Vec<_>, String>>()?;
            let function = builder.function_state.current_function.as_ref()
                .ok_or_else(|| reject("function-missing"))?;
            let plan = claims.prepare_source_loop_port_cleanup_v2(&self.product, index, reads, function)?;
            Some(source_loop_cleanup::emit(builder, &mut self.ledger.borrow_mut(), plan)?)
        } else { None };
        let from = builder.function_state.current_block.ok_or_else(|| reject("edge-block"))?;
        let mut values = Vec::new();
        let incoming = self.product.source.incoming_rows().map_err(reject)?;
        let claims = self.port.ordinary_new_claim_ledger.as_ref().ok_or_else(|| reject("claims-missing"))?;
        let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
        for row in incoming.iter() {
            let binding = row.basis.binding();
            let expected = row.header_incoming().iter().chain(row.after_incoming().iter()).find(|row| row.edge == source)
                .ok_or_else(|| reject("source-edge-carrier-missing"))?;
            let observation = self.ledger.borrow().observe_binding_value_v2(binding).map_err(|error| error.to_string())?;
            let before = observation.binding_value().1;
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
            let dependencies = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::validate_loop_binding_v2(
                binding, &expected.producer, &observation, context, function)?;
            let joins = match &expected.producer {
                crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Scalar(source) =>
                    crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::scalar_binding_join_v2(
                        binding, source, &observation, context, function)?.into_iter().collect(),
                _ => Vec::new(),
            };
            let value = crate::mir::builder::ssa::local::try_ensure(builder, before, crate::mir::builder::ssa::local::LocalKind::Arg)?;
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
            let localized = builder.function_state.local_ssa_correspondence.loan(function, before, value)
                .ok_or_else(|| reject("edge-localization"))?;
            localized.verify(function)?;
            values.push(EmittedLoopIncomingV2 { binding, original_value: expected.value, observation, dependencies, joins, localized, entry_phi: None });
        }
        let mut predecessor = from;
        if source == Edge::LoopEntry {
            for binding in &self.product.source.split_static_entries {
                let value = values.iter_mut().find(|row| row.binding == *binding)
                    .ok_or_else(|| reject("entry-text-binding"))?;
                let block = builder.next_block_id();
                crate::mir::builder::emission::branch::emit_jump(builder, block)?;
                builder.start_new_block(block)?;
                let dst = builder.alloc_typed(crate::mir::MirType::TextOperand);
                crate::mir::builder::emission::phi_lifecycle::define_phi_final_with_type_hint(
                    builder, block, dst, vec![(predecessor, value.localized.values().1)], Some(crate::mir::MirType::TextOperand), "source-loop-entry-text",
                )?;
                let function = builder.function_state.current_function.as_ref().ok_or_else(|| reject("function-missing"))?;
                let relation = builder.function_state.local_ssa_correspondence.loan(function, dst, dst)
                    .ok_or_else(|| reject("entry-text-phi"))?;
                value.entry_phi = Some(relation.identity_phi_binding_v1()?.clone());
                predecessor = block;
            }
        }
        crate::mir::builder::emission::branch::emit_jump(builder, target)?;
        self.edges.push(EmittedLoopEdgeV2 { source, from, predecessor, target, cleanup, values });
        Ok(())
    }
}
fn reject(reason: &str) -> String { format!("[freeze:contract][source-loop/driver/{reason}]") }
