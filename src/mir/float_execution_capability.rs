//! FL-1 (decision 2026-12-15): no EXE route computes with a Float value yet.
//! The mixed numeric rule (Float arithmetic, IEEE division, fmod, exact
//! Integer-Float ordering) is FL-2. Until then a finished module with an
//! operation that computes with a Float operand is refused before any
//! physical output, object or EXE; the MIR dump keeps its current answer.
//! A Float value that is only carried (an Array payload kept as its exact
//! bits) is not refused here. This is an execution capability, not the
//! language's TypeError.
//!
//! The same gate refuses a truth test (a `Branch` condition or a `Not`
//! operand) of a value statically typed Float, String, null, Array or Box:
//! the older lowering hands it on unchanged and the backend would only test
//! its bits for zero. Bool, Integer and untyped values are not refused.
use crate::mir::{MirModule, MirType};

pub(crate) const FLOAT_EXECUTION_UNSUPPORTED_TAG: &str =
    "[freeze:contract][float-execution/unsupported]";
pub(crate) const CONDITION_TRUTH_UNSUPPORTED_TAG: &str =
    "[freeze:contract][condition-truth/unsupported]";

/// The first operation, in function, block and instruction order, that
/// computes with an operand whose type fact is Float: a binary, compare or
/// unary operation. Operand facts decide, not the result's: an
/// Integer-typed Div of a Float divisor is refused.
pub(crate) fn enforce_float_execution_supported_v1(module: &MirModule) -> Result<(), String> {
    for (name, function) in &module.functions {
        let types = &function.metadata.value_types;
        for (block, body) in &function.blocks {
            for (index, instruction) in body.all_instructions().enumerate() {
                if let Some((tag, ty)) = truth_refusal_v1(instruction, types) {
                    return Err(format!(
                        "{tag} function={name} block={block:?} instruction_index={index} condition={ty:?}"
                    ));
                }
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

/// The refusal of a truth test whose operand has a static type the older
/// lowering cannot read. No truth rule is decided here.
fn truth_refusal_v1<'a>(
    instruction: &crate::mir::MirInstruction,
    types: &'a std::collections::BTreeMap<crate::mir::ValueId, MirType>,
) -> Option<(&'static str, &'a MirType)> {
    use crate::mir::{MirInstruction as I, UnaryOp};
    let condition = match instruction {
        I::Branch { condition, .. } => condition,
        I::UnaryOp { op: UnaryOp::Not, operand, .. } => operand,
        _ => return None,
    };
    let ty = types.get(condition)?;
    match ty {
        MirType::Float => Some((FLOAT_EXECUTION_UNSUPPORTED_TAG, ty)),
        MirType::String | MirType::Void | MirType::Array(_) | MirType::Box(_) =>
            Some((CONDITION_TRUTH_UNSUPPORTED_TAG, ty)),
        _ => None,
    }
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
