use super::*;

#[test]
fn refresh_module_global_call_routes_marks_void_sentinel_const_reason() {
    let mut module = MirModule::new("global_call_void_const_reason_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.flag/1",
        Some(ValueId::new(7)),
        vec![ValueId::new(1)],
    );
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.flag/1".to_string(),
            params: vec![MirType::String],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.params = vec![ValueId::new(1)];
    let block = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Void,
    });
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    module.functions.insert("main".to_string(), caller);
    module.functions.insert("Helper.flag/1".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), None);
    assert_eq!(
        route.target_shape_reason(),
        Some("generic_string_unsupported_void_sentinel_const")
    );
    assert_eq!(route.target_shape_blocker_symbol(), None);
    assert_eq!(route.target_shape_blocker_reason(), None);
}

#[test]
fn refresh_module_global_call_routes_marks_object_return_abi_reason() {
    let mut module = MirModule::new("global_call_object_return_reason_test".to_string());
    let caller = make_function_with_global_call_args("Helper.map/0", Some(ValueId::new(7)), vec![]);
    let callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.map/0".to_string(),
            params: vec![],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    module.functions.insert("main".to_string(), caller);
    module.functions.insert("Helper.map/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), None);
    assert_eq!(
        route.target_shape_reason(),
        Some("generic_string_return_object_abi_not_handle_compatible")
    );
    assert_eq!(route.target_shape_blocker_symbol(), None);
    assert_eq!(route.target_shape_blocker_reason(), None);
}

#[test]
fn refresh_module_global_call_routes_accepts_map_handle_child_field_get_string_body() {
    let mut module = MirModule::new("global_call_map_child_field_get_string_test".to_string());
    let mut caller =
        make_function_with_global_call_args("Helper.get_value/0", Some(ValueId::new(7)), vec![]);

    caller
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .unwrap()
        .add_instruction(MirInstruction::Call(
            crate::mir::definitions::MirCall::global(
                Some(ValueId::new(8)),
                crate::mir::test_global_target("Helper.make_map/0".to_string()),
                vec![],
            ),
        ));

    let mut make_map = MirFunction::new(
        FunctionSignature {
            name: "Helper.make_map/0".to_string(),
            params: vec![],
            return_type: MirType::Box("MapBox".to_string()),
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let make_map_entry = make_map.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    make_map_entry.instructions.push(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    make_map_entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(1)),
    });

    let mut get_value = MirFunction::new(
        FunctionSignature {
            name: "Helper.get_value/0".to_string(),
            params: vec![],
            return_type: MirType::String,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    get_value
        .metadata
        .value_types
        .insert(ValueId::new(2), MirType::String);
    let get_value_entry = get_value.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    get_value_entry.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    get_value_entry.instructions.push(MirInstruction::FieldGet {
        dst: ValueId::new(2),
        base: ValueId::new(1),
        field: "value".to_string(),
        declared_type: None,
    });
    get_value_entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });

    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.make_map/0".to_string(), make_map);
    module
        .functions
        .insert("Helper.get_value/0".to_string(), get_value);

    refresh_module_global_call_routes(&mut module);

    let child_route = module.functions["main"]
        .metadata
        .global_call_routes
        .iter()
        .find(|route| route.callee_name() == "Helper.make_map/0")
        .expect("child map factory route");
    assert_eq!(child_route.reason(), None);
    assert_eq!(child_route.return_shape(), Some("map_handle"));
    assert_eq!(child_route.target_result_box_name(), Some("MapBox"));

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.reason(), None, "{route:?}");
    assert_eq!(route.return_shape(), Some("string_handle"));
    assert_eq!(route.definition_owner(), "module_generic");
    assert_eq!(route.proof(), "typed_global_call_generic_pure_string");
}

#[test]
fn refresh_module_global_call_routes_accepts_same_module_bool_return() {
    let mut module = MirModule::new("global_call_same_module_bool_return_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.is_zero/1",
        Some(ValueId::new(7)),
        vec![ValueId::new(1)],
    );
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.is_zero/1".to_string(),
            params: vec![MirType::Integer],
            return_type: MirType::Bool,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.params = vec![ValueId::new(1)];
    let entry = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Integer(0),
    });
    entry.instructions.push(MirInstruction::Compare {
        dst: ValueId::new(3),
        op: CompareOp::Eq,
        lhs: ValueId::new(1),
        rhs: ValueId::new(2),
    });
    entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.is_zero/1".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.reason(), None);
    assert_eq!(route.return_shape(), Some("ScalarI64"));
    assert_eq!(route.target_result_box_name(), None);
    assert_eq!(route.definition_owner(), "generic_i64_or_leaf");
    assert_eq!(route.proof(), "typed_global_call_generic_i64");
}

#[test]
fn refresh_module_global_call_routes_marks_void_signature_object_or_void_return_reason() {
    let mut module =
        MirModule::new("global_call_void_signature_object_return_reason_test".to_string());
    let caller =
        make_function_with_global_call_args("Helper.entries/0", Some(ValueId::new(7)), vec![]);
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.entries/0".to_string(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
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
    let mut void_block = BasicBlock::new(BasicBlockId::new(1));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    let mut object_block = BasicBlock::new(BasicBlockId::new(2));
    object_block.instructions.push(MirInstruction::NewBox {
        dst: ValueId::new(3),
        target: crate::mir::ConstructionTarget::Named("ArrayBox".to_string()),
        args: vec![],
    });
    object_block.instructions.push(MirInstruction::Copy {
        dst: ValueId::new(4),
        src: ValueId::new(3),
    });
    object_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(4)),
    });
    callee.blocks.insert(BasicBlockId::new(1), void_block);
    callee.blocks.insert(BasicBlockId::new(2), object_block);
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.entries/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_return_type(), Some("void".to_string()));
    assert_eq!(route.target_shape(), None);
    assert_eq!(
        route.target_shape_reason(),
        Some("generic_string_return_object_abi_not_handle_compatible")
    );
    assert_eq!(route.target_shape_blocker_symbol(), None);
    assert_eq!(route.target_shape_blocker_reason(), None);
}
