//! Canonical fallible transport preserves the selected call, not a display name.
use crate::mir::{
    definitions::Callee,
    instruction::{InvokeCallResultKind, InvokeOperation},
    MirInstruction,
};
use hakorune_mir_defs::{CanonicalGlobalTargetV1, CanonicalSameModuleGlobalTargetV1};
use serde_json::{json, Value};
use crate::mir::instruction::plugin_wire::PluginWireDeclarations;

pub(super) fn call_payload(call: &crate::mir::definitions::MirCall) -> Result<Value, String> {
    let Callee::Global(CanonicalGlobalTargetV1::SameModule(
        CanonicalSameModuleGlobalTargetV1::StaticBoxMethod {
            owner,
            method,
            arity,
        },
    )) = &call.callee
    else {
        return Err("[freeze:contract][mir-json/call-target-outside-profile]".into());
    };
    Ok(json!({"dst":call.dst.map(|v|v.as_u32()),
        "target":{"namespace":"static_box_method","owner":owner,"name":method,"arity":arity},
        "args":call.args.iter().map(|v|v.as_u32()).collect::<Vec<_>>(),
        "flags":{"tail_call":call.flags.tail_call,"no_return":call.flags.no_return,"can_inline":call.flags.can_inline,"is_constructor":call.flags.is_constructor},
        "effects_bits":call.effects.bits()}))
}

pub(super) fn emit(
    inst: &MirInstruction,
    transport: super::super::canonical_transport::TransportV1,
    plugin_declarations: Option<&mut PluginWireDeclarations>,
) -> Result<Value, String> {
    if !transport.canonical() {
        return Err("[freeze:contract][mir-json/invoke-requires-canonical-transport]".into());
    }
    Ok(match inst {
        MirInstruction::Invoke { operation, fault_frame, normal_landing, fault_landing } => {
            let outside = "[freeze:contract][mir-json/invoke-operation-outside-profile]";
            let operation = match operation {
                InvokeOperation::Call { call, result: InvokeCallResultKind::I64 } => {
                    if call.dst.is_some() {
                        return Err("[freeze:contract][mir-json/invoke-embedded-result]".into());
                    }
                    json!({"kind":"call","result":"i64","call":call_payload(call)?})
                }
                InvokeOperation::PluginInvoke(call) => plugin_declarations.ok_or(outside)?.operation(call)?,
                InvokeOperation::String(operation) =>
                    crate::mir::public_seed_profile::encode_string_invoke(operation).ok_or(outside)?,
                operation if transport.boxes() => super::boxes::row(operation).ok_or(outside)?.to_json(),
                operation => crate::mir::public_seed_profile::encode_array_invoke(operation).ok_or(outside)?,
            };
            json!({"op":"invoke", "operation":operation, "fault_frame":fault_frame.as_u32(),
                "normal":normal_landing.as_u32(), "fault":fault_landing.as_u32()})
        }
        MirInstruction::InvokeNormalResult { invoke_block, dst } => {
            json!({"op": "invoke_normal_result", "invoke_block": invoke_block.as_u32(), "dst": dst.as_u32()})
        }
        MirInstruction::ReturnFault { fault_frame } => {
            json!({"op": "return_fault", "fault_frame": fault_frame.as_u32()})
        }
        _ => return Err("[freeze:contract][mir-json/invoke-operation-outside-profile]".into()),
    })
}

pub(super) fn string_seed_read(row: &MirInstruction) -> Option<Value> {
    use MirInstruction as I;
    Some(match row {
        I::StringResidenceInstall { value, replaces: None, returning: false } =>
            json!({"op":"string_residence_install", "value":value.as_u32()}),
        _ => return crate::mir::public_seed_profile::encode_string_read(row),
    })
}
