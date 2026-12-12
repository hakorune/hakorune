//! Operand observations for canonical calls.

mod tests {
    use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
    use crate::mir::{
        Callee, EffectMask, MirInstruction, ValueId,
    };

    fn call(callee: Callee, dst: Option<ValueId>) -> MirInstruction {
        MirInstruction::call(
            dst,
            callee,
            vec![ValueId::new(40), ValueId::new(41)],
            EffectMask::PURE,
        )
    }

    #[test]
    fn query_call_reads_match_canonical_used_values_for_every_shape() {
        let cases = [
            (
                Callee::Global(crate::mir::test_global_target("global/2".to_string())),
                vec![],
            ),
            (Callee::Extern("env.global/2".to_string()), vec![]),
            (
                Callee::Constructor {
                    box_type: "QueryTestBox".to_string(),
                },
                vec![],
            ),
            (
                Callee::Method {
                    box_name: "QueryTestBox".to_string(),
                    method: "read".to_string(),
                    receiver: None,
                    certainty: TypeCertainty::Known,
                    box_kind: CalleeBoxKind::UserDefined,
                },
                vec![],
            ),
            (
                Callee::Method {
                    box_name: "QueryTestBox".to_string(),
                    method: "read".to_string(),
                    receiver: Some(ValueId::new(10)),
                    certainty: TypeCertainty::Known,
                    box_kind: CalleeBoxKind::RuntimeData,
                },
                vec![ValueId::new(10)],
            ),
            (Callee::Value(ValueId::new(20)), vec![ValueId::new(20)]),
            (
                Callee::Closure {
                    params: vec!["x".to_string()],
                    captures: vec![
                        ("a".to_string(), ValueId::new(30)),
                        ("b".to_string(), ValueId::new(30)),
                    ],
                    me_capture: Some(ValueId::new(31)),
                },
                vec![ValueId::new(30), ValueId::new(30), ValueId::new(31)],
            ),
        ];

        for (callee, target_operands) in cases {
            let instruction = call(callee, Some(ValueId::new(1)));
            let mut expected = target_operands;
            expected.extend([ValueId::new(40), ValueId::new(41)]);
            assert_eq!(instruction.used_values(), expected);
        }
    }

    #[test]
    fn query_call_writes_match_canonical_dst_value_and_ignore_target_shape() {
        for callee in [
            Callee::Global(crate::mir::test_global_target("global/0".to_string())),
            Callee::Value(ValueId::new(20)),
        ] {
            for dst in [Some(ValueId::new(1)), None] {
                let instruction = call(callee.clone(), dst);
                assert_eq!(instruction.dst_value(), dst);
            }
        }
    }
}
