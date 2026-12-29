//! Project a sealed normal join back into the legacy name-indexed view.

use super::FunctionSsaKeyV1;
use crate::mir::builder::MirBuilder;
use crate::mir::function::cfg::compute_def_blocks;
use crate::mir::resolved_semantics::BindingRefV1;
use crate::mir::builder::LocalSsaPhysicalRelationV1;
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{BasicBlockId, MirInstruction, ValueId};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(in crate::mir::builder) struct BranchBindingV1 {
    pub key: FunctionSsaKeyV1,
    pub incoming: Vec<(BasicBlockId, ValueId)>,
    pub reusable: Option<ValueId>,
}

/// Reaching values for the lowerer's name cache and source binding ledger.
/// The receipt also keeps the Normal exits and the source slots it joined,
/// so the source state is restored from the same edges and slots.
#[derive(Default)]
pub(in crate::mir::builder) struct BranchBindingProjectionV1 {
    pub names: BTreeMap<String, ValueId>,
    pub source_values: BTreeMap<BindingRefV1, ValueId>,
    pub emitted_phis: Vec<BranchBindingPhiV1>,
    pub exits: Vec<Option<BasicBlockId>>,
    pub slots: Vec<(BindingRefV1, String)>,
}

/// The inputs given to SSA and the exact Phi issued by this branch read.
#[derive(Debug, Clone)]
pub(in crate::mir) struct BranchBindingPhiV1 {
    binding: Option<BindingRefV1>,
    relation: Rc<LocalSsaPhysicalRelationV1>,
    incoming: Vec<(BasicBlockId, ValueId)>,
}

impl BranchBindingPhiV1 {
    pub(in crate::mir::builder) fn source_binding(&self) -> Option<BindingRefV1> {
        self.binding
    }

    pub(in crate::mir::builder) fn input_value(&self, predecessor: BasicBlockId) -> Option<ValueId> {
        self.incoming.iter().find_map(|(at, value)| (*at == predecessor).then_some(*value))
    }

    pub(in crate::mir) fn original(&self) -> Result<&(BasicBlockId, MirInstruction), String> {
        self.relation.identity_phi_binding_v1()
    }

    pub(in crate::mir) fn verify(
        &self,
        geometry: &FunctionVerificationGeometry<'_>,
        row: &(BasicBlockId, MirInstruction),
    ) -> Result<(), String> {
        let invalid = || "[freeze:contract][source-loop/binding-join-geometry]".to_owned();
        self.relation.require_completed_v1()?;
        let original = self.original()?;
        let value = self.relation.values().0;
        let MirInstruction::Phi { dst, inputs, .. } = &row.1 else { return Err(invalid()); };
        let mut actual = inputs.clone();
        actual.sort_unstable();
        let mut expected = self.incoming.clone();
        expected.sort_unstable();
        let mut predecessors = geometry.actual_predecessors().get(&row.0).cloned().unwrap_or_default();
        predecessors.sort_unstable();
        if self.incoming.is_empty() || *dst != value || original.0 != row.0 || actual != expected
            || !expected.iter().map(|(pred, _)| *pred).eq(predecessors.iter().copied())
            || expected.windows(2).any(|pair| pair[0].0 == pair[1].0)
            || geometry.instruction_definition_count(value) != 1
            || geometry.ambiguous(value)
            || geometry.definition(value).is_none_or(|(block, _, instruction)| (block, instruction) != (row.0, &row.1))
        {
            return Err(invalid());
        }
        for (pred, input) in &expected {
            if geometry.as_function().get_block(*pred).is_none_or(|block|
                block.out_edges().iter().filter(|edge| edge.target == row.0).count() != 1)
                || geometry.ambiguous(*input)
            {
                return Err(invalid());
            }
            let dominators = geometry.dominators();
            if !geometry.params.contains(input) && dominators.is_reachable(*pred)
                && geometry.definition(*input).is_none_or(|(block, _, _)|
                    !dominators.dominates(block, *pred))
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

impl MirBuilder {
    /// Observe a normal exit in the arm's own CFG. Its enclosing branch may
    /// still be uncommitted, so the function entry is not the reachability root.
    pub(in crate::mir::builder) fn reachable_branch_exit(
        &self,
        entry: BasicBlockId,
    ) -> Result<Option<BasicBlockId>, String> {
        let Some(cursor) = self.function_state.current_block else {
            return Ok(None);
        };
        let function = self.function_state.current_function.as_ref()
            .ok_or("[freeze:contract][if-form/function-missing]")?;
        let block = function.get_block(cursor)
            .ok_or("[freeze:contract][if-form/block-missing]")?;
        Ok((!block.is_terminated()
            && super::mir_adapter::reachable_from(function, entry).contains(&cursor))
            .then_some(cursor))
    }

    /// Join every visible binding at the current merge block and publish the
    /// reaching values to the name cache. Both the If form and the
    /// short-circuit merge read their Phi observations from this receipt.
    pub(in crate::mir::builder) fn join_branch_bindings_v1(
        &mut self,
        branch: BasicBlockId,
        before: &BTreeMap<String, ValueId>,
        arms: &[(Option<BasicBlockId>, &BTreeMap<String, ValueId>)],
        source_slots: &[(BindingRefV1, String)],
    ) -> Result<BranchBindingProjectionV1, String> {
        let mut joined = self.merge_branch_bindings(branch, before, arms, source_slots)?;
        self.function_state.variable_ctx.variable_map.append(&mut joined.names);
        Ok(joined)
    }

    pub(in crate::mir::builder) fn merge_branch_bindings(
        &mut self,
        branch: BasicBlockId,
        before: &BTreeMap<String, ValueId>,
        arms: &[(Option<BasicBlockId>, &BTreeMap<String, ValueId>)],
        source_slots: &[(BindingRefV1, String)],
    ) -> Result<BranchBindingProjectionV1, String> {
        let block = self
            .function_state
            .current_block
            .ok_or("branch binding join block missing")?;
        let function = self
            .function_state
            .current_function
            .as_mut()
            .ok_or("branch binding function missing")?;
        function.update_cfg();
        let mut projection = BranchBindingProjectionV1 {
            exits: arms.iter().map(|(edge, _)| *edge).collect(),
            slots: source_slots.to_vec(),
            ..BranchBindingProjectionV1::default()
        };
        let predecessors = arms
            .iter()
            .filter_map(|(edge, _)| *edge)
            .collect::<Vec<_>>();
        if predecessors.is_empty() {
            return Ok(projection);
        }
        let geometry = FunctionVerificationGeometry::new(function);
        let definition_block = branch_definition_block_lookup(&geometry);
        let dominance = geometry.dominators();
        let reusable =
            reusable_join_values(&geometry, block, &predecessors, &definition_block, Some(branch));
        let names: BTreeSet<_> = arms
            .iter()
            .flat_map(|(_, map)| map.keys())
            .chain(before.keys())
            .collect();
        let mut selected = Vec::new();
        let mut rows = Vec::new();
        for name in names {
            let outer = before.get(name).copied();
            let mut unchanged = true;
            let mut incoming = Vec::new();
            for (edge, values) in arms {
                let candidate = values.get(name).copied().or(outer);
                let Some(value) = candidate else { break };
                let Some(pred) = edge else { continue };
                let Some(available) =
                    [Some(value), outer]
                        .into_iter()
                        .flatten()
                        .find(|candidate| {
                            definition_block(*candidate)
                                .is_some_and(|definition| dominance.dominates(definition, *pred))
                        })
                else {
                    break;
                };
                unchanged &= value == available;
                incoming.push((*pred, available));
            }
            if incoming.len() != predecessors.len()
                || arms
                    .iter()
                    .any(|(_, map)| outer.is_none() && !map.contains_key(name))
            {
                continue;
            }
            let first = incoming[0].1;
            let common = (unchanged
                && reusable.contains(&first)
                && incoming.iter().all(|(_, value)| *value == first))
            .then_some(first);
            let key = source_slots.iter().find(|(_, slot)| slot == name).map_or(
                FunctionSsaKeyV1::PhysicalJoinSlot {
                    block,
                    ordinal: rows.len(),
                },
                |(binding, _)| FunctionSsaKeyV1::Source(*binding),
            );
            rows.push(BranchBindingV1 {
                key,
                incoming,
                reusable: common,
            });
            selected.push(name.clone());
        }
        if rows.is_empty() {
            return Ok(projection);
        }
        drop(definition_block);
        let control = Rc::clone(&self.function_state.canonical_control);
        let (values, mut emitted) = control
            .borrow_mut()
            .read_branch_bindings(self, block, branch, &rows)?;
        let mut phi_rows = Vec::new();
        for ((row, value), name) in rows.into_iter().zip(values).zip(selected) {
            if row.reusable.is_none() && row.incoming.len() > 1 {
                self.propagate_record_local_value_from_phi(&row.incoming, value);
            }
            if let FunctionSsaKeyV1::Source(binding) = row.key {
                projection.source_values.insert(binding, value);
            }
            if emitted.remove(&value) {
                phi_rows.push((value, row));
            }
            projection.names.insert(name, value);
        }
        if !emitted.is_empty() {
            return Err("branch binding Phi has no originating row".into());
        }
        let function = self.function_state.current_function.as_ref()
            .ok_or("branch binding function missing")?;
        let geometry = FunctionVerificationGeometry::new(function);
        for (value, row) in phi_rows {
            let relation = self.function_state.local_ssa_correspondence
                .loan_with_geometry(&geometry, value, value)
                .ok_or("branch binding Phi definition missing")?;
            self.function_state.local_ssa_correspondence.require_member(&relation)?;
            let binding = match row.key {
                FunctionSsaKeyV1::Source(binding) => Some(binding),
                _ => None,
            };
            let phi = BranchBindingPhiV1 { binding, relation, incoming: row.incoming };
            phi.verify(&geometry, phi.original()?)?;
            projection.emitted_phis.push(phi);
        }
        Ok(projection)
    }
}

/// The builder's lookup only sees span-covered body instructions. Preserve
/// that view if a shorter span vector leaves rows for the verifier to reject.
fn branch_definition_block_lookup<'a>(
    geometry: &'a FunctionVerificationGeometry<'_>,
) -> impl Fn(ValueId) -> Option<BasicBlockId> + 'a {
    let span_limited = geometry
        .blocks
        .values()
        .any(|body| body.instruction_spans.len() < body.instructions.len());
    let span_limited_defs = span_limited.then(|| compute_def_blocks(geometry));
    move |value| match &span_limited_defs {
        Some(defs) => defs.get(&value).copied(),
        None => geometry.definition_block(value),
    }
}

/// Entry parameters or dominating values may cross a complete join without a new Phi.
/// This is physical correspondence only; it issues no type or source authority.
fn reusable_join_values(
    geometry: &FunctionVerificationGeometry<'_>,
    merge: BasicBlockId,
    exits: &[BasicBlockId],
    definition_block: &impl Fn(ValueId) -> Option<BasicBlockId>,
    building_branch: Option<BasicBlockId>,
) -> BTreeSet<ValueId> {
    let expected: BTreeSet<_> = exits.iter().copied().collect();
    let actual: Vec<_> = geometry
        .blocks
        .iter()
        .flat_map(|(pred, body)| {
            body.out_edges()
                .into_iter()
                .filter_map(move |edge| (edge.target == merge).then_some(*pred))
        })
        .collect();
    if exits.len() < 2
        || expected.len() != exits.len()
        || actual.len() != exits.len()
        || actual.into_iter().collect::<BTreeSet<_>>() != expected
    {
        return BTreeSet::new();
    }
    let dominance = geometry.dominators();
    // A unique parameter is available on every execution of this function,
    // including a nested If whose enclosing entry edge is still being built.
    let reachable =
        dominance.is_reachable(merge) && expected.iter().all(|pred| dominance.is_reachable(*pred));
    // The enclosing edge can still be pending. Use the inner branch's
    // actual edges to confirm the join, and only an executed entry definition
    // to establish availability in that case. The final recheck has no fallback.
    let deferred_entry = if !reachable {
        building_branch.filter(|branch| {
            if !matches!(geometry.get_block(*branch).and_then(|body| body.terminator.as_ref()),
                Some(MirInstruction::Branch { .. }))
            {
                return false;
            }
            let local = super::mir_adapter::reachable_from(geometry, *branch);
            local.contains(&merge) && expected.iter().all(|pred| local.contains(pred))
        }).and_then(|_| geometry.get_block(geometry.entry_block))
            .map(|entry| entry.instructions.len())
    } else {
        None
    };
    geometry
        .definitions()
        .keys()
        .copied()
        .filter(|&value| {
            let Some(block) = definition_block(value) else {
                return false;
            };
            if geometry.ambiguous(value) || block == merge {
                return false;
            }
            geometry.params.contains(&value)
                || (reachable && dominance.is_reachable(block) && dominance.dominates(block, merge))
                || deferred_entry.is_some_and(|len| {
                    geometry.definition(value).is_some_and(|(entry, index, row)| {
                        entry == geometry.entry_block && index < len
                            && !matches!(row,
                                MirInstruction::Phi { .. } | MirInstruction::InvokeNormalResult { .. }
                                | MirInstruction::CheckedCallOutNormalResult { .. } | MirInstruction::Catch { .. })
                            && !row.used_values().contains(&value)
                    })
                })
        })
        .collect()
}

/// Recheck the same physical eligibility used by the sole merge writer.
/// Source joins still need their original incoming/branch observations.
pub(in crate::mir) fn reusable_branch_value_v1(
    geometry: &FunctionVerificationGeometry<'_>,
    merge: BasicBlockId,
    exits: &[BasicBlockId],
    value: ValueId,
) -> bool {
    let definition_block = branch_definition_block_lookup(geometry);
    reusable_join_values(geometry, merge, exits, &definition_block, None).contains(&value)
}
