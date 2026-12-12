//! Emit checked branches and jumps through the active function CFG.

use crate::mir::builder::MirBuilder;
use crate::mir::{BasicBlockId, EdgeArgs, MirInstruction, ValueId};

pub(in crate::mir::builder) fn branch_terminator(
    condition: ValueId,
    targets: (BasicBlockId, BasicBlockId),
    args: (Option<EdgeArgs>, Option<EdgeArgs>),
) -> MirInstruction {
    MirInstruction::Branch {
        condition,
        then_bb: targets.0,
        else_bb: targets.1,
        then_edge_args: args.0,
        else_edge_args: args.1,
    }
}

pub(in crate::mir::builder) fn emit_conditional(
    builder: &mut MirBuilder,
    source: BasicBlockId,
    condition: ValueId,
    targets: (BasicBlockId, BasicBlockId),
    args: (Option<EdgeArgs>, Option<EdgeArgs>),
) -> Result<(), String> {
    builder.ensure_block_exists(targets.0)?;
    builder.ensure_block_exists(targets.1)?;
    let function = builder
        .function_state
        .current_function
        .as_mut()
        .expect("target blocks have a function");
    builder
        .function_state
        .canonical_control
        .borrow()
        .cfg
        .emit_branch_with_edge_args(function, source, condition, targets, args)
        .map_err(|error| error.to_string())
}

#[inline]
pub fn emit_jump(b: &mut MirBuilder, target: BasicBlockId) -> Result<(), String> {
    if let (Some(cur_bb), true) = (
        b.function_state.current_block,
        b.function_state.current_function.is_some(),
    ) {
        b.ensure_block_exists(target)?;
        let function = b
            .function_state
            .current_function
            .as_mut()
            .expect("function checked");
        b.function_state
            .canonical_control
            .borrow()
            .cfg
            .emit_jump(function, cur_bb, target)
            .map_err(|error| error.to_string())
    } else {
        b.emit_instruction(MirInstruction::Jump {
            target,
            edge_args: None,
        })
    }
}
