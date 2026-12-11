use crate::mir::builder::MirBuilder;
use crate::mir::MirInstruction;

/// BlockScheduleBox — manage physical insertion points within a block.
/// Contract: PHI group → materialize group (Copy/Id) → body (Call etc.)
pub struct BlockScheduleBox;

impl BlockScheduleBox {

    /// Dev-only: verify simple block order invariants.
    /// - PHI group must be at the block head (no PHI after first non-PHI)
    /// - If a Copy immediately precedes a Call-like instruction, prefer that Copy's src
    ///   to be the previously materialized after-PHIs id (best-effort warning only).
    pub fn verify_order(builder: &mut MirBuilder) {
        if !crate::config::env::builder_block_schedule_verify() {
            return;
        }
        let (f_opt, bb_opt) = (
            builder.function_state.current_function.as_ref(),
            builder.function_state.current_block,
        );
        let (Some(fun), Some(bb_id)) = (f_opt, bb_opt) else {
            return;
        };
        let Some(bb) = fun.get_block(bb_id) else {
            return;
        };

        // 1) PHI group must be at head
        let mut seen_non_phi = false;
        for (idx, inst) in bb.instructions.iter().enumerate() {
            match inst {
                MirInstruction::Phi { .. } => {
                    if seen_non_phi {
                        if crate::config::env::builder_schedule_trace() {
                            let ring0 = hakorune_runtime::runtime::get_global_ring0();
                            ring0.log.warn(&format!("[block-schedule][verify] WARN: PHI found after non-PHI at bb={:?} idx={}", bb_id, idx));
                        }
                    }
                }
                _ => {
                    seen_non_phi = true;
                }
            }
        }
    }
}
