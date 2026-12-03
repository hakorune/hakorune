use super::*;

fn arbitrary_map_return_function(name: &str) -> MirFunction {
    let mut function = MirFunction::new(
        FunctionSignature {
            name: name.to_string(),
            params: vec![MirType::Unknown],
            return_type: MirType::Unknown,
            effects: EffectMask::PURE,
        },
        BasicBlockId::new(0),
    );
    function.params = vec![ValueId::new(1)];
    let block = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    block.instructions.push(MirInstruction::NewBox {
        dst: ValueId::new(2),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(2)),
    });
    function
}

#[test]
fn refresh_module_global_call_routes_rejects_arbitrary_unknown_map_return_as_box_type_inspector() {
    let mut module = MirModule::new("global_call_arbitrary_map_return_test".to_string());
    let caller = make_function_with_global_call_args(
        "Helper.map/1",
        Some(ValueId::new(30)),
        vec![ValueId::new(20)],
    );
    module.functions.insert("main".to_string(), caller);
    module.functions.insert(
        "Helper.map/1".to_string(),
        arbitrary_map_return_function("Helper.map/1"),
    );

    refresh_module_global_call_routes(&mut module);

    let route = &module.functions["main"].metadata.global_call_routes[0];
    assert_eq!(route.target_shape(), None);
    assert_eq!(route.target_shape_reason(), None);
    assert_eq!(route.reason(), None);
    assert_eq!(route.return_shape(), Some("map_handle"));
    assert_eq!(route.target_result_box_name(), None);
    assert_eq!(route.proof(), "typed_global_call_same_module_object_handle");
    assert_eq!(route.definition_owner(), "uniform_mir");
}
