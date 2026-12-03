use super::*;

#[test]
fn void_sentinel_route_reports_the_blocking_child() {
    let module_name = "global_call_void_sentinel_return_child_test";
    let blocker_symbol = "Helper.pending/0";
    let condition = MirInstruction::Const {
        dst: ValueId::new(1),
        value: ConstValue::Bool(true),
    };
    let when_true = MirInstruction::LegacyCallV0 {
        dst: Some(ValueId::new(2)),
        func: ValueId::INVALID,
        callee: Some(Callee::Global(crate::mir::test_global_target(
            blocker_symbol.to_string(),
        ))),
        args: vec![],
        effects: EffectMask::PURE,
    };
    let mut module = MirModule::new(module_name.to_string());
    let caller =
        make_function_with_global_call_args("Helper.maybe_text/0", Some(ValueId::new(7)), vec![]);
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.maybe_text/0".to_string(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let entry = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.push(condition);
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(1),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut text_block = BasicBlock::new(BasicBlockId::new(1));
    text_block.instructions.push(when_true);
    text_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    let mut void_block = BasicBlock::new(BasicBlockId::new(2));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    let pending = MirFunction::new(
        FunctionSignature {
            name: blocker_symbol.to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.blocks.insert(BasicBlockId::new(1), text_block);
    callee.blocks.insert(BasicBlockId::new(2), void_block);
    module.functions.insert("main".to_string(), caller);
    module.functions.insert(blocker_symbol.to_string(), pending);
    module
        .functions
        .insert("Helper.maybe_text/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert!(route.target_exists());
    assert_eq!(route.target_symbol(), Some("Helper.maybe_text/0"));
    assert_eq!(route.target_return_type(), Some("void".to_string()));
    assert_eq!(route.target_shape(), None);
    assert_eq!(
        route.target_shape_reason(),
        Some("generic_string_global_target_shape_unknown")
    );
    assert_eq!(route.target_shape_blocker_symbol(), Some(blocker_symbol));
    assert_eq!(
        route.target_shape_blocker_reason(),
        Some("generic_string_no_string_surface")
    );
}

#[test]
fn refresh_module_global_call_routes_marks_void_typed_call_result_child_blocker() {
    let mut module = MirModule::new("global_call_void_typed_call_child_blocker_test".to_string());
    let caller =
        make_function_with_global_call_args("Helper.maybe_text/0", Some(ValueId::new(7)), vec![]);
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.maybe_text/0".to_string(),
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
    let mut child_block = BasicBlock::new(BasicBlockId::new(1));
    child_block.instructions.push(MirInstruction::LegacyCallV0 {
        dst: Some(ValueId::new(2)),
        func: ValueId::INVALID,
        callee: Some(Callee::Global(crate::mir::test_global_target(
            "Helper.pending/0".to_string(),
        ))),
        args: vec![],
        effects: EffectMask::PURE,
    });
    child_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    let mut void_block = BasicBlock::new(BasicBlockId::new(2));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    callee
        .metadata
        .value_types
        .insert(ValueId::new(2), MirType::Void);
    let pending = MirFunction::new(
        FunctionSignature {
            name: "Helper.pending/0".to_string(),
            params: vec![],
            return_type: MirType::Integer,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    callee.blocks.insert(BasicBlockId::new(1), child_block);
    callee.blocks.insert(BasicBlockId::new(2), void_block);
    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.pending/0".to_string(), pending);
    module
        .functions
        .insert("Helper.maybe_text/0".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), None);
    assert_eq!(
        route.target_shape_reason(),
        Some("generic_string_global_target_shape_unknown")
    );
    assert_eq!(
        route.target_shape_blocker_symbol(),
        Some("Helper.pending/0")
    );
    assert_eq!(
        route.target_shape_blocker_reason(),
        Some("generic_string_no_string_surface")
    );
}

#[test]
fn string_return_blocker_ignores_direct_string_child_targets() {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "Helper.maybe_text/0".to_string(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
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
    let mut text_block = BasicBlock::new(BasicBlockId::new(1));
    text_block.instructions.push(MirInstruction::LegacyCallV0 {
        dst: Some(ValueId::new(2)),
        func: ValueId::INVALID,
        callee: Some(Callee::Global(crate::mir::test_global_target(
            "Helper.text/0".to_string(),
        ))),
        args: vec![],
        effects: EffectMask::PURE,
    });
    text_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    let mut void_block = BasicBlock::new(BasicBlockId::new(2));
    void_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Void,
    });
    void_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(3)),
    });
    function.blocks.insert(BasicBlockId::new(1), text_block);
    function.blocks.insert(BasicBlockId::new(2), void_block);
    let mut targets = BTreeMap::new();
    targets.insert(
        "Helper.text/0".to_string(),
        GlobalCallTargetFacts::present_with_shape(0, GlobalCallTargetShape::GenericPureStringBody),
    );

    assert_eq!(
        generic_string_void_sentinel_return_global_blocker(&function, &targets),
        None
    );
}

#[test]
fn return_profile_follows_copied_child_contract_despite_void_metadata() {
    let mut parent = MirFunction::new(
        FunctionSignature {
            name: "Helper.resolve/0".to_string(),
            params: vec![],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let child = "Helper.child/0";
    let result = ValueId::new(1);
    let copied = ValueId::new(2);
    parent.metadata.value_types.insert(result, MirType::Void);
    parent.metadata.value_types.insert(copied, MirType::Void);
    let entry = parent.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.add_instruction(MirInstruction::LegacyCallV0 {
        dst: Some(result),
        func: ValueId::INVALID,
        callee: Some(Callee::Global(crate::mir::test_global_target(
            child.to_string(),
        ))),
        args: vec![],
        effects: EffectMask::PURE,
    });
    entry.add_instruction(MirInstruction::Copy {
        dst: copied,
        src: result,
    });
    entry.set_terminator(MirInstruction::Return {
        value: Some(copied),
    });

    let facts = |target| {
        std::collections::BTreeMap::from([(
            child.to_string(),
            crate::mir::global_call_route_plan::test_support::target_facts(
                child,
                0,
                MirType::Void,
                target,
            ),
        )])
    };
    assert!(
        crate::mir::global_call_route_plan::test_support::has_string_or_void_return_profile(
            &parent,
            &facts(crate::mir::global_call_route_plan::test_support::Target::StringOrVoid)
        )
    );
    assert!(
        !crate::mir::global_call_route_plan::test_support::has_string_or_void_return_profile(
            &parent,
            &facts(crate::mir::global_call_route_plan::test_support::Target::Void)
        )
    );
}
