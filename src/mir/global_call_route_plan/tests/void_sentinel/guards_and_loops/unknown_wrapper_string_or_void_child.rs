use super::*;

#[test]
fn return_profile_follows_nullable_child_with_unknown_signature() {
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
    wrapper_entry
        .instructions
        .push(MirInstruction::LegacyCallV0 {
            dst: Some(ValueId::new(1)),
            func: ValueId::INVALID,
            callee: Some(Callee::Global(crate::mir::test_global_target(
                "Helper.child/0".to_string(),
            ))),
            args: vec![],
            effects: EffectMask::PURE,
        });
    wrapper_entry.set_terminator(MirInstruction::Return {
        value: Some(ValueId::new(1)),
    });

    assert!(
        crate::mir::global_call_route_plan::test_support::has_string_or_void_return_profile(
            &wrapper,
            &std::collections::BTreeMap::from([(
                "Helper.child/0".to_string(),
                crate::mir::global_call_route_plan::test_support::target_facts(
                    "Helper.child/0",
                    0,
                    MirType::Void,
                    crate::mir::global_call_route_plan::test_support::Target::StringOrVoid
                ),
            )]),
        )
    );
}
