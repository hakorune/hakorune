//! FL-1 (decision 2026-12-15): no EXE route computes with a Float value yet.
//! The mixed numeric rule (Float arithmetic, IEEE division, fmod, exact
//! Integer-Float ordering) is FL-2. Until then a finished module with an
//! operation that computes with a Float operand is refused before any
//! physical output, object or EXE; the MIR dump keeps its current answer.
//! A Float value that is only carried (an Array payload kept as its exact
//! bits) is not refused here. This is an execution capability, not the
//! language's TypeError.
use crate::mir::{MirModule, MirType};

pub(crate) const FLOAT_EXECUTION_UNSUPPORTED_TAG: &str =
    "[freeze:contract][float-execution/unsupported]";

/// The first operation, in function, block and instruction order, that
/// computes with an operand whose type fact is Float: a binary, compare or
/// unary operation. Operand facts decide, not the result's: an
/// Integer-typed Div of a Float divisor is refused.
pub(crate) fn enforce_float_execution_supported_v1(module: &MirModule) -> Result<(), String> {
    for (name, function) in &module.functions {
        let types = &function.metadata.value_types;
        for (block, body) in &function.blocks {
            for (index, instruction) in body.all_instructions().enumerate() {
                let Some((operator, operands)) = float_operation_v1(instruction) else {
                    continue;
                };
                if !operands.iter().any(|value| types.get(value) == Some(&MirType::Float)) {
                    continue;
                }
                let kinds = operands
                    .iter()
                    .map(|value| types.get(value).map_or_else(|| "Unknown".to_owned(), |ty| format!("{ty:?}")))
                    .collect::<Vec<_>>()
                    .join(",");
                return Err(format!(
                    "{FLOAT_EXECUTION_UNSUPPORTED_TAG} function={name} block={block:?} instruction_index={index} operator={operator} operands=[{kinds}]"
                ));
            }
        }
    }
    Ok(())
}

/// The numeric operations a Float operand changes: their operator and their
/// operands in order. Every other instruction only carries a value.
fn float_operation_v1(instruction: &crate::mir::MirInstruction) -> Option<(String, Vec<crate::mir::ValueId>)> {
    use crate::mir::MirInstruction as I;
    match instruction {
        I::BinOp { op, lhs, rhs, .. } => Some((format!("{op:?}"), vec![*lhs, *rhs])),
        I::Compare { op, lhs, rhs, .. } => Some((format!("{op:?}"), vec![*lhs, *rhs])),
        I::UnaryOp { op, operand, .. } => Some((format!("{op:?}"), vec![*operand])),
        _ => None,
    }
}

#[cfg(test)]
#[path = "float_execution_capability_tests.rs"]
mod tests;
