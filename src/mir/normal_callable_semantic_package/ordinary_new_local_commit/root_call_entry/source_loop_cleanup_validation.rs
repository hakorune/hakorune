//! Exact source cleanup receipts through original and finishing consumers.
//! No source operation, Home obligation or replacement Invoke is inferred from MIR.
use super::*;
use crate::mir::builder::{EmittedSourceCleanupV2, EmittedSourceLoopCleanupV2};
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::{
    physical_boundary::{self, FinishedBindings},
    root_cleanup_graph::ordered_structure,
};
use std::collections::{BTreeMap, BTreeSet};
type Binding = (BasicBlockId, MirInstruction);

impl SourceLoopCleanupPlanV2 {
    pub(in crate::mir) fn validate_original_emitted_v2(
        &self,
        emitted: &EmittedSourceLoopCleanupV2,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.validate_emitted_v2(emitted, context, function, None)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_emitted_v2(
        &self,
        emitted: &EmittedSourceLoopCleanupV2,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        context.require_original_source_loop_v2(self.product())?;
        context.require_source_loop_parent_v2(
            self.product(),
            context.is_finalized(),
        )?;
        let expected = self.exit.cleanup_order_v2(context, function)?;
        if self.full != expected.0 || self.normal != expected.1 || !self.unsettled.is_empty() {
            return Err(freeze("source-loop/cleanup-source-plan-drift"));
        }
        self.validate_cleanup_emission(emitted, context, function, finishing)
    }
}

impl<Exit> SourceCleanupPlanV2<Exit> {
    pub(super) fn validate_cleanup_emission(
        &self,
        emitted: &EmittedSourceCleanupV2<Exit>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        if !std::ptr::eq(self, &emitted.plan) {
            return Err(freeze("source-loop/cleanup-plan-substitution"));
        }
        if self.normal_is_empty() {
            if emitted.from != emitted.entry
                || emitted.from != emitted.continuation
                || !emitted.bindings.is_empty()
                || !emitted.operations.is_empty()
                || !emitted.normal_origins.is_empty()
            {
                return Err(freeze("source-loop/empty-cleanup-effects"));
            }
            return Ok(());
        }
        let finalized = context.is_finalized();
        let coordinate = |id| match finishing {
            Some(projection) => projection
                .destination(id)
                .ok_or_else(|| freeze("source-loop/cleanup-destination")),
            None => Ok(id),
        };
        let effect = |row: &Binding| match finishing {
            Some(projection) if finalized => projection.required_effect_binding(function, row),
            Some(projection) => projection.captured_effect_binding(function, row),
            None => {
                if !physical_boundary::check_binding(function, None, row.0, &row.1)? {
                    return Err(freeze("source-loop/cleanup-effect"));
                }
                Ok(row.clone())
            }
        };
        let producer = |row: &Binding| match finishing {
            Some(projection) => projection.relation_binding(function, row),
            None => {
                if !physical_boundary::check_binding(function, None, row.0, &row.1)? {
                    return Err(freeze("source-loop/cleanup-producer"));
                }
                Ok(Some(row.clone()))
            }
        };
        let frame_binding = emitted
            .bindings
            .first()
            .ok_or_else(|| freeze("source-loop/cleanup-frame"))?;
        let MirInstruction::FaultFrameEnter { dst: frame, .. } = frame_binding.1 else {
            return Err(freeze("source-loop/cleanup-frame"));
        };
        if producer(frame_binding)?.is_none()
            || emitted
                .bindings
                .iter()
                .filter(|row| *row == frame_binding)
                .count()
                != 1
        {
            return Err(freeze("source-loop/cleanup-frame"));
        }
        let mut prefix_allowed = Vec::new();
        let mut mapped_operations = BTreeMap::new();
        for (index, loan) in emitted.operations.iter().enumerate() {
            if emitted
                .bindings
                .iter()
                .filter(|row| **row == loan.binding)
                .count()
                != 1
            {
                return Err(freeze("source-loop/cleanup-invoke-membership"));
            }
            let mut rewritten = loan.original.clone();
            let mut cursor = 0;
            let mut mismatch = false;
            rewritten.rewrite_values(|value| {
                match loan.operands.get(cursor) {
                    Some(relation) if relation.values().0 == *value => *value = relation.values().1,
                    _ => mismatch = true,
                }
                cursor += 1;
            });
            if mismatch || cursor != loan.operands.len() {
                return Err(freeze("source-loop/cleanup-operands"));
            }
            for relation in &loan.operands {
                context
                    .ledger()
                    .verify_relation_geometry_v1(relation, function, finishing)?;
                let mut observed = Vec::new();
                relation.append_observed_bindings_v1(&mut observed);
                for row in observed.into_iter().filter(|row| row.0 == loan.binding.0) {
                    if !prefix_allowed.contains(&row) {
                        prefix_allowed.push(row);
                    }
                }
            }
            let actual = effect(&loan.binding)?;
            if !rewritten.matches_instruction(&actual.1)
                || matches!(&actual.1, MirInstruction::Invoke { fault_frame, .. } if *fault_frame != frame)
                || mapped_operations
                    .insert(actual.0, (index, loan.original.clone(), rewritten))
                    .is_some()
            {
                return Err(freeze("source-loop/cleanup-invoke-drift"));
            }
        }
        if emitted.bindings.last()
            != Some(&(
                emitted.from,
                MirInstruction::Jump {
                    target: emitted.entry,
                    edge_args: None,
                },
            ))
            || emitted.from == emitted.entry
            || emitted.from == emitted.continuation
            || emitted.entry == emitted.continuation
            || emitted
                .normal_origins
                .first()
                .is_none_or(|row| row.0 != emitted.entry)
        {
            return Err(freeze("source-loop/cleanup-ingress"));
        }
        let normal = self.normal_operations();
        if emitted.normal_origins.len() != normal.len() {
            return Err(freeze("source-loop/cleanup-normal-census"));
        }
        let mut normal_origins = BTreeSet::new();
        for (binding, expected) in emitted.normal_origins.iter().zip(&normal) {
            let matches = match expected {
                HomeCleanupActionV1::GuardedInvoke { condition, operation } => {
                    matches!(binding.1, MirInstruction::Branch { condition: selected, then_bb, .. }
                        if *condition == selected && emitted.operations.iter().any(|loan|
                            loan.binding.0 == then_bb
                                && loan.original == HomeCleanupActionV1::Invoke(operation.clone())))
                }
                _ => emitted.operations.iter().any(|loan|
                    &loan.binding == binding && &loan.original == expected),
            };
            if !matches || !normal_origins.insert(binding.0) {
                return Err(freeze("source-loop/cleanup-normal-origin"));
            }
        }
        let mut terminals: Vec<Binding> = Vec::new();
        let mut release_blocks = BTreeSet::new();
        let mut original_terminals = BTreeSet::new();
        let mut prefix = Vec::new();
        let mut guards = BTreeMap::new();
        for row in emitted.bindings.iter().skip(1) {
            let mapped = match &row.1 {
                MirInstruction::Jump {
                    edge_args: None, ..
                } => {
                    if !original_terminals.insert(row.0) {
                        return Err(freeze("source-loop/cleanup-terminal-repeat"));
                    }
                    match finishing {
                        Some(projection) => {
                            projection.structural_jump_binding(function, row, finalized)?
                        }
                        None => Some(effect(row)?),
                    }
                }
                MirInstruction::ArrayResidenceRelease { .. } => {
                    if !emitted.operations.iter().any(|loan| &loan.binding == row)
                        || !release_blocks.insert(effect(row)?.0)
                    {
                        return Err(freeze("source-loop/cleanup-array-release"));
                    }
                    prefix.push(row.clone());
                    None
                }
                MirInstruction::Branch { condition, then_bb, .. } => {
                    let mapped = effect(row)?;
                    let MirInstruction::Branch { condition: actual, then_bb: owned, .. } = mapped.1
                        else { return Err(freeze("source-loop/cleanup-guard")); };
                    if !original_terminals.insert(row.0)
                        || coordinate(*then_bb)? != owned
                        || guards.insert(mapped.0, (*condition, actual, owned)).is_some()
                    {
                        return Err(freeze("source-loop/cleanup-guard"));
                    }
                    Some(mapped)
                }
                MirInstruction::Invoke { .. } | MirInstruction::ReturnFault { .. } => {
                    if !original_terminals.insert(row.0) {
                        return Err(freeze("source-loop/cleanup-terminal-repeat"));
                    }
                    Some(effect(row)?)
                }
                _ => {
                    if !prefix_allowed.contains(row) || prefix.contains(row) {
                        return Err(freeze("source-loop/cleanup-prefix-owner"));
                    }
                    producer(row)?;
                    prefix.push(row.clone());
                    None
                }
            };
            if let Some(mapped) = mapped {
                if let Some((_, prior)) = terminals.iter().find(|(id, _)| *id == mapped.0) {
                    if prior != &mapped.1 {
                        return Err(freeze("source-loop/cleanup-mapped-terminal"));
                    }
                } else {
                    terminals.push(mapped);
                }
            }
        }
        if prefix_allowed.iter().any(|row| !prefix.contains(row)) {
            return Err(freeze("source-loop/cleanup-prefix-missing"));
        }
        let invokes = terminals
            .iter()
            .filter(|row| matches!(row.1, MirInstruction::Invoke { .. }))
            .count();
        if invokes + release_blocks.len() != mapped_operations.len() {
            return Err(freeze("source-loop/cleanup-invoke-census"));
        }
        if finishing.is_none() {
            for id in &original_terminals {
                if *id == emitted.from {
                    continue;
                }
                let expected = prefix
                    .iter()
                    .filter(|row| row.0 == *id)
                    .map(|row| &row.1)
                    .collect::<Vec<_>>();
                let block = function
                    .blocks
                    .get(id)
                    .ok_or_else(|| freeze("source-loop/cleanup-block"))?;
                // The ordered Fault walk checks the exact wrapper suffix at ReturnFault.
                // These rows own only the lexical prefix on that terminal.
                let length = if matches!(block.terminator, Some(MirInstruction::ReturnFault { .. })) {
                    expected.len()
                } else {
                    block.instructions.len()
                };
                if !block.instructions.iter().take(length).eq(expected) {
                    return Err(freeze("source-loop/cleanup-prefix-sequence"));
                }
            }
        }
        let start = coordinate(emitted.from)?;
        let stop = coordinate(emitted.continuation)?;
        let text_arrays = context.ledger().planned_text_array_releases(self.owner);
        let mut localized = BTreeSet::new();
        for original in &prefix_allowed {
            let Some((block, instruction)) = producer(original)? else { continue; };
            let at = crate::mir::verification::utils::unique_instruction_position(
                function.blocks[&block].all_instructions(), &instruction,
                || freeze("source-loop/cleanup-prefix-missing"),
                || freeze("source-loop/cleanup-prefix-repeat"),
            )?;
            localized.insert((block, at));
        }
        let fault_exit = BodyFaultPath::projected(context.ledger(), function, self.owner, finishing)?
            .with_localized_prefix(localized);
        let shared = context.ledger().physical_validation_scope.shared_fault_stages(self.owner)
            .into_iter().map(coordinate).collect::<Result<BTreeSet<_>, _>>()?;
        let mut used = BTreeSet::new();
        self.validate_paths_v2(function, start, stop, Some(frame), &text_arrays, &fault_exit, &mut |id, expected| {
            if let HomeCleanupActionV1::GuardedInvoke { condition, operation } = expected {
                let Some((original_flag, actual_flag, owned)) = guards.get(&id) else {
                    return shared.contains(&id).then(|| expected.clone())
                        .ok_or_else(|| freeze("source-loop/cleanup-guard"));
                };
                let (index, original, actual) = mapped_operations.get(owned)
                    .ok_or_else(|| freeze("source-loop/cleanup-origin"))?;
                let HomeCleanupActionV1::Invoke(actual) = actual else {
                    return Err(freeze("source-loop/cleanup-guard"));
                };
                if original_flag != condition || *original != HomeCleanupActionV1::Invoke(operation.clone()) {
                    return Err(freeze("source-loop/cleanup-source-operation"));
                }
                used.insert(*index);
                return Ok(HomeCleanupActionV1::GuardedInvoke {
                    condition: *actual_flag, operation: actual.clone(),
                });
            }
            let Some((index, original, actual)) = mapped_operations.get(&id) else {
                return shared.contains(&id).then(|| expected.clone())
                    .ok_or_else(|| freeze("source-loop/cleanup-origin"));
            };
            if original != expected {
                return Err(freeze("source-loop/cleanup-source-operation"));
            }
            used.insert(*index);
            Ok(actual.clone())
        })?;
        context.ledger().with_function_geometry_v1(function, |geometry| {
            ordered_structure::validate_to_continuation_v2(geometry, &terminals, start, stop, &fault_exit)
        })?;
        if used.len() != emitted.operations.len() {
            return Err(freeze("source-loop/cleanup-unconsumed-invoke"));
        }
        Ok(())
    }
}
