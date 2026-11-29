use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::verification::invoke::check_function_with_geometry;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::instruction::{FaultFrameMode, InvokeOperation};
use crate::mir::types::ConstValue;
use crate::mir::{EffectMask, MirInstruction, ValueId};
pub(super) fn allocation_invoke_function() -> crate::mir::MirFunction {
    use crate::mir::{BasicBlock, BasicBlockId, FunctionSignature, MirFunction, MirType};
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "invoke_control_test".into(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::CONTROL,
        },
        BasicBlockId::new(0),
    );
    let mut entry = BasicBlock::new(BasicBlockId::new(0));
    entry.add_instruction(MirInstruction::FaultFrameEnter {
        dst: ValueId::new(0),
        mode: FaultFrameMode::RootOwned,
    });
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId::new(1),
        value: ConstValue::Integer(7),
    });
    entry.set_terminator(MirInstruction::Jump {
        target: BasicBlockId::new(1),
        edge_args: None,
    });
    let mut origin = BasicBlock::new(BasicBlockId::new(1));
    origin.set_terminator(MirInstruction::Invoke {
        operation: InvokeOperation::NewBox {
            object: hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap(),
        },
        fault_frame: ValueId::new(0),
        normal_landing: BasicBlockId::new(2),
        fault_landing: BasicBlockId::new(3),
    });
    let mut normal = BasicBlock::new(BasicBlockId::new(2));
    normal.add_instruction(MirInstruction::InvokeNormalResult {
        invoke_block: BasicBlockId::new(1),
        dst: ValueId::new(2),
    });
    normal.set_terminator(MirInstruction::Return { value: None });
    let mut fault = BasicBlock::new(BasicBlockId::new(3));
    fault.set_terminator(MirInstruction::ReturnFault {
        fault_frame: ValueId::new(0),
    });
    for block in [entry, origin, normal, fault] {
        function.add_block(block);
    }
    function.update_cfg();
    function
}

#[test]
fn module_invoke_diagnostics_follow_block_order() {
    use crate::mir::verification_types::VerificationError;
    use crate::mir::{BasicBlock, BasicBlockId, MirModule, MirVerifier};
    use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};

    let read_block = BasicBlockId(4);
    let read_normal = BasicBlockId(5);
    let read_fault = BasicBlockId(6);
    let field = CanonicalFieldRefV1::from_declaration_ordinal(
        CanonicalObjectIdV1::from_declaration_index(0).unwrap(),
        0,
    )
    .unwrap();
    let expected = [
        (BasicBlockId(1), "[freeze:contract][mir/invoke/object-definition-missing]"),
        (read_block, "[freeze:contract][mir/invoke/field-read-definition-invalid]"),
    ];

    // Each build gets an independently seeded block map for the same MIR.
    for _ in 0..16 {
        let mut function = allocation_invoke_function();
        function.blocks.get_mut(&BasicBlockId(2)).unwrap().set_terminator(
            MirInstruction::Jump { target: read_block, edge_args: None },
        );
        let mut read = BasicBlock::new(read_block);
        read.set_terminator(MirInstruction::Invoke {
            operation: InvokeOperation::FieldGet { field, base: ValueId(1) },
            fault_frame: ValueId(0),
            normal_landing: read_normal,
            fault_landing: read_fault,
        });
        let mut normal = BasicBlock::new(read_normal);
        normal.add_instruction(MirInstruction::InvokeNormalResult {
            invoke_block: read_block,
            dst: ValueId(3),
        });
        normal.set_terminator(MirInstruction::Return { value: None });
        let mut fault = BasicBlock::new(read_fault);
        fault.set_terminator(MirInstruction::ReturnFault { fault_frame: ValueId(0) });
        for block in [read, normal, fault] {
            function.add_block(block);
        }
        function.update_cfg();
        let mut module = MirModule::new("invoke_diagnostic_order".into());
        module.add_function(function);

        let errors = MirVerifier::new().verify_module(&module).unwrap_err();
        let actual: Vec<_> = errors
            .iter()
            .map(|error| match error {
                VerificationError::ControlFlowError { block, reason } => (*block, reason.as_str()),
                other => panic!("unexpected verification error: {other:?}"),
            })
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn allocation_identity_requires_definition_and_is_not_a_value_operand() {
    use crate::mir::function::{CanonicalObjectDefinitionV1, ObjectLayoutUnavailableV1};
    use crate::mir::{BasicBlockId, MirModule, MirVerifier};
    use hakorune_mir_defs::CanonicalObjectIdV1;

    let mut function = allocation_invoke_function();
    let invoke = function
        .blocks
        .get_mut(&BasicBlockId::new(1))
        .unwrap()
        .terminator
        .as_mut()
        .unwrap();
    let MirInstruction::Invoke { operation, .. } = invoke else {
        unreachable!()
    };
    let original = operation.clone();
    assert!(operation.used_values().is_empty());
    operation.rewrite_values(|_| panic!("object identity is not a ValueId"));
    assert_eq!(*operation, original);

    // Physical membership test only: source provenance belongs to the
    // branded declaration/claim handoff, not a numerically equal local ID.
    let mut module = MirModule::new("allocation_identity".into());
    module.add_function(function);
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(format!("{errors:?}").contains("object-definition-missing"));
    module.install_object_definitions_preflighted(
        vec![CanonicalObjectDefinitionV1::from_source_declaration(
            "RenamedForDiagnostics".into(),
            Box::new([]),
            Err(ObjectLayoutUnavailableV1::Inheritance),
            crate::mir::function::ObjectDestructionDispositionV1::Unavailable(
                crate::mir::function::ObjectDestructionUnavailableV1::Declaration(
                    ObjectLayoutUnavailableV1::Inheritance,
                ),
            ), Box::new([]),
        )]
        .into_boxed_slice(),
    );
    // A present but unsupported definition is not a missing identity.
    MirVerifier::new().verify_module(&module).unwrap();
    let function = module.functions.get_mut("invoke_control_test").unwrap();
    let MirInstruction::Invoke { operation, .. } = function
        .blocks
        .get_mut(&BasicBlockId::new(1))
        .unwrap()
        .terminator
        .as_mut()
        .unwrap()
    else {
        unreachable!()
    };
    *operation = InvokeOperation::NewBox {
        object: CanonicalObjectIdV1::from_declaration_index(1).unwrap(),
    };
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(format!("{errors:?}").contains("object-definition-missing"));
    // Structural End body and SSA projection only, not source ownership.
    use crate::mir::function::{ObjectDestructionDispositionV1 as D, UserBoxFieldDecl};
    use crate::mir::instruction::ObjectEndStepV1 as Step;
    use hakorune_mir_defs::CanonicalFieldRefV1;
    let root = CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    let child = CanonicalObjectIdV1::from_declaration_index(1).unwrap();
    let field = |ordinal| CanonicalFieldRefV1::from_declaration_ordinal(root, ordinal).unwrap();
    let mut end_module = MirModule::new("end_structure".into());
    end_module.install_object_definitions_preflighted(vec![
        CanonicalObjectDefinitionV1::from_source_declaration("Owner".into(), vec![
            UserBoxFieldDecl { name: "items".into(), declared_type_name: Some("ArrayBox".into()), is_weak: false },
            UserBoxFieldDecl { name: "child".into(), declared_type_name: Some("Child".into()), is_weak: false },
            UserBoxFieldDecl { name: "weak".into(), declared_type_name: Some("ArrayBox".into()), is_weak: true },
        ].into_boxed_slice(), Ok(()), D::OBJECT_FIELDS_NO_HOOK, Box::new([]),),
        CanonicalObjectDefinitionV1::from_source_declaration("Child".into(), Box::new([]), Ok(()), D::NUMERIC_NO_HOOK, Box::new([]),),
    ].into_boxed_slice());
    end_module.metadata.canonical_object_membership = Some(std::collections::BTreeMap::from([("Owner".into(), root), ("Child".into(), child)]));
    let body = vec![Step::ObjectField { field: field(1), child }, Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(0) }, Step::ReleaseOuter];
    for (steps, valid) in [
        (body.clone(), true), (vec![], false),
        (vec![Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(0) }, Step::ObjectField { field: field(1), child }, Step::ReleaseOuter], false),
        (vec![Step::ReleaseOuter, Step::ReleaseOuter], false),
        (vec![Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(0) }], false),
        (vec![Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(0) }, Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(0) }, Step::ReleaseOuter], false),
        (vec![Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(2) }, Step::ReleaseOuter], false),
        (vec![Step::FieldResidence { mode: crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence, field: field(1) }, Step::ReleaseOuter], false),
        (vec![Step::ObjectField { field: field(1), child: root }, Step::ReleaseOuter], false),
    ] {
        let mut function = allocation_invoke_function();
        let Some(MirInstruction::Invoke { operation, .. }) = &mut function.blocks.get_mut(&BasicBlockId(1)).unwrap().terminator else { unreachable!() };
        *operation = InvokeOperation::ObjectEndIfOwned { object: root, value: ValueId(1), end: steps.into_boxed_slice() };
        let before = operation.clone();
        assert_eq!(operation.used_values(), vec![ValueId(1)]);
        operation.rewrite_values(|value| *value = ValueId(7));
        let InvokeOperation::ObjectEndIfOwned { object: after_object, value: after_value, end: after_end } = &*operation else { unreachable!() };
        let InvokeOperation::ObjectEndIfOwned { end: original_end, .. } = before else { unreachable!() };
        assert_eq!((*after_object, *after_value, after_end.as_ref()), (root, ValueId(7), original_end.as_ref()));
        operation.rewrite_values(|value| *value = ValueId(1));
        function.blocks.get_mut(&BasicBlockId(2)).unwrap().instructions.clear();
        let mut candidate = end_module.clone(); candidate.add_function(function);
        let checked = MirVerifier::new().verify_module(&candidate);
        if valid { checked.unwrap(); }
        else { assert!(format!("{:?}", checked.unwrap_err()).contains("conditional-object-end-invalid")); }
    }
    // Independent Dynamic boundary: Empty is still a required End step, and
    // a static Array drain cannot stand in for take/End/dispose of that slot.
    use crate::mir::function::{TypedObjectPlan, TypedObjectFieldPlan, TypedObjectFieldStorage};
    use crate::mir::instruction::FieldResidenceEndModeV1 as Mode;
    let mut dynamic = MirModule::new("dynamic_end_structure".into());
    dynamic.install_object_definitions_preflighted(vec![
        CanonicalObjectDefinitionV1::from_source_declaration("DynamicOwner".into(),
            ["a", "b"].map(|name| UserBoxFieldDecl { name: name.into(), declared_type_name: None, is_weak: false }).into(),
            Ok(()), D::no_hook_fields(false, false, true), Box::new([])),
    ].into_boxed_slice());
    dynamic.install_object_layouts_preflighted(vec![Ok(TypedObjectPlan {
        box_name: "DynamicOwner".into(), type_id: 41,
        layout_kind: "runtime_slot_object_v0".into(), field_count: 2,
        fields: ["a", "b"].into_iter().enumerate().map(|(slot, name)| TypedObjectFieldPlan {
            name: name.into(), slot: slot as u32, declared_type_name: None,
            storage: TypedObjectFieldStorage::Dynamic, is_weak: false,
        }).collect(),
    })]);
    let drain = |ordinal| Step::FieldResidence { field: field(ordinal), mode: Mode::DynamicResidence };
    for (steps, valid) in [
        (vec![drain(1), drain(0), Step::ReleaseOuter], true),
        (vec![Step::ReleaseOuter], false),
        (vec![drain(1), Step::ReleaseOuter], false),
        (vec![drain(0), drain(1), Step::ReleaseOuter], false),
        (vec![drain(1), drain(1), drain(0), Step::ReleaseOuter], false),
        (vec![drain(1), Step::FieldResidence { field: field(0), mode: Mode::ArrayResidence }, Step::ReleaseOuter], false),
    ] {
        let mut function = allocation_invoke_function();
        let Some(MirInstruction::Invoke { operation, .. }) = &mut function.blocks.get_mut(&BasicBlockId(1)).unwrap().terminator else { unreachable!() };
        *operation = InvokeOperation::ObjectEndIfOwned { object: root, value: ValueId(1), end: steps.into_boxed_slice() };
        function.blocks.get_mut(&BasicBlockId(2)).unwrap().instructions.clear();
        let mut candidate = dynamic.clone(); candidate.add_function(function);
        assert_eq!(MirVerifier::new().verify_module(&candidate).is_ok(), valid);
    }

}

#[test]
fn exact_field_store_is_unit_and_requires_published_definition() {
    use crate::mir::{BasicBlockId, MirModule, MirVerifier};
    use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
    let field = CanonicalFieldRefV1::from_declaration_ordinal(
        CanonicalObjectIdV1::from_declaration_index(0).unwrap(),
        0,
    )
    .unwrap();
    let mut function = allocation_invoke_function();
    let invoke = function
        .blocks
        .get_mut(&BasicBlockId::new(1))
        .unwrap()
        .terminator
        .as_mut()
        .unwrap();
    let MirInstruction::Invoke { operation, .. } = invoke else {
        unreachable!()
    };
    *operation = InvokeOperation::FieldSet { mode: crate::mir::instruction::FieldSetModeV1::ExactSlot,
        field,
        base: ValueId::new(1),
        value: ValueId::new(1),
    };
    assert_eq!(
        operation.used_values(),
        vec![ValueId::new(1), ValueId::new(1)]
    );
    let mut rewritten = operation.clone();
    rewritten.rewrite_values(|value| *value = ValueId::new(9));
    assert_eq!(
        rewritten.used_values(),
        vec![ValueId::new(9), ValueId::new(9)]
    );
    let errors = check_function_with_geometry(&FunctionVerificationGeometry::new(&function)).unwrap_err();
    assert!(
        format!("{errors:?}").contains("normal-result-count"),
        "Unit store cannot expose an internal status as a source value"
    );
    function
        .blocks
        .get_mut(&BasicBlockId::new(2))
        .unwrap()
        .instructions
        .clear();
    check_function_with_geometry(&FunctionVerificationGeometry::new(&function)).unwrap();
    let mut module = MirModule::new("missing_field_definition".into());
    module.add_function(function);
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(format!("{errors:?}").contains("field-definition-missing"));

    // The fallible read shares the structural Fault kernel, but its source
    // value exists solely on Normal and is independent of the input base.
    let mut read = allocation_invoke_function();
    let MirInstruction::Invoke { operation, .. } = read.blocks.get_mut(&BasicBlockId::new(1))
        .unwrap().terminator.as_mut().unwrap() else { unreachable!() };
    *operation = InvokeOperation::FieldGet { field, base: ValueId::new(1) };
    assert_eq!(operation.normal_result_kind(), Some(crate::mir::instruction::InvokeNormalResultKind::I64));
    assert_eq!(operation.used_values(), vec![ValueId::new(1)]);
    assert_eq!(operation.effects(), crate::mir::EffectMask::READ.add(crate::mir::Effect::Control));
    let mut rewritten = operation.clone();
    rewritten.rewrite_values(|value| *value = ValueId::new(9));
    assert_eq!(rewritten.used_values(), vec![ValueId::new(9)]);
    check_function_with_geometry(&FunctionVerificationGeometry::new(&read)).unwrap();
    let mut missing_normal = read.clone();
    missing_normal.blocks.get_mut(&BasicBlockId::new(2)).unwrap().instructions.clear();
    assert!(format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&missing_normal)).unwrap_err()).contains("normal-result-count"));
    let mut escaped = read.clone();
    escaped.blocks.get_mut(&BasicBlockId::new(3)).unwrap().add_instruction(
        MirInstruction::Copy { dst: ValueId::new(9), src: ValueId::new(2) });
    assert!(check_function_with_geometry(&FunctionVerificationGeometry::new(&escaped)).is_err(), "Fault cannot use the Normal read result");
    for (declared_type_name, is_weak, accepted) in [("i64", false, true), ("i64", true, false), ("String", false, false)] {
        use crate::mir::function::{CanonicalObjectDefinitionV1, ObjectDestructionDispositionV1, UserBoxFieldDecl};
        let mut module = MirModule::new("field_read_structure".into());
        module.install_object_definitions_preflighted(vec![CanonicalObjectDefinitionV1::from_source_declaration(
            "Owner".into(), vec![UserBoxFieldDecl { name: "n".into(), declared_type_name: Some(declared_type_name.into()), is_weak }].into_boxed_slice(),
            Ok(()), ObjectDestructionDispositionV1::NUMERIC_NO_HOOK, Box::new([]),
        )].into_boxed_slice());
        module.add_function(read.clone());
        let result = MirVerifier::new().verify_module(&module);
        assert_eq!(result.is_ok(), accepted, "field read {declared_type_name}/weak={is_weak}: {result:?}");
    }
}

#[test]
fn invoke_normal_definition_and_backend_fence_survive_optimization() {
    use crate::mir::{BasicBlockId, MirModule, MirVerifier};
    let mut function = allocation_invoke_function();
    MirVerifier::new().verify_function(&function).unwrap();
    let origin = &function.blocks[&BasicBlockId::new(1)];
    assert_eq!(origin.out_edges().len(), 2);
    let invoke = origin.terminator.as_ref().unwrap();
    assert_eq!(invoke.dst_value(), None);
    assert_eq!(invoke.used_values(), vec![ValueId::new(0)]);
    assert!(!invoke.effects().is_pure());
    crate::mir::passes::dce::eliminate_dead_code_in_function(&mut function);
    assert!(function.blocks[&BasicBlockId::new(2)]
        .instructions
        .iter()
        .any(|inst| matches!(inst, MirInstruction::InvokeNormalResult { .. })));
    let mut module = MirModule::new("invoke_control_test".into());
    module.install_object_definitions_preflighted(
        vec![
            crate::mir::function::CanonicalObjectDefinitionV1::from_source_declaration(
                "Object".into(),
                Box::new([]),
                Ok(()),
                crate::mir::function::ObjectDestructionDispositionV1::NUMERIC_NO_HOOK, Box::new([]),
            ),
        ]
        .into_boxed_slice(),
    );
    module.add_function(function);
    crate::mir::passes::simplify_cfg::simplify(&mut module);
    let function = &module.functions["invoke_control_test"];
    assert!(!function.blocks.contains_key(&BasicBlockId::new(1)));
    assert!(
        matches!(&function.blocks[&BasicBlockId::new(2)].instructions[0],
            MirInstruction::InvokeNormalResult { invoke_block, .. } if *invoke_block == BasicBlockId::new(0))
    );
    MirVerifier::new().verify_module(&module).unwrap();
    let view = crate::mir::function::PublishedMirBackendView::try_new(&module).unwrap();
    assert_eq!(
        view.route(),
        crate::mir::function::PublishedStaticMethodRouteV1::UnsupportedBeforeObject
    );
}

#[test]
fn invoke_rejects_fault_result_use_and_invalid_origin_shapes() {
    use crate::mir::{BasicBlockId, MirVerifier};
    for mutation in 0..7 {
        let mut function = allocation_invoke_function();
        match mutation {
            0 => function
                .blocks
                .get_mut(&BasicBlockId::new(3))
                .unwrap()
                .set_terminator(MirInstruction::Return {
                    value: Some(ValueId::new(2)),
                }),
            1 => {
                let normal = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
                normal.instructions[0] = MirInstruction::InvokeNormalResult {
                    invoke_block: BasicBlockId::new(99),
                    dst: ValueId::new(2),
                };
            }
            2 => {
                let normal = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
                normal.instructions.clear();
                normal.instruction_spans.clear();
            }
            3 => {
                let normal = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
                normal.add_instruction(MirInstruction::InvokeNormalResult {
                    invoke_block: BasicBlockId::new(1),
                    dst: ValueId::new(3),
                });
            }
            4 => function
                .blocks
                .get_mut(&BasicBlockId::new(3))
                .unwrap()
                .set_terminator(MirInstruction::Jump {
                    target: BasicBlockId::new(2),
                    edge_args: None,
                }),
            5 => function
                .blocks
                .get_mut(&BasicBlockId::new(3))
                .unwrap()
                .add_instruction(MirInstruction::Phi {
                    dst: ValueId::new(4),
                    inputs: vec![(BasicBlockId::new(1), ValueId::new(2))],
                    type_hint: None,
                }),
            6 => {
                function.entry_block = BasicBlockId::new(2);
                function
                    .blocks
                    .get_mut(&BasicBlockId::new(2))
                    .unwrap()
                    .set_terminator(MirInstruction::Jump {
                        target: BasicBlockId::new(1),
                        edge_args: None,
                    });
            }
            _ => unreachable!(),
        }
        function.update_cfg();
        assert!(
            MirVerifier::new().verify_function(&function).is_err(),
            "mutation={mutation}"
        );
    }
}

#[test]
fn cleanup_is_unit_and_requires_definition_owned_home_disposition() {
    use crate::mir::function::{
        CanonicalObjectDefinitionV1, ObjectDestructionDispositionV1 as D,
        ObjectDestructionUnavailableV1 as U,
    };
    use crate::mir::{BasicBlockId, MirModule, MirVerifier};
    let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0).unwrap();
    for home in [false, true] {
        let mut operation = if home {
            InvokeOperation::HomeRelease {
                object,
                value: ValueId(1),
            }
        } else {
            InvokeOperation::ReclaimUnpublished {
                object,
                value: ValueId(1),
            }
        };
        let original = operation.clone();
        assert_eq!(operation.used_values(), vec![ValueId(1)]);
        operation.rewrite_values(|value| value.0 += 4);
        assert_eq!(operation.used_values(), vec![ValueId(5)]);
        operation.rewrite_values(|value| value.0 -= 4);
        assert_eq!(
            operation, original,
            "object identity is not a ValueId operand"
        );
        for disposition in [D::NUMERIC_NO_HOOK, D::Unavailable(U::MemberRole)] {
            // Physical verifier witness, not source or runtime admission.
            let mut function = allocation_invoke_function();
            let origin = function.blocks.get_mut(&BasicBlockId(1)).unwrap();
            let Some(MirInstruction::Invoke {
                operation: target, ..
            }) = &mut origin.terminator
            else {
                unreachable!()
            };
            *target = operation.clone();
            let normal = function.blocks.get_mut(&BasicBlockId(2)).unwrap();
            normal.instructions.clear();
            normal.instruction_spans.clear();
            let mut module = MirModule::new("cleanup".into());
            module.add_function(function);
            module.install_object_definitions_preflighted(
                vec![CanonicalObjectDefinitionV1::from_source_declaration(
                    "Object".into(),
                    Box::new([]),
                    Ok(()),
                    disposition, Box::new([]),
                )]
                .into_boxed_slice(),
            );
            let result = MirVerifier::new().verify_module(&module);
            if home && disposition != D::NUMERIC_NO_HOOK {
                assert!(
                    format!("{:?}", result.unwrap_err()).contains("home-destruction-unavailable")
                );
            } else {
                result.unwrap();
            }
        }
    }
}

#[test]
fn invoke_birth_is_unit_and_rewrites_receiver_arguments_and_frame_uses() {
    use crate::mir::{BasicBlockId, Callee, MirVerifier};
    let key = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor("Object", 1);
    let mut operation = InvokeOperation::Birth(crate::mir::instruction::BirthInvokeV1::from_value_arguments(
        key.clone(), ValueId::new(1), vec![ValueId::new(1)], crate::mir::EffectMask::CONTROL));
    assert_eq!(
        operation.used_values(),
        vec![ValueId::new(1), ValueId::new(1)]
    );
    operation.rewrite_values(|value| value.0 += 4);
    assert_eq!(
        operation.used_values(),
        vec![ValueId::new(5), ValueId::new(5)]
    );
    let InvokeOperation::Birth(call) = &operation else { unreachable!() };
    assert_eq!(&call.key, &key);
    let mut function = allocation_invoke_function();
    let origin = function.blocks.get_mut(&BasicBlockId::new(1)).unwrap();
    let MirInstruction::Invoke {
        operation: target, ..
    } = origin.terminator.as_mut().unwrap()
    else {
        unreachable!()
    };
    operation.rewrite_values(|value| value.0 -= 4);
    *target = operation;
    let normal = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
    normal.instructions.clear();
    normal.instruction_spans.clear();
    MirVerifier::new().verify_function(&function).unwrap();
    let origin = function.blocks.get_mut(&BasicBlockId::new(1)).unwrap();
    let MirInstruction::Invoke { operation, .. } = origin.terminator.as_mut().unwrap()
        else { unreachable!() };
    // The old generic Call form must still reject an embedded destination.
    *operation = InvokeOperation::Call {
        call: crate::mir::definitions::MirCall::new(Some(ValueId::new(2)),
            Callee::BirthConstructor { key, receiver: ValueId::new(1) }, vec![ValueId::new(1)]),
        result: InvokeCallResultKind::Unit,
    };
    let errors = MirVerifier::new().verify_function(&function).unwrap_err();
    assert!(format!("{errors:?}").contains("embedded-call-destination"));
}

#[test]
fn fault_frame_is_internal_and_rejects_substitution_or_escape() {
    use crate::mir::{BasicBlockId, MirType, MirVerifier};
    let entry_id = BasicBlockId::new(0);
    let origin_id = BasicBlockId::new(1);
    let normal_id = BasicBlockId::new(2);
    let mut borrowed = allocation_invoke_function();
    borrowed.blocks.get_mut(&entry_id).unwrap().instructions[0] = MirInstruction::FaultFrameEnter {
        dst: ValueId::new(0),
        mode: FaultFrameMode::Borrowed,
    };
    MirVerifier::new().verify_function(&borrowed).unwrap();
    assert!(borrowed.params.is_empty() && borrowed.signature.params.is_empty());
    for mutation in 0..10 {
        let mut function = allocation_invoke_function();
        let expected = match mutation {
            0 => {
                function.blocks.get_mut(&entry_id).unwrap().instructions[0] =
                    MirInstruction::Const {
                        dst: ValueId::new(0),
                        value: ConstValue::Integer(0),
                    };
                "frame-entry-count"
            }
            1 => {
                function.blocks.get_mut(&entry_id).unwrap().add_instruction(
                    MirInstruction::FaultFrameEnter {
                        dst: ValueId::new(7),
                        mode: FaultFrameMode::Borrowed,
                    },
                );
                "frame-entry-count"
            }
            2 => {
                function
                    .blocks
                    .get_mut(&entry_id)
                    .unwrap()
                    .instructions
                    .swap(0, 1);
                "frame-entry-position"
            }
            3 => {
                function.params.push(ValueId::new(0));
                function.signature.params.push(MirType::Integer);
                "frame-source-value"
            }
            4 => {
                function
                    .metadata
                    .value_types
                    .insert(ValueId::new(0), MirType::Integer);
                "frame-source-value"
            }
            5 => {
                if let Some(MirInstruction::Invoke { fault_frame, .. }) =
                    &mut function.blocks.get_mut(&origin_id).unwrap().terminator
                {
                    *fault_frame = ValueId::new(1);
                }
                "foreign-frame-operand"
            }
            6 => {
                function.blocks.get_mut(&normal_id).unwrap().set_terminator(
                    MirInstruction::Return {
                        value: Some(ValueId::new(0)),
                    },
                );
                "frame-escaped-as-source-value"
            }
            7 => {
                function
                    .blocks
                    .get_mut(&normal_id)
                    .unwrap()
                    .add_instruction(MirInstruction::Copy {
                        dst: ValueId::new(8),
                        src: ValueId::new(0),
                    });
                "frame-escaped-as-source-value"
            }
            8 => {
                if let Some(MirInstruction::Invoke { operation, .. }) =
                    &mut function.blocks.get_mut(&origin_id).unwrap().terminator
                {
                    *operation = InvokeOperation::FieldSet { mode: crate::mir::instruction::FieldSetModeV1::ExactSlot,
                        field: hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(
                            hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(0)
                                .unwrap(),
                            0,
                        )
                        .unwrap(),
                        base: ValueId::new(1),
                        value: ValueId::new(0),
                    };
                }
                "frame-escaped-as-source-value"
            }
            9 => {
                function
                    .blocks
                    .get_mut(&normal_id)
                    .unwrap()
                    .set_terminator(MirInstruction::Jump {
                        target: entry_id,
                        edge_args: None,
                    });
                "frame-entry-reentered"
            }
            _ => unreachable!(),
        };
        function.update_cfg();
        let errors = MirVerifier::new().verify_function(&function).unwrap_err();
        assert!(
            format!("{errors:?}").contains(expected),
            "mutation={mutation}: {errors:?}"
        );
    }
}

#[test]
fn object_field_read_admits_numeric_fields_and_rejects_other_types() {
    use crate::mir::function::{
        CanonicalObjectDefinitionV1, ObjectDestructionDispositionV1, UserBoxFieldDecl,
    };
    use crate::mir::{
        BasicBlock, BasicBlockId, FunctionSignature, MirFunction, MirModule, MirType, MirVerifier,
    };
    use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};

    fn field_decl(name: &str, declared: Option<&str>, is_weak: bool) -> UserBoxFieldDecl {
        UserBoxFieldDecl {
            name: name.into(),
            declared_type_name: declared.map(str::to_string),
            is_weak,
        }
    }
    fn read_function(ordinal: usize) -> MirFunction {
        let mut function = MirFunction::new(
            FunctionSignature {
                name: format!("read_field_{ordinal}"),
                params: vec![MirType::Box("Page".into())],
                return_type: MirType::Integer,
                effects: EffectMask::PURE,
            },
            BasicBlockId::new(0),
        );
        let mut block = BasicBlock::new(BasicBlockId::new(0));
        block.add_instruction(MirInstruction::ObjectFieldGet {
            dst: ValueId::new(1),
            base: ValueId::new(0),
            field: CanonicalFieldRefV1::from_declaration_ordinal(
                CanonicalObjectIdV1::from_declaration_index(0).unwrap(),
                ordinal,
            )
            .unwrap(),
        });
        block.set_terminator(MirInstruction::Return {
            value: Some(ValueId::new(1)),
        });
        function.add_block(block);
        function.update_cfg();
        function
    }
    let mut module = MirModule::new("field_read_types".into());
    module.install_object_definitions_preflighted(
        vec![CanonicalObjectDefinitionV1::from_source_declaration(
            "Page".into(),
            vec![
                field_decl("page_id", Some("i64"), false),
                field_decl("free_top", Some("usize"), false),
                field_decl("child", Some("ChildBox"), false),
                field_decl("items", Some("ArrayBox"), false),
                field_decl("weak_id", Some("i64"), true),
                field_decl("untyped", None, false),
            ]
            .into_boxed_slice(),
            Ok(()),
            ObjectDestructionDispositionV1::NUMERIC_NO_HOOK, Box::new([]),
        )]
        .into_boxed_slice(),
    );
    let cases: &[(usize, &str, bool)] = &[
        (0, "i64", true),
        (1, "usize", true),
        (2, "ChildBox", false),
        (3, "ArrayBox", false),
        (4, "weak i64", false),
        (5, "untyped", false),
    ];
    for (ordinal, name, admitted) in cases {
        let mut case = module.clone();
        case.add_function(read_function(*ordinal));
        let outcome = MirVerifier::new().verify_module(&case);
        let rejected = outcome
            .as_ref()
            .err()
            .map(|errors| format!("{errors:?}").contains("object-field-read-definition-invalid"))
            .unwrap_or(false);
        assert_eq!(
            *admitted, !rejected,
            "field {name} (ordinal {ordinal}): outcome={outcome:?}"
        );
    }
}


fn null_read_function(carrier: ConstValue) -> crate::mir::MirFunction {
    use crate::mir::{BasicBlockId, FunctionSignature, MirFunction, MirType};
    let mut function = MirFunction::new(
        FunctionSignature {
            name: "null_read/0".into(),
            params: vec![],
            return_type: MirType::Bool,
            effects: EffectMask::READ,
        },
        BasicBlockId(0),
    );
    let block = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
    for instruction in [
        MirInstruction::Const {
            dst: ValueId(0),
            value: carrier,
        },
        MirInstruction::Const {
            dst: ValueId(1),
            value: ConstValue::Null,
        },
        MirInstruction::NullCompare {
            dst: ValueId(2),
            op: crate::mir::CompareOp::Eq,
            lhs: ValueId(0),
            rhs: ValueId(1),
        },
    ] {
        block.add_instruction(instruction);
    }
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId(2)),
    });
    function.update_cfg();
    function
}

#[test]
fn null_comparison_reads_scalar_carriers_in_source_order_without_a_fault_frame() {
    for value in [ConstValue::Integer(0), ConstValue::Bool(false)] {
        for swapped in [false, true] {
            let mut function = null_read_function(value.clone());
            let row = &mut function
                .blocks
                .get_mut(&crate::mir::BasicBlockId(0))
                .unwrap()
                .instructions[2];
            if let MirInstruction::NullCompare { lhs, rhs, op, .. } = row {
                if swapped {
                    std::mem::swap(lhs, rhs);
                    *op = crate::mir::CompareOp::Ne;
                }
            }
            assert_eq!(row.effects(), EffectMask::READ);
            check_function_with_geometry(&FunctionVerificationGeometry::new(&function)).unwrap();
        }
    }
    // Metadata-only uses, including unreachable captured scopes, are not dead.
    for metadata in [None, Some(0), Some(9)] {
        for memory in [false, true] {
            let mut function = null_read_function(ConstValue::Integer(7));
            function.signature.return_type = crate::mir::MirType::Void;
            function
                .blocks
                .get_mut(&crate::mir::BasicBlockId(0))
                .unwrap()
                .set_terminator(MirInstruction::Return { value: None });
            if let Some(id) = metadata {
                if id != 0 {
                    let mut block = crate::mir::BasicBlock::new(crate::mir::BasicBlockId(id));
                    block.set_terminator(MirInstruction::Return { value: None });
                    function.add_block(block);
                }
                function
                    .blocks
                    .get_mut(&crate::mir::BasicBlockId(id))
                    .unwrap()
                    .return_env = Some(vec![ValueId(2)]);
            }
            if memory {
                let mut module = crate::mir::MirModule::new("null_metadata".into());
                module.add_function(function);
                crate::mir::passes::memory_effect::apply(&mut module);
                function = module.functions.remove("null_read/0").unwrap();
            } else {
                crate::mir::passes::dce::eliminate_dead_code_in_function(&mut function);
            }
            let retained = function.blocks.values().any(|block| {
                block.instructions.iter().any(|row| {
                    matches!(
                        row,
                        MirInstruction::NullCompare {
                            dst: ValueId(2),
                            ..
                        }
                    )
                })
            });
            // memory-effect retains READ by default; DCE may elide a truly unused read.
            assert_eq!(retained, memory || metadata.is_some());
        }
    }
}

#[test]
fn null_comparison_rejects_forged_sentinels_results_order_and_ended_carriers() {
    use crate::mir::{BasicBlockId, CompareOp, MirType};
    let baseline = null_read_function(ConstValue::Integer(7));
    for replacement in [ConstValue::Integer(0), ConstValue::Bool(false)] {
        let mut function = baseline.clone();
        function
            .blocks
            .get_mut(&BasicBlockId(0))
            .unwrap()
            .instructions[1] = MirInstruction::Const {
            dst: ValueId(1),
            value: replacement,
        };
        assert!(
            format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&function)).unwrap_err())
                .contains("exact-sentinel")
        );
    }
    let mut both = null_read_function(ConstValue::Null);
    assert!(format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&both)).unwrap_err()).contains("exact-sentinel"));
    for op in [CompareOp::Lt, CompareOp::Le, CompareOp::Gt, CompareOp::Ge] {
        both = baseline.clone();
        if let MirInstruction::NullCompare { op: actual, .. } =
            &mut both.blocks.get_mut(&BasicBlockId(0)).unwrap().instructions[2]
        {
            *actual = op;
        }
        assert!(format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&both)).unwrap_err())
            .contains("null-comparison/operator"));
    }
    let mut copy_null = baseline.clone();
    copy_null
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions
        .insert(
            2,
            MirInstruction::Copy {
                dst: ValueId(3),
                src: ValueId(1),
            },
        );
    if let MirInstruction::NullCompare { rhs, .. } = &mut copy_null
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions[3]
    {
        *rhs = ValueId(3);
    }
    assert!(
        format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&copy_null)).unwrap_err()).contains("exact-sentinel")
    );
    let mut wrong_type = baseline.clone();
    wrong_type
        .metadata
        .value_types
        .insert(ValueId(2), MirType::Integer);
    assert!(
        format!("{:?}", check_function_with_geometry(&FunctionVerificationGeometry::new(&wrong_type)).unwrap_err()).contains("result-type")
    );
    let mut early = baseline.clone();
    early
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions
        .swap(0, 2);
    assert!(check_function_with_geometry(&FunctionVerificationGeometry::new(&early)).is_err());
    let mut ended = baseline.clone();
    ended
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions
        .insert(2, MirInstruction::DestroyOwned { value: ValueId(0) });
    assert_eq!(
        super::null_compare::check(&ended).unwrap_err().1,
        "null-comparison/carrier-not-live"
    );
    let mut legacy = baseline;
    legacy
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .instructions[2] = MirInstruction::Compare {
        dst: ValueId(2),
        op: CompareOp::Eq,
        lhs: ValueId(0),
        rhs: ValueId(1),
    };
    assert_eq!(
        crate::mir::verification::reject_canonical_legacy_null_comparisons(&legacy),
        Err("null-comparison/legacy-compare")
    );
}

#[test]
fn null_comparison_keeps_copy_phi_values_and_rejects_missing_incoming_or_carrier_kind() {
    use crate::mir::{BasicBlock, BasicBlockId, CompareOp, MirType};
    let mut function = null_read_function(ConstValue::Integer(0));
    let entry = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
    entry.instructions.pop();
    entry.instruction_spans.pop();
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId(3),
        value: ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId(3),
        then_bb: BasicBlockId(1),
        else_bb: BasicBlockId(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    for (id, value) in [(1, 4), (2, 5)] {
        let mut block = BasicBlock::new(BasicBlockId(id));
        block.add_instruction(MirInstruction::Copy {
            dst: ValueId(value),
            src: ValueId(0),
        });
        block.set_terminator(MirInstruction::Jump {
            target: BasicBlockId(3),
            edge_args: None,
        });
        function.add_block(block);
    }
    let mut join = BasicBlock::new(BasicBlockId(3));
    for instruction in [
        MirInstruction::Phi {
            dst: ValueId(6),
            inputs: vec![(BasicBlockId(1), ValueId(4)), (BasicBlockId(2), ValueId(5))],
            type_hint: Some(MirType::Integer),
        },
        MirInstruction::NullCompare {
            dst: ValueId(7),
            op: CompareOp::Eq,
            lhs: ValueId(6),
            rhs: ValueId(1),
        },
        MirInstruction::Copy {
            dst: ValueId(8),
            src: ValueId(7),
        },
    ] {
        join.add_instruction(instruction);
    }
    join.set_terminator(MirInstruction::Return {
        value: Some(ValueId(8)),
    });
    function.add_block(join);
    function.update_cfg();
    check_function_with_geometry(&FunctionVerificationGeometry::new(&function)).unwrap();
    let mut missing = function.clone();
    if let MirInstruction::Phi { inputs, .. } = &mut missing
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    {
        inputs.pop();
    }
    assert!(check_function_with_geometry(&FunctionVerificationGeometry::new(&missing)).is_err());
    let mut wrong_return = function;
    wrong_return.signature.return_type = MirType::Integer;
    assert!(check_function_with_geometry(&FunctionVerificationGeometry::new(&wrong_return)).is_err());
    let mut wrong_kind = null_read_function(ConstValue::String("text".into()));
    wrong_kind
        .metadata
        .value_types
        .insert(ValueId(0), MirType::Integer);
    assert_eq!(
        super::null_compare::check(&wrong_kind).unwrap_err().1,
        "null-comparison/carrier-kind"
    );
}

#[test]
fn null_comparison_uses_the_phi_incoming_edge_for_lifetime() {
    use crate::mir::{BasicBlock, BasicBlockId, CompareOp, MirType};
    let mut function = null_read_function(ConstValue::Integer(7));
    let entry = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
    entry.instructions.pop();
    entry.instruction_spans.pop();
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId(3),
        value: ConstValue::Bool(true),
    });
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId(4),
        value: ConstValue::Integer(9),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition: ValueId(3),
        then_bb: BasicBlockId(1),
        else_bb: BasicBlockId(2),
        then_edge_args: None,
        else_edge_args: None,
    });
    for (id, ended) in [(1, 4), (2, 0)] {
        let mut block = BasicBlock::new(BasicBlockId(id));
        block.add_instruction(MirInstruction::DestroyOwned {
            value: ValueId(ended),
        });
        block.set_terminator(MirInstruction::Jump {
            target: BasicBlockId(3),
            edge_args: None,
        });
        function.add_block(block);
    }
    let mut join = BasicBlock::new(BasicBlockId(3));
    join.add_instruction(MirInstruction::Phi {
        dst: ValueId(6),
        inputs: vec![(BasicBlockId(1), ValueId(0)), (BasicBlockId(2), ValueId(4))],
        type_hint: Some(MirType::Integer),
    });
    join.add_instruction(MirInstruction::NullCompare {
        dst: ValueId(7),
        op: CompareOp::Eq,
        lhs: ValueId(6),
        rhs: ValueId(1),
    });
    join.set_terminator(MirInstruction::Return {
        value: Some(ValueId(7)),
    });
    function.add_block(join);
    function.update_cfg();
    super::null_compare::check(&function).unwrap();
    let mut dead = function.clone();
    if let MirInstruction::Phi { inputs, .. } =
        &mut dead.blocks.get_mut(&BasicBlockId(3)).unwrap().instructions[0]
    {
        inputs.swap(0, 1);
        inputs[0].0 = BasicBlockId(1);
        inputs[1].0 = BasicBlockId(2);
    }
    assert_eq!(
        super::null_compare::check(&dead).unwrap_err().1,
        "null-comparison/carrier-not-live"
    );
    let mut missing = function;
    missing.blocks.remove(&BasicBlockId(2));
    assert_eq!(
        super::null_compare::check(&missing).unwrap_err().1,
        "null-comparison/successor-missing"
    );
}

#[test]
fn null_comparison_preserves_correlated_phi_resources() {
    use crate::mir::{BasicBlock, BasicBlockId, CompareOp, MirType};
    for same in [false, true] {
        let mut function = null_read_function(ConstValue::Integer(7));
        let entry = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
        entry.instructions.pop();
        entry.instruction_spans.pop();
        entry.add_instruction(MirInstruction::Const {
            dst: ValueId(3),
            value: ConstValue::Bool(true),
        });
        entry.add_instruction(MirInstruction::Const {
            dst: ValueId(4),
            value: ConstValue::Integer(9),
        });
        entry.set_terminator(MirInstruction::Branch {
            condition: ValueId(3),
            then_bb: BasicBlockId(1),
            else_bb: BasicBlockId(2),
            then_edge_args: None,
            else_edge_args: None,
        });
        for id in [1, 2] {
            let mut block = BasicBlock::new(BasicBlockId(id));
            block.set_terminator(MirInstruction::Jump {
                target: BasicBlockId(3),
                edge_args: None,
            });
            function.add_block(block);
        }
        let mut join = BasicBlock::new(BasicBlockId(3));
        for (dst, left, right) in [
            (6, 0, 4),
            (8, if same { 0 } else { 4 }, if same { 4 } else { 0 }),
        ] {
            join.add_instruction(MirInstruction::Phi {
                dst: ValueId(dst),
                inputs: vec![
                    (BasicBlockId(1), ValueId(left)),
                    (BasicBlockId(2), ValueId(right)),
                ],
                type_hint: Some(MirType::Integer),
            });
        }
        join.add_instruction(MirInstruction::DestroyOwned { value: ValueId(8) });
        join.add_instruction(MirInstruction::NullCompare {
            dst: ValueId(7),
            op: CompareOp::Eq,
            lhs: ValueId(6),
            rhs: ValueId(1),
        });
        join.set_terminator(MirInstruction::Return {
            value: Some(ValueId(7)),
        });
        function.add_block(join);
        function.update_cfg();
        assert_eq!(super::null_compare::check(&function).is_err(), same);
    }
}

#[test]
fn null_comparison_backedge_keeps_ended_observations_invalid() {
    use crate::mir::{BasicBlock, BasicBlockId, CompareOp};
    let mut f = null_read_function(ConstValue::Integer(7));
    let e = f.blocks.get_mut(&BasicBlockId(0)).unwrap();
    e.instructions.clear();
    e.instruction_spans.clear();
    e.add_instruction(MirInstruction::Const {
        dst: ValueId(1),
        value: ConstValue::Null,
    });
    e.set_terminator(MirInstruction::Jump {
        target: BasicBlockId(1),
        edge_args: None,
    });
    let mut b = BasicBlock::new(BasicBlockId(1));
    b.add_instruction(MirInstruction::Const {
        dst: ValueId(0),
        value: ConstValue::Integer(7),
    });
    b.add_instruction(MirInstruction::NullCompare {
        dst: ValueId(2),
        op: CompareOp::Eq,
        lhs: ValueId(0),
        rhs: ValueId(1),
    });
    b.add_instruction(MirInstruction::DestroyOwned { value: ValueId(0) });
    b.set_terminator(MirInstruction::Jump {
        target: BasicBlockId(1),
        edge_args: None,
    });
    f.add_block(b);
    f.update_cfg();
    assert_eq!(
        super::null_compare::check(&f).unwrap_err().1,
        "null-comparison/carrier-not-live"
    );
}

#[test]
fn null_comparison_kind_dag_and_fault_prefix_remain_independent() {
    use crate::mir::{BasicBlock, BasicBlockId, CompareOp, MirType};
    let mut f = null_read_function(ConstValue::Integer(7));
    let e = f.blocks.get_mut(&BasicBlockId(0)).unwrap();
    e.instructions.pop();
    e.instruction_spans.pop();
    e.add_instruction(MirInstruction::Const {
        dst: ValueId(3),
        value: ConstValue::Bool(true),
    });
    let mut current = 0;
    let mut value = 0;
    for n in 0..40 {
        let left = 3 * n + 1;
        let right = left + 1;
        let join = left + 2;
        f.blocks
            .get_mut(&BasicBlockId(current))
            .unwrap()
            .set_terminator(MirInstruction::Branch {
                condition: ValueId(3),
                then_bb: BasicBlockId(left),
                else_bb: BasicBlockId(right),
                then_edge_args: None,
                else_edge_args: None,
            });
        for id in [left, right] {
            let mut block = BasicBlock::new(BasicBlockId(id));
            block.set_terminator(MirInstruction::Jump {
                target: BasicBlockId(join),
                edge_args: None,
            });
            f.add_block(block);
        }
        let mut block = BasicBlock::new(BasicBlockId(join));
        let next = 10 + n;
        block.add_instruction(MirInstruction::Phi {
            dst: ValueId(next),
            inputs: vec![
                (BasicBlockId(left), ValueId(value)),
                (BasicBlockId(right), ValueId(value)),
            ],
            type_hint: Some(MirType::Integer),
        });
        f.add_block(block);
        current = join;
        value = next;
    }
    let tail = f.blocks.get_mut(&BasicBlockId(current)).unwrap();
    tail.add_instruction(MirInstruction::NullCompare {
        dst: ValueId(2),
        op: CompareOp::Eq,
        lhs: ValueId(value),
        rhs: ValueId(1),
    });
    tail.set_terminator(MirInstruction::Return {
        value: Some(ValueId(2)),
    });
    f.update_cfg();
    super::null_compare::check(&f).unwrap();
    // The same DAG must still reject a non-carrier leaf; memoization is not a waiver.
    f.blocks.get_mut(&BasicBlockId(0)).unwrap().instructions[0] = MirInstruction::Const {
        dst: ValueId(0),
        value: ConstValue::String("text".into()),
    };
    assert_eq!(
        super::null_compare::check(&f).unwrap_err().1,
        "null-comparison/carrier-kind"
    );
    for target in [2, 3] {
        let mut f = allocation_invoke_function();
        f.blocks
            .get_mut(&BasicBlockId(0))
            .unwrap()
            .add_instruction(MirInstruction::Const {
                dst: ValueId(3),
                value: ConstValue::Null,
            });
        f.blocks
            .get_mut(&BasicBlockId(target))
            .unwrap()
            .add_instruction(MirInstruction::NullCompare {
                dst: ValueId(4),
                op: CompareOp::Eq,
                lhs: ValueId(1),
                rhs: ValueId(3),
            });
        let result = super::null_compare::check(&f);
        if target == 2 {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err().1, "null-comparison/carrier-not-live");
        }
    }
    let mut f = null_read_function(ConstValue::Integer(7));
    f.params = vec![ValueId(8), ValueId(8)];
    f.signature.params = vec![MirType::Integer, MirType::Integer];
    assert_eq!(
        super::null_compare::check(&f).unwrap_err().1,
        "null-comparison/parameter-duplicate"
    );
}
