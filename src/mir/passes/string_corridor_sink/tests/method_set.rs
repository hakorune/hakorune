use super::*;
use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
use crate::mir::{Callee, ConstValue, EffectMask, MirInstruction, ValueId};

fn method_set_callee(receiver: Option<ValueId>, method: &str) -> Callee {
    Callee::Method {
        box_name: "ArrayBox".to_string(),
        method: method.to_string(),
        receiver,
        certainty: TypeCertainty::Union,
        box_kind: CalleeBoxKind::UserDefined,
    }
}

#[test]
fn rewrite_method_set_value_preserves_typed_call_fields_and_replaces_only_value() {
    let callee = method_set_callee(Some(ValueId(1)), "set");
    let inst = MirInstruction::call(
        Some(ValueId(9)),
        callee.clone(),
        vec![ValueId(2), ValueId(3)],
        EffectMask::READ,
    );

    let rewritten = rewrite_method_set_value(&inst, ValueId(4)).expect("set call rewrite");
    match rewritten {
        MirInstruction::Call(call) => {
            assert_eq!(call.dst, Some(ValueId(9)));
            assert_eq!(call.callee, callee);
            assert_eq!(call.args, vec![ValueId(2), ValueId(4)]);
            assert_eq!(call.effects, EffectMask::READ);
        }
        other => panic!("expected canonical method-set Call, got {other:?}"),
    }
}

#[test]
fn rewrite_method_set_value_rejects_finite_non_method_set_shapes() {
    let base_args = vec![ValueId(2), ValueId(3)];
    let cases = vec![
        (
            "method-none",
            MirInstruction::call(
                Some(ValueId(9)),
                method_set_callee(None, "set"),
                base_args.clone(),
                EffectMask::READ,
            ),
        ),
        (
            "global",
            MirInstruction::call(
                Some(ValueId(9)),
                Callee::Global(crate::mir::test_global_target("array.set/2".to_string())),
                base_args.clone(),
                EffectMask::READ,
            ),
        ),
        (
            "missing-callee",
            MirInstruction::call(
                Some(ValueId(9)),
                Callee::Value(ValueId(99)),
                base_args.clone(),
                EffectMask::READ,
            ),
        ),
        (
            "wrong-method",
            MirInstruction::call(
                Some(ValueId(9)),
                method_set_callee(Some(ValueId(1)), "get"),
                base_args.clone(),
                EffectMask::READ,
            ),
        ),
        (
            "wrong-arity",
            MirInstruction::call(
                Some(ValueId(9)),
                method_set_callee(Some(ValueId(1)), "set"),
                vec![ValueId(2)],
                EffectMask::READ,
            ),
        ),
        (
            "non-call",
            MirInstruction::Const {
                dst: ValueId(9),
                value: ConstValue::Integer(0),
            },
        ),
    ];

    for (label, inst) in cases {
        assert!(
            rewrite_method_set_value(&inst, ValueId(4)).is_none(),
            "{label} must not publish a replacement"
        );
    }
}
