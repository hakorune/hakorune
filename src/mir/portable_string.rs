//! Logical, source-free entry contract for the executable public transport.
use super::instruction::{
    FaultFrameMode, InvokeNormalResultKind, InvokeOperation, StringInvokeOperand,
    StringInvokeOperation,
};
use super::value_origin::{indexed_value_definitions, ValueOriginQueryContext};
use super::{ConstValue, MirFunction, MirInstruction, MirType, ValueId};

pub(crate) fn root(module: &super::MirModule) -> Option<&MirFunction> {
    if module.functions.len() != 1 || !module.canonical_callable_definitions.is_empty() {
        return None;
    }
    module
        .functions
        .get("main")
        .filter(|function| supports(function))
}

pub(crate) fn supports(function: &MirFunction) -> bool {
    function.params.is_empty()
        && function.signature.params.is_empty()
        && function.signature.return_type == MirType::Integer
        && function.metadata.declared_param_decls.is_empty()
        && function.metadata.declared_return_type_name.is_none()
        && function
            .metadata
            .exact_numeric_runtime_check_contracts
            .is_empty()
        && function.blocks.values().any(|block| {
            matches!(
                block.terminator,
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::String(_) | InvokeOperation::PluginInvoke(_),
                    ..
                })
            )
        })
        && function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .all(supported_row)
}

fn supported_row(row: &MirInstruction) -> bool {
    use MirInstruction as I;
    use StringInvokeOperand as Value;
    use StringInvokeOperation as Op;
    let supported_operand = |value: &Value| {
        matches!(
            value,
            Value::StaticText { .. } | Value::NormalInteger(_) | Value::OwnedString(_)
        )
    };
    match row {
        I::Invoke {
            operation: InvokeOperation::String(op),
            ..
        } => match op {
            Op::Add { left, right } => supported_operand(left) && supported_operand(right),
            Op::Print { value } => supported_operand(value),
            Op::End { .. } => true,
            _ => false,
        },
        I::Invoke { operation: InvokeOperation::PluginInvoke(call), .. } => {
            call.has_checked_signature()
        }
        I::Const {
            value: ConstValue::Integer(_) | ConstValue::Bool(_),
            ..
        }
        | I::Copy { .. }
        | I::FaultFrameEnter {
            mode: FaultFrameMode::RootOwned,
            ..
        }
        | I::InvokeNormalResult { .. }
        | I::Jump {
            edge_args: None, ..
        }
        | I::Return { value: Some(_) }
        | I::ReturnFault { .. } => true,
        _ => false,
    }
}

/// Check the scalar operands against actual definitions. A value-type hint
/// can corroborate a definition but cannot make a Boolean read an Integer.
pub(crate) fn verify_scalar_operands(function: &MirFunction) -> Result<(), String> {
    let (definitions, conflicts) = indexed_value_definitions(function);
    if !conflicts.is_empty() {
        return Err("[freeze:contract][public-string/duplicate-definition]".into());
    }
    for (value, ty) in &function.metadata.value_types {
        let MirType::Box(name) = ty else { continue };
        let projection = definitions
            .get(value)
            .and_then(|&(block, index)| function.get_block(block)?.instructions.get(index));
        let birth = match projection {
            Some(MirInstruction::InvokeNormalResult { invoke_block, .. }) => function
                .get_block(*invoke_block)
                .and_then(|body| body.terminator.as_ref()),
            _ => None,
        };
        if !matches!(birth, Some(MirInstruction::Invoke {
            operation: InvokeOperation::PluginInvoke(call), ..
        }) if call.declaration.role == crate::box_callable::BoxCallableRole::Birth
            && &call.declaration.box_name == name)
        {
            return Err("[freeze:contract][public-seed/plugin-handle-type]".into());
        }
    }
    let mut origins = ValueOriginQueryContext::new(function, &definitions);
    let mut is_integer = |id: ValueId| {
        let origin = origins.origin(id);
        let Some(&(block, index)) = definitions.get(&origin) else {
            return false;
        };
        match function.get_block(block).and_then(|body| body.instructions.get(index)) {
            Some(MirInstruction::Const {
                value: ConstValue::Integer(_),
                ..
            }) => true,
            Some(MirInstruction::InvokeNormalResult { invoke_block, .. }) => matches!(
                function.get_block(*invoke_block).and_then(|body| body.terminator.as_ref()),
                Some(MirInstruction::Invoke {
                    operation: op @ InvokeOperation::PluginInvoke(_),
                    normal_landing,
                    ..
                }) if *normal_landing == block
                    && op.normal_result_kind() == Some(InvokeNormalResultKind::I64)
            ),
            _ => false,
        }
    };
    for row in function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
    {
        if let MirInstruction::Invoke {
            operation: InvokeOperation::String(op),
            ..
        } = row
        {
            for operand in op.operands() {
                if let StringInvokeOperand::NormalInteger(id) = operand {
                    if !is_integer(*id) {
                        return Err("[freeze:contract][public-string/integer-operand]".into());
                    }
                }
            }
        }
        if let MirInstruction::Return { value: Some(id) } = row {
            if !is_integer(*id) {
                return Err("[freeze:contract][public-string/integer-exit]".into());
            }
        }
    }
    Ok(())
}
