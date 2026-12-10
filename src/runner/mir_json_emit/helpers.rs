use crate::mir::definitions::call_unified::Callee;
use serde_json::json;

/// Helper: Emit unified mir_call JSON (v1 format)
/// Supports all 6 Callee types in a single unified JSON structure
pub(crate) fn emit_unified_mir_call(
    dst: Option<u32>,
    callee: &Callee,
    args: &[u32],
    effects: &[&str],
) -> serde_json::Value {
    let mut call_obj = json!({
        "op": "mir_call",
        "dst": dst,
        "mir_call": {
            "args": args,
            "effects": effects,
            "flags": {}
        }
    });

    // Generate Callee-specific mir_call structure
    match callee {
        Callee::Global(name) => {
            let wire_name = name.display_name();
            call_obj["mir_call"]["callee"] = json!({
                "type": "Global",
                "name": wire_name
            });
        }
        Callee::Method {
            box_name,
            method,
            receiver,
            certainty,
            ..
        } => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "Method",
                "box_name": box_name,
                "name": method,
                "receiver": receiver.map(|v| v.as_u32()),
                "certainty": match certainty { crate::mir::definitions::call_unified::TypeCertainty::Known => "Known", crate::mir::definitions::call_unified::TypeCertainty::Union => "Union" }
            });
        }
        Callee::SameModuleInstance { key, receiver } => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "SameModuleInstance",
                "namespace": "InstanceBoxMethod",
                "owner": key.owner(),
                "name": key.name(),
                "arity": key.arity(),
                "receiver": receiver.as_u32()
            });
        }
        Callee::BirthConstructor { key, receiver } => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "BirthConstructor", "namespace": "BirthConstructor",
                "owner": key.owner(), "name": key.name(), "arity": key.arity(),
                "receiver": receiver.as_u32()
            });
        }
        Callee::Constructor { box_type } => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "Constructor",
                "name": box_type
            });
        }
        Callee::Closure {
            params,
            captures,
            me_capture,
        } => {
            let captures_json: Vec<_> = captures
                .iter()
                .map(|(name, vid)| json!([name, vid.as_u32()]))
                .collect();
            call_obj["mir_call"]["callee"] = json!({
                "type": "Closure",
                "params": params,
                "captures": captures_json,
                "me_capture": me_capture.map(|v| v.as_u32())
            });
        }
        Callee::Value(vid) => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "Value",
                "value": vid.as_u32()
            });
        }
        Callee::Extern(name) => {
            call_obj["mir_call"]["callee"] = json!({
                "type": "Extern",
                "name": name
            });
        }
    }

    call_obj
}
