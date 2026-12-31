//! Source-to-selected-consumer dependency; ordinary package install stays stopped.
use super::*;
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
use crate::mir::{MirInstruction, MirModule, ValueId};

pub(super) fn follow_jumps(
    function: &crate::mir::MirFunction,
    mut id: crate::mir::BasicBlockId,
) -> crate::mir::BasicBlockId {
    for _ in 0..=function.blocks.len() {
        match function.blocks[&id].terminator.as_ref() {
            Some(MirInstruction::Jump { target, .. }) => id = *target,
            _ => return id,
        }
    }
    panic!("cyclic source cleanup");
}

/// Walk one cleanup path from `head` following Jumps and Invoke normal
/// landings until a `Return`/`ReturnFault` exit, collecting every
/// `HomeRelease` operand in path order.
pub(super) fn cleanup_path_releases(
    function: &crate::mir::MirFunction,
    mut head: crate::mir::BasicBlockId,
) -> Vec<ValueId> {
    let mut released = Vec::new();
    for _ in 0..=function.blocks.len() {
        let block = &function.blocks[&head];
        let mut next = None;
        for instruction in block.all_instructions() {
            match instruction {
                MirInstruction::Jump { target, .. } => next = Some(*target),
                MirInstruction::Invoke {
                    operation,
                    normal_landing,
                    ..
                } => {
                    if let InvokeOperation::HomeRelease { value, .. } = operation {
                        released.push(*value);
                    }
                    next = Some(*normal_landing);
                }
                MirInstruction::Return { .. } | MirInstruction::ReturnFault { .. } => {
                    next = None;
                    break;
                }
                _ => {}
            }
        }
        match next {
            Some(target) => head = target,
            None => return released,
        }
    }
    panic!("cyclic source cleanup");
}

#[path = "direct_object_return_physical_tests.rs"]
mod object_return;
