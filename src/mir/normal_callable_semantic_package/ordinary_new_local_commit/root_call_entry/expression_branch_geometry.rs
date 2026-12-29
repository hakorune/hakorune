use super::*;
use std::{cell::RefCell, collections::BTreeMap};
use crate::mir::resolved_semantics::{BindingRefV1, FunctionOwnerIdV1, SourceNodeSiteV1, SourcePathSegmentV1};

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
        let actual = |row: &Binding| {
            projected_branch_binding_v1(function, finishing, row,
                "expression/reference-dependency-missing",
                || function.blocks.get(&row.0).is_some_and(|body|
                    body.all_instructions().filter(|old| **old == row.1).count() == 1))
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
                || !branch_reaches_v1(function, arms[index], exits[index], &[merge])
                || branch_reaches_v1(function, arms[index], exits[1 - index], &[merge])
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

pub(super) fn projected_branch_binding_v1(
    geometry: &FunctionVerificationGeometry<'_>,
    finishing: Option<&Finished>,
    row: &Binding,
    reason: &str,
    verify_original: impl FnOnce() -> bool,
) -> Result<Option<Binding>, String> {
    match finishing {
        Some(projection) if row.1.dst_value().is_some() =>
            projection.relation_binding_with_geometry(geometry, row),
        Some(projection) => projection.captured_effect_binding(geometry, row).map(Some),
        None => verify_original().then(|| Some(row.clone())).ok_or_else(|| freeze(reason)),
    }
}

pub(super) fn finished_or_original_block_v1(finishing: Option<&Finished>, block: BasicBlockId) -> BasicBlockId {
    finishing.and_then(|projection| projection.destination(block)).unwrap_or(block)
}

fn branch_reaches_v1(
    function: &MirFunction,
    entry: BasicBlockId,
    exit: BasicBlockId,
    stop: &[BasicBlockId],
) -> bool {
    let mut pending = vec![entry];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(block) = pending.pop() {
        if stop.contains(&block) || !seen.insert(block) {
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
        let original = self.input.loan_current_value_v1(incoming.0)?;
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
            source, arm, &self.earlier, &self.carrier_reads, context, function, finishing,
        )?;
        let arrays = context.ledger().planned_text_array_releases(incoming.0.owner());
        super::super::super::root_cleanup_graph::ordered_paths::pending_operations(
            function, fault_landing, &pending, Some(fault_frame), &arrays,
        )?;
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn branch_acquisition_loop_v1(
        &self,
        source: &crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1,
    ) -> Result<Option<&Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>>, String> {
        use crate::mir::resolved_semantics::{SourceNodeSiteV1, SourcePathSegmentV1, SourceStmtSiteV1};
        let Some(path) = SourcePathSegmentV1::nearest_enclosing_loop(source.site().node().segments()) else {
            return Ok(None);
        };
        let site = SourceStmtSiteV1::from_node(SourceNodeSiteV1::from_segments(path.to_vec()));
        self.retained_source_loop_recipe_v2(source.binding().owner(), &site)?
            .map(Some).ok_or_else(|| freeze("source-loop/dynamic-branch-correlation"))
    }

    pub(in crate::mir) fn branch_acquisition_pending(
        &self,
        source: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
        arm: usize,
        earlier: &[ValueId],
        carrier_reads: &[BindingValueObservationV2],
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1;
        let refuse = || freeze("source-loop/dynamic-branch-correlation");
        let Some((_, _, DynamicBranchInputV1::Acquire { prior, .. })) = source.incoming().get(arm) else {
            return Err(refuse());
        };
        self.require_branch_dynamic_source_v1(source)?;
        let mut unwind = self.prior_home_unwind_for(prior)?;
        if let Some(product) = self.branch_acquisition_loop_v1(source)? {
            self.validate_loop_carrier_reads_v2(
                product, product.source.carriers_in_prior_homes_v2(prior)?,
                carrier_reads, context, function, finishing,
            )?;
        } else if !carrier_reads.is_empty() {
            return Err(refuse());
        }
        unwind.splice(0..0, earlier.iter().rev().map(|carrier| HomeCleanupActionV1::dynamic_end(*carrier, None)));
        Ok(unwind)
    }
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) type BranchSiteV1 = (SourceNodeSiteV1, FunctionOwnerIdV1);
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) type BranchSplitV1 = (
    BasicBlockId,
    (BasicBlockId, BasicBlockId),
    Option<BasicBlockId>,
    Option<BasicBlockId>,
);

#[derive(Debug, Clone, Copy)]
pub(in crate::mir) enum BranchPointRoleV1 {
    StatementEntry,
    StatementEnd,
    ConditionEntry,
}

#[derive(Debug, Default)]
pub(in crate::mir) struct BranchEmissionTableV1(
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) RefCell<BTreeMap<BranchSiteV1, BranchEmissionV1>>,
);

#[derive(Debug, Default)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) struct BranchEmissionV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) split: Option<BranchSplitV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) entry: Option<(BasicBlockId, usize)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) statement_end: Option<(BasicBlockId, usize)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) condition_entry: Option<(BasicBlockId, usize)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) if_merge: Option<BranchMergeV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) text: BTreeMap<BindingRefV1, Rc<BranchTextPhiObservationV1>>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) dynamic: BTreeMap<BindingRefV1, Rc<BranchDynamicPhiObservationV1>>,
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) struct BranchMergeV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) condition: Rc<crate::mir::builder::IfConditionMaterializationV1>,
    // A Jump's original block is the Normal predecessor after arm cleanup.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) jumps: Vec<(BasicBlockId, crate::mir::MirInstruction)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) bindings: Vec<crate::mir::builder::BranchBindingPhiV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) scalars: Vec<Rc<BranchScalarPhiObservationV1>>,
}

impl BranchEmissionV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn validate_merge_v1(
        &self, context: CallValidationContextV1<'_>, function: &MirFunction,
        merge: &BranchMergeV1, normal: [bool; 2],
    ) -> Result<(), String> {
        use std::collections::BTreeSet;
        let refuse = || freeze("if-form/merge-census");
        let target = merge.condition.merge();
        let split = merge.condition.block();
        let (then_arm, else_arm) = merge.condition.arms();
        let closed = normal.contains(&false);
        context.ledger().with_function_geometry_v1(function, |geometry| {
            let actual = geometry.actual_predecessors().get(&target).map_or(&[][..], Vec::as_slice);
            if actual.len() != merge.jumps.len() || actual.iter().any(|block| !merge.jumps.iter().any(|jump| jump.0 == *block)) {
                return Err(refuse());
            }
            let mut reached = [0, 0];
            for predecessor in actual {
                let reaches = |arm| branch_reaches_v1(function, arm, *predecessor, &[split, target]);
                let from_else = reaches(else_arm);
                if reaches(then_arm) == from_else {
                    return Err(refuse());
                }
                reached[usize::from(from_else)] += 1;
            }
            if reached != normal.map(usize::from) {
                return Err(refuse());
            }

            let count = function.get_block(target).map_or(0, |block| block.phi_instructions().count());
            let mut expected = BTreeSet::new();
            let mut record = |phi: &Binding| {
                let value = phi.1.dst_value().ok_or_else(refuse)?;
                if phi.0 != target || !geometry.matches_exact_definition(phi.0, &phi.1, true)
                    || geometry.definition(value).is_none_or(|(_, position, _)| position >= count)
                {
                    return Err(refuse());
                }
                expected.insert(value);
                Ok(())
            };
            for point in &merge.scalars {
                point.validate(context, function, None)?;
            }
            for point in self.text.values() {
                point.validate(context, function, None)?;
            }
            for point in self.dynamic.values() {
                point.validate(context, function, None)?;
                record(point.ownership_binding_v2()?)?;
            }
            for relation in merge.scalars.iter().map(|point| point.relation())
                .chain(self.text.values().map(|point| point.relation()))
                .chain(self.dynamic.values().map(|point| point.relation()))
                .filter(|relation| relation.is_indexed_phi_v1())
            {
                let phi = relation.identity_phi_binding_v1()?;
                if phi.0 == target {
                    record(phi)?;
                }
            }
            for phi in &merge.bindings {
                let phi = phi.original()?;
                let value = phi.1.dst_value().ok_or_else(refuse)?;
                if phi.0 != target || !geometry.value_is_absent(value) {
                    record(phi)?;
                }
            }
            if count != expected.len() || (closed && count != 0) {
                return Err(refuse());
            }
            Ok(())
        })
    }
}

impl BranchEmissionTableV1 {
    pub(in crate::mir) fn record_if_merge(
        &self,
        site: BranchSiteV1,
        condition: Rc<crate::mir::builder::IfConditionMaterializationV1>,
        exits: [Option<BasicBlockId>; 2],
        bindings: &[crate::mir::builder::BranchBindingPhiV1],
        scalars: &[Rc<BranchScalarPhiObservationV1>],
        function: &crate::mir::MirFunction,
    ) -> Result<(), String> {
        let target = condition.merge();
        let merge = exits.iter().any(Option::is_some).then_some(target);
        let jumps = exits
            .into_iter()
            .flatten()
            .map(|block| {
                match function
                    .blocks
                    .get(&block)
                    .and_then(|body| body.terminator.as_ref())
                {
                    Some(jump @ crate::mir::MirInstruction::Jump { target: actual, .. })
                        if *actual == target =>
                    {
                        Ok((block, jump.clone()))
                    }
                    _ => Err(
                        "[freeze:contract][if-form/outer-branch-drift] Normal exit Jump".to_owned(),
                    ),
                }
            })
            .collect::<Result<_, _>>()?;
        self.record_split(
            site.clone(),
            (condition.block(), condition.arms(), merge, None),
        )?;
        self.0.borrow_mut().entry(site).or_default().if_merge = Some(BranchMergeV1 {
            condition,
            jumps,
            bindings: bindings.to_vec(),
            scalars: scalars.to_vec(),
        });
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn loop_merges<'a>(
        rows: &'a BTreeMap<BranchSiteV1, BranchEmissionV1>,
        product: &'a crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2,
    ) -> impl Iterator<Item = (&'a SourceNodeSiteV1, &'a BranchMergeV1)> {
        let source = &product.source.source;
        let prefix = source.site().node();
        rows.range((prefix.clone(), source.owner())..)
            .take_while(move |((site, _), _)| site.segments().starts_with(prefix.segments()))
            .filter_map(move |((site, owner), row)| {
            let merge = row.if_merge.as_ref()?;
            (*owner == source.owner()
                && SourcePathSegmentV1::nearest_enclosing_loop(site.segments())
                    == Some(source.site().node().segments()))
            .then_some((site, merge))
        })
    }

    pub(in crate::mir) fn record_split(
        &self,
        site: BranchSiteV1,
        split: BranchSplitV1,
    ) -> Result<(), String> {
        let mut rows = self.0.borrow_mut();
        let row = rows.entry(site).or_default();
        if row.split.is_some() {
            return Err(format!(
                "[freeze:contract][if-form/outer-branch-drift] split recorded twice: {split:?}"
            ));
        }
        row.split = Some(split);
        Ok(())
    }

    pub(in crate::mir) fn record_point(
        &self,
        site: BranchSiteV1,
        point: (BasicBlockId, usize),
        role: BranchPointRoleV1,
    ) -> Result<(), String> {
        let mut rows = self.0.borrow_mut();
        let row = rows.entry(site.clone()).or_default();
        let slot = match role {
            BranchPointRoleV1::StatementEntry => &mut row.entry,
            BranchPointRoleV1::StatementEnd => &mut row.statement_end,
            BranchPointRoleV1::ConditionEntry => &mut row.condition_entry,
        };
        if let Some(previous) = *slot {
            if previous != point {
                return Err(format!("[freeze:contract][control-placement/point-drift] {site:?} {role:?}: {previous:?} != {point:?}"));
            }
        } else {
            *slot = Some(point);
        }
        Ok(())
    }

    pub(in crate::mir) fn record_text_phi(
        &self,
        observed: &Rc<BranchTextPhiObservationV1>,
    ) -> Result<(), String> {
        let source = observed.source();
        let mut branches = self.0.borrow_mut();
        let row = branches.entry((source.site().node().clone(), source.binding().owner())).or_default();
        insert_free_v1(&mut row.text, source.binding(), Rc::clone(observed),
            || freeze("source-loop/text-branch-obligation"))
    }

    pub(in crate::mir) fn record_dynamic_phi(
        &self, observation: &Rc<BranchDynamicPhiObservationV1>,
    ) -> Result<(), String> {
        let source = observation.source();
        let key = (source.site().node().clone(), source.binding().owner());
        let mut branches = self.0.borrow_mut();
        insert_free_v1(&mut branches.entry(key).or_default().dynamic,
            source.binding(), Rc::clone(observation), || freeze("source-loop/dynamic-branch-source"))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn text_observation(
        &self,
        source: &Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>,
    ) -> Result<Rc<BranchTextPhiObservationV1>, String> {
        let branches = self.0.borrow();
        branches.get(&(source.site().node().clone(), source.binding().owner()))
            .and_then(|branch| branch.text.get(&source.binding()))
            .filter(|observation| observation.source() == source)
            .cloned()
            .ok_or_else(|| freeze("expression/text-producer-kind"))
    }
}
