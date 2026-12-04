//! Value-operand substitution only; CFG/PHI predecessor decisions stay in flow.
use crate::mir::{BasicBlock, MirFunction, MirInstruction, ValueId};

pub(super) fn rewrite_value_uses_in_function(
    function: &mut MirFunction,
    from: ValueId,
    to: ValueId,
) {
    for block in function.blocks.values_mut() {
        rewrite_value_uses_in_block(block, from, to);
    }
}

pub(super) fn rewrite_value_uses_in_block(block: &mut BasicBlock, from: ValueId, to: ValueId) {
    for instruction in &mut block.instructions {
        rewrite_value_uses_in_instruction(instruction, from, to);
    }
    if let Some(terminator) = &mut block.terminator {
        rewrite_value_uses_in_instruction(terminator, from, to);
    }
    if let Some(return_env) = &mut block.return_env {
        for value in return_env {
            rewrite_value_use(value, from, to);
        }
    }
}

fn rewrite_value_uses_in_instruction(instruction: &mut MirInstruction, from: ValueId, to: ValueId) {
    instruction.rewrite_value_uses(|value| rewrite_value_use(value, from, to));
}

fn rewrite_value_use(value: &mut ValueId, from: ValueId, to: ValueId) {
    if *value == from {
        *value = to;
    }
}

#[cfg(test)]
#[path = "value_uses_tests.rs"]
mod tests;
