use super::*;

#[test]
fn return_profile_combines_string_child_and_void() {
    let mut wrapper = MirFunction::new(
        FunctionSignature {
            name: "Helper.wrapper/0".to_string(),
            params: vec![],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let wrapper_entry = wrapper.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    wrapper_entry.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(1),
            value: ConstValue::Bool(true),
        },
        MirInstruction::LegacyCallV0 {
            dst: Some(ValueId::new(2)),
            func: ValueId::INVALID,
            callee: Some(Callee::Global(crate::mir::test_global_target(
                "Helper.child_text/0".to_string(),
            ))),
            args: vec![],
            effects: EffectMask::PURE,
        },
    ]);
    wrapper_entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(1),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut text_block = BasicBlock::new(BasicBlockId::new(1));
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
    wrapper.blocks.insert(BasicBlockId::new(1), text_block);
    wrapper.blocks.insert(BasicBlockId::new(2), void_block);

    assert!(
        crate::mir::global_call_route_plan::test_support::has_string_or_void_return_profile(
            &wrapper,
            &std::collections::BTreeMap::from([(
                "Helper.child_text/0".to_string(),
                crate::mir::global_call_route_plan::test_support::target_facts(
                    "Helper.child_text/0",
                    0,
                    MirType::String,
                    crate::mir::global_call_route_plan::test_support::Target::String
                ),
            )]),
        )
    );
}

#[test]
fn string_void_compare_guard_keeps_direct_string_route() {
    let mut module = MirModule::new("global_call_direct_child_string_void_guard_test".to_string());
    let caller =
        make_function_with_global_call_args("Helper.wrapper/0", Some(ValueId::new(20)), vec![]);
    let mut wrapper = MirFunction::new(
        FunctionSignature {
            name: "Helper.wrapper/0".to_string(),
            params: vec![],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    let wrapper_entry = wrapper.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    wrapper_entry.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(1),
            value: ConstValue::String("text".to_string()),
        },
        MirInstruction::Const {
            dst: ValueId::new(2),
            value: ConstValue::Void,
        },
        MirInstruction::Compare {
            dst: ValueId::new(3),
            op: CompareOp::Eq,
            lhs: ValueId::new(1),
            rhs: ValueId::new(2),
        },
    ]);
    wrapper_entry.set_terminator(MirInstruction::Branch {
        condition: ValueId::new(3),
        then_bb: BasicBlockId::new(1),
        else_bb: BasicBlockId::new(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    let mut empty_block = BasicBlock::new(BasicBlockId::new(1));
    empty_block.instructions.push(MirInstruction::Const {
        dst: ValueId::new(4),
        value: ConstValue::String(String::new()),
    });
    empty_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(4)),
    });
    let mut text_block = BasicBlock::new(BasicBlockId::new(2));
    text_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(1)),
    });
    wrapper.blocks.insert(BasicBlockId::new(1), empty_block);
    wrapper.blocks.insert(BasicBlockId::new(2), text_block);

    module.functions.insert("main".to_string(), caller);
    module
        .functions
        .insert("Helper.wrapper/0".to_string(), wrapper);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(
        route.target_shape(),
        Some("generic_pure_string_body"),
        "reason={:?} blocker={:?}/{:?}",
        route.target_shape_reason(),
        route.target_shape_blocker_symbol(),
        route.target_shape_blocker_reason()
    );
    assert_eq!(route.return_shape(), Some("string_handle"));
}
