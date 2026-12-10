use crate::ast::Span;
use crate::mir::{
    BasicBlockId, CompareOp, MirFunction, MirInstruction, MirType, SpannedInstruction, ValueId,
};

/// Shared packet/prepared block append. Callers own permission, sealing and CFG
/// bookkeeping; no source or route is selected at this boundary.
pub(in crate::mir) fn append_instruction_core(
    function: &mut MirFunction,
    block_id: BasicBlockId,
    instruction: MirInstruction,
    span: Option<crate::ast::Span>,
) -> Result<(), String> {
    let block = function
        .get_block_mut(block_id)
        .ok_or_else(|| format!("Basic block {} does not exist", block_id))?;
    match span {
        Some(span) => block.add_instruction_with_span(instruction, span),
        None => block.set_terminator(instruction),
    }
    Ok(())
}

/// Emit a MIR Compare instruction into the current block (function-level SSOT helper)
pub fn emit_compare_func(
    f: &mut MirFunction,
    cur_bb: BasicBlockId,
    dst: ValueId,
    op: CompareOp,
    lhs: ValueId,
    rhs: ValueId,
) {
    if let Some(bb) = f.get_block_mut(cur_bb) {
        bb.add_instruction(MirInstruction::Compare { dst, op, lhs, rhs });
    }
}

/// Insert a PHI instruction at block head (after existing PHIs) with normalized inputs order.
/// Allows passing a span to retain source mapping when available.
pub fn insert_phi_at_head_spanned(
    f: &mut MirFunction,
    bb_id: BasicBlockId,
    dst: ValueId,
    inputs: Vec<(BasicBlockId, ValueId)>,
    span: Span,
) -> Result<(), String> {
    insert_phi_at_head_spanned_with_type_hint(f, bb_id, dst, inputs, None, span)
}

/// Insert a PHI instruction at block head with an optional type hint.
pub fn insert_phi_at_head_spanned_with_type_hint(
    f: &mut MirFunction,
    bb_id: BasicBlockId,
    dst: ValueId,
    mut inputs: Vec<(BasicBlockId, ValueId)>,
    type_hint: Option<MirType>,
    span: Span,
) -> Result<(), String> {
    inputs.sort_by_key(|(bb, _)| bb.0);
    let fn_name = f.signature.name.clone();
    let bb = f.get_block_mut(bb_id).ok_or_else(|| {
        format!(
            "[freeze:contract][cf_common/phi_block_missing] fn={} bb_id={:?} dst={:?}",
            fn_name, bb_id, dst
        )
    })?;
    bb.insert_spanned_after_phis(SpannedInstruction {
        inst: MirInstruction::Phi {
            dst,
            inputs,
            type_hint,
        },
        span,
    });
    Ok(())
}
