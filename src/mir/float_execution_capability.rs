//! FL-1 (decision 2026-12-15): no EXE route keeps a Float value yet. The
//! mixed numeric rule (Float arithmetic, IEEE division, fmod, exact
//! Integer-Float ordering) is FL-2. Until then a finished module whose
//! instructions read or compute a Float value is refused before any physical
//! output, object or EXE; the MIR dump keeps its current answer. This is an
//! execution capability, not the language's TypeError.
use crate::mir::{MirModule, MirType};

pub(crate) const FLOAT_EXECUTION_UNSUPPORTED_TAG: &str =
    "[freeze:contract][float-execution/unsupported]";

/// The first instruction, in function, block and instruction order, that
/// reads a value with the Float type fact, or computes a Float result from
/// operands. The operand facts are read as well as the result's: an
/// Integer-typed Div of a Float divisor is refused. A Float constant alone
/// computes nothing; the instruction that reads it is the refused site.
pub(crate) fn enforce_float_execution_supported_v1(module: &MirModule) -> Result<(), String> {
    for (name, function) in &module.functions {
        let types = &function.metadata.value_types;
        let is_float = |value: &crate::mir::ValueId| types.get(value) == Some(&MirType::Float);
        for (block, body) in &function.blocks {
            for (index, instruction) in body.all_instructions().enumerate() {
                let operands = instruction.used_values();
                let computes_float = !operands.is_empty() && instruction.dst_value().as_ref().is_some_and(is_float);
                if !operands.iter().any(is_float) && !computes_float {
                    continue;
                }
                let kinds = operands
                    .iter()
                    .map(|value| types.get(value).map_or_else(|| "Unknown".to_owned(), |ty| format!("{ty:?}")))
                    .collect::<Vec<_>>()
                    .join(",");
                return Err(format!(
                    "{FLOAT_EXECUTION_UNSUPPORTED_TAG} function={name} block={block:?} instruction_index={index} operator={} operands=[{kinds}]",
                    operator_label_v1(instruction)
                ));
            }
        }
    }
    Ok(())
}

/// The instruction's operator for the diagnostic: the binary, compare or
/// unary operator when it has one, else the instruction's own kind.
fn operator_label_v1(instruction: &crate::mir::MirInstruction) -> String {
    use crate::mir::MirInstruction as I;
    match instruction {
        I::BinOp { op, .. } => format!("{op:?}"),
        I::Compare { op, .. } => format!("{op:?}"),
        I::UnaryOp { op, .. } => format!("{op:?}"),
        other => {
            let text = format!("{other:?}");
            text.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("instruction").to_owned()
        }
    }
}

#[cfg(test)]
#[path = "float_execution_capability_tests.rs"]
mod tests;
