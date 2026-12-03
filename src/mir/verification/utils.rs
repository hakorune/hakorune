use crate::mir::{BasicBlockId, ValueId};
use std::collections::HashSet;

/// Prove the exact integer operand at a use through unique ordered Copy defs.
/// The same check serves source append correspondence and finished MIR.
pub(in crate::mir) fn exact_integer_operand_origin(
    function: &super::geometry::FunctionVerificationGeometry<'_>,
    value: ValueId,
    use_site: &(BasicBlockId, crate::mir::MirInstruction),
    expected: i64,
) -> Option<(BasicBlockId, crate::mir::MirInstruction)> {
    let (use_block, use_index) = {
        let body = function.blocks.get(&use_site.0)?;
        let index =
            unique_instruction_position(body.all_instructions(), &use_site.1, || (), || ()).ok()?;
        (use_site.0, index)
    };
    exact_integer_operand_chain_at(function, value, use_block, use_index, expected)?
        .last()
        .cloned()
}

/// Query exact row identity and order; callers retain their domain-specific refusals.
pub(in crate::mir) fn unique_instruction_position<'a, E>(
    rows: impl Iterator<Item = &'a crate::mir::MirInstruction>,
    instruction: &crate::mir::MirInstruction,
    missing: impl FnOnce() -> E,
    duplicate: impl FnOnce() -> E,
) -> Result<usize, E> {
    let mut positions = rows.enumerate().filter(|(_, row)| *row == instruction);
    let (index, _) = positions.next().ok_or_else(missing)?;
    if positions.next().is_some() {
        return Err(duplicate());
    }
    Ok(index)
}

/// One complete Copy chain, checked before a writer emits any correspondence.
/// Generic origin traversal owns the path; this domain proves order and Const.
pub(in crate::mir) fn exact_integer_operand_chain_at(
    function: &super::geometry::FunctionVerificationGeometry<'_>,
    value: ValueId,
    mut use_block: BasicBlockId,
    mut use_index: usize,
    expected: i64,
) -> Option<Vec<(BasicBlockId, crate::mir::MirInstruction)>> {
    use crate::mir::{ConstValue, MirInstruction};
    let definitions = function.definitions();
    let (root, path) = crate::mir::value_origin::trace_value_origin(function, &definitions, value);
    let mut seen = HashSet::new();
    let mut chain = Vec::new();
    for (offset, value) in path.iter().copied().enumerate() {
        if function.ambiguous(value) || !seen.insert(value) {
            return None;
        }
        let (block, index, definition) = function.definition(value)?;
        if block == use_block {
            if index >= use_index {
                return None;
            }
        } else {
            let tree = function.dominators();
            if !tree.is_reachable(block)
                || !tree.is_reachable(use_block)
                || !tree.dominates(block, use_block)
            {
                return None;
            }
        }
        chain.push((block, definition.clone()));
        match definition {
            MirInstruction::Const {
                value: ConstValue::Integer(actual),
                ..
            } if *actual == expected && root == value && offset + 1 == path.len() => {
                return Some(chain)
            }
            MirInstruction::Copy { src, .. } if path.get(offset + 1) == Some(src) => {
                use_block = block;
                use_index = index;
            }
            _ => return None,
        }
    }
    None
}
