//! Finite instruction parsing; the executable v1 reader stays unchanged.
use super::{shape::*, Definitions};
use crate::mir::instruction::{
    FaultFrameMode, InvokeCallResultKind, InvokeOperation, StringInvokeOperand,
    StringInvokeOperation, StringSearch,
};
use crate::mir::{BasicBlockId, ConstValue, MirInstruction as I, ValueId};
use serde_json::Value;

pub(super) fn parse(
    row: &Value,
    definitions: &Definitions<'_>,
    profile: &super::ProfileV1,
    plugin_table: Option<&mut super::plugin::PluginTable>,
) -> Result<I, String> {
    let seed = profile.version.seed();
    let strings = profile.version.strings();
    let op = string(row, "op")?;
    let dst = || id(row, "dst").map(ValueId::new);
    let operand = |key| id(row, key).map(ValueId::new);
    Ok(match op {
        "const" => {
            fields(row, &["op", "dst", "value"], &[])?;
            fields(&row["value"], &["type", "value"], &[])?;
            let raw = &row["value"]["value"];
            let value = match row["value"]["type"].as_str() {
                Some("i64") => {
                    ConstValue::Integer(raw.as_i64().ok_or_else(|| error("integer-constant"))?)
                }
                Some("i1") => {
                    ConstValue::Bool(raw.as_bool().ok_or_else(|| error("boolean-constant"))?)
                }
                Some("void") if raw == &Value::from(0) => ConstValue::Void,
                Some("null") if profile.objects.is_some() && raw.is_null() => ConstValue::Null,
                // A v3 text constant; a box handle of any name stays outside.
                Some("string") if profile.objects.is_some() => {
                    ConstValue::String(raw.as_str().ok_or_else(|| error("string-constant"))?.to_owned())
                }
                _ => return Err(error("constant-outside-profile")),
            };
            I::Const { dst: dst()?, value }
        }
        "copy" => {
            fields(row, &["op", "dst", "src"], &[])?;
            I::Copy {
                dst: dst()?,
                src: operand("src")?,
            }
        }
        "unop" if profile.objects.is_some() && row["operation"] == "not" => {
            fields(row, &["op", "operation", "src", "dst"], &[])?;
            I::UnaryOp {
                dst: dst()?,
                op: crate::mir::UnaryOp::Not,
                operand: operand("src")?,
            }
        }
        "binop" | "compare" => {
            fields(
                row,
                &["op", "operation", "lhs", "rhs", "dst"],
                &["dst_type", "cmp_kind"],
            )?;
            if let Some(hint) = row.get("dst_type") {
                profile.ty(hint)?;
            }
            if row.get("cmp_kind").is_some_and(|kind|
                !(profile.objects.is_some() && op == "compare" && kind == "string"
                    && matches!(row["operation"].as_str(), Some("==" | "!=")))) {
                return Err(error("compare-kind-outside-profile"));
            }
            let operation = string(row, "operation")?;
            let lhs = operand("lhs")?;
            let rhs = operand("rhs")?;
            if op == "binop" {
                if !(matches!(operation, "+" | "-" | "*" | "/")
                    || (operation == "%" && profile.objects.is_some()))
                {
                    return Err(error("binary-outside-profile"));
                }
                I::BinOp {
                    dst: dst()?,
                    op: super::super::helpers::parse_binop(operation)?,
                    lhs,
                    rhs,
                }
            } else {
                I::Compare {
                    dst: dst()?,
                    op: super::super::helpers::parse_compare(operation)?,
                    lhs,
                    rhs,
                }
            }
        }
        "phi" => {
            fields(row, &["op", "dst", "incoming", "type_hint"], &["dst_type"])?;
            if let Some(hint) = row.get("dst_type") {
                profile.ty(hint)?;
            }
            let mut inputs = Vec::new();
            for pair in array(row, "incoming")? {
                let pair = pair
                    .as_array()
                    .filter(|pair| pair.len() == 2)
                    .ok_or_else(|| error("phi-pair"))?;
                inputs.push((
                    BasicBlockId::new(id_value(&pair[1])?),
                    ValueId::new(id_value(&pair[0])?),
                ));
            }
            I::Phi {
                dst: dst()?,
                inputs,
                type_hint: if row["type_hint"].is_null() {
                    None
                } else {
                    Some(profile.ty(&row["type_hint"])?)
                },
            }
        }
        "fault_frame_enter" => {
            fields(row, &["op", "dst", "mode"], &[])?;
            let mode = match string(row, "mode")? {
                "root_owned" => FaultFrameMode::RootOwned,
                "borrowed" => FaultFrameMode::Borrowed,
                _ => return Err(error("frame-mode")),
            };
            I::FaultFrameEnter { dst: dst()?, mode }
        }
        "invoke_normal_result" => {
            fields(row, &["op", "invoke_block", "dst"], &[])?;
            I::InvokeNormalResult {
                invoke_block: BasicBlockId::new(id(row, "invoke_block")?),
                dst: dst()?,
            }
        }
        "string_length" if strings => {
            fields(row, &["op", "dst", "value"], &[])?;
            I::StringLength { dst: dst()?, value: string_operand(&row["value"])? }
        }
        "string_index_of" if strings => {
            fields(row, &["op", "dst", "value", "needle"], &[])?;
            I::StringIndexOf { dst: dst()?, value: string_operand(&row["value"])?, needle: string_operand(&row["needle"])? }
        }
        "string_index_of_from" | "string_last_index_of" | "string_last_index_of_from" | "string_contains" if strings => {
            let keys = ["op", "dst", "value", "needle", "from"];
            let search = match op {
                "string_index_of_from" => StringSearch::ForwardFrom(operand("from")?),
                "string_last_index_of_from" => StringSearch::BackwardFrom(operand("from")?),
                "string_last_index_of" => StringSearch::Backward,
                _ => StringSearch::Contains,
            };
            fields(row, &keys[..4 + usize::from(search.from().is_some())], &[])?;
            I::StringSearch { dst: dst()?, value: string_operand(&row["value"])?, needle: string_operand(&row["needle"])?, search }
        }
        // v3 document transport only: no executable admission takes this row.
        "string_compare" if profile.objects.is_some() => {
            use crate::mir::CompareOp as C;
            fields(row, &["op", "dst", "comparison", "left", "right"], &[])?;
            let spelled = string(row, "comparison")?;
            let comparison = [C::Eq, C::Ne, C::Lt, C::Le, C::Gt, C::Ge]
                .into_iter()
                .find(|op| crate::mir::public_seed_profile::text_comparison_wire_v1(*op) == Some(spelled))
                .ok_or_else(|| error("instruction-outside-profile"))?;
            I::StringCompare {
                dst: dst()?,
                op: comparison,
                left: string_operand(&row["left"])?,
                right: string_operand(&row["right"])?,
            }
        }
        // v3's Array reads: pure rows with the site Lower gave them. A
        // read always gives a value; the count's is an i64 by the row.
        "array_element_read" | "array_count_read" if profile.objects.is_some() => {
            let element = op == "array_element_read";
            fields(row, &["op", "site_id", "dst", "receiver", "index"][..4 + usize::from(element)], &[])?;
            I::ArrayRead {
                site_id: crate::mir::ArrayReadSiteId(id(row, "site_id")?),
                dst: Some(dst()?),
                receiver: operand("receiver")?,
                operation: if element {
                    crate::mir::instruction::ArrayReadOperationV1::Element { index: operand("index")? }
                } else {
                    crate::mir::instruction::ArrayReadOperationV1::Count
                },
            }
        }
        "string_residence_install" if strings => {
            fields(row, &["op", "value"], &[])?;
            I::StringResidenceInstall { value: operand("value")?, replaces: None, returning: false }
        }
        "invoke" => {
            fields(
                row,
                &["op", "operation", "fault_frame", "normal", "fault"],
                &[],
            )?;
            let value = &row["operation"];
            let operation = if seed && value["kind"] == "plugin_invoke" {
                let table = plugin_table.ok_or_else(|| error("plugin-declaration-table"))?;
                InvokeOperation::PluginInvoke(table.operation(value)?)
            } else if matches!(value["kind"].as_str(), Some("array_new" | "counted_box_release"))
                || (!seed && value["kind"] == "array_element_write")
            {
                parse_array_operation(value)?
            } else if let Some(operation) = parse_string_operation(value, profile.version)? {
                InvokeOperation::String(operation)
            } else if let Some(operation) = super::box_operation::parse(value, definitions, profile)? {
                operation
            } else {
                // An operation of no known kind is outside the profile by its
                // kind, before its fields are read as a call's.
                if value["kind"] != "call" {
                    return Err(error("invoke-outside-profile"));
                }
                fields(value, &["kind", "result", "call"], &[])?;
                // A Bool result is v3 document transport only.
                let (result, returns) = match value["result"].as_str() {
                    Some("i64") => (InvokeCallResultKind::I64, "i64"),
                    Some("bool") if profile.objects.is_some() => (InvokeCallResultKind::Bool, "i1"),
                    _ => return Err(error("invoke-outside-profile")),
                };
                let call = parse_call(&value["call"], definitions, &[returns])?;
                if call.dst.is_some() {
                    return Err(error("embedded-result"));
                }
                InvokeOperation::Call { call, result }
            };
            I::Invoke {
                operation,
                fault_frame: operand("fault_frame")?,
                normal_landing: BasicBlockId::new(id(row, "normal")?),
                fault_landing: BasicBlockId::new(id(row, "fault")?),
            }
        }
        "canonical_call" if !seed => {
            fields(row, &["op", "call"], &[])?;
            // An integer ordinary Call in v3 also requires the document's
            // independent argument and return proof after decoding.
            let allowed = if profile.objects.is_some() { &["i1", "i64", "unknown"][..] } else { &["i1"] };
            let call = parse_call(&row["call"], definitions, allowed)?;
            if call.dst.is_none() {
                return Err(error("missing-call-result"));
            }
            I::Call(call)
        }
        "return_fault" => {
            fields(row, &["op", "fault_frame"], &[])?;
            I::ReturnFault {
                fault_frame: operand("fault_frame")?,
            }
        }
        "ret" => {
            fields(row, &["op", "value"], &[])?;
            I::Return {
                value: if row["value"].is_null() {
                    None
                } else {
                    Some(operand("value")?)
                },
            }
        }
        "jump" => {
            fields(row, &["op", "target", "edge_args"], &[])?;
            I::Jump {
                target: BasicBlockId::new(id(row, "target")?),
                edge_args: edge(&row["edge_args"])?,
            }
        }
        "branch" => {
            fields(
                row,
                &[
                    "op",
                    "cond",
                    "then",
                    "else",
                    "then_edge_args",
                    "else_edge_args",
                ],
                &[],
            )?;
            I::Branch {
                condition: operand("cond")?,
                then_bb: BasicBlockId::new(id(row, "then")?),
                else_bb: BasicBlockId::new(id(row, "else")?),
                then_edge_args: edge(&row["then_edge_args"])?,
                else_edge_args: edge(&row["else_edge_args"])?,
            }
        }
        _ => return Err(error("instruction-outside-profile")),
    })
}

fn string_operand(row: &Value) -> Result<StringInvokeOperand, String> {
    let constructor: fn(ValueId) -> StringInvokeOperand = match string(row, "kind")? {
        "static_text" => {
            fields(row, &["kind", "utf8"], &[])?;
            return Ok(StringInvokeOperand::StaticText {
                utf8: string(row, "utf8")?.into(),
            });
        }
        "normal_integer" => StringInvokeOperand::NormalInteger,
        "normal_bool" => StringInvokeOperand::NormalBool,
        "owned_string" => StringInvokeOperand::OwnedString,
        _ => return Err(error("string-operand")),
    };
    fields(row, &["kind", "value"], &[])?;
    Ok(constructor(ValueId::new(id(row, "value")?)))
}

fn parse_string_operation(
    row: &Value,
    version: VersionV1,
) -> Result<Option<StringInvokeOperation>, String> {
    if !version.strings() {
        return Ok(None);
    }
    let operation = match row["kind"].as_str() {
        Some("string_add") => {
            fields(row, &["kind", "left", "right"], &[])?;
            StringInvokeOperation::Add {
                left: string_operand(&row["left"])?,
                right: string_operand(&row["right"])?,
            }
        }
        Some("string_print") => {
            fields(row, &["kind", "value"], &[])?;
            StringInvokeOperation::Print {
                value: string_operand(&row["value"])?,
            }
        }
        Some("string_substring") => {
            fields(row, &["kind", "value", "start", "end"], &[])?;
            let end = (!row["end"].is_null()).then(|| string_operand(&row["end"])).transpose()?;
            StringInvokeOperation::Substring {
                value: string_operand(&row["value"])?,
                start: string_operand(&row["start"])?,
                end,
            }
        }
        Some("string_end") => {
            fields(row, &["kind", "value"], &[])?;
            StringInvokeOperation::End {
                value: ValueId::new(id(row, "value")?),
            }
        }
        // Seed Invoke has no fallthrough to ordinary Call or user-box rows.
        None if version.seed() => return Err(error("expected-string")),
        _ if version.seed() => return Err(error("invoke-outside-profile")),
        _ => return Ok(None),
    };
    Ok(Some(operation))
}

/// Exactly the approved local Array allocation, share release and checked
/// I64 element write (the write in v1 and v3, never in the seed). Retain,
/// other targets, nullable shares and End steps are outside this transport.
fn parse_array_operation(row: &Value) -> Result<InvokeOperation, String> {
    use crate::mir::instruction::{ArrayElementWriteValueV1, CountedBoxInvokeOperation, CountedBoxTargetV1, MapPlacementV1};
    use crate::mir::{ArrayElementWriteKind, ArrayWriteProducerKind, ArrayWriteSiteId};
    if row["kind"] == "array_element_write" {
        fields(row, &["kind", "write_kind", "producer", "site_id", "receiver", "index", "value"], &[])?;
        let kind = row["write_kind"].as_str().and_then(ArrayElementWriteKind::from_wire)
            .ok_or_else(|| error("array-write-kind"))?;
        let producer = row["producer"].as_str().and_then(ArrayWriteProducerKind::from_wire)
            .ok_or_else(|| error("array-write-producer"))?;
        let index = if row["index"].is_null() { None } else { Some(ValueId::new(id(row, "index")?)) };
        let value = match row["value"].is_object() {
            false => ArrayElementWriteValueV1::Scalar(ValueId::new(id(row, "value")?)),
            true => match string_operand(&row["value"])? {
                operand @ StringInvokeOperand::StaticText { .. }
                    if kind == ArrayElementWriteKind::LiteralAppend => ArrayElementWriteValueV1::Text(operand),
                _ => return Err(error("array-write-shape")),
            },
        };
        if !value.valid_for(kind, producer, index) {
            return Err(error("array-write-shape"));
        }
        return Ok(InvokeOperation::ArrayElementWrite {
            site_id: ArrayWriteSiteId(id(row, "site_id")?),
            kind, producer, receiver: ValueId::new(id(row, "receiver")?), index, value,
        });
    }
    if row["kind"] == "array_new" {
        fields(row, &["kind", "placement"], &[])?;
        if row["placement"] != "direct_counted" {
            return Err(error("array-placement"));
        }
        return Ok(InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted });
    }
    fields(row, &["kind", "value", "nullable", "builtin_target", "end"], &[])?;
    if row["builtin_target"] != "array" {
        return Err(error("counted-target"));
    }
    if !array(row, "end")?.is_empty() {
        return Err(error("counted-end"));
    }
    Ok(InvokeOperation::CountedBox(CountedBoxInvokeOperation::Release {
        object: CountedBoxTargetV1::Array,
        value: ValueId::new(id(row, "value")?),
        nullable: boolean(row, "nullable")?,
        end: Box::new([]),
    }))
}

fn parse_call(
    value: &Value,
    definitions: &Definitions<'_>,
    allowed_results: &[&str],
) -> Result<crate::mir::definitions::MirCall, String> {
    fields(
        value,
        &["dst", "target", "args", "flags", "effects_bits"],
        &[],
    )?;
    let key = key(&value["target"])?;
    if key.0 != "static_box_method" {
        return Err(error("invoke-target-outside-profile"));
    }
    let function = definitions
        .get(&key)
        .ok_or_else(|| error("foreign-invoke-target"))?;
    let result = &function["metadata"]["canonical_transport_v1"]["signature"]["return_type"];
    if !result.as_str().is_some_and(|ty| allowed_results.contains(&ty)) {
        return Err(error("invoke-result-type"));
    }
    let args = array(value, "args")?
        .iter()
        .map(|v| id_value(v).map(ValueId::new))
        .collect::<Result<Vec<_>, _>>()?;
    if args.len() != key.3 as usize {
        return Err(error("invoke-arity"));
    }
    let target = hakorune_mir_defs::CanonicalGlobalTargetV1::new_static_box_method(
        key.1.into(),
        key.2.into(),
        key.3,
    )
    .map_err(|_| error("canonical-key"))?;
    let dst = if value["dst"].is_null() {
        None
    } else {
        Some(ValueId::new(id(value, "dst")?))
    };
    let mut call = crate::mir::definitions::MirCall::global(dst, target, args);
    let flags = &value["flags"];
    fields(
        flags,
        &["tail_call", "no_return", "can_inline", "is_constructor"],
        &[],
    )?;
    call.flags.tail_call = boolean(flags, "tail_call")?;
    call.flags.no_return = boolean(flags, "no_return")?;
    call.flags.can_inline = boolean(flags, "can_inline")?;
    call.flags.is_constructor = boolean(flags, "is_constructor")?;
    call.effects = effects(value)?;
    Ok(call)
}

pub(super) fn static_call_key(call: &crate::mir::definitions::MirCall) -> Option<(&str, &str, &str, u32)> {
    use crate::mir::definitions::Callee;
    use hakorune_mir_defs::{CanonicalGlobalTargetV1, CanonicalSameModuleGlobalTargetV1};
    match &call.callee {
        Callee::Global(CanonicalGlobalTargetV1::SameModule(
            CanonicalSameModuleGlobalTargetV1::StaticBoxMethod { owner, method, arity },
        )) => Some(("static_box_method", owner, method, *arity)),
        _ => None,
    }
}
