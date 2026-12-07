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
        MirInstruction::call(
            None,
            Callee::Global(crate::mir::test_global_target("print".to_string())),
            vec![ValueId::new(3)],
            EffectMask::IO,
        ),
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
