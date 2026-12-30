//! Emit the loop boundary and let the ordinary statement writer visit its body.
use crate::mir::builder::normal_callable_loop_source_facts::SourceLoopCondPhysicalInputV1;
use crate::mir::builder::normal_callable_semantic_lowering_state::{
    CallableSemanticLoweringState, MaterializedValuesV1,
};
use crate::mir::builder::ordinary_new_admission::selected::source_loop_cleanup::{
    self, EmittedSourceLoopCleanupV2,
};
use crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1;
use crate::mir::builder::recursive_child_lowering::{
    RawInvocationChildPortV1, RecursiveChildLoweringPortV1,
};
use crate::mir::builder::vars::lexical_scope::LocalBindingStateSnapshot;
use crate::mir::builder::{BindingValueObservationV2, LocalSsaPhysicalRelationV1, MirBuilder};
use crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2 as Product;
use crate::mir::resolved_semantics::source_value_flow::{
    SourceValueEdgeV1 as Edge, SourceValueRefV1,
};
use crate::mir::resolved_semantics::BindingRefV1;
use crate::mir::{BasicBlockId, MirInstruction, ValueId};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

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
        self.entry_phi
            .as_ref()
            .map_or(self.localized.values().1, |(_, row)| {
                row.dst_value().expect("recorded entry Phi")
            })
    }
}
pub(in crate::mir) struct EmittedLoopEdgeV2 {
    pub(in crate::mir) source: Edge,
    pub(in crate::mir) from: BasicBlockId,
    pub(in crate::mir) predecessor: BasicBlockId,
    pub(in crate::mir) target: BasicBlockId,
    pub(in crate::mir) cleanup: Option<EmittedSourceLoopCleanupV2>,
    pub(in crate::mir) values: Vec<EmittedLoopIncomingV2>,
    pub(in crate::mir) jumps: Vec<(BasicBlockId, MirInstruction)>,
}
#[derive(Debug)]
pub(in crate::mir) struct EmittedLoopAfterV2 {
    pub(in crate::mir) block: BasicBlockId,
    pub(in crate::mir) result: crate::mir::builder::CompletedConstV1,
}

pub(in crate::mir) struct EmittedSourceLoopGraphV2 {
    pub(in crate::mir) product: Rc<Product>,
    pub(in crate::mir) header: BasicBlockId,
    pub(in crate::mir) body: BasicBlockId,
    pub(in crate::mir) normal_end: Option<BasicBlockId>,
    pub(in crate::mir) after: Option<EmittedLoopAfterV2>,
    pub(in crate::mir) condition: (BasicBlockId, MirInstruction),
    pub(in crate::mir) edges: Vec<EmittedLoopEdgeV2>,
    pub(in crate::mir) carrier_constants: Vec<(BasicBlockId, MirInstruction)>,
}

pub(super) struct SourceLoopEntryStateV2 {
    values: MaterializedValuesV1,
    cache: LocalBindingStateSnapshot,
}
impl SourceLoopEntryStateV2 {
    fn capture(builder: &MirBuilder, ledger: &CallableSemanticLoweringState) -> Self {
        Self {
            values: ledger.source_values_snapshot(),
            cache: builder.snapshot_local_binding_state(),
        }
    }

    pub(super) fn restore(
        self,
        builder: &mut MirBuilder,
        ledger: &mut CallableSemanticLoweringState,
    ) {
        ledger.restore_source_values(self.values);
        builder.restore_local_binding_state(self.cache);
    }
}
impl std::fmt::Debug for EmittedSourceLoopGraphV2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmittedSourceLoopGraphV2")
            .field("header", &self.header)
            .field("after", &self.after)
            .finish_non_exhaustive()
    }
}

impl EmittedSourceLoopGraphV2 {
    pub(in crate::mir) fn after_block(&self) -> Option<BasicBlockId> {
        self.after.as_ref().map(|after| after.block)
    }

    pub(in crate::mir) fn prepare_phi_completion_v2<'session>(
        &self,
        builder: &mut MirBuilder,
        source: &'session SourceLoopCondPhysicalInputV1<'_, '_>,
        state: &CallableSemanticLoweringState,
    ) -> Result<
        crate::mir::builder::normal_callable_loop_source_facts::PreparedSourceLoopPhiCompletionV2<
            'session,
        >,
        String,
    > {
        let inputs = self.verify_source_edges_v2(builder, state, source.phi_session_v1())?;
        source
            .phi_session_v1()
            .prepare_checked_completion_v2(builder, inputs)
    }
}

pub(in crate::mir) fn emit(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    source: &SourceLoopCondPhysicalInputV1<'_, '_>,
) -> Result<(EmittedSourceLoopGraphV2, SourceLoopEntryStateV2), String> {
    source.validate_for_source_port()?;
    let product = Rc::clone(
        source
            .checked_source_product_v2()
            .ok_or_else(|| reject("source-product-missing"))?,
    );
    let ledger = port
        .source_ledger
        .callable()
        .cloned()
        .ok_or_else(|| reject("state-missing"))?;
    let entry = SourceLoopEntryStateV2::capture(builder, &ledger.borrow());
    let (condition_false, reaches_break) = product.source.normal_exit_ports_v1().map_err(reject)?;
    let header = builder.next_block_id();
    let body = builder.next_block_id();
    let false_exit = condition_false.then(|| builder.next_block_id());
    let after = (condition_false || reaches_break).then(|| builder.next_block_id());
    source.prepare_checked_phis_v2(builder, header, after)?;
    let edges = Rc::new(RefCell::new(RecursiveSourceLoopEdgesV1 {
        product: Rc::clone(&product),
        header,
        after,
        edges: Vec::new(),
    }));
    edges
        .borrow_mut()
        .emit_edge(builder, port, Edge::LoopEntry)?;
    let mut header_values = BTreeMap::new();
    for &binding in product.source.headers.keys() {
        let name = ledger
            .borrow()
            .source_loop_binding_name(binding, &builder.function_state.variable_ctx.variable_map)?
            .to_owned();
        let point = source.checked_header_point_v2(binding)?;
        ledger
            .borrow_mut()
            .publish_source_loop_point_v2(builder, &point)?;
        let value = ledger
            .borrow()
            .value_for_exact_binding(source.owner(), binding)
            .map_err(|error| error.to_string())?;
        header_values.insert(binding, (value, point.ownership()));
        builder
            .function_state
            .variable_ctx
            .variable_map
            .insert(name, value);
    }
    port.ordinary_new_claim_ledger
        .as_ref()
        .ok_or_else(|| reject("claim-ledger-missing"))?
        .record_source_loop_header_values_v2(&product, header_values)?;

    builder.start_new_block(header)?;
    let condition = if let Some(false_exit) = false_exit {
        let (condition, context) = source.condition_input_v1();
        let branch = super::source_loop_frames::emit_source_condition_v1(
            builder,
            port,
            &product,
            condition,
            context,
            (body, false_exit),
        )?;
        let header_state = SourceLoopEntryStateV2::capture(builder, &ledger.borrow());
        builder.start_new_block(false_exit)?;
        edges
            .borrow_mut()
            .emit_edge(builder, port, Edge::ConditionFalse)?;
        header_state.restore(builder, &mut ledger.borrow_mut());
        branch
    } else {
        emit_jump(builder, body)?
    };

    let pending: Vec<_> = {
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| reject("function-missing"))?;
        std::iter::once(header)
            .chain(after)
            .filter_map(|block| function.blocks.get(&block))
            .flat_map(|block| block.phi_instructions())
            .filter_map(MirInstruction::dst_value)
            .collect()
    };
    builder.start_new_block(body)?;
    let (statements, body_source) = source.body_input_v1();
    let obligations = builder
        .function_state
        .local_ssa_correspondence
        .open_ancestor_phi_obligations_v1(&pending)?;
    let previous = port.recursive_source_loop_edges.replace(Rc::clone(&edges));
    obligations.lower_body_v1(|| {
        let lowered = port
            .with_prepared_child_source_v1(PreparedRawChildSourceV1::Exact(body_source), |port| {
                port.lower_body_for_effects_v1(builder, statements)
            });
        port.recursive_source_loop_edges = previous;
        lowered
    })?;

    let normal_end = if builder.checked_current_block_terminated()? {
        None
    } else {
        let block = builder
            .function_state
            .current_block
            .ok_or_else(|| reject("body-end"))?;
        edges
            .borrow_mut()
            .emit_edge(builder, port, Edge::Backedge)?;
        Some(block)
    };
    let edges = Rc::try_unwrap(edges)
        .map_err(|_| reject("escaped-loop-scope"))?
        .into_inner()
        .edges;
    let after = after
        .map(|block| -> Result<_, String> {
            builder.start_new_block(block)?;
            let result = crate::mir::builder::emission::constant::emit_void_recorded(builder)?;
            Ok(EmittedLoopAfterV2 { block, result })
        })
        .transpose()?;
    Ok((
        EmittedSourceLoopGraphV2 {
            product,
            header,
            body,
            normal_end,
            after,
            condition,
            edges,
            carrier_constants: source.phi_session_v1().ownership_constants_v2(),
        },
        entry,
    ))
}

pub(in crate::mir::builder) struct RecursiveSourceLoopEdgesV1 {
    product: Rc<Product>,
    header: BasicBlockId,
    after: Option<BasicBlockId>,
    edges: Vec<EmittedLoopEdgeV2>,
}

impl RecursiveSourceLoopEdgesV1 {
    pub(in crate::mir::builder) fn emit_edge(
        &mut self,
        builder: &mut MirBuilder,
        port: &mut RawInvocationChildPortV1<'_, '_>,
        source: Edge,
    ) -> Result<(), String> {
        if self.edges.iter().any(|row| row.source == source) {
            return Err(reject("source-edge-repeat"));
        }
        let target = match source {
            Edge::LoopEntry | Edge::Continue(_) | Edge::Backedge => self.header,
            Edge::ConditionFalse | Edge::Break(_) => {
                self.after.ok_or_else(|| reject("source-edge-after"))?
            }
            _ => return Err(reject("source-edge-role")),
        };
        let original_port = self
            .product
            .source
            .ports
            .iter()
            .position(|port| port.kind.edge_v1() == source);
        if matches!(source, Edge::Backedge | Edge::Break(_) | Edge::Continue(_))
            && original_port.is_none()
        {
            return Err(reject("source-edge-port"));
        }
        let state = port
            .source_ledger
            .callable()
            .ok_or_else(|| reject("state-missing"))?;
        let cleanup = if let Some(index) = original_port {
            let claims = port
                .ordinary_new_claim_ledger
                .as_ref()
                .ok_or_else(|| reject("claims-missing"))?;
            let reads = self
                .product
                .source
                .port_dynamic_carrier_fault_producers_v2(index)?
                .iter()
                .map(|(binding, _)| {
                    state
                        .borrow()
                        .observe_binding_value_v2(*binding)
                        .map_err(|error| error.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| reject("function-missing"))?;
            let plan = claims.prepare_source_loop_port_cleanup_v2(
                &self.product,
                index,
                reads,
                function,
            )?;
            Some(source_loop_cleanup::emit(
                builder,
                &mut state.borrow_mut(),
                plan,
            )?)
        } else {
            None
        };
        let from = builder
            .function_state
            .current_block
            .ok_or_else(|| reject("edge-block"))?;
        let mut values = Vec::new();
        let incoming = self.product.source.incoming_rows().map_err(reject)?;
        let claims = port
            .ordinary_new_claim_ledger
            .as_ref()
            .ok_or_else(|| reject("claims-missing"))?;
        let context =
            crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
        for row in incoming.iter() {
            let binding = row.basis.binding();
            let expected = row
                .header_incoming()
                .iter()
                .chain(row.after_incoming().iter())
                .find(|row| row.edge == source)
                .ok_or_else(|| reject("source-edge-carrier-missing"))?;
            let observation = state
                .borrow()
                .observe_binding_value_v2(binding)
                .map_err(|error| error.to_string())?;
            let before = observation.binding_value().1;
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| reject("function-missing"))?;
            let dependencies = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::validate_loop_binding_v2(
                binding, &expected.producer, &observation, context, function)?;
            let joins = match &expected.producer {
                crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Scalar(source) =>
                    crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::scalar_binding_join_v2(
                        binding, source, &observation, context, function)?.into_iter().collect(),
                _ => Vec::new(),
            };
            let value = crate::mir::builder::ssa::local::try_ensure(
                builder,
                before,
                crate::mir::builder::ssa::local::LocalKind::Arg,
            )?;
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| reject("function-missing"))?;
            let localized = builder
                .function_state
                .local_ssa_correspondence
                .loan(function, before, value)
                .ok_or_else(|| reject("edge-localization"))?;
            localized.verify(function)?;
            values.push(EmittedLoopIncomingV2 {
                binding,
                original_value: expected.value,
                observation,
                dependencies,
                joins,
                localized,
                entry_phi: None,
            });
        }
        let mut predecessor = from;
        let mut jumps = Vec::new();
        if source == Edge::LoopEntry {
            for binding in &self.product.source.split_static_entries {
                let value = values
                    .iter_mut()
                    .find(|row| row.binding == *binding)
                    .ok_or_else(|| reject("entry-text-binding"))?;
                let block = builder.next_block_id();
                jumps.push(emit_jump(builder, block)?);
                builder.start_new_block(block)?;
                let dst = builder.alloc_typed(crate::mir::MirType::TextOperand);
                crate::mir::builder::emission::phi_lifecycle::define_phi_final_with_type_hint(
                    builder,
                    block,
                    dst,
                    vec![(predecessor, value.localized.values().1)],
                    Some(crate::mir::MirType::TextOperand),
                    "source-loop-entry-text",
                )?;
                let function = builder
                    .function_state
                    .current_function
                    .as_ref()
                    .ok_or_else(|| reject("function-missing"))?;
                let relation = builder
                    .function_state
                    .local_ssa_correspondence
                    .loan(function, dst, dst)
                    .ok_or_else(|| reject("entry-text-phi"))?;
                value.entry_phi = Some(relation.identity_phi_binding_v1()?.clone());
                predecessor = block;
            }
        }
        jumps.push(emit_jump(builder, target)?);
        self.edges.push(EmittedLoopEdgeV2 {
            source,
            from,
            predecessor,
            target,
            cleanup,
            values,
            jumps,
        });
        Ok(())
    }
}

fn emit_jump(
    builder: &mut MirBuilder,
    target: BasicBlockId,
) -> Result<(BasicBlockId, MirInstruction), String> {
    let block = builder
        .function_state
        .current_block
        .ok_or_else(|| reject("edge-block"))?;
    crate::mir::builder::emission::branch::emit_jump(builder, target)?;
    let jump = builder
        .function_state
        .current_function
        .as_ref()
        .and_then(|function| function.blocks.get(&block))
        .and_then(|body| body.terminator.clone())
        .ok_or_else(|| reject("edge-jump-missing"))?;
    Ok((block, jump))
}

fn reject(reason: &str) -> String {
    format!("[freeze:contract][source-loop/driver/{reason}]")
}
