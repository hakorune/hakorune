//! Logical, source-free entry contract for the executable public transport.
use super::instruction::{
    CountedBoxInvokeOperation, CountedBoxTargetV1, FaultFrameMode, InvokeNormalResultKind,
    InvokeOperation, StringInvokeOperand, StringInvokeOperation,
};
use super::value_origin::{indexed_value_definitions, ValueDefMap, ValueOriginQueryContext};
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

pub(crate) fn uses_extended_text(function: &MirFunction) -> bool {
    function.blocks.values().flat_map(|block| block.all_instructions()).any(|row| matches!(
        row,
        MirInstruction::StringLength { .. } | MirInstruction::StringIndexOf { .. }
        | MirInstruction::StringSearch { .. }
        | MirInstruction::Invoke { operation: InvokeOperation::String(StringInvokeOperation::Substring { .. }), .. }
    ))
}

/// The one judgement of which finished rows the executable public transport
/// carries. The writer selects with it and the reader re-checks with it.
pub(crate) fn supports(function: &MirFunction) -> bool {
    let profile = if creates_counted_array(function) {
        Profile::LocalArrays
    } else {
        Profile::Text { extended: uses_extended_text(function) }
    };
    function.has_nullary_i64_signature()
        && function.metadata.declared_param_decls.is_empty()
        && function.metadata.declared_return_type_name.is_none()
        && function
            .metadata
            .exact_numeric_runtime_check_contracts
            .is_empty()
        && (profile != (Profile::Text { extended: false }) || function.blocks.values().any(|block| {
            matches!(
                block.terminator,
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::String(_) | InvokeOperation::PluginInvoke(_),
                    ..
                })
            )
        }))
        && function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .all(|row| supported_row(row, profile))
}

/// Whether a root calls a plugin. Its declaration table is v2's alone, so
/// the writer keeps such a root in v2.
pub(crate) fn calls_plugins(function: &MirFunction) -> bool {
    function.blocks.values().any(|block| matches!(
        block.terminator,
        Some(MirInstruction::Invoke { operation: InvokeOperation::PluginInvoke(_), .. })
    ))
}

/// Text and plugin rows, or local direct counted Arrays; never both in one
/// root, so each profile keeps its own independent ownership verifier.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile {
    Text { extended: bool },
    LocalArrays,
}

/// Whether a function allocates a counted Array: the seed's profile, and
/// the public document's version, are chosen from this one answer.
pub(crate) fn creates_counted_array(function: &MirFunction) -> bool {
    function.blocks.values().any(|block| matches!(
        &block.terminator,
        Some(MirInstruction::Invoke { operation, .. })
            if operation.counted_container_new_target() == Some(CountedBoxTargetV1::Array)
    ))
}

/// Results whose kind the producer's Normal projection fixes: the value of a
/// direct counted Array New, defined in its own Normal landing. Their
/// `value_types` row is redundant; the public table never carries it.
/// The one reader of that rule: the writer hides the rows, the scalar check
/// and the reader compare or restore the internal type from it.
pub(crate) struct ProjectedResultsV1(std::collections::BTreeSet<ValueId>);

impl ProjectedResultsV1 {
    pub(crate) fn of(function: &MirFunction) -> Self {
        Self(function.blocks.iter().flat_map(|(landing, block)| block.all_instructions().filter_map(move |row| {
            let (invoke, result) = row.invoke_normal_projection()?;
            matches!(function.get_block(invoke)?.terminator.as_ref()?,
                MirInstruction::Invoke { operation, normal_landing, .. }
                    if normal_landing == landing
                        && operation.normal_result_kind() == Some(InvokeNormalResultKind::Array))
            .then_some(result)
        })).collect())
    }

    /// The rows the public table never carries.
    pub(crate) fn hidden(&self) -> impl Iterator<Item = ValueId> + '_ {
        self.0.iter().copied()
    }

    pub(crate) fn contains(&self, value: ValueId) -> bool {
        self.0.contains(&value)
    }

    /// An internal row, when present, is exactly the projection's type.
    pub(crate) fn internal_rows_match(&self, function: &MirFunction) -> bool {
        self.0.iter().all(|value| {
            function.metadata.value_types.get(value).is_none_or(|ty| *ty == projected_array_type())
        })
    }

    /// A public document never restates these rows; the projection restores
    /// them. `false` when the document restated one.
    pub(crate) fn restore(&self, function: &mut MirFunction) -> bool {
        if self.0.iter().any(|value| function.metadata.value_types.contains_key(value)) {
            return false;
        }
        for value in &self.0 {
            function.metadata.value_types.insert(*value, projected_array_type());
        }
        true
    }
}

/// The internal type the Array projection stands for. Writer and reader
/// agree on it without the public table naming it.
pub(crate) fn projected_array_type() -> MirType {
    MirType::Box(hakorune_runtime::runtime::CoreBoxId::Array.name().into())
}

/// Public spelling of the admitted Array allocation, share release and
/// checked I64 element write. The seed profile admits only the first two
/// (`supported_row`), so a write never reaches an executable seed.
pub(crate) fn encode_array_invoke(op: &InvokeOperation) -> Option<serde_json::Value> {
    use super::instruction::counted_wire::{encode_array_new, encode_counted_box};
    Some(match op {
        InvokeOperation::IntrinsicArrayNew { placement } => encode_array_new(*placement),
        InvokeOperation::CountedBox(counted) => encode_counted_box(counted),
        InvokeOperation::ArrayElementWrite { site_id, kind, producer, receiver, index, value } => {
            use super::instruction::ArrayElementWriteValueV1 as Value;
            if !value.valid_for(*kind, *producer, *index) {
                return None;
            }
            // An I64 value is named by its id; an Array literal's static Text
            // element is spelled as the String operand it is.
            let value = match value {
                Value::Scalar(value) => serde_json::json!(value.as_u32()),
                Value::Text(operand @ StringInvokeOperand::StaticText { .. })
                    if *kind == crate::mir::ArrayElementWriteKind::LiteralAppend => serde_json::json!(operand),
                _ => return None,
            };
            serde_json::json!({"kind": "array_element_write", "write_kind": kind.as_str(),
                "producer": producer.as_str(), "site_id": site_id.0, "receiver": receiver.as_u32(),
                "index": index.map(|index| index.as_u32()), "value": value})
        }
        _ => return None,
    })
}

/// Public spelling of an Array read, a pure row and not an Invoke: the
/// element read and the count read, with the site Lower gave the row. The
/// generic document and v3 both write it here; which of them may carry a
/// row is each one's own vocabulary.
pub(crate) fn encode_array_read(
    site_id: super::ArrayReadSiteId,
    dst: Option<ValueId>,
    receiver: ValueId,
    operation: super::instruction::ArrayReadOperationV1,
) -> serde_json::Value {
    use super::instruction::ArrayReadOperationV1 as Read;
    let dst = dst.map(|value| value.as_u32());
    match operation {
        Read::Element { index } => serde_json::json!({"op": "array_element_read", "site_id": site_id.0,
            "dst": dst, "receiver": receiver.as_u32(), "index": index.as_u32()}),
        Read::Count => serde_json::json!({"op": "array_count_read", "site_id": site_id.0,
            "dst": dst, "receiver": receiver.as_u32()}),
    }
}

/// The one spelling of a Text comparison in both JSON documents.
pub(crate) fn text_comparison_wire_v1(op: super::CompareOp) -> Option<&'static str> {
    use super::CompareOp as Op;
    Some(match op {
        Op::Eq => "eq",
        Op::Ne => "ne",
        Op::Lt => "lt",
        Op::Le => "le",
        Op::Gt => "gt",
        Op::Ge => "ge",
        Op::DynamicScalarEquality { .. } => return None,
    })
}

pub(crate) fn encode_string_read(row: &MirInstruction) -> Option<serde_json::Value> {
    use MirInstruction as I;
    Some(match row {
        I::StringCompare { dst, op, left, right } => serde_json::json!({"op":"string_compare",
            "dst":dst.as_u32(), "comparison":text_comparison_wire_v1(*op)?, "left":left, "right":right}),
        I::StringLength { dst, value } =>
            serde_json::json!({"op":"string_length", "dst":dst.as_u32(), "value":value}),
        I::StringIndexOf { dst, value, needle } =>
            serde_json::json!({"op":"string_index_of", "dst":dst.as_u32(), "value":value, "needle":needle}),
        I::StringSearch { dst, value, needle, search } => {
            let mut row = serde_json::json!({"op":search.wire_op(), "dst":dst.as_u32(), "value":value, "needle":needle});
            if let Some(from) = search.from() { row["from"] = serde_json::json!(from.as_u32()); }
            row
        }
        _ => return None,
    })
}

pub(crate) fn encode_string_invoke(op: &StringInvokeOperation) -> Option<serde_json::Value> {
    use serde_json::json;
    use StringInvokeOperation as Op;
    Some(match op {
        Op::Add { left, right } => json!({"kind":"string_add", "left":left, "right":right}),
        Op::Print { value } => json!({"kind":"string_print", "value":value}),
        Op::Substring { value, start, end } =>
            json!({"kind":"string_substring", "value":value, "start":start, "end":end}),
        Op::End { value } => json!({"kind":"string_end", "value":value.as_u32()}),
        _ => return None,
    })
}

fn supported_row(row: &MirInstruction, profile: Profile) -> bool {
    use MirInstruction as I;
    use StringInvokeOperand as Value;
    use StringInvokeOperation as Op;
    if matches!(
        row,
        I::Const { value: ConstValue::Integer(_) | ConstValue::Bool(_), .. }
            | I::Copy { .. }
            | I::FaultFrameEnter { mode: FaultFrameMode::RootOwned, .. }
            | I::InvokeNormalResult { .. }
            | I::Jump { edge_args: None, .. }
            | I::Return { value: Some(_) }
            | I::ReturnFault { .. }
    ) {
        return true;
    }
    let Profile::Text { extended } = profile else {
        // Only the approved allocation (A) and share release (B). Retain,
        // append, and Array arguments or results stay outside the transport.
        return matches!(row, I::Invoke { operation, .. }
            if operation.counted_container_new_target() == Some(CountedBoxTargetV1::Array)
                || matches!(operation, InvokeOperation::CountedBox(counted)
                    if counted.target() == CountedBoxTargetV1::Array && !counted.nullable()
                        && matches!(counted, CountedBoxInvokeOperation::Release { end, .. } if end.is_empty())));
    };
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
            Op::Print { value } => supported_operand(value)
                || extended && matches!(value, Value::NormalBool(_)),
            Op::End { .. } => true,
            Op::Substring { value, start, end } => extended && value.is_text()
                && supported_operand(value) && matches!(start, Value::NormalInteger(_))
                && end.as_ref().is_none_or(|end| matches!(end, Value::NormalInteger(_))),
            _ => false,
        },
        I::Invoke { operation: InvokeOperation::PluginInvoke(call), .. } => {
            call.has_checked_signature()
        }
        I::StringLength { .. } | I::StringIndexOf { .. } | I::StringSearch { .. } =>
            row.text_read_operands_v1().is_some_and(|(_, _, operands)|
                operands.into_iter().all(|value| value.is_text() && supported_operand(value))),
        I::StringResidenceInstall { replaces: None, returning: false, .. } => true,
        I::Compare { .. } => extended,
        I::Branch { then_edge_args, else_edge_args, .. } => extended
            && crate::mir::EdgeArgs::absent_or_empty_carriers(then_edge_args)
            && crate::mir::EdgeArgs::absent_or_empty_carriers(else_edge_args),
        _ => false,
    }
}

/// Scalar kinds fixed directly by a producer, without a type-table hint or
/// an Invoke's edge and operation contract.
pub(crate) fn direct_scalar_result(row: &MirInstruction) -> Option<(ValueId, MirType)> {
    use MirInstruction as I;
    match row {
        I::Const { dst, value: ConstValue::Integer(_) } => Some((*dst, MirType::Integer)),
        I::Const { dst, value: ConstValue::Bool(_) } | I::Compare { dst, .. } =>
            Some((*dst, MirType::Bool)),
        I::ArrayRead { dst: Some(dst), operation: super::instruction::ArrayReadOperationV1::Count, .. } =>
            Some((*dst, MirType::Integer)),
        _ => row.scalar_read_result_v1(),
    }
}

/// Check the scalar operands against actual definitions. A value-type hint
/// can corroborate a definition but cannot make a Boolean read an Integer.
pub(crate) fn verify_scalar_operands(function: &MirFunction) -> Result<(), String> {
    let (definitions, conflicts) = indexed_value_definitions(function);
    if !conflicts.is_empty() {
        return Err("[freeze:contract][public-string/duplicate-definition]".into());
    }
    // A projected Array result is checked before any other row: an internal
    // row must be exactly the projection's type, and a missing row is fixed
    // by the projection. Integer, Bool or Unknown here would otherwise be
    // dropped by the writer and restored by the reader unnoticed.
    let arrays = ProjectedResultsV1::of(function);
    if !arrays.internal_rows_match(function) {
        return Err("[freeze:contract][json-v1/canonical-transport/projected-result-type]".into());
    }
    for (value, ty) in &function.metadata.value_types {
        if arrays.contains(*value) {
            continue;
        }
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
        }) if call.declaration.role == hakorune_runtime::box_callable::BoxCallableRole::Birth
            && &call.declaration.box_name == name)
        {
            return Err("[freeze:contract][public-seed/plugin-handle-type]".into());
        }
    }
    verify_scalar_uses(function, &definitions, true)
}

/// A document proves its String operands without adopting the executable
/// seed's Branch and Return types or its PluginInvoke result contract.
pub(crate) fn verify_document_string_operands(function: &MirFunction) -> Result<(), String> {
    // The document decoder has already checked for duplicate definitions.
    let (definitions, _) = indexed_value_definitions(function);
    verify_scalar_uses(function, &definitions, false)
}

/// Results of checked arithmetic on Integers. The least fixed point over
/// producer-fixed Integers, so rows that only feed each other prove nothing.
fn computed_integers(
    function: &MirFunction,
    definitions: &ValueDefMap,
    origins: &mut ValueOriginQueryContext<'_>,
) -> std::collections::BTreeSet<ValueId> {
    use crate::mir::BinaryOp as Op;
    let row = |id: ValueId| definitions.get(&id)
        .and_then(|&(block, index)| function.get_block(block)?.instructions.get(index));
    let rows: Vec<_> = definitions.keys()
        .filter_map(|id| match row(*id)? {
            MirInstruction::BinOp { op: Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod, lhs, rhs, .. } =>
                Some((*id, [origins.origin(*lhs), origins.origin(*rhs)])),
            _ => None,
        })
        .collect();
    let fixed = |id: ValueId| row(id).and_then(direct_scalar_result).is_some_and(|(_, ty)| ty == MirType::Integer);
    let mut computed = std::collections::BTreeSet::new();
    loop {
        let before = computed.len();
        for (dst, operands) in &rows {
            if operands.iter().all(|id| computed.contains(id) || fixed(*id)) {
                computed.insert(*dst);
            }
        }
        if computed.len() == before {
            return computed;
        }
    }
}

fn verify_scalar_uses(
    function: &MirFunction,
    definitions: &ValueDefMap,
    seed: bool,
) -> Result<(), String> {
    let mut origins = ValueOriginQueryContext::new(function, definitions);
    let computed = computed_integers(function, definitions, &mut origins);
    let mut has_scalar_kind = |id: ValueId, kind: MirType| {
        let origin = origins.origin(id);
        if kind == MirType::Integer && computed.contains(&origin) {
            return true;
        }
        let Some(&(block, index)) = definitions.get(&origin) else {
            return false;
        };
        match function.get_block(block).and_then(|body| body.instructions.get(index)) {
            Some(MirInstruction::InvokeNormalResult { invoke_block, .. }) if seed => matches!(
                function.get_block(*invoke_block).and_then(|body| body.terminator.as_ref()),
                Some(MirInstruction::Invoke {
                    operation: op @ InvokeOperation::PluginInvoke(_),
                    normal_landing,
                    ..
                }) if *normal_landing == block
                    && kind == MirType::Integer
                    && op.normal_result_kind() == Some(InvokeNormalResultKind::I64)
            ),
            Some(row) => direct_scalar_result(row).is_some_and(|(_, ty)| ty == kind),
            None => false,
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
            let mut operands = op.operands();
            if let StringInvokeOperation::Substring { start, end, .. } = op {
                operands.extend(std::iter::once(start).chain(end));
            }
            for operand in operands {
                match operand {
                    StringInvokeOperand::NormalInteger(id) if !has_scalar_kind(*id, MirType::Integer) =>
                        return Err("[freeze:contract][public-string/integer-operand]".into()),
                    StringInvokeOperand::NormalBool(id) if !has_scalar_kind(*id, MirType::Bool) =>
                        return Err("[freeze:contract][public-string/bool-operand]".into()),
                    _ => {}
                }
            }
        }
        if let MirInstruction::StringSearch { search, .. } = row {
            if search.from().is_some_and(|id| !has_scalar_kind(id, MirType::Integer)) {
                return Err("[freeze:contract][public-string/integer-operand]".into());
            }
        }
        if let (true, MirInstruction::Branch { condition, .. }) = (seed, row) {
            if !has_scalar_kind(*condition, MirType::Bool) {
                return Err("[freeze:contract][public-string/bool-operand]".into());
            }
        }
        if let (true, MirInstruction::Return { value: Some(id) }) = (seed, row) {
            if !has_scalar_kind(*id, MirType::Integer) {
                return Err("[freeze:contract][public-string/integer-exit]".into());
            }
        }
    }
    Ok(())
}
