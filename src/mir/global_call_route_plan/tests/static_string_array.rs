use super::*;

fn method_call(
    dst: Option<ValueId>,
    box_name: &str,
    method: &str,
    receiver: ValueId,
    args: Vec<ValueId>,
) -> MirInstruction {
    MirInstruction::call(
        dst,
        Callee::Method {
            box_name: box_name.to_string(),
            method: method.to_string(),
            receiver: Some(receiver),
            certainty: TypeCertainty::Known,
            box_kind: CalleeBoxKind::RuntimeData,
        },
        args,
        EffectMask::PURE,
    )
}

fn static_string_array_function(name: &str) -> MirFunction {
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![],
            return_type: MirType::Box("ArrayBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let block = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(1),
            target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
            args: vec![],
        },
        MirInstruction::Copy {
            dst: ValueId::new(2),
            src: ValueId::new(1),
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::String("if.compare.intint".to_string()),
        },
        method_call(
            Some(ValueId::new(4)),
            "ArrayBox",
            "push",
            ValueId::new(2),
            vec![ValueId::new(2), ValueId::new(3)],
        ),
        MirInstruction::Const {
            dst: ValueId::new(5),
            value: ConstValue::String("return.int".to_string()),
        },
        method_call(
            Some(ValueId::new(6)),
            "ArrayBox",
            "push",
            ValueId::new(2),
            vec![ValueId::new(2), ValueId::new(5)],
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    callee
}
