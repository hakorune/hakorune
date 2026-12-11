//! Return instruction emission.

use crate::ast::ASTNode;
use crate::mir::builder::control_flow::plan::facts::match_return_facts::check_match_return_source;
use crate::mir::{MirBuilder, MirInstruction, ValueId};

pub(in crate::mir::builder) fn check_match_return_before_value(value: &ASTNode) -> Result<(), String> {
    check_match_return_source(value, hakorune_runtime::config::env::joinir_dev::strict_enabled())
        .map_err(|freeze| freeze.to_string())
}

/// Emit the final return instruction from an already-evaluated value.
///
/// This is the shared shell used by ordinary lowering and fastmem lowering.
pub(in crate::mir::builder) fn emit_return_from_value(
    builder: &mut MirBuilder,
    return_value: ValueId,
) -> Result<ValueId, String> {
    builder.emit_instruction(MirInstruction::Return {
        value: Some(return_value),
    })?;
    Ok(return_value)
}

/// Lower the exact `return;` source shape.
///
/// Value-bearing Return is owned by `drive_value_return_statement_v1`.
pub(in crate::mir::builder) fn build_void_return_statement(
    builder: &mut MirBuilder,
) -> Result<ValueId, String> {
    let return_value = crate::mir::builder::emission::constant::emit_void(builder)?;
    emit_return_from_value(builder, return_value)
}
