//! Legacy whole-function PHI repair.
//!
//! This module preserves the existing post-Lower repair behavior. It is not
//! the completion mechanism for the future canonical Binding SSA owner.

use super::edge_rematerialization::{
    rematerialize_for_pred, PhiInputMaterializationAnalysis, PhiInputRematContext,
};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction};
use std::collections::{HashMap, HashSet};

pub(in crate::mir::builder) fn materialize_all_phi_inputs_with_source_v1(
    func: &mut MirFunction, context: &str, root_key: Option<&str>,
    source: Option<&crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1>,
) -> Result<usize, String> {
    let preserved = match source {
        Some(source) => source.original_source_phis_for_repair_v1(func, root_key)?,
        None => Vec::new(),
    };
    materialize_with_preserved_phis(func, context, &preserved)
}

fn materialize_with_preserved_phis(
    func: &mut MirFunction, context: &str, preserved: &[(BasicBlockId, MirInstruction)],
) -> Result<usize, String> {
    let validate = |func: &MirFunction| -> Result<(), String> {
        for (id, row) in preserved {
            if !matches!(row, MirInstruction::Phi { .. }) || func.blocks.get(id)
                .is_none_or(|block| block.instructions.iter().filter(|actual| *actual == row).count() != 1) {
                return Err(format!("[freeze:contract][ssa/phi_input/source-phi-drift] context={context} original={row:?}"));
            }
        }
        Ok(())
    };
    validate(func)?;
    let mut changed = prune_unused_phi_instructions(func, preserved);
    let analysis = PhiInputMaterializationAnalysis::new(func);
    changed += complete_missing_self_carried_phi_inputs_with_analysis(func, &analysis);
    let mut work = Vec::new();
    for (block_id, block) in &func.blocks {
        for (inst_idx, inst) in block.instructions.iter().enumerate() {
            if let MirInstruction::Phi { inputs, .. } = inst {
                for (input_idx, (pred, incoming)) in inputs.iter().enumerate() {
                    work.push((*block_id, inst_idx, input_idx, *pred, *incoming));
                }
            }
        }
    }

    let mut remat_contexts: HashMap<BasicBlockId, PhiInputRematContext> = HashMap::new();
    for (block_id, inst_idx, input_idx, pred, incoming) in work {
        let remat_ctx = remat_contexts
            .entry(pred)
            .or_insert_with(|| PhiInputRematContext::new(pred));
        let materialized =
            rematerialize_for_pred(func, &analysis, incoming, context, "phi", remat_ctx)?;
        if materialized == incoming {
            continue;
        }
        let fn_name = func.signature.name.clone();
        let block = func.get_block_mut(block_id).ok_or_else(|| {
            format!(
                "[freeze:contract][ssa/phi_input/missing_phi_block] fn={} block={:?} context={}",
                fn_name, block_id, context
            )
        })?;
        let Some(MirInstruction::Phi { inputs, .. }) = block.instructions.get_mut(inst_idx) else {
            return Err(format!(
                "[freeze:contract][ssa/phi_input/missing_phi_inst] fn={} block={:?} inst_idx={} context={}",
                fn_name, block_id, inst_idx, context
            ));
        };
        let Some((_, slot)) = inputs.get_mut(input_idx) else {
            return Err(format!(
                "[freeze:contract][ssa/phi_input/missing_phi_input] fn={} block={:?} inst_idx={} input_idx={} context={}",
                fn_name, block_id, inst_idx, input_idx, context
            ));
        };
        *slot = materialized;
        changed += 1;
    }

    validate(func)?;
    Ok(changed)
}

fn prune_unused_phi_instructions(func: &mut MirFunction, preserved: &[(BasicBlockId, MirInstruction)]) -> usize {
    let mut used = HashSet::new();
    for block in func.blocks.values() {
        for inst in block.all_instructions() {
            for value in inst.used_values() {
                used.insert(value);
            }
        }
    }

    let mut changed = 0usize;
    for block in func.blocks.values_mut() {
        let mut remove_indices = Vec::new();
        for (idx, inst) in block.instructions.iter().enumerate() {
            let MirInstruction::Phi { dst, .. } = inst else {
                continue;
            };
            if !used.contains(dst) && !preserved.iter().any(|(id, row)| *id == block.id && row == inst) {
                remove_indices.push(idx);
            }
        }

        for idx in remove_indices.into_iter().rev() {
            block.instructions.remove(idx);
            if idx < block.instruction_spans.len() {
                block.instruction_spans.remove(idx);
            }
            changed += 1;
        }
    }
    changed
}

pub(super) fn complete_missing_self_carried_phi_inputs_with_analysis(
    func: &mut MirFunction,
    analysis: &PhiInputMaterializationAnalysis,
) -> usize {
    let preds = &analysis.predecessors;
    let reachable = &analysis.reachable;
    let def_blocks = &analysis.def_blocks;
    let dominators = &analysis.dominators;

    let mut additions = Vec::new();
    for (block_id, block) in &func.blocks {
        if !reachable.contains(block_id) {
            continue;
        }
        let Some(expected_preds) = preds.get(block_id) else {
            continue;
        };

        for (inst_idx, inst) in block.instructions.iter().enumerate() {
            let MirInstruction::Phi { dst, inputs, .. } = inst else {
                continue;
            };
            let input_preds: HashSet<BasicBlockId> = inputs.iter().map(|(pred, _)| *pred).collect();

            for pred in expected_preds {
                if !reachable.contains(pred) || input_preds.contains(pred) {
                    continue;
                }
                // A missing input can be completed as "unchanged on this edge"
                // only when the PHI definition block dominates that predecessor.
                // This covers loop-invariant / unchanged-carrier backedges while
                // avoiding fabricated values for unrelated merge predecessors.
                if dominators.dominates(*block_id, *pred) {
                    additions.push((*block_id, inst_idx, *pred, *dst));
                    continue;
                }

                let mut dominating_inputs = inputs
                    .iter()
                    .filter_map(|(_, incoming)| {
                        let def_bb = def_blocks.get(incoming).copied()?;
                        dominators.dominates(def_bb, *pred).then_some(*incoming)
                    })
                    .collect::<Vec<_>>();
                dominating_inputs.sort_by_key(|value| value.0);
                dominating_inputs.dedup();
                if dominating_inputs.len() == 1 {
                    additions.push((*block_id, inst_idx, *pred, dominating_inputs[0]));
                }
            }
        }
    }

    let changed = additions.len();
    for (block_id, inst_idx, pred, dst) in additions {
        let Some(block) = func.get_block_mut(block_id) else {
            continue;
        };
        let Some(MirInstruction::Phi { inputs, .. }) = block.instructions.get_mut(inst_idx) else {
            continue;
        };
        if !inputs
            .iter()
            .any(|(existing_pred, _)| *existing_pred == pred)
        {
            inputs.push((pred, dst));
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::super::test_support::test_signature;
    use super::materialize_with_preserved_phis;
    use crate::mir::{BasicBlock, BasicBlockId, ConstValue, MirFunction, MirInstruction, MirType};

    fn phi_repair_fixture() -> (MirFunction, (BasicBlockId, MirInstruction)) {
        let entry = BasicBlockId::new(0);
        let merge = BasicBlockId::new(1);
        let mut function = MirFunction::new(test_signature("source_phi_repair"), entry);
        let seed = function.next_value_id();
        let source_dst = function.next_value_id();
        let synthetic_dst = function.next_value_id();
        let entry_block = function.get_block_mut(entry).unwrap();
        entry_block.add_instruction(MirInstruction::Const {
            dst: seed,
            value: ConstValue::Integer(1),
        });
        entry_block.set_terminator(MirInstruction::Jump {
            target: merge,
            edge_args: None,
        });

        let source_phi = MirInstruction::Phi {
            dst: source_dst,
            inputs: vec![(entry, seed)],
            type_hint: None,
        };
        let mut merge_block = BasicBlock::new(merge);
        merge_block.add_instruction(source_phi.clone());
        merge_block.add_instruction(MirInstruction::Phi {
            dst: synthetic_dst,
            inputs: vec![(entry, seed)],
            type_hint: None,
        });
        merge_block.set_terminator(MirInstruction::Return { value: None });
        function.add_block(merge_block);
        (function, (merge, source_phi))
    }

    #[test]
    fn repair_keeps_exactly_one_unused_source_phi_and_prunes_the_synthetic_phi() {
        let (mut function, (block, source_phi)) = phi_repair_fixture();
        let preserved = [(block, source_phi.clone())];

        let changed = materialize_with_preserved_phis(&mut function, "test", &preserved).unwrap();

        assert_eq!(changed, 1);
        assert_eq!(
            function.get_block(block).unwrap().instructions,
            vec![source_phi]
        );
    }

    #[test]
    fn repair_rejects_missing_or_changed_source_phi() {
        let (function, (block, source_phi)) = phi_repair_fixture();
        let preserved = [(block, source_phi)];

        let mut missing = function.clone();
        let merge = missing.get_block_mut(block).unwrap();
        merge.instructions.remove(0);
        merge.instruction_spans.remove(0);
        let error = materialize_with_preserved_phis(&mut missing, "missing", &preserved).unwrap_err();
        assert!(error.contains("[ssa/phi_input/source-phi-drift]"));

        let mut changed = function;
        let MirInstruction::Phi { type_hint, .. } =
            &mut changed.get_block_mut(block).unwrap().instructions[0]
        else {
            panic!("expected the original source PHI");
        };
        *type_hint = Some(MirType::Integer);
        let error = materialize_with_preserved_phis(&mut changed, "changed", &preserved).unwrap_err();
        assert!(error.contains("[ssa/phi_input/source-phi-drift]"));
    }
}
