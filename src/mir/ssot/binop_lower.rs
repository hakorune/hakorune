use crate::mir::{BasicBlockId, BinaryOp, MirFunction, MirInstruction, ValueId};

/// Observe the same append without changing placement or allocation policy.
/// An absent target block retains the existing no-append behavior. This
/// observation is not source evidence or permission to use an operand.
pub fn emit_binop_to_dst_recorded(
    f: &mut MirFunction,
    cur_bb: BasicBlockId,
    dst: ValueId,
    op: BinaryOp,
    lhs: ValueId,
    rhs: ValueId,
) -> Option<(BasicBlockId, MirInstruction)> {
    if let Some(bb) = f.get_block_mut(cur_bb) {
        let instruction = MirInstruction::BinOp { dst, op, lhs, rhs };
        bb.add_instruction(instruction.clone());
        Some((cur_bb, instruction))
    } else {
        None
    }
}
