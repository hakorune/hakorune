//! Physical write boundary for the root exit graph.
//! The raw implementation preserves the current block and binding order.
use super::*;

/// An incoming Home can be ended by the first source statement. Keep the
/// function prologue outside the cleanup DAG, whose ingress has a real caller.
pub(super) fn separate_plain_entry_v1(builder: &mut MirBuilder, frame: &mut impl RootExitFramePortV1) -> Result<(), String> {
    let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
    if builder.function_state.current_block == Some(function.entry_block) {
        frame.materialize(builder)?;
        let body = builder.next_block_id();
        builder.emit_instruction(MirInstruction::Jump { target: body, edge_args: None })?;
        builder.start_new_block(body)?;
    }
    Ok(())
}

pub(in crate::mir::builder) trait RootGraphWriterPortV1 {
    fn reserve_block(&mut self, builder: &mut MirBuilder) -> Result<BasicBlockId, String>;
    fn append_terminated(
        &mut self,
        builder: &mut MirBuilder,
        id: BasicBlockId,
        terminator: MirInstruction,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String>;
    fn append_array_release(
        &mut self,
        builder: &mut MirBuilder,
        id: BasicBlockId,
        value: ValueId,
        target: BasicBlockId,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(BasicBlockId, MirInstruction), String>;
    fn emit_current(
        &mut self,
        builder: &mut MirBuilder,
        instruction: MirInstruction,
    ) -> Result<(BasicBlockId, MirInstruction), String>;
    fn insert_projection(
        &mut self,
        builder: &mut MirBuilder,
        landing: BasicBlockId,
        projection: MirInstruction,
    ) -> Result<(), String>;
}

pub(in crate::mir::builder) struct RawRootGraphWriterV1;

impl RootGraphWriterPortV1 for RawRootGraphWriterV1 {
    fn reserve_block(&mut self, builder: &mut MirBuilder) -> Result<BasicBlockId, String> {
        Ok(builder.next_block_id())
    }

    fn append_terminated(
        &mut self,
        builder: &mut MirBuilder,
        id: BasicBlockId,
        terminator: MirInstruction,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        if !matches!(
            terminator,
            MirInstruction::Return { .. }
                | MirInstruction::ReturnFault { .. }
                | MirInstruction::Jump {
                    edge_args: None,
                    ..
                }
                | MirInstruction::Invoke { .. }
        ) {
            return Err(freeze("root-graph-terminator-unsupported"));
        }
        new_block_function(builder.function_state.current_function.as_mut(), id)?;
        builder.append_packet_block_v1(id, std::slice::from_ref(&terminator))?;
        bindings.push((id, terminator));
        Ok(())
    }

    fn append_array_release(
        &mut self,
        builder: &mut MirBuilder,
        id: BasicBlockId,
        value: ValueId,
        target: BasicBlockId,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(BasicBlockId, MirInstruction), String> {
        let release = MirInstruction::ArrayResidenceRelease { value };
        let jump = MirInstruction::Jump {
            target,
            edge_args: None,
        };
        new_block_function(builder.function_state.current_function.as_mut(), id)?;
        builder.append_packet_block_v1(id, &[release.clone(), jump.clone()])?;
        bindings.extend([(id, release.clone()), (id, jump)]);
        Ok((id, release))
    }

    fn emit_current(
        &mut self,
        builder: &mut MirBuilder,
        instruction: MirInstruction,
    ) -> Result<(BasicBlockId, MirInstruction), String> {
        if !matches!(
            instruction,
            MirInstruction::Jump {
                edge_args: None,
                ..
            } | MirInstruction::Invoke { .. }
        ) {
            return Err(freeze("root-graph-current-unsupported"));
        }
        let block = builder
            .function_state
            .current_block
            .ok_or_else(|| freeze("no-block"))?;
        builder.emit_instruction(instruction.clone())?;
        Ok((block, instruction))
    }

    fn insert_projection(
        &mut self,
        builder: &mut MirBuilder,
        landing: BasicBlockId,
        projection: MirInstruction,
    ) -> Result<(), String> {
        if !matches!(projection, MirInstruction::InvokeNormalResult { .. }) {
            return Err(freeze("root-graph-projection-unsupported"));
        }
        let function = builder
            .function_state
            .current_function
            .as_mut()
            .ok_or_else(|| freeze("no-function"))?;
        if !function.blocks.contains_key(&landing) {
            return Err(freeze("no-normal-landing"));
        }
        builder
            .function_state
            .canonical_control
            .borrow()
            .cfg
            .commit_instruction(
                function,
                landing,
                projection,
                Some(crate::ast::Span::unknown()),
            );
        Ok(())
    }
}

/// One physical cleanup algorithm for a caller-owned clean continuation. The
/// root caller supplies a Return block; a body expression supplies its next
/// block. This port neither infers Home obligations nor manufactures origins.
pub(super) struct CleanupSuffixGraphV1 {
    pub(super) clean: BasicBlockId,
    pub(super) fault_terminal: BasicBlockId,
    pub(super) acquisition_fault: BasicBlockId,
    pub(super) normal_origins: Vec<(BasicBlockId, MirInstruction)>,
}

pub(super) fn emit_cleanup_suffixes_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    clean: BasicBlockId,
    plan: &FaultCleanupPlanV1,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<CleanupSuffixGraphV1, String> {
    emit_cleanup_suffixes_with_parent_v1(writer, builder, frame, clean, plan, None, bindings)

}

/// The caller lends an older source-owned suffix, or owns the final Fault.
pub(super) fn emit_cleanup_suffixes_with_parent_v1(
    writer: &mut impl RootGraphWriterPortV1, builder: &mut MirBuilder,
    frame: ValueId, clean: BasicBlockId, plan: &FaultCleanupPlanV1,
    older: Option<BasicBlockId>, bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<CleanupSuffixGraphV1, String> {
    match older {
        Some(fault) => emit_cleanup_suffixes_to_fault_with_writer(writer, builder, frame, clean, plan, fault, bindings),
        None => emit_cleanup_actions_with_writer(writer, builder, frame, clean, plan.normal(), plan.fault(),
            plan.after_normal(), plan.acquisition(), bindings),
    }
}

pub(super) fn emit_cleanup_actions_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    clean: BasicBlockId,
    normal_operations: &[HomeCleanupActionV1],
    fault_operations: &[HomeCleanupActionV1],
    after_normal: &[Vec<usize>],
    acquisition: &[usize],
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<CleanupSuffixGraphV1, String> {
    if after_normal.len() != normal_operations.len()
        || after_normal
            .iter()
            .flatten()
            .chain(acquisition)
            .any(|index| *index >= fault_operations.len())
    {
        return Err(freeze("root-fault-sequence-shape"));
    }
    if acquisition.is_empty()
        && !normal_operations.is_empty()
        && normal_operations
            .iter()
            .all(|operation| matches!(operation, HomeCleanupActionV1::ArrayRelease(_)))
    {
        return emit_cleanup_actions_to_fault_with_writer(
            writer,
            builder,
            frame,
            clean,
            normal_operations,
            fault_operations,
            after_normal,
            acquisition,
            clean,
            bindings,
        );
    }
    let fault_terminal = writer.reserve_block(builder)?;
    writer.append_terminated(
        builder,
        fault_terminal,
        MirInstruction::ReturnFault { fault_frame: frame },
        bindings,
    )?;
    emit_cleanup_actions_to_fault_with_writer(writer, builder, frame, clean,
        normal_operations, fault_operations, after_normal, acquisition, fault_terminal, bindings)
}

/// Compose a younger cleanup prefix with an already emitted older Fault suffix.
/// The suffix runs once; it must not also appear in fault_operations.
pub(super) fn emit_cleanup_suffixes_to_fault_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    clean: BasicBlockId,
    plan: &FaultCleanupPlanV1,
    fault_terminal: BasicBlockId,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<CleanupSuffixGraphV1, String> {
    emit_cleanup_actions_to_fault_with_writer(writer, builder, frame, clean,
        plan.normal(),
        plan.fault(),
        plan.after_normal(), plan.acquisition(), fault_terminal, bindings)
}

pub(super) fn emit_cleanup_actions_to_fault_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    mut clean: BasicBlockId,
    normal_operations: &[HomeCleanupActionV1],
    fault_operations: &[HomeCleanupActionV1],
    after_normal: &[Vec<usize>],
    acquisition: &[usize],
    fault_terminal: BasicBlockId,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<CleanupSuffixGraphV1, String> {
    if after_normal.len() != normal_operations.len()
        || after_normal.iter().flatten().chain(acquisition)
            .any(|index| *index >= fault_operations.len()) {
        return Err(freeze("root-fault-sequence-shape"));
    }
    let mut fault_nodes = std::collections::BTreeMap::new();
    fault_nodes.insert(Vec::<usize>::new(), fault_terminal);
    let mut normal_origins = Vec::with_capacity(normal_operations.len());
    for (index, operation) in normal_operations.iter().enumerate().rev() {
        let fault = if matches!(operation, HomeCleanupActionV1::Invoke(_)) {
            emit_pending_root_fault_sequence(
                writer,
                builder,
                frame,
                fault_operations,
                &after_normal[index],
                &mut fault_nodes,
                bindings,
            )?
        } else {
            clean
        };
        let (entry, binding) = cleanup_action_step_with_writer(
            writer,
            builder,
            frame,
            operation.clone(),
            clean,
            fault,
            bindings,
        )?;
        clean = entry;
        normal_origins.push(binding);
    }
    let acquisition_fault = emit_pending_root_fault_sequence(
        writer,
        builder,
        frame,
        fault_operations,
        acquisition,
        &mut fault_nodes,
        bindings,
    )?;
    normal_origins.reverse();
    Ok(CleanupSuffixGraphV1 {
        clean,
        fault_terminal,
        acquisition_fault,
        normal_origins,
    })
}

/// Share only exact original-origin suffixes within this emission.
fn emit_pending_root_fault_sequence(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    full: &[HomeCleanupActionV1],
    sequence: &[usize],
    nodes: &mut std::collections::BTreeMap<Vec<usize>, crate::mir::BasicBlockId>,
    bindings: &mut Vec<(crate::mir::BasicBlockId, MirInstruction)>,
) -> Result<crate::mir::BasicBlockId, String> {
    let mut next = *nodes
        .get(&Vec::new())
        .ok_or_else(|| freeze("root-fault-terminal-missing"))?;
    for offset in (0..sequence.len()).rev() {
        let suffix = &sequence[offset..];
        if let Some(existing) = nodes.get(suffix) {
            next = *existing;
            continue;
        }
        let origin = full
            .get(sequence[offset])
            .ok_or_else(|| freeze("root-fault-origin-missing"))?;
        next =
            cleanup_action_step_with_writer(writer, builder, frame, origin.clone(), next, next, bindings)?.0;
        nodes.insert(suffix.to_vec(), next);
    }
    Ok(next)
}

pub(super) fn cleanup_action_step_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    action: HomeCleanupActionV1,
    normal_next: BasicBlockId,
    fault_next: BasicBlockId,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<(BasicBlockId, (BasicBlockId, MirInstruction)), String> {
    let operation = match action {
        HomeCleanupActionV1::Invoke(operation) => operation,
        HomeCleanupActionV1::ArrayRelease(value) => {
            let entry = writer.reserve_block(builder)?;
            let binding =
                writer.append_array_release(builder, entry, value, normal_next, bindings)?;
            return Ok((entry, binding));
        }
    };
    let entry = cleanup_step_with_writer(writer, builder, frame, operation, normal_next, fault_next, bindings)?;
    let binding = bindings.last().cloned().ok_or_else(|| freeze("root-home-release-binding-missing"))?;
    Ok((entry, binding))
}

pub(super) fn cleanup_step_with_writer(
    writer: &mut impl RootGraphWriterPortV1,
    builder: &mut MirBuilder,
    frame: ValueId,
    operation: InvokeOperation,
    normal_next: BasicBlockId,
    fault_next: BasicBlockId,
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<BasicBlockId, String> {
    let origin = writer.reserve_block(builder)?;
    let normal = writer.reserve_block(builder)?;
    let fault = writer.reserve_block(builder)?;
    for (landing, target) in [(normal, normal_next), (fault, fault_next)] {
        writer.append_terminated(
            builder,
            landing,
            MirInstruction::Jump {
                target,
                edge_args: None,
            },
            bindings,
        )?;
    }
    writer.append_terminated(
        builder,
        origin,
        MirInstruction::Invoke {
            operation,
            fault_frame: frame,
            normal_landing: normal,
            fault_landing: fault,
        },
        bindings,
    )?;
    Ok(origin)
}

/// Observations from the same argument prefix and older root suffix writer.
pub(in crate::mir::builder) type RootArgumentCleanupV1 = (
    (BasicBlockId, MirInstruction), (BasicBlockId, MirInstruction),
    Vec<(BasicBlockId, MirInstruction)>, BasicBlockId,
);

pub(in crate::mir::builder) fn emit_root_graph_with_arguments_v1(
    builder: &mut MirBuilder,
    frame_port: &mut impl RootExitFramePortV1,
    writer: &mut impl RootGraphWriterPortV1,
    operations: Vec<RootHomeReleaseOriginV1>,
    fault_sequences: RootHomeFaultSequencesV1,
    return_value: Option<ValueId>,
    statement_result: ValueId,
    ingress_operation: Option<InvokeOperation>,
    argument_ends: &[InvokeOperation],
) -> Result<RootGraphEmissionV1, String> {
    let prepared = prepare_root_cleanup_graph_v1(builder, frame_port, writer, operations,
        &fault_sequences, ingress_operation.is_some())?;
    let return_block = prepared.return_block;
    let fault_terminal = prepared.fault_terminal;
    let acquisition_fault = prepared.acquisition_fault;
    let RootGraphEmissionV1 { origins, mut bindings, frame: frame_value, clean, .. } = prepared;
    writer.append_terminated(builder, return_block, MirInstruction::Return { value: return_value }, &mut bindings)?;
    bindings.rotate_right(1);
    let mut ingress = None;
    let mut argument_cleanup = None;
    if let Some(frame) = frame_value {
        let fault = acquisition_fault.or(fault_terminal).ok_or_else(|| freeze("root-fault-terminal-missing"))?;
        if let Some(operation) = ingress_operation {
            let mut normal_landing = clean;
            let mut fault_landing = fault;
            let mut prefix_receipt = None;
            if !argument_ends.is_empty() {
                let cancellation = fault_sequences.result_cancellation_v1()?;
                let argument_plan = FaultCleanupPlanV1::operation(argument_ends.to_vec(), &cancellation, Vec::new())?;
                let continuation_block = writer.reserve_block(builder)?;
                let continuation = (continuation_block, MirInstruction::Jump { target: clean, edge_args: None });
                writer.append_terminated(builder, continuation.0, continuation.1.clone(), &mut bindings)?;
                let prefix = emit_cleanup_suffixes_to_fault_with_writer(writer, builder, frame,
                    continuation_block, &argument_plan, fault, &mut bindings)?;
                normal_landing = prefix.clean;
                fault_landing = prefix.acquisition_fault;
                prefix_receipt = Some((continuation, prefix.normal_origins));
            }
            ingress = Some(terminal_call::emit_ingress(
                writer,
                builder,
                frame,
                statement_result,
                normal_landing,
                fault_landing,
                operation,
                &mut bindings,
            )?);
            if let Some((continuation, normal)) = prefix_receipt {
                let landing = ingress.as_ref().unwrap().1.0;
                let start = (landing, MirInstruction::Jump { target: normal_landing, edge_args: None });
                if !bindings.contains(&start) { return Err(freeze("call-argument/cleanup-delimiters")); }
                argument_cleanup = Some((start, continuation, normal, fault));
            }
        }
    }
    if ingress.is_none() {
        bindings.push(writer.emit_current(
            builder,
            MirInstruction::Jump {
                target: clean,
                edge_args: None,
            },
        )?);
    }
    Ok(RootGraphEmissionV1 {
        origins,
        bindings,
        ingress,
        frame: frame_value,
        clean,
        argument_cleanup,
        return_block, fault_terminal, acquisition_fault,
    })
}

/// Physical cleanup delimiters shared by owned operation consumers.
pub(in crate::mir::builder) type OperationCleanupV1 = (
    BasicBlockId, BasicBlockId, (BasicBlockId, MirInstruction), Vec<(BasicBlockId, MirInstruction)>,
);

/// End the caller's deferred acquisitions on Normal and before prior Homes on
/// Fault. Source owners supply the exact operations; this writer adds no rights.
pub(in crate::mir::builder) fn prepare_operation_cleanup_v1(
    builder: &mut MirBuilder,
    frame: ValueId,
    outward: BasicBlockId,
    normal_ends: Vec<InvokeOperation>,
    unwind: Vec<HomeCleanupActionV1>,
    normal_fault_cancellation: &[HomeCleanupActionV1],
    bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<(BasicBlockId, Option<OperationCleanupV1>), String> {
    let result = if normal_ends.is_empty() {
        append_block(builder, outward, MirInstruction::ReturnFault { fault_frame: frame }, bindings)?;
        (cleanup_chain(builder, frame, &FaultCleanupPlanV1::unwind(unwind), outward, bindings)?, None)
    } else {
        let plan = FaultCleanupPlanV1::operation(normal_ends, normal_fault_cancellation, unwind)?;
        plan.reject_duplicate_acquisition()?;
        let clean = builder.next_block_id();
        let next = builder.next_block_id();
        let continuation = (clean, MirInstruction::Jump { target: next, edge_args: None });
        append_block(builder, clean, continuation.1.clone(), bindings)?;
        let graph = emit_cleanup_suffixes_with_writer(
            &mut RawRootGraphWriterV1, builder, frame, clean, &plan, bindings)?;
        (graph.acquisition_fault, Some((graph.clean, next, continuation, graph.normal_origins)))
    };
    Ok(result)
}

fn new_block_function(
    function: Option<&mut MirFunction>,
    id: BasicBlockId,
) -> Result<&mut MirFunction, String> {
    let function = function.ok_or_else(|| freeze("no-function"))?;
    if function.blocks.contains_key(&id) {
        return Err(freeze("duplicate-block"));
    }
    Ok(function)
}


/// Reserve the real Return destination, then compose this source order once.
/// Its value is filled by the Return owner only after expression evaluation.
pub(super) fn prepare_root_cleanup_graph_v1(
    builder: &mut MirBuilder,
    frame_port: &mut impl RootExitFramePortV1,
    writer: &mut impl RootGraphWriterPortV1,
    operations: Vec<RootHomeReleaseOriginV1>,
    faults: &RootHomeFaultSequencesV1,
    needs_acquisition: bool,
) -> Result<RootGraphEmissionV1, String> {
    let return_block = writer.reserve_block(builder)?;
    let mut result = RootGraphEmissionV1 {
        origins: Vec::new(), bindings: Vec::new(), ingress: None, frame: None,
        clean: return_block, argument_cleanup: None, return_block,
        fault_terminal: None, acquisition_fault: None,
    };
    if !operations.is_empty() || needs_acquisition {
        let frame = frame_port.materialize(builder)?;
        let plan = FaultCleanupPlanV1::from_residuals(
            operations.iter().map(|origin| origin.operation().clone()).collect(),
            faults.full.iter().map(|origin| origin.operation().clone()).collect(),
            faults.after_normal.clone(),
            if needs_acquisition { faults.acquisition.clone() } else { Vec::new() },
        );
        let graph = emit_cleanup_suffixes_with_writer(writer, builder, frame, return_block,
            &plan, &mut result.bindings)?;
        result.clean = graph.clean;
        result.frame = Some(frame);
        result.fault_terminal = Some(graph.fault_terminal);
        result.acquisition_fault = needs_acquisition.then_some(graph.acquisition_fault);
        result.origins = operations.into_iter().zip(graph.normal_origins)
            .map(|(source, (block, instruction))| (source, block, instruction)).collect();
    }
    Ok(result)
}
