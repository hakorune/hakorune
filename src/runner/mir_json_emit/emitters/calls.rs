use serde_json::json;

use crate::mir::definitions::Callee;
use crate::mir::{EffectMask, ValueId};

use super::super::helpers::emit_unified_mir_call;

pub(crate) fn emit_call(
    dst: &Option<ValueId>,
    callee: &Callee,
    args: &[ValueId],
    effects: &EffectMask,
) -> serde_json::Value {
    let effects = if effects.is_io() { &["IO"][..] } else { &[] };
    let args: Vec<_> = args.iter().map(|value| value.as_u32()).collect();
    emit_unified_mir_call(dst.map(|value| value.as_u32()), callee, &args, effects)
}

pub(crate) fn emit_new_box(dst: &ValueId, box_type: &str, args: &[ValueId]) -> serde_json::Value {
    let args_a: Vec<_> = args.iter().map(|v| json!(v.as_u32())).collect();
    json!({"op":"newbox","type": box_type, "args": args_a, "dst": dst.as_u32()})
}

pub(crate) fn emit_new_closure(
    dst: &ValueId,
    params: &[String],
    body_id: &Option<crate::mir::function::ClosureBodyId>,
    body: &[crate::ast::ASTNode],
    captures: &[(String, ValueId)],
    me: &Option<ValueId>,
) -> Result<serde_json::Value, String> {
    if body_id.is_some() || !body.is_empty() {
        return Err("[freeze:contract][mir-json/closure-body-wire-unavailable]".to_string());
    }

    // NewClosure is already canonicalized callsite shape.
    // Emit the empty descriptor only; a body-backed closure must not be
    // silently projected without its module metadata relation.
    let callee = Callee::Closure {
        params: params.to_vec(),
        captures: captures.to_vec(),
        me_capture: *me,
    };
    Ok(emit_unified_mir_call(Some(dst.as_u32()), &callee, &[], &[]))
}

#[cfg(test)]
mod tests {
    use super::{emit_call, emit_new_closure};
    use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
    use crate::mir::definitions::Callee;
    use crate::mir::{EffectMask, ValueId};

    #[test]
    fn canonical_profile_defaults_to_mir_call_for_method() {
        let v = emit_call(
            &Some(ValueId::new(9)),
            &Callee::Method {
                box_name: "FileBox".to_string(),
                method: "open".to_string(),
                receiver: Some(ValueId::new(1)),
                certainty: TypeCertainty::Known,
                box_kind: CalleeBoxKind::RuntimeData,
            },
            &[ValueId::new(2), ValueId::new(3)],
            &EffectMask::IO,
        );

        assert_eq!(
            v.get("op").and_then(|x| x.as_str()),
            Some("mir_call"),
            "Stage1 mainline defaults must stay on canonical mir_call"
        );
    }

    #[test]
    fn empty_new_closure_keeps_descriptor_projection() {
        let value = emit_new_closure(&ValueId::new(3), &[], &None, &[], &[], &None)
            .expect("empty closure descriptor is lossless");

        assert_eq!(value["op"].as_str(), Some("mir_call"));
        assert_eq!(
            value["mir_call"]["callee"]["type"].as_str(),
            Some("Closure")
        );
    }

    #[test]
    fn body_backed_new_closure_rejects_lossy_wire_projection() {
        let error = emit_new_closure(&ValueId::new(3), &[], &Some(7), &[], &[], &None)
            .expect_err("body identity must not be dropped");

        assert!(error.contains("closure-body-wire-unavailable"));
    }
}
