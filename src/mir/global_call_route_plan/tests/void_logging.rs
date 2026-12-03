use super::*;

#[test]
fn void_logging_body_keeps_ordinary_void_abi() {
    let mut module = MirModule::new("global_call_void_logging_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.log/1",
        Some(ValueId::new(7)),
        vec![ValueId::new(1)],
    );
    let mut callee = MirFunction::new(
        FunctionSignature {
            name: "Helper.log/1".to_string(),
            params: vec![MirType::String],
            return_type: MirType::Void,
            effects: EffectMask::IO,
        },
        BasicBlockId::new(0),
    );
    callee.params = vec![ValueId::new(1)];
    let entry = callee.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    entry.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(2),
            value: ConstValue::String("log:".to_string()),
        },
        MirInstruction::BinOp {
            dst: ValueId::new(3),
            op: BinaryOp::Add,
            lhs: ValueId::new(2),
            rhs: ValueId::new(1),
        },
        MirInstruction::LegacyCallV0 {
            dst: None,
            func: ValueId::INVALID,
            callee: Some(Callee::Global(crate::mir::test_global_target(
                "print".to_string(),
            ))),
            args: vec![ValueId::new(3)],
            effects: EffectMask::IO,
        },
        MirInstruction::Const {
            dst: ValueId::new(4),
            value: ConstValue::Void,
        },
    ]);
    entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(4)),
    });
    module.functions.insert("main".to_string(), caller);
    module.functions.insert("Helper.log/1".to_string(), callee);

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert!(route.target_exists());
    assert_eq!(route.target_symbol(), Some("Helper.log/1"));
    assert_eq!(route.target_return_type(), Some("void".to_string()));
    assert_eq!(
        route.target_shape(),
        None,
        "reason={:?}",
        route.target_shape_reason()
    );
    assert_eq!(route.target_shape_reason(), None);
    assert_eq!(route.proof(), "typed_global_call_same_module_void_sentinel");
    assert_eq!(route.tier(), "DirectAbi");
    assert_eq!(route.return_shape(), Some("void_sentinel_i64_zero"));
    assert_eq!(route.value_demand(), "scalar_i64");
    assert_eq!(route.definition_owner(), "uniform_mir");
    assert_eq!(
        route.emit_trace_consumer(),
        "mir_call_global_uniform_mir_emit"
    );
    assert_eq!(route.reason(), None);
}

#[test]
fn return_profile_combines_string_with_void_child() {
    let mut wrapper = MirFunction::new(
        FunctionSignature {
            name: "Helper.maybe_text_or_fail/1".to_string(),
            params: vec![MirType::String],
            return_type: MirType::Void,
            effects: EffectMask::IO,
        },
        BasicBlockId::new(0),
    );
    wrapper.params = vec![ValueId::new(1)];
    let wrapper_entry = wrapper.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    wrapper_entry.instructions.push(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Bool(true),
    });
    wrapper_entry.set_terminator(MirInstruction::Branch {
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
    let mut fail_block = BasicBlock::new(BasicBlockId::new(2));
    fail_block.instructions.push(MirInstruction::LegacyCallV0 {
        dst: Some(ValueId::new(4)),
        func: ValueId::INVALID,
        callee: Some(Callee::Global(crate::mir::test_global_target(
            "Helper.fail/1".to_string(),
        ))),
        args: vec![ValueId::new(1)],
        effects: EffectMask::IO,
    });
    fail_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(4)),
    });
    wrapper.blocks.insert(BasicBlockId::new(1), text_block);
    wrapper.blocks.insert(BasicBlockId::new(2), fail_block);

    assert!(
        crate::mir::global_call_route_plan::test_support::has_string_or_void_return_profile(
            &wrapper,
            &std::collections::BTreeMap::from([(
                "Helper.fail/1".to_string(),
                crate::mir::global_call_route_plan::test_support::target_facts(
                    "Helper.fail/1",
                    1,
                    MirType::Void,
                    crate::mir::global_call_route_plan::test_support::Target::Void
                ),
            )]),
        )
    );
}
