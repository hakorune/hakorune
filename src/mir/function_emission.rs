//! FunctionEmissionBox — MirFunction 直編集時の発行ヘルパ（仕様不変・dev補助）
//!
//! MirBuilder 経由ではなく MirFunction/BasicBlock を直接編集する箇所（dev 補助）向けに、
//! よく使う Const/Return/Jump の発行を薄い関数で提供する。

use crate::mir::{BasicBlockId, MirFunction, MirInstruction};

#[inline]
pub fn emit_jump(f: &mut MirFunction, bb: BasicBlockId, target: BasicBlockId) {
    if let Some(block) = f.get_block_mut(bb) {
        block.add_instruction(MirInstruction::Jump {
            target,
            edge_args: None,
        });
    }
}
