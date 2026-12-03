use super::*;

#[test]
fn refresh_module_global_call_routes_accepts_scalar_void_guard_in_string_or_void_body() {
    let mut module = MirModule::new("global_call_scalar_void_guard_string_body_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.lower_bool/1",
        Some(ValueId::new(40)),
        vec![ValueId::new(1)],
    );
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.lower_bool/1".to_string(),
            params: vec![MirType::String],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.params = vec![ValueId::new(1)];
    let entry = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(11),
            value: ConstValue::Bool(true),
        },
        MirInstruction::Const {
            dst: ValueId::new(12),
            value: ConstValue::Integer(1),
        },
        MirInstruction::Const {
            dst: ValueId::new(3),
            value: ConstValue::Void,
        },
        MirInstruction::Select {
            dst: ValueId::new(2),
            cond: ValueId::new(11),
            then_val: ValueId::new(12),
            else_val: ValueId::new(3),
        },
        MirInstruction::Compare {
            dst: ValueId::new(4),
            op: CompareOp::Eq,
            lhs: ValueId::new(2),
            rhs: ValueId::new(3),
        },
    ]);
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(4),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut null_block = BasicBlock::new(BasicBlockId::new(1));
    null_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(5),
        value: ConstValue::Void,
    });
    null_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(5)),
    });

    let mut non_null = BasicBlock::new(BasicBlockId::new(2));
    non_null.instructions.extend([
        MirInstruction::Phi {
            dst: ValueId::new(6),
            inputs: vec![(BasicBlockId::new(0), ValueId::new(2))],
            type_hint: Some(MirType::Unknown),
        },
        MirInstruction::Const {
            dst: ValueId::new(7),
            value: ConstValue::Integer(1),
        },
        MirInstruction::Compare {
            dst: ValueId::new(8),
            op: CompareOp::Eq,
            lhs: ValueId::new(6),
            rhs: ValueId::new(7),
        },
    ]);
    non_null.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(8),
        then_bb: BasicBlockId::new(3),
        else_bb: BasicBlockId::new(4),
        then_edge_args: None,
        else_edge_args: None,
    });

    let mut true_block = BasicBlock::new(BasicBlockId::new(3));
    true_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(9),
        value: ConstValue::String("true-json".to_string()),
    });
    true_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(9)),
    });

    let mut false_block = BasicBlock::new(BasicBlockId::new(4));
    false_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(10),
        value: ConstValue::String("false-json".to_string()),
    });
    false_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(10)),
    });

    callee.blocks.insert(BasicBlockId::new(1), null_block);
    callee.blocks.insert(BasicBlockId::new(2), non_null);
    callee.blocks.insert(BasicBlockId::new(3), true_block);
    callee.blocks.insert(BasicBlockId::new(4), false_block);

    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.lower_bool/1".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(
        route.target_shape(),
        None,
        "reason={:?} blocker={:?}/{:?}",
        route.target_shape_reason(),
        route.target_shape_blocker_symbol(),
        route.target_shape_blocker_reason()
    );
    assert_eq!(
        route.proof(),
        "typed_global_call_generic_string_or_void_sentinel"
    );
    assert_eq!(route.return_shape(), Some("string_handle_or_null"));
}
