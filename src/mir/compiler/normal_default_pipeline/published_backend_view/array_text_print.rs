//! StaticV2 prints an Array element as an integer. An App Main that holds Text
//! in an Array and prints an element would print the handle number: refuse it.

use crate::mir::{Callee, MirInstruction, MirModule, MirType, ValueId};
use std::collections::BTreeSet;

pub(super) fn refuse_printed_text_element_v1(module: &MirModule) -> Result<(), String> {
    let mut text_written = false;
    let mut element_printed = false;
    for function in module.functions.values() {
        let mut elements = BTreeSet::<ValueId>::new();
        let instructions = || function.block_ids().into_iter()
            .flat_map(|id| function.blocks[&id].all_instructions());
        for instruction in instructions() {
            match instruction {
                MirInstruction::ArrayRead {
                    dst: Some(dst),
                    operation: crate::mir::instruction::ArrayReadOperationV1::Element { .. }, ..
                } => { elements.insert(*dst); }
                MirInstruction::Copy { dst, src } if elements.contains(src) => {
                    elements.insert(*dst);
                }
                MirInstruction::ArrayElementWrite { value, .. } => {
                    text_written |= match function.metadata.value_types.get(value) {
                        Some(MirType::String) => true,
                        Some(MirType::Box(name)) => name == "StringBox",
                        _ => false,
                    };
                }
                MirInstruction::Call(call) => {
                    element_printed |= matches!(&call.callee, Callee::Global(target)
                        if super::is_builtin_print_target(target))
                        && call.args.iter().any(|arg| elements.contains(arg));
                }
                _ => {}
            }
        }
    }
    if text_written && element_printed {
        return Err("[freeze:contract][array-append/value-source] App Main prints an element of \
            an Array that holds Text, which only the lifecycle path can display".into());
    }
    Ok(())
}
