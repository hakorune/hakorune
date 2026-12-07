use super::rewrite_value_uses_in_instruction;
use crate::mir::definitions::call_unified::{Callee, CalleeBoxKind, TypeCertainty};
use crate::mir::{EffectMask, MirInstruction, ValueId};

#[test]
fn simplify_cfg_call_use_rewrite_preserves_typed_targets_and_args() {
    let from = ValueId::new(1);
    let to = ValueId::new(2);
    let mut instruction = MirInstruction::call(
        Some(ValueId::new(30)),
        Callee::Closure {
            params: vec!["x".to_string()],
            captures: vec![("a".to_string(), from), ("b".to_string(), from)],
            me_capture: Some(from),
        },
        vec![from, ValueId::new(4)],
        EffectMask::PURE,
    );

    rewrite_value_uses_in_instruction(&mut instruction, from, to);

    let MirInstruction::Call(call) = instruction else {
        panic!("typed Call shape changed");
    };
    let Callee::Closure {
        captures,
        me_capture,
        ..
    } = call.callee
    else {
        panic!("typed closure shape changed");
    };
    assert_eq!(call.dst, Some(ValueId::new(30)));
    assert_eq!(
        captures
            .into_iter()
            .map(|(_, value)| value)
            .collect::<Vec<_>>(),
        vec![to, to]
    );
    assert_eq!(me_capture, Some(to));
    assert_eq!(call.args, vec![to, ValueId::new(4)]);
}

#[test]
fn simplify_cfg_call_use_rewrite_keeps_targetless_callees_empty() {
    let from = ValueId::new(1);
    let to = ValueId::new(2);
    let mut shapes = vec![
        Callee::Global(crate::mir::test_global_target("f".to_string())),
        Callee::Extern("env.f".to_string()),
        Callee::Constructor {
            box_type: "Box".to_string(),
        },
        Callee::Method {
            box_name: "Box".to_string(),
            method: "f".to_string(),
            receiver: None,
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::UserDefined,
        },
    ];
    for callee in &mut shapes {
        let mut instruction =
            MirInstruction::call(None, callee.clone(), vec![from], EffectMask::PURE);
        rewrite_value_uses_in_instruction(&mut instruction, from, to);
        let MirInstruction::Call(call) = instruction else {
            panic!("targetless Call shape changed");
        };
        assert_eq!(call.callee, *callee);
        assert_eq!(call.args, vec![to]);
    }
}
