use super::*;

fn make_registry_dispatch(child_name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "Registry.try_lower/1".to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.extend([
        MirInstruction::NewBox {
            dst: ValueId::new(2),
            target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
            args: vec![],
        },
        MirInstruction::call(
            Some(ValueId::new(3)),
            Callee::Method {
                box_name: "RuntimeDataBox".to_string(),
                method: "length".to_string(),
                receiver: Some(ValueId::new(2)),
                certainty: TypeCertainty::Union,
                box_kind: CalleeBoxKind::RuntimeData,
            },
            vec![],
            EffectMask::PURE,
        ),
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::Integer(0),
        },
        MirInstruction::Compare {
            dst: ValueId::new(5),
            op: CompareOp::Lt,
            lhs: ValueId::new(4),
            rhs: ValueId::new(3),
        },
    ]);
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(5),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(5),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut match_block = BasicBlock::new(BasicBlockId::new(1));
    match_block.instructions.extend([
        MirInstruction::call(
            Some(ValueId::new(6)),
            Callee::Method {
                box_name: "RuntimeDataBox".to_string(),
                method: "get".to_string(),
                receiver: Some(ValueId::new(2)),
                certainty: TypeCertainty::Union,
                box_kind: CalleeBoxKind::RuntimeData,
            },
            vec![ValueId::new(4)],
            EffectMask::PURE,
        ),
        MirInstruction::Const {
            dst: ValueId::new(7),
            value: ConstValue::String("return.int".to_string()),
        },
        MirInstruction::Compare {
            dst: ValueId::new(8),
            op: CompareOp::Eq,
            lhs: ValueId::new(6),
            rhs: ValueId::new(7),
        },
    ]);
    match_block.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(8),
        then_bb: BasicBlockId::new(2),
        else_bb: BasicBlockId::new(5),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut child_block = BasicBlock::new(BasicBlockId::new(2));
    child_block.instructions.extend([
        MirInstruction::call(
            Some(ValueId::new(9)),
            Callee::Global(crate::mir::test_global_target(child_name)),
            vec![ValueId::new(1)],
            EffectMask::PURE,
        ),
        MirInstruction::Const {
            dst: ValueId::new(10),
            value: ConstValue::Void,
        },
        MirInstruction::Compare {
            dst: ValueId::new(11),
            op: CompareOp::Ne,
            lhs: ValueId::new(9),
            rhs: ValueId::new(10),
        },
    ]);
    child_block.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(11),
        then_bb: BasicBlockId::new(3),
        else_bb: BasicBlockId::new(5),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut return_child = BasicBlock::new(BasicBlockId::new(3));
    return_child.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(9)),
    });
    let mut return_void = BasicBlock::new(BasicBlockId::new(5));
    return_void.instructions.push(MirInstruction::Const {
        dst: ValueId::new(12),
        value: ConstValue::Void,
    });
    return_void.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(12)),
    });

    function.blocks.insert(BasicBlockId::new(1), match_block);
    function.blocks.insert(BasicBlockId::new(2), child_block);
    function.blocks.insert(BasicBlockId::new(3), return_child);
    function.blocks.insert(BasicBlockId::new(5), return_void);
    function
}

fn make_string_or_void_child(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(2),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut text_block = BasicBlock::new(BasicBlockId::new(1));
    text_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::String("ok".to_string()),
    });
    text_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    let mut void_block = BasicBlock::new(BasicBlockId::new(2));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(4),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(4)),
    });
    function.blocks.insert(BasicBlockId::new(1), text_block);
    function.blocks.insert(BasicBlockId::new(2), void_block);
    function
}

fn make_unsupported_child(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(MirInstruction::call(
        Some(ValueId::new(2)),
        Callee::Method {
            box_name: "UnknownBox".to_string(),
            method: "unknown".to_string(),
            receiver: Some(ValueId::new(1)),
            certainty: TypeCertainty::Union,
            box_kind: CalleeBoxKind::RuntimeData,
        },
        vec![],
        EffectMask::PURE,
    ));
    entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    function
}
