use super::*;

/// The physical join shared by the source-qualified branch observations.
#[derive(Debug)]
pub(super) struct BranchPhiPhysicalV1 {
    pub(super) pending: std::rc::Rc<crate::mir::builder::IfConditionMaterializationV1>,
    pub(super) branch: Binding,
    pub(super) exits: [BasicBlockId; 2],
    pub(super) jumps: [Binding; 2],
    pub(super) inputs: [BindingValueObservationV2; 2],
    pub(super) relation: std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>,
}

impl BranchPhiPhysicalV1 {
    /// Payload ownership and incoming producer checks stay with the caller.
    pub(super) fn validate(
        &self,
        function: &crate::mir::verification::geometry::FunctionVerificationGeometry<'_>,
        finishing: Option<&Finished>,
        kind_refusal: &'static str,
    ) -> Result<(), String> {
        let pending = &self.pending;
        let relation = &self.relation;
        let values = self.inputs.each_ref().map(|input| input.binding_value().1);
        let map_block = |block| finished_or_original_block_v1(finishing, block);
        let actual = |row: &Binding| -> Result<Option<Binding>, String> {
            match finishing {
                Some(projection) if row.1.dst_value().is_some() => {
                    projection.relation_binding(function, row)
                }
                Some(projection) => projection.captured_effect_binding(function, row).map(Some),
                None => {
                    if function.blocks.get(&row.0).is_none_or(|body| {
                        body.all_instructions().filter(|old| **old == row.1).count() != 1
                    }) {
                        return Err(freeze("expression/reference-dependency-missing"));
                    }
                    Ok(Some(row.clone()))
                }
            }
        };
        relation.require_completed_v1()?;
        for relation in [relation, pending.relation()] {
            if finishing.is_some() {
                relation.verify_projected_with_geometry(function, &mut |row| actual(row))?;
            } else {
                relation.verify_with_geometry(function)?;
            }
        }
        let required = |row: &Binding| {
            actual(row)?.ok_or_else(|| freeze("expression/reference-dependency-missing"))
        };
        let branch = required(&self.branch)?;
        let merge = map_block(pending.merge());
        let arms = [map_block(pending.arms().0), map_block(pending.arms().1)];
        let exits = self.exits.map(map_block);
        if branch.0 != map_block(pending.block())
            || !matches!(branch.1, MirInstruction::Branch { condition, then_bb, else_bb, .. }
                if condition == pending.values().1 && [then_bb, else_bb] == arms)
        {
            return Err(freeze(kind_refusal));
        }
        for (index, jump) in self.jumps.iter().enumerate() {
            let jump = required(jump)?;
            if jump.0 != exits[index]
                || !matches!(jump.1, MirInstruction::Jump { target, .. } if target == merge)
                || !branch_reaches_v1(function, arms[index], exits[index], merge)
                || branch_reaches_v1(function, arms[index], exits[1 - index], merge)
            {
                return Err(freeze(kind_refusal));
            }
        }
        let expected: std::collections::BTreeSet<_> = exits.into_iter().collect();
        let actual_preds: std::collections::BTreeSet<_> = function
            .predecessors()
            .get(&merge)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        if expected.len() != 2
            || actual_preds != expected
            || function
                .blocks
                .get(&merge)
                .is_none_or(|body| body.predecessors != expected)
        {
            return Err(freeze(kind_refusal));
        }
        // The merge writer may retain one already-dominating SSA value instead
        // of emitting a Phi. Both original arms and all geometry above still apply.
        if values[0] == values[1] && relation.values() == (values[0], values[0]) {
            if !relation.is_identity_v1()
                || !crate::mir::builder::reusable_branch_value_v1(
                    function, merge, &exits, values[0],
                )
            {
                return Err(freeze(kind_refusal));
            }
            return Ok(());
        }
        let phi = required(relation.identity_phi_binding_v1()?)?;
        let mut expected_inputs = [(exits[0], values[0]), (exits[1], values[1])];
        expected_inputs.sort_by_key(|(block, _)| block.0);
        if phi.0 != merge
            || !matches!(phi.1, MirInstruction::Phi { dst, ref inputs, .. }
            if dst == relation.values().0 && inputs.as_slice() == expected_inputs)
        {
            return Err(freeze(kind_refusal));
        }
        Ok(())
    }
}

pub(super) fn finished_or_original_block_v1(finishing: Option<&Finished>, block: BasicBlockId) -> BasicBlockId {
    finishing.and_then(|projection| projection.destination(block)).unwrap_or(block)
}

fn branch_reaches_v1(
    function: &MirFunction,
    entry: BasicBlockId,
    exit: BasicBlockId,
    merge: BasicBlockId,
) -> bool {
    let mut pending = vec![entry];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(block) = pending.pop() {
        if block == merge || !seen.insert(block) {
            continue;
        }
        if block == exit {
            return true;
        }
        if let Some(body) = function.blocks.get(&block) {
            pending.extend(body.out_edges().into_iter().map(|edge| edge.target));
        }
    }
    false
}

impl BranchDynamicAcquisitionV1 {
    pub(super) fn validate(
        &self,
        source: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
        incoming: (crate::mir::resolved_semantics::BindingRefV1, ValueId),
        arm_entry: BasicBlockId,
        predecessor: BasicBlockId,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
        geometry: &FunctionVerificationGeometry<'_>,
        project: &impl Fn(&Binding) -> Result<Option<Binding>, String>,
    ) -> Result<(), String> {
        use crate::mir::instruction::{DynamicMaterializationOperandV1, InvokeOperation};
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1;
        let refuse = || freeze("source-loop/dynamic-branch-correlation");
        let DynamicBranchInputV1::Acquire { value, .. } = &source.incoming()[arm].2 else {
            return Err(refuse());
        };
        if self.input.binding_value().0 != incoming.0 {
            return Err(refuse());
        }
        let original = self.input.loan_local_initializer_v1(incoming.0)?.0;
        let Some((original_block, _, MirInstruction::Const { value: actual, .. })) = geometry.definition(original) else {
            return Err(refuse());
        };
        if actual != value || geometry.definition_count(original) != 1 {
            return Err(refuse());
        }
        let (call_block, instruction) = project(&self.pair[0])?.ok_or_else(refuse)?;
        let MirInstruction::Invoke {
            operation: InvokeOperation::DynamicMaterializeBorrowed { operand },
            fault_frame, normal_landing, fault_landing,
        } = instruction else {
            return Err(refuse());
        };
        let (result_block, result) = project(&self.pair[1])?.ok_or_else(refuse)?;
        if DynamicMaterializationOperandV1::for_constant(original, value) != Some(operand)
            || result != (MirInstruction::InvokeNormalResult { invoke_block: call_block, dst: incoming.1 })
            || result_block != normal_landing || normal_landing == fault_landing
            || geometry.actual_predecessors().get(&normal_landing).map(Vec::as_slice) != Some(&[call_block])
            || !geometry.dominators().dominates(original_block, call_block)
            || !geometry.dominators().dominates(arm_entry, call_block)
            || !geometry.dominators().dominates(normal_landing, predecessor)
        {
            return Err(refuse());
        }
        let pending = context.ledger().branch_acquisition_pending(
            source, arm, &self.earlier, self.loop_reads.as_ref(), context, function, finishing,
        )?;
        let arrays = context.ledger().planned_text_array_releases(incoming.0.owner());
        super::super::super::root_cleanup_graph::ordered_paths::pending_operations(
            function, fault_landing, &pending, Some(fault_frame), &arrays,
        )?;
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn prepare_branch_acquisition_pending(
        &self,
        source: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
        earlier: &[ValueId],
        loop_reads: Option<&BranchLoopReadV1>,
        function: &MirFunction,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        self.branch_acquisition_pending(source, arm, earlier, loop_reads,
            CallValidationContextV1::Lowering(self), function, None)
    }

    fn branch_acquisition_pending(
        &self,
        source: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
        earlier: &[ValueId],
        loop_reads: Option<&BranchLoopReadV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1;
        let refuse = || freeze("source-loop/dynamic-branch-correlation");
        let Some((_, _, DynamicBranchInputV1::Acquire { prior, loop_body, .. })) = source.incoming().get(arm) else {
            return Err(refuse());
        };
        if *loop_body != loop_reads.is_some() {
            return Err(refuse());
        }
        let mut unwind = self.branch_acquisition_unwind_v1(prior)?;
        if let Some((product, reads)) = loop_reads {
            unwind = self.project_loop_carrier_unwind_v2(
                prior, product, product.branch_acquisition_fault_producers_v2(source, arm)?,
                reads, unwind, context, function, finishing,
            )?;
        }
        unwind.splice(0..0, earlier.iter().rev().map(|carrier| HomeCleanupActionV1::dynamic_end(*carrier, None)));
        Ok(unwind)
    }
}
