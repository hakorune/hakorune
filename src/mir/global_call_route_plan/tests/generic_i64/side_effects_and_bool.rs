use super::*;

fn module_with_print_destination(
    module_name: &str,
    print_destination: Option<ValueId>,
    returned: ValueId,
) -> MirModule {
    let mut module = MirModule::new(module_name.to_string());
    let caller =
        make_function_with_global_call_args("Helper.debug_flag/0", Some(ValueId::new(7)), vec![]);
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.debug_flag/0".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let block = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(1),
            value: ConstValue::Integer(1),
        },
        MirInstruction::call(
            print_destination,
            Callee::Global(crate::mir::test_global_target("print".to_string())),
            vec![ValueId::new(1)],
            EffectMask::IO,
        ),
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(returned),
    });
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.debug_flag/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    module
}

#[test]
fn refresh_module_global_call_routes_rejects_print_used_dst_in_generic_i64_body() {
    let module = module_with_print_destination(
        "global_call_generic_i64_print_used_dst_test",
        Some(ValueId::new(2)),
        ValueId::new(2),
    );
    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), None);
    assert_ne!(route.proof(), "typed_global_call_generic_i64");
}

#[test]
fn refresh_module_global_call_routes_accepts_bool_return_generic_i64_body() {
    let mut module = MirModule::new("global_call_generic_i64_bool_return_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.is_blank/1",
        Some(ValueId::new(7)),
        vec![ValueId::new(1)],
    );
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.is_blank/1".to_string(),
            params: vec![MirType::String],
            return_type: MirType::Bool,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.params = vec![ValueId::new(1)];
    let block = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(2),
            value: ConstValue::String(" ".to_string()),
        },
        MirInstruction::Compare {
            dst: ValueId::new(3),
            op: CompareOp::Eq,
            lhs: ValueId::new(1),
            rhs: ValueId::new(2),
        },
    ]);
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.is_blank/1".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(
        route.target_shape(),
        Some("generic_i64_body"),
        "reason={:?}",
        route.target_shape_reason()
    );
    assert_eq!(route.proof(), "typed_global_call_generic_i64");
    assert_eq!(route.return_shape(), Some("ScalarI64"));
}

#[test]
fn refresh_module_global_call_routes_accepts_i64_bool_phi_in_generic_i64_body() {
    let mut module = MirModule::new("global_call_generic_i64_bool_phi_test".to_string());
    let caller =
        make_function_with_global_call_args("Helper.bool_phi/0", Some(ValueId::new(7)), vec![]);
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.bool_phi/0".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee
        .metadata
        .value_types
        .insert(ValueId::new(4), MirType::Bool);
    let entry = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(MirInstruction::Const {
        dst: ValueId::new(1),
        value: ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(1),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut yes_block = BasicBlock::new(BasicBlockId::new(1));
    yes_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Integer(1),
    });
    yes_block.set_terminator(MirInstruction::Jump {
        target: BasicBlockId::new(3),
        edge_args: None,
    });
    let mut no_block = BasicBlock::new(BasicBlockId::new(2));
    no_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Integer(0),
    });
    no_block.set_terminator(MirInstruction::Jump {
        target: BasicBlockId::new(3),
        edge_args: None,
    });
    let mut merge_block = BasicBlock::new(BasicBlockId::new(3));
    merge_block.instructions.push(MirInstruction::Phi {
        dst: ValueId::new(4),
        inputs: vec![
            (BasicBlockId::new(1), ValueId::new(2)),
            (BasicBlockId::new(2), ValueId::new(3)),
        ],
        type_hint: Some(MirType::Bool),
    });
    merge_block.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(4),
        then_bb: BasicBlockId::new(4),
        else_bb: BasicBlockId::new(5),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut ret_yes = BasicBlock::new(BasicBlockId::new(4));
    ret_yes.instructions.push(MirInstruction::Const {
        dst: ValueId::new(5),
        value: ConstValue::Integer(1),
    });
    ret_yes.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(5)),
    });
    let mut ret_no = BasicBlock::new(BasicBlockId::new(5));
    ret_no.instructions.push(MirInstruction::Const {
        dst: ValueId::new(6),
        value: ConstValue::Integer(0),
    });
    ret_no.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(6)),
    });
    callee.blocks.insert(BasicBlockId::new(1), yes_block);
    callee.blocks.insert(BasicBlockId::new(2), no_block);
    callee.blocks.insert(BasicBlockId::new(3), merge_block);
    callee.blocks.insert(BasicBlockId::new(4), ret_yes);
    callee.blocks.insert(BasicBlockId::new(5), ret_no);
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.bool_phi/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), Some("generic_i64_body"));
    assert_eq!(route.target_shape_reason(), None);
    assert_eq!(route.proof(), "typed_global_call_generic_i64");
    assert_eq!(route.return_shape(), Some("ScalarI64"));
}
