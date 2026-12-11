fn canonical_static_function(key: &CanonicalSameModuleCallableKeyV1) -> MirFunction {
    let mut function = crate::mir::test_support::function(
        key.mir_symbol_projection(),
        vec![MirType::Integer; key.arity() as usize],
        MirType::Integer,
        EffectMask::PURE,
        BasicBlockId::new(0),
    );
    let target = key
        .canonical_global_target_v1()
        .expect("static key must project to global target");
    function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry block")
        .add_instruction(MirInstruction::call(
            Some(ValueId::new(10)),
            Callee::Global(target),
            vec![ValueId::new(1), ValueId::new(2)],
            EffectMask::PURE,
        ));
    function
}

fn canonical_static_function_with_two_calls(key: &CanonicalSameModuleCallableKeyV1) -> MirFunction {
    let mut function = canonical_static_function(key);
    let target = key
        .canonical_global_target_v1()
        .expect("static key must project to global target");
    function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry block")
        .add_instruction(MirInstruction::call(
            Some(ValueId::new(11)),
            Callee::Global(target),
            vec![ValueId::new(1), ValueId::new(2)],
            EffectMask::PURE,
        ));
    function
}

#[test]
fn selected_normal_admission_accepts_canonical_typed_calls_only() {
    let key = static_key();
    let mut module = MirModule::new("selected-normal-typed".to_owned());
    module
        .add_cataloged_box_method(key.clone(), canonical_static_function(&key))
        .expect("publish relation");

    let view =
        PublishedMirBackendView::try_new_selected_normal(&module).expect("canonical selected view");
    assert_eq!(view.route(), PublishedStaticMethodRouteV1::CanonicalTyped);
    assert_eq!(view.static_method_calls().len(), 1);
}
