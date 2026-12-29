//! Exact physical Phi closure shared by both Loop entry forms.
//! The caller owns the original source producers and edge permissions.
use super::loop_cond_after_role::freeze;
use crate::mir::{BasicBlockId, ValueId, MirInstruction, MirFunction};
use crate::mir::{function::cfg::terminator_edges, value_origin::instruction_value_definitions};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::mir::builder) type LoopPhiInputRowsV2 = Vec<(BasicBlockId, ValueId, Vec<(BasicBlockId, ValueId)>)>;
pub(in crate::mir) fn capture_exact_loop_phis_v2(
    function: &MirFunction,
    required_prefixes: &[BasicBlockId],
    rows: &[(BasicBlockId, ValueId, Vec<(BasicBlockId, ValueId)>)],
) -> Result<BTreeMap<BasicBlockId, Box<[MirInstruction]>>, String> {
    let mut definitions = BTreeMap::new();
    for (_, dst, _) in rows {
        if definitions.insert(*dst, None).is_some() {
            return Err(freeze("plan-destination-duplicate"));
        }
    }
    let mut expected: BTreeMap<_, Vec<_>> = required_prefixes.iter().map(|block| (*block, Vec::new())).collect();
    let mut predecessors: BTreeMap<_, Vec<_>> = rows.iter().map(|(block, _, _)| (*block, Vec::new())).collect();
    for (value, (block, _), instruction) in instruction_value_definitions(function, true) {
        if let Some(found) = definitions.get_mut(&value) {
            if found.replace((block, instruction)).is_some() {
                return Err(freeze("phi-definition-cardinality"));
            }
        }
    }
    for (source, target) in terminator_edges(function) {
        if let Some(incoming) = predecessors.get_mut(&target) {
            incoming.push(source);
        }
    }
    for (phi_block, phi_dst, phi_inputs) in rows {
        if phi_inputs.is_empty() { return Err(freeze("plan-input-missing")); }
        if function.get_block(*phi_block).is_none() { return Err(freeze("block-missing")); }
        let (block, row) = definitions[phi_dst].ok_or_else(|| freeze("phi-definition-cardinality"))?;
        if block != *phi_block || function.params.contains(phi_dst) {
            return Err(freeze("phi-definition-cardinality"));
        }
        if !matches!(row, MirInstruction::Phi { dst, inputs, .. } if *dst == *phi_dst && inputs == phi_inputs) {
            return Err(freeze("plan-phi-drift"));
        }
        let mut incoming = BTreeSet::new();
        if phi_inputs.iter().any(|(pred, _)| !incoming.insert(*pred)) { return Err(freeze("duplicate-predecessor")); }
        if !incoming.iter().eq(predecessors[phi_block].iter()) { return Err(freeze("predecessor-coverage")); }
        expected.entry(*phi_block).or_default().push(row.clone());
    }
    let mut loop_phis = BTreeMap::new();
    for (block, rows) in expected {
        let body = function.get_block(block).ok_or_else(|| freeze("block-missing"))?;
        let prefix: Vec<_> = body.instructions.iter().take_while(|row| matches!(row, MirInstruction::Phi { .. })).cloned().collect();
        if prefix != rows { return Err(freeze("phi-prefix-drift")); }
        loop_phis.insert(block, rows.into_boxed_slice());
    }
    Ok(loop_phis)
}
