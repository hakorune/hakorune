//! Checked operation transport inside the sole lifecycle JSON owner.
use super::*;

pub(super) fn encode_text_comparison_v1(op: crate::mir::CompareOp) -> Result<&'static str, String> {
    Ok(match op {
        crate::mir::CompareOp::Eq => "eq", crate::mir::CompareOp::Ne => "ne",
        crate::mir::CompareOp::Lt => "lt", crate::mir::CompareOp::Le => "le",
        crate::mir::CompareOp::Gt => "gt", crate::mir::CompareOp::Ge => "ge",
        crate::mir::CompareOp::DynamicScalarEquality { .. } => return Err(fault("string-comparison/operator")),
    })
}

pub(super) fn encode_invoke(
    operation: &InvokeOperation,
    births: &BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
    ordinary: &BTreeMap<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1, u32>,
    caller_function_index: u32,
    diagnostic_site: Option<u64>,
    abi_input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>,
    call_context: Option<CallContext<'_>>,
    plugin_declarations: &mut PluginWireDeclarations,
) -> Result<Value, String> {
    Ok(match operation {
        InvokeOperation::PluginInvoke(call) => with_site(
            plugin_declarations.operation(call).map_err(|issue| fault(&issue))?,
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::ObjectEndIfOwned { object, value: ended, end } => {
            let steps = encode_end(end);
            with_site(json!({ "kind": "object_end_if_owned",
                "object_id": object.declaration_index(), "value": value(ended), "end": steps }),
                required_site(diagnostic_site, true)?)?
        }
        InvokeOperation::Shared(operation) => {
            use crate::mir::instruction::SharedInvokeOperation as Op;
            let descriptor = operation.descriptor();
            let steps = encode_end(&descriptor.end);
            let (kind, operand) = match operation {
                Op::New { payload, .. } => ("shared_new", payload),
                Op::Clone { handle, .. } => ("shared_clone", handle),
                Op::Borrow { handle, .. } => ("shared_borrow", handle),
                Op::Release { handle, .. } => ("shared_release", handle),
            };
            with_site(json!({"kind":kind, "value":value(operand), "object_id":descriptor.payload.declaration_index(), "profile":"thread_local_v1", "abi":1, "end":steps}), required_site(diagnostic_site, true)?)?
        }
        InvokeOperation::CountedBox(operation) => {
            use crate::mir::instruction::CountedBoxInvokeOperation as Op;
            let mut wire = json!({
                "kind": match operation {
                    Op::Retain { .. } => "counted_box_retain",
                    Op::Release { .. } => "counted_box_release",
                },
                "value": operation.value().0,
                "nullable": operation.nullable(),
            });
            encode_ownership_target(&mut wire, operation.target());
            if let Op::Release { end, .. } = operation {
                wire["end"] = json!(encode_end(end));
            }
            with_site(wire, required_site(diagnostic_site, true)?)?
        }
        InvokeOperation::OwnedArray(operation) => {
            use crate::mir::instruction::OwnedArrayInvokeOperation as Op;
            let descriptor = operation.descriptor();
            let kind = match operation {
                Op::Claim { .. } => "array_owned_claim",
                Op::Append { .. } => "array_owned_append",
                Op::Get { .. } => "array_owned_get",
                Op::End { .. } => "array_owned_end",
            };
            let mut encoded = json!({"kind":kind, "array":value(&operation.array()),
                "nullable":descriptor.nullable()});
            if descriptor.target() == crate::mir::instruction::CountedBoxTargetV1::Array {
                return Err(fault("owned-array-candidate-descriptor-drift"));
            }
            encode_ownership_target(&mut encoded, descriptor.target());
            match operation {
                Op::Append { candidate, .. } => { encoded["value"] = value(candidate).into(); }
                Op::Get { index, .. } => { encoded["index"] = value(index).into(); }
                Op::Claim { .. } | Op::End { .. } => {}
            }
            with_site(encoded, required_site(diagnostic_site, true)?)?
        }
        InvokeOperation::DynamicCarrierArray(operation) => {
            use crate::mir::instruction::DynamicCarrierArrayInvokeOperation as CarrierArray;
            let encoded = match operation {
                CarrierArray::Claim { array } => json!({
                    "kind": "array_carrier_claim", "array": value(array),
                }),
                CarrierArray::End { array } => json!({
                    "kind": "array_carrier_end", "array": value(array),
                }),
            };
            with_site(encoded, required_site(diagnostic_site, true)?)?
        }
        InvokeOperation::String(operation) => {
            use crate::mir::instruction::StringInvokeOperation as Op;
            let operand = encode_string_operand_v1;
            let encoded = match operation {
                Op::Compare { op, left, right } => json!({"kind":"string_compare", "comparison":encode_text_comparison_v1(*op)?, "left":operand(left), "right":operand(right)}),
                Op::Materialize { value } => json!({"kind":"string_materialize", "value":operand(value)}),
                Op::FieldMaterialize { field, base } => json!({"kind":"string_field_materialize",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base)}),
                Op::EndIfOwned { value:v } => json!({"kind":"string_end_if_owned", "value":value(v)}),
                _ => crate::mir::portable_string::encode_string_invoke(operation)
                    .ok_or_else(|| fault("unsupported-instruction"))?,
            };
            with_site(encoded, required_site(diagnostic_site, abi_input.is_some())?)?
        }
        InvokeOperation::DynamicInvocation(operation) => with_site(
            json!({
                "kind": "dynamic_invoke",
                "selector": operation.selector(),
                "receiver": operation.receiver(),
                "arguments": operation.arguments(),
            }),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::DynamicArrayGet { array, index } => with_site(
            json!({ "kind": "dynamic_array_get", "array": value(array), "index": value(index) }),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::DynamicCarrierInteger { carrier } => with_site(
            json!({"kind":"dynamic_carrier_integer", "carrier":value(carrier)}),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::DynamicMaterializeBorrowed { operand } => {
            let site = required_site(diagnostic_site, true)?;
            let value = operand.value().as_u32();
            let operation = if let Some(scalar_kind) = operand.scalar_wire_kind() {
                json!({
                    "kind": "dynamic_materialize_borrowed",
                    "scalar": { "kind": scalar_kind, "value": value },
                })
            } else {
                json!({ "kind": "dynamic_materialize_borrowed", "tagged": value })
            };
            with_site(operation, site)?
        }
        InvokeOperation::DynamicBorrowedInteger { tagged } => with_site(
            json!({"kind":"dynamic_borrowed_integer", "tagged":value(tagged)}),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::DynamicCarrierSubI64 { carrier, rhs } => with_site(
            json!({"kind":"dynamic_carrier_sub_i64", "carrier":value(carrier), "rhs":value(rhs)}),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::DynamicCarrierEnd { carrier } => with_site(
            json!({"kind":"dynamic_carrier_end", "carrier":value(carrier)}),
            required_site(diagnostic_site, true)?,
        )?,
        InvokeOperation::Map(operation) => {
            use crate::mir::instruction::MapInvokeOperation as Map;
            use hakorune_runtime::abi::fault_abi_v1::{
                NYRT_MAP_COUNTED_INSTALL_OPERATION_V1, NYRT_MAP_COUNTED_READ_OPERATION_V1,
            };
            let encoded = match operation {
                Map::New { placement } => encode_container_new("map_new", *placement),
                Map::FieldKeys { field, base } => json!({"kind":"map_field_keys",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base)}),
                Map::FieldHas { field, base, key } => json!({"kind":"map_field_has",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base), "key":encode_string_operand_v1(key)}),
                Map::FieldGetIndexed { field, base, key, object } => json!({"kind":"map_field_get_indexed",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base), "key":encode_string_operand_v1(key), "payload_object_id":object.declaration_index()}),
                Map::FieldInstallIndexed { field, base, key, object, value: stored } => json!({"kind":"map_field_install_indexed",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base), "key":encode_string_operand_v1(key),
                    "payload_object_id":object.declaration_index(), "value":value(stored)}),
                Map::FieldDeleteIndexed { field, base, key, object } => json!({"kind":"map_field_delete_indexed",
                    "object_id":field.object().declaration_index(), "field_ordinal":field.declaration_ordinal(),
                    "base":value(base), "key":encode_string_operand_v1(key), "payload_object_id":object.declaration_index()}),
                Map::PrepareKey { utf8 } => json!({"kind": "map_prepare_key", "utf8": utf8}),
                Map::InstallIndexed {
                    map,
                    key,
                    object,
                    value: stored,
                } => json!({
                    "kind": "map_install_indexed", "map": value(map), "key": value(key),
                    "object_id": object.declaration_index(), "value": value(stored),
                }),
                Map::InstallCounted { map, key, value: stored } if abi_input.is_some() => json!({
                    "kind": NYRT_MAP_COUNTED_INSTALL_OPERATION_V1, "map": value(map), "key": value(key),
                    "value": value(stored),
                }),
                Map::BorrowCounted { map, utf8 } if abi_input.is_some() => json!({
                    "kind": NYRT_MAP_COUNTED_READ_OPERATION_V1, "map": value(map), "utf8": utf8,
                }),
                Map::InstallCounted { .. } | Map::BorrowCounted { .. } =>
                    return Err(fault("map-residence-input-missing")),
                Map::InstallValue {
                    map,
                    key,
                    value: stored,
                    kind,
                } => json!({
                    "kind": "map_install_value", "map": value(map), "key": value(key),
                    // NYRT_MAP_VALUE_* checked-map kinds — a different
                    // namespace from the static-V2 HAKO_LLVMC_MAP_VALUE_*
                    // table, where the same field name maps 3 to F64.
                    "value": value(stored), "value_kind": match kind {
                        crate::mir::instruction::MapValueKind::I64 => 1u32,
                        crate::mir::instruction::MapValueKind::Bool => 2u32,
                        crate::mir::instruction::MapValueKind::BorrowedHandle => 3u32,
                    },
                }),
                Map::InstallText { map, key, utf8 } => json!({
                    "kind": "map_install_text", "map": value(map), "key": value(key),
                    "utf8": utf8,
                }),
                Map::InstallEmptyArray { map, key } => json!({
                    "kind": "map_install_empty_array", "map": value(map), "key": value(key),
                }),
                Map::InstallBorrowedArray { map, key, elements } => json!({
                    "kind": "map_install_borrowed_array",
                    "map": value(map),
                    "key": value(key),
                    "elements": elements.iter().map(value).collect::<Vec<_>>(),
                }),
                Map::EndOutcome { outcome } => {
                    json!({"kind": "map_end_outcome", "outcome": value(outcome)})
                }
                Map::End { map } => json!({"kind": "map_end", "map": value(map)}),
                Map::CheckedGetI64 { map, utf8 } => {
                    json!({"kind": "map_checked_get", "map": value(map), "utf8": utf8})
                }
                Map::ArrayLength { map, utf8 } => {
                    json!({"kind": "map_array_length", "map": value(map), "utf8": utf8})
                }
                Map::ArrayIndexMap { map, utf8, index } => json!({
                    "kind": "map_array_index_map", "map": value(map),
                    "utf8": utf8, "index": index,
                }),
                Map::MapGetText { map, utf8 } => {
                    json!({"kind": "map_get_text", "map": value(map), "utf8": utf8})
                }
            };
            with_site(
                encoded,
                required_site(diagnostic_site, abi_input.is_some())?,
            )?
        }
        InvokeOperation::ScriptArgumentsNew { values } => with_site(
            json!({"kind": "script_arguments_new", "values": values}),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::IntrinsicArrayNew { placement } => with_site(
            encode_container_new("array_new", *placement),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::ArrayStateContractClaim { contract_id, array } => {
            let input = require_native_input(abi_input)?;
            let mut rows = input
                .entry()
                .array_claims()
                .iter()
                .filter(|row| row.array == *array && row.contract_id == contract_id);
            let issued = rows.next().ok_or_else(|| fault("array-claim-unissued"))?;
            if rows.next().is_some() {
                return Err(fault("array-claim-duplicate"));
            }
            with_site(
                json!({"kind": "array_claim", "array": value(array),
                "element_tag": super::super::physical_abi::array_element_tag(issued.spec)}),
                required_site(diagnostic_site, true)?,
            )?
        }
        InvokeOperation::ArrayElementWrite {
            site_id,
            kind,
            producer,
            receiver,
            index,
            value: operand,
        } => {
            let input = abi_input.ok_or_else(|| fault("array-write-input-missing"))?;
            let native = input.program().is_native_array();
            if native { require_native_input(abi_input)?; }
            let shape = if native {
                *kind == crate::mir::ArrayElementWriteKind::LiteralAppend
                    && *producer == crate::mir::ArrayWriteProducerKind::Literal
            } else {
                *kind == crate::mir::ArrayElementWriteKind::Push
                    && *producer == crate::mir::ArrayWriteProducerKind::MethodCall
            };
            if !shape || index.is_some() { return Err(fault("array-write-shape")); }
            let (_, caller, (block, instruction)) = call_context.ok_or_else(|| fault("array-write-coordinate-missing"))?;
            call_transport::corroborate_function(caller, caller_function_index, input)?;
            let mut rows = input.entry().array_writes().iter().filter(|row| {
                row.function_index == caller_function_index && row.block == block
                    && row.instruction_index == instruction
                    && row.site == *site_id && row.array == *receiver && row.value.operand() == *operand
            });
            let issued = rows.next().ok_or_else(|| fault("array-write-unissued"))?;
            if rows.next().is_some() {
                return Err(fault("array-write-duplicate"));
            }
            use super::super::compiled_entry_contract::{CompiledEntryArrayValueKindV1 as Kind, CompiledEntryArrayWriteValueV1 as Payload};
            if !operand.valid_for(*kind, *producer, *index) { return Err(fault("array-write-shape")); }
            let (representation, payload) = match &issued.value {
                Payload::Scalar { value: scalar, kind } => {
                    if !native && *kind != Kind::I64 { return Err(fault("field-array-write-representation")); }
                    (match kind { Kind::I64 => "i64", Kind::Bool => "bool", Kind::F64 => "f64" }, json!(value(scalar)))
                }
                Payload::Text(value) if !native && value.is_text() => ("text", json!(value)),
                Payload::DynamicCarrier(carrier) if !native => ("dynamic", json!(value(carrier))),
                _ => return Err(fault("field-array-write-representation")),
            };
            with_site(
                json!({"kind": "array_append", "array": value(receiver),
                "value": payload, "representation": representation}),
                required_site(diagnostic_site, true)?,
            )?
        }

        InvokeOperation::Birth(call) => {
            if diagnostic_site.is_some() {
                return Err(fault("site-on-birth-call"));
            }
            json!({ "kind": "birth_call", "call": call_transport::encode_birth_call(call, births, caller_function_index, abi_input)? })
        }
        InvokeOperation::Call {
            call,
            result:
                result_kind @ (InvokeCallResultKind::Unit | InvokeCallResultKind::I64 | InvokeCallResultKind::OwnedString
                | InvokeCallResultKind::NullableText
                | InvokeCallResultKind::OwnedDynamicCarrier
                | InvokeCallResultKind::Bool
                | InvokeCallResultKind::Map
                | InvokeCallResultKind::Handle
                | InvokeCallResultKind::NullableHandle
                | InvokeCallResultKind::BorrowedNullableHandle { .. }
                | InvokeCallResultKind::MixedHandle { .. }),
        } => {
            if diagnostic_site.is_some() {
                return Err(fault("site-on-ordinary-call"));
            }
            call_transport::encode_ordinary_call(
                call,
                *result_kind,
                ordinary,
                call_context,
                caller_function_index,
                abi_input,
            )?
        }
        InvokeOperation::NewBox { object } => with_site(
            json!({
                "kind": "new_box", "object_id": object.declaration_index(),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::FieldGet { field, base } => with_site(
            json!({
                "kind": "field_get", "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::ObjectFieldBorrow { field, base, child, nullable } => with_site(
            json!({ "kind": "object_field_borrow", "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base),
                "expected_object_id": child.declaration_index(), "nullable": nullable }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::FieldSet { mode, field, base, value: stored } => {
            let mut encoded = with_site(json!({
                "kind": "field_set", "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base), "value": value(stored),
                "exact_numeric_runtime_check": numeric::range_check(abi_input, caller_function_index, call_context),
            }), required_site(diagnostic_site, abi_input.is_some())?)?;
            use crate::mir::instruction::FieldSetModeV1 as Mode;
            match mode {
                Mode::ExactSlot => {},
                Mode::DynamicValue(contract) => {
                    use crate::mir::instruction::{DynamicFieldResidenceV1 as Residence,
                        DynamicFieldValueTagV1 as Tag, DynamicFieldWriteIntentV1 as Intent};
                    if *mode == Mode::DYNAMIC_TEXT_INITIALIZE && abi_input.is_none() {
                        return Err("[freeze:contract][construction-store/source-or-cleanup-contract]".into());
                    }
                    encoded["transaction"] = match contract.intent() {
                        Intent::Initialize => "dynamic_value_initialize",
                        Intent::Replace => "dynamic_value_replace",
                    }.into();
                    encoded["value_tag"] = match contract.value_tag() {
                        Tag::Null => "null", Tag::I64 => "i64",
                        Tag::Text => "text", Tag::Map => "map", Tag::Object => "object",
                        Tag::NullableObject => "nullable_object", Tag::Array => "array",
                    }.into();
                    match contract.residence() {
                        Residence::None => {
                            encoded["residence"] = "none".into();
                            encoded["residence_object_id"] = Value::Null;
                        }
                        Residence::TextHome => {
                            encoded["residence"] = "text_home".into();
                            encoded["residence_object_id"] = Value::Null;
                        }
                        Residence::MapHome => {
                            encoded["residence"] = "map_home".into();
                            encoded["residence_object_id"] = Value::Null;
                        }
                        Residence::ObjectHome(object) => {
                            encoded["residence"] = "object_home".into();
                            encoded["residence_object_id"] = object.declaration_index().into();
                        }
                        Residence::EmptyArrayHome => {
                            encoded["residence"] = "empty_array_home".into();
                            encoded["residence_object_id"] = Value::Null;
                        }
                    }
                }
            }
            encoded
        },
        InvokeOperation::ObjectFieldSet {
            field,
            base,
            value: stored,
            child,
        } => with_site(
            json!({
                "kind": "object_field_set", "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base),
                "value": value(stored), "child_object_id": child.declaration_index(),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::HomeRelease {
            object,
            value: released,
        } => with_site(
            json!({ "kind": "home_release", "object_id": object.declaration_index(), "value": value(released),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::HomeReleaseIfLive {
            object,
            value: released,
        } => with_site(
            json!({ "kind": "home_release_if_live", "object_id": object.declaration_index(), "value": value(released),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::OwnedFieldResidenceRelease { mode, field, base } => {
            let mut encoded = with_site(json!({ "kind": "field_residence_release",
                "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base),
            }), required_site(diagnostic_site, abi_input.is_some())?)?;
            if *mode == crate::mir::instruction::FieldResidenceEndModeV1::DynamicResidence {
                encoded["transaction"] = "take_dynamic".into();
            }
            encoded
        },
        InvokeOperation::OwnedObjectFieldRelease { field, base, child } => with_site(
            json!({ "kind": "object_field_release",
                "object_id": field.object().declaration_index(),
                "field_ordinal": field.declaration_ordinal(), "base": value(base),
                "child_object_id": child.declaration_index(),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
        InvokeOperation::ReclaimUnpublished {
            object,
            value: reclaimed,
        } => with_site(
            json!({ "kind": "reclaim_unpublished", "object_id": object.declaration_index(), "value": value(reclaimed),
            }),
            required_site(diagnostic_site, abi_input.is_some())?,
        )?,
    })
}

fn require_native_input<'input, 'module>(
    input: Option<&'input PublishedLifecyclePhysicalAbiInputV1<'module>>,
) -> Result<&'input PublishedLifecyclePhysicalAbiInputV1<'module>, String> {
    input
        .filter(|input| input.program().is_native_array())
        .ok_or_else(|| fault("native-array-input-missing"))
}

fn with_site(mut operation: Value, site: Option<u64>) -> Result<Value, String> {
    if let Some(site) = site {
        operation
            .as_object_mut()
            .ok_or_else(|| fault("operation-object"))?
            .insert("site".into(), json!(site));
    }
    Ok(operation)
}

/// Shared descriptor spelling; only the Call/source owners issue an operand.
pub(super) fn encode_string_operand_v1(operand: &crate::mir::instruction::StringInvokeOperand) -> Value {
    json!(operand)
}

/// One wire owner for complete End plans, shared by all typed operations.
fn encode_end(end: &[crate::mir::instruction::ObjectEndStepV1]) -> Vec<Value> {
    use crate::mir::instruction::{FieldResidenceEndModeV1 as Mode, ObjectEndStepV1 as Step};
    end.iter().map(|step| match step {
        Step::FieldResidence { mode, field } => json!({
            "kind": match mode { Mode::ArrayResidence => "array_field", Mode::DynamicResidence => "dynamic_field" },
            "field_ordinal": field.declaration_ordinal(),
        }),
        Step::ObjectField { field, child } => json!({
            "kind":"object_field", "field_ordinal":field.declaration_ordinal(),
            "child_object_id":child.declaration_index(),
        }),
        Step::ReleaseOuter => json!({"kind":"release_outer"}),
    }).collect()
}

fn encode_container_new(kind: &str, placement: crate::mir::instruction::MapPlacementV1) -> serde_json::Value {
    match placement {
        crate::mir::instruction::MapPlacementV1::Local => json!({"kind": kind}),
        crate::mir::instruction::MapPlacementV1::DirectCounted =>
            json!({"kind": kind, "placement": "direct_counted"}),
    }
}

fn encode_ownership_target(wire: &mut serde_json::Value, target: crate::mir::instruction::CountedBoxTargetV1) {
    use crate::mir::instruction::CountedBoxTargetV1;
    match target {
        CountedBoxTargetV1::Object(object) => {
            wire["object_id"] = json!(object.declaration_index());
        }
        CountedBoxTargetV1::Map => wire["builtin_target"] = json!("map"),
        CountedBoxTargetV1::Array => wire["builtin_target"] = json!("array"),
    }
}
