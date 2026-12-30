//! Loop ports share the existing suffix graph and installed End plans.
//! Each operation is localized at its actual Invoke block, never at entry.
use super::*;
use std::rc::Rc;
use crate::mir::normal_callable_semantic_package::{SourceCleanupPlanV2, SourceLoopExitV2};
use crate::mir::builder::ssa::local::{self, LocalKind, LocalSsaPhysicalRelationV1};

#[derive(Debug)]
pub(in crate::mir) struct CleanupOperationLoanV2 {
    pub(in crate::mir) original: HomeCleanupActionV1,
    pub(in crate::mir) binding: (BasicBlockId, MirInstruction),
    pub(in crate::mir) operands: Vec<Rc<LocalSsaPhysicalRelationV1>>,
}
#[derive(Debug)]
pub(in crate::mir) struct EmittedSourceCleanupV2<Exit> {
    pub(in crate::mir) plan: SourceCleanupPlanV2<Exit>,
    pub(in crate::mir) from: BasicBlockId,
    pub(in crate::mir) entry: BasicBlockId,
    pub(in crate::mir) continuation: BasicBlockId,
    pub(in crate::mir) bindings: Vec<(BasicBlockId, MirInstruction)>,
    pub(in crate::mir) operations: Vec<CleanupOperationLoanV2>,
    pub(in crate::mir) normal_origins: Vec<(BasicBlockId, MirInstruction)>,
}

pub(in crate::mir) type EmittedSourceLoopCleanupV2 = EmittedSourceCleanupV2<SourceLoopExitV2>;

/// Calls the sole cleanup algorithm after the source plan's ledger borrow has
/// ended. The caller owns the actual continuation and emits its final Jump.
pub(in crate::mir::builder) fn emit<Exit>(builder: &mut MirBuilder,
    state: &mut CallableSemanticLoweringState, plan: SourceCleanupPlanV2<Exit>,
) -> Result<EmittedSourceCleanupV2<Exit>, String> {
    let from = builder.function_state.current_block.ok_or_else(|| freeze("source-loop/cleanup-block"))?;
    if plan.normal_is_empty() {
        return Ok(EmittedSourceCleanupV2 { plan, from, entry: from, continuation: from,
            bindings: Vec::new(), operations: Vec::new(), normal_origins: Vec::new() });
    }
    let frame = state.borrow_fault_frame(builder)?;
    let mut bindings = vec![fault_frame_binding(builder, state, frame)?];
    let continuation = builder.next_block_id();
    builder.ensure_block_exists(continuation)?;
    let mut writer = LocalizedCleanupWriterV2 {
        operations: Vec::new(),
    };
    let mut private = plan.fault_operations();
    let first_copyless = private.iter().rposition(|action| match action {
        HomeCleanupActionV1::Invoke(operation) | HomeCleanupActionV1::GuardedInvoke { operation, .. } =>
            !preserves_cleanup_operands(operation),
        HomeCleanupActionV1::ArrayRelease(_) => false,
    }).map_or(0, |index| index + 1);
    let homes = private.split_off(first_copyless);
    let cleanup = FaultCleanupPlanV1::from_residuals(
        plan.normal_operations(), private, homes, plan.residuals().to_vec(), Vec::new(), plan.unsettled(),
    );
    let graph = root_graph::emit_cleanup_suffixes_with_parent_v1(&mut writer, builder, frame, continuation,
        &cleanup, None, &mut bindings)?;
    // graph.clean is an ENTRY; only continuation becomes the Loop predecessor.
    let jump = writer.emit_current(builder, MirInstruction::Jump { target: graph.clean, edge_args: None })?;
    bindings.push(jump);
    builder.start_new_block(continuation)?;
    Ok(EmittedSourceCleanupV2 { plan, from, entry: graph.clean, continuation,
        bindings, operations: writer.operations, normal_origins: graph.normal_origins })
}

fn preserves_cleanup_operands(operation: &InvokeOperation) -> bool {
    // These Ends consume the exact slot that owns disposal on either edge.
    use crate::mir::instruction::StringInvokeOperation as StringOp;
    matches!(operation,
        InvokeOperation::String(StringOp::End { .. } | StringOp::EndIfOwned { .. })
        | InvokeOperation::CountedBox(crate::mir::instruction::CountedBoxInvokeOperation::Release { .. })
        | InvokeOperation::Map(crate::mir::instruction::MapInvokeOperation::End { .. })
        | InvokeOperation::DynamicCarrierEnd { .. })
}

struct LocalizedCleanupWriterV2 {
    operations: Vec<CleanupOperationLoanV2>,
}
impl RootGraphWriterPortV1 for LocalizedCleanupWriterV2 {
    fn reserve_block(&mut self, builder: &mut MirBuilder) -> Result<BasicBlockId, String> {
        RawRootGraphWriterV1.reserve_block(builder)
    }
    fn append_terminated(&mut self, builder: &mut MirBuilder, id: BasicBlockId,
        terminator: MirInstruction, bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let MirInstruction::Invoke { mut operation, fault_frame, normal_landing, fault_landing } = terminator else {
            return RawRootGraphWriterV1.append_terminated(builder, id, terminator, bindings);
        };
        let saved = builder.function_state.current_block.ok_or_else(|| freeze("source-loop/cleanup-saved-block"))?;
        if builder.function_state.current_function.as_ref().is_none_or(|function| function.blocks.contains_key(&id)) {
            return Err(freeze("source-loop/cleanup-origin-repeat"));
        }
        let original = operation.clone();
        let preserve_operand = preserves_cleanup_operands(&operation);
        let action = (|| {
            builder.start_new_block(id)?;
            let mut error = None;
            let mut pairs = Vec::new();
            operation.rewrite_values(|value| {
                if error.is_some() { return; }
                let before = *value;
                if preserve_operand { pairs.push((before, before)); return; }
                match local::try_ensure(builder, before, LocalKind::Arg) {
                    Ok(after) => { *value = after; pairs.push((before, after)); }
                    Err(failure) => error = Some(failure),
                }
            });
            if let Some(error) = error { return Err(error); }
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("no-function"))?;
            let mut operands = Vec::new();
            for (before, after) in pairs {
                let relation = builder.function_state.local_ssa_correspondence.loan(function, before, after)
                    .ok_or_else(|| freeze("source-loop/cleanup-operand-relation"))?;
                relation.verify(function)?;
                operands.push(relation);
            }
            bindings.extend(function.blocks[&id].instructions.iter().cloned().map(|row| (id, row)));
            let actual = MirInstruction::Invoke { operation, fault_frame, normal_landing, fault_landing };
            builder.emit_instruction(actual.clone())?;
            bindings.push((id, actual.clone()));
            self.operations.push(CleanupOperationLoanV2 {
                original: original.into(),
                binding: (id, actual),
                operands,
            });
            Ok(())
        })();
        let restored = builder.start_new_block(saved);
        match (action, restored) {
            (Err(primary), Err(restore)) => Err(format!("{primary} [cleanup-restore: {restore}]")),
            (Err(error), _) | (_, Err(error)) => Err(error),
            _ => Ok(()),
        }
    }
    fn append_array_release(
        &mut self,
        builder: &mut MirBuilder,
        id: BasicBlockId,
        value: ValueId,
        target: BasicBlockId,
        bindings: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(BasicBlockId, MirInstruction), String> {
        let binding =
            RawRootGraphWriterV1.append_array_release(builder, id, value, target, bindings)?;
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(|| freeze("no-function"))?;
        let relation = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, value, value)
            .ok_or_else(|| freeze("source-loop/cleanup-operand-relation"))?;
        relation.verify(function)?;
        self.operations.push(CleanupOperationLoanV2 {
            original: HomeCleanupActionV1::ArrayRelease(value),
            binding: binding.clone(),
            operands: vec![relation],
        });
        Ok(binding)
    }

    fn emit_current(&mut self, builder: &mut MirBuilder, instruction: MirInstruction)
        -> Result<(BasicBlockId, MirInstruction), String> {
        RawRootGraphWriterV1.emit_current(builder, instruction)
    }
    fn insert_projection(&mut self, builder: &mut MirBuilder, landing: BasicBlockId, projection: MirInstruction)
        -> Result<(), String> {
        RawRootGraphWriterV1.insert_projection(builder, landing, projection)
    }
}
