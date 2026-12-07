use super::*;

fn assert_array_slot_contract(
    route: &crate::mir::extern_call_route_plan::ExternCallRoute,
    expected: (&str, &str, usize, &str, u32, Option<u32>, u32),
) {
    let (core_op, symbol, arity, effect, key, value, result) = expected;
    assert_eq!(route.core_op(), core_op);
    assert_eq!(route.symbol(), symbol);
    assert_eq!(route.source_symbol(), symbol);
    assert_eq!(route.tier(), "ColdRuntime");
    assert_eq!(route.emit_kind(), "runtime_call");
    assert_eq!(route.proof(), "extern_registry");
    assert_eq!(route.key_value(), ValueId::new(key));
    assert_eq!(route.value_value(), value.map(ValueId::new));
    assert_eq!(route.result_value(), ValueId::new(result));
    assert_eq!(route.arity(), arity);
    assert_eq!(route.return_shape(), "scalar_i64");
    assert_eq!(route.value_demand(), "runtime_i64");
    assert_eq!(route.effect_tags(), &[effect]);
}

fn array_slot_i64_bridge(
    module_name: &str,
    wrapper_name: &str,
    pointer_name: &str,
    extern_name: &str,
    arity: u32,
) -> MirModule {
    let mut module = MirModule::new(module_name.to_string());
    let main = make_function_with_global_call_args(
        wrapper_name,
        Some(ValueId::new(7)),
        (1..1 + arity).map(ValueId::new).collect(),
    );

    let mut pointer = MirFunction::new(
        FunctionSignature {
            name: pointer_name.to_string(),
            params: vec![MirType::Integer; arity as usize],
            return_type: MirType::Integer,
            effects: EffectMask::IO,
        },
        BasicBlockId::new(0),
    );
    pointer.params = (10..10 + arity).map(ValueId::new).collect();
    let pointer_params = pointer.params.clone();
    let ptr_block = pointer.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    ptr_block.instructions.push(MirInstruction::call(
        Some(ValueId::new(10 + arity)),
        Callee::Extern(extern_name.to_string()),
        pointer_params,
        EffectMask::IO,
    ));
    ptr_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(10 + arity)),
    });

    let mut wrapper = MirFunction::new(
        FunctionSignature {
            name: wrapper_name.to_string(),
            params: vec![MirType::Integer; arity as usize],
            return_type: MirType::Integer,
            effects: EffectMask::IO,
        },
        BasicBlockId::new(0),
    );
    wrapper.params = (20..20 + arity).map(ValueId::new).collect();
    let wrapper_params = wrapper.params.clone();
    let wrapper_block = wrapper.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    wrapper_block.instructions.push(MirInstruction::call(
        Some(ValueId::new(20 + arity)),
        Callee::Global(crate::mir::test_global_target(pointer_name.to_string())),
        wrapper_params,
        EffectMask::IO,
    ));
    wrapper_block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(20 + arity)),
    });

    module.functions.insert("main".to_string(), main);
    module.functions.insert(pointer_name.to_string(), pointer);
    module.functions.insert(wrapper_name.to_string(), wrapper);

    crate::mir::extern_call_route_plan::refresh_module_extern_call_routes(&mut module);
    refresh_module_global_call_routes(&mut module);

    module
}
