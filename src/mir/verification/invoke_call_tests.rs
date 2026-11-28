//! Physical structure tests only; canonical source admission stays upstream.
use crate::mir::instruction::BorrowedResultSupportV1;
use crate::mir::instruction::BorrowedResultAccessV1;
use super::tests::allocation_invoke_function;
use crate::mir::instruction::{
    InvokeCallResultKind as ResultKind, InvokeNormalResultKind, InvokeOperation,
};
use crate::mir::{BasicBlockId, Callee, MirInstruction, MirVerifier, ValueId};

fn call_function() -> crate::mir::MirFunction {
    let mut function = allocation_invoke_function();
    let target = hakorune_mir_defs::CanonicalGlobalTargetV1::new_static_box_method(
        "Worker".into(),
        "run".into(),
        1,
    )
    .unwrap();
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
    *operation = InvokeOperation::Call {
        call: crate::mir::definitions::MirCall::new(
            None,
            Callee::Global(target),
            vec![ValueId::new(1)],
        ),
        result: ResultKind::I64,
    };
    function
}

#[test]
fn i64_call_has_one_normal_projection_and_shared_operand_rewrite() {
    let function = call_function();
    MirVerifier::new().verify_function(&function).unwrap();
    let MirInstruction::Invoke { operation, .. } = function.blocks[&BasicBlockId::new(1)]
        .terminator
        .as_ref()
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(
        operation.normal_result_kind(),
        Some(InvokeNormalResultKind::I64)
    );
    let mut operation = operation.clone();
    operation.rewrite_values(|value| value.0 += 1);
    assert_eq!(operation.used_values(), vec![ValueId::new(2)]);
}

#[test]
fn same_module_free_function_i64_call_uses_source_arity_contract() {
    let mut function = call_function();
    let MirInstruction::Invoke {
        operation:
            InvokeOperation::Call {
                call,
                result: ResultKind::I64,
            },
        ..
    } = function
        .blocks
        .get_mut(&BasicBlockId::new(1))
        .unwrap()
        .terminator
        .as_mut()
        .unwrap()
    else {
        unreachable!()
    };
    call.callee = Callee::Global(
        hakorune_mir_defs::CanonicalGlobalTargetV1::new_free_function("helper".into(), 1).unwrap(),
    );
    MirVerifier::new().verify_function(&function).unwrap();
}

#[test]
fn same_module_instance_call_preserves_result_class_and_source_arity() {
    for (result_kind, normal_kind) in [
        (ResultKind::I64, InvokeNormalResultKind::I64),
        (ResultKind::Bool, InvokeNormalResultKind::Bool),
        (ResultKind::BorrowedNullableHandle {
            support: BorrowedResultSupportV1::Formal(0),
            access: BorrowedResultAccessV1::LegacyUnqualified,
        }, InvokeNormalResultKind::BorrowedNullableHandle),
        (ResultKind::BorrowedNullableHandle { support: crate::mir::instruction::BorrowedResultSupportV1::Formal(0), access: crate::mir::instruction::BorrowedResultAccessV1::ReadOnly }, InvokeNormalResultKind::BorrowedNullableHandle),
        (ResultKind::MixedHandle { formal_ordinal: 0 }, InvokeNormalResultKind::MixedHandle),
    ] {
        let mut function = call_function();
        let MirInstruction::Invoke {
            operation: InvokeOperation::Call { call, result },
            ..
        } = function
            .blocks
            .get_mut(&BasicBlockId::new(1))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            unreachable!()
        };
        *result = result_kind;
        call.callee = Callee::SameModuleInstance {
            key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method(
                "Worker", "run", 1,
            ),
            receiver: ValueId::new(1),
        };
        assert_eq!(result_kind, *result);
        MirVerifier::new().verify_function(&function).unwrap();
        let MirInstruction::Invoke { operation, .. } = function.blocks[&BasicBlockId::new(1)]
            .terminator
            .as_ref()
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(operation.normal_result_kind(), Some(normal_kind));
        if matches!(result_kind, ResultKind::BorrowedNullableHandle { .. } | ResultKind::MixedHandle { .. }) {
            for invalid in [1, u32::MAX].map(|formal_ordinal| match result_kind {
                ResultKind::BorrowedNullableHandle { .. } => ResultKind::BorrowedNullableHandle { access: crate::mir::instruction::BorrowedResultAccessV1::LegacyUnqualified, support: crate::mir::instruction::BorrowedResultSupportV1::Formal(formal_ordinal) },
                ResultKind::MixedHandle { .. } => ResultKind::MixedHandle { formal_ordinal },
                _ => unreachable!(),
            }) {
                let mut changed = function.clone();
                if let Some(MirInstruction::Invoke { operation: InvokeOperation::Call { result, .. }, .. }) = changed.blocks.get_mut(&BasicBlockId::new(1)).unwrap().terminator.as_mut() {
                    *result = invalid;
                }
                assert!(MirVerifier::new().verify_function(&changed).is_err(), "foreign formal ordinal must refuse");
            }
            let mut changed = call_function();
            if let Some(MirInstruction::Invoke { operation: InvokeOperation::Call { result, .. }, .. }) = changed.blocks.get_mut(&BasicBlockId::new(1)).unwrap().terminator.as_mut() {
                *result = result_kind;
            }
            assert!(MirVerifier::new().verify_function(&changed).is_err(), "unconnected Static borrow result must refuse");
            let mut changed = function.clone();
            if let Some(MirInstruction::Invoke { operation: InvokeOperation::Call { call, .. }, .. }) = changed.blocks
                .get_mut(&BasicBlockId::new(1)).unwrap().terminator.as_mut() {
                call.callee = Callee::SameModuleInstance {
                    key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Worker", "run", 1),
                    receiver: ValueId::new(1),
                };
            }
            assert!(MirVerifier::new().verify_function(&changed).is_err(), "foreign target namespace must refuse");
        }
        function
            .blocks
            .get_mut(&BasicBlockId::new(2))
            .unwrap()
            .instructions
            .clear();
        assert!(
            MirVerifier::new().verify_function(&function).is_err(),
            "scalar result must retain its unique Normal projection"
        );
    }
    // Unit has a real Normal edge but owns no Normal result projection.
    let mut function = call_function();
    let MirInstruction::Invoke { operation: InvokeOperation::Call { call, result }, .. } =
        function.blocks.get_mut(&BasicBlockId::new(1)).unwrap().terminator.as_mut().unwrap()
        else { unreachable!() };
    *result = ResultKind::Unit;
    call.callee = Callee::SameModuleInstance {
        key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Worker", "run", 1),
        receiver: ValueId::new(1),
    };
    assert!(MirVerifier::new().verify_function(&function).is_err(), "Unit cannot retain a value projection");
    let normal = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
    normal.instructions.clear();
    normal.instruction_spans.clear();
    normal.terminator = Some(MirInstruction::Return { value: None });
    MirVerifier::new().verify_function(&function).unwrap();

}

#[test]
fn i64_call_rejects_role_arity_destination_and_projection_drift() {
    for mutation in 0..7 {
        let mut function = call_function();
        let MirInstruction::Invoke {
            operation: InvokeOperation::Call { call, result },
            ..
        } = function
            .blocks
            .get_mut(&BasicBlockId::new(1))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            unreachable!()
        };
        let expected = match mutation {
            0 => {
                *result = ResultKind::Unit;
                "call-result-contract-not-connected"
            }
            1 => {
                call.args.clear();
                "call-result-contract-not-connected"
            }
            2 => {
                call.dst = Some(ValueId::new(8));
                "embedded-call-destination"
            }
            3 => {
                call.callee = Callee::BirthConstructor {
                    key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor(
                        "Worker", 1,
                    ),
                    receiver: ValueId::new(1),
                };
                "call-result-contract-not-connected"
            }
            4 => {
                call.callee = Callee::Extern("foreign".into());
                "call-result-contract-not-connected"
            }
            5 => {
                let block = function.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
                block.instructions.clear();
                block.instruction_spans.clear();
                "normal-result-count"
            }
            _ => {
                function
                    .blocks
                    .get_mut(&BasicBlockId::new(2))
                    .unwrap()
                    .add_instruction(MirInstruction::InvokeNormalResult {
                        invoke_block: BasicBlockId::new(1),
                        dst: ValueId::new(9),
                    });
                "normal-result-count"
            }
        };
        let error = MirVerifier::new().verify_function(&function).unwrap_err();
        assert!(
            format!("{error:?}").contains(expected),
            "{mutation}: {error:?}"
        );
    }
}

#[test]
fn call_fault_cannot_read_normal_result() {
    let mut function = call_function();
    function
        .blocks
        .get_mut(&BasicBlockId::new(3))
        .unwrap()
        .add_instruction(MirInstruction::Copy {
            dst: ValueId::new(9),
            src: ValueId::new(2),
        });
    assert!(MirVerifier::new().verify_function(&function).is_err());
}

fn cataloged_callee(
    param: crate::mir::MirType,
) -> (
    hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    crate::mir::MirFunction,
) {
    use crate::mir::{FunctionSignature, MirType};
    let key =
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method("Worker", "run", 1);
    let mut callee = crate::mir::MirFunction::new(
        FunctionSignature {
            name: key.mir_symbol_projection(),
            params: vec![param],
            return_type: MirType::Integer,
            effects: crate::mir::EffectMask::CONTROL,
        },
        BasicBlockId::new(0),
    );
    callee
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .unwrap()
        .set_terminator(MirInstruction::Return { value: None });
    (key, callee)
}

fn call_module(
    callee: (
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        crate::mir::MirFunction,
    ),
) -> crate::mir::MirModule {
    let mut module = crate::mir::MirModule::new("call_argument_conformance".into());
    module.add_function(call_function());
    module.add_cataloged_box_method(callee.0, callee.1).unwrap();
    module
}

#[test]
fn cataloged_call_rejects_non_i64_parameter_on_the_scalar_edge() {
    // The published ordinary Call/Invoke edge spells every argument as a
    // scalar; a cataloged callee whose formal is a borrowed map (MapBox)
    // cannot be reached by it. Typed and untyped arguments both fail
    // closed: the map lane is T1-beta caller handoff, not this verifier's
    // concern to invent.
    for typed in [true, false] {
        let mut module = call_module(cataloged_callee(crate::mir::MirType::Box("MapBox".into())));
        if typed {
            module
                .functions
                .get_mut("invoke_control_test")
                .unwrap()
                .metadata
                .value_types
                .insert(ValueId::new(1), crate::mir::MirType::Integer);
        }
        let errors = MirVerifier::new().verify_module(&module).unwrap_err();
        assert!(
            format!("{errors:?}").contains("call-argument-type-drift"),
            "typed={typed}: {errors:?}"
        );
    }
}

#[test]
fn cataloged_call_rejects_carrier_name_drift() {
    // The skeleton-installed carrier is the formal's physical authority: a
    // `CheckedMapStorage` carrier behind an `Integer` signature spelling is
    // drift, not a clean scalar formal — the scalar edge stays closed.
    use hakorune_mir_defs::PhysicalCallableLaneCarrierV1;
    let (key, mut callee) = cataloged_callee(crate::mir::MirType::Integer);
    callee.metadata.physical_param_carriers =
        Some(Box::new([PhysicalCallableLaneCarrierV1::CheckedMapStorage]));
    let module = call_module((key, callee));
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(
        format!("{errors:?}").contains("call-argument-type-drift"),
        "{errors:?}"
    );
}

#[test]
fn cataloged_call_accepts_i64_carrier_contract() {
    use hakorune_mir_defs::PhysicalCallableLaneCarrierV1;
    let (key, mut callee) = cataloged_callee(crate::mir::MirType::Integer);
    callee.metadata.physical_param_carriers = Some(Box::new([
        PhysicalCallableLaneCarrierV1::ExistingCallableI64,
    ]));
    let module = call_module((key, callee));
    MirVerifier::new().verify_module(&module).unwrap();
}

#[test]
fn cataloged_call_rejects_proven_non_scalar_argument() {
    let mut module = call_module(cataloged_callee(crate::mir::MirType::Integer));
    module
        .functions
        .get_mut("invoke_control_test")
        .unwrap()
        .metadata
        .value_types
        .insert(ValueId::new(1), crate::mir::MirType::Float);
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(
        format!("{errors:?}").contains("call-argument-type-drift"),
        "{errors:?}"
    );
}

#[test]
fn document_policy_admits_proven_non_scalar_argument_on_cataloged_edge() {
    // Document publication serializes cataloged call edges without
    // claiming the sealed corridor: a proven `String` argument stays
    // honest document data instead of drifting on the Integer-domain
    // rule, while the same edge still fails under `verify_module`.
    for arg_type in [
        crate::mir::MirType::String,
        crate::mir::MirType::Box("MapBox".into()),
    ] {
        let mut module = call_module(cataloged_callee(crate::mir::MirType::Integer));
        module
            .functions
            .get_mut("invoke_control_test")
            .unwrap()
            .metadata
            .value_types
            .insert(ValueId::new(1), arg_type.clone());
        let errors = MirVerifier::new().verify_module(&module).unwrap_err();
        assert!(
            format!("{errors:?}").contains("call-argument-type-drift"),
            "{arg_type:?}: {errors:?}"
        );
        MirVerifier::new()
            .verify_document_module_with_finalized_root(&module, None)
            .unwrap_or_else(|errors| panic!("{arg_type:?}: {errors:?}"));
    }
}

#[test]
fn document_policy_keeps_arity_drift_on_cataloged_edge() {
    // Canonical structure is not corridor data: the arity relation
    // between a cataloged call and its published definition is still
    // enforced for the document.
    let mut module = call_module(cataloged_callee(crate::mir::MirType::Integer));
    {
        let function = module.functions.get_mut("invoke_control_test").unwrap();
        let MirInstruction::Invoke {
            operation: InvokeOperation::Call { call, .. },
            ..
        } = function
            .blocks
            .get_mut(&BasicBlockId::new(1))
            .unwrap()
            .terminator
            .as_mut()
            .unwrap()
        else {
            unreachable!()
        };
        call.args.clear();
    }
    for outcome in [
        MirVerifier::new().verify_module(&module),
        MirVerifier::new().verify_document_module_with_finalized_root(&module, None),
    ] {
        let errors = outcome.unwrap_err();
        assert!(
            format!("{errors:?}").contains("call-argument-type-drift"),
            "{errors:?}"
        );
    }
}

#[test]
fn cataloged_call_accepts_i64_argument_contract() {
    for typed in [true, false] {
        let mut module = call_module(cataloged_callee(crate::mir::MirType::Integer));
        if typed {
            module
                .functions
                .get_mut("invoke_control_test")
                .unwrap()
                .metadata
                .value_types
                .insert(ValueId::new(1), crate::mir::MirType::Integer);
        }
        MirVerifier::new().verify_module(&module).unwrap();
    }
}

#[test]
fn cataloged_call_rejects_i64_result_when_callee_declares_another_type() {
    // The Invoke names the result kind; the callee's published return type is
    // the independent authority. Any non-Integer declaration is drift, a declared `Bool` included.
    for declared in [crate::mir::MirType::Void, crate::mir::MirType::Bool, crate::mir::MirType::Box("Worker".into())] {
        let mut callee = cataloged_callee(crate::mir::MirType::Integer);
        callee.1.signature.return_type = declared.clone();
        let errors = MirVerifier::new().verify_module(&call_module(callee)).unwrap_err();
        assert!(
            format!("{errors:?}").contains("call-result-type-drift"),
            "declared={declared:?}: {errors:?}"
        );
    }
    MirVerifier::new()
        .verify_module(&call_module(cataloged_callee(crate::mir::MirType::Integer)))
        .unwrap();
}

#[test]
fn cataloged_call_checks_bool_and_unit_results_against_the_callee_declaration() {
    use crate::mir::MirType;
    // (named kind, the return type the callee must declare, a wrong one)
    for (kind, declared, wrong) in [
        (ResultKind::Bool, MirType::Bool, MirType::Integer),
        (ResultKind::Unit, MirType::Void, MirType::Integer),
    ] {
        let unit = kind == ResultKind::Unit;
        let module_for = |callee_return: MirType| {
            let mut callee = cataloged_callee(MirType::Integer);
            if unit {
                // Unit is published on the instance edge: the callee takes the receiver first.
                callee.0 = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::instance_box_method("Worker", "run", 1);
                callee.1.signature.name = callee.0.mir_symbol_projection();
                callee.1.signature.params = vec![MirType::Box("Worker".into()), MirType::Integer];
            }
            callee.1.signature.return_type = callee_return;
            let key = callee.0.clone();
            let mut module = call_module(callee);
            let caller = module.functions.get_mut("invoke_control_test").unwrap();
            let MirInstruction::Invoke { operation: InvokeOperation::Call { call, result }, .. } =
                caller.blocks.get_mut(&BasicBlockId::new(1)).unwrap().terminator.as_mut().unwrap()
            else { unreachable!() };
            *result = kind.clone();
            if unit {
                call.callee = Callee::SameModuleInstance { key, receiver: ValueId::new(1) };
                // Unit has a real Normal edge but owns no value projection.
                let normal = caller.blocks.get_mut(&BasicBlockId::new(2)).unwrap();
                normal.instructions.clear();
                normal.instruction_spans.clear();
                normal.terminator = Some(MirInstruction::Return { value: None });
            }
            module
        };
        MirVerifier::new().verify_module(&module_for(declared.clone())).unwrap_or_else(|errors| {
            panic!("{kind:?} with a matching callee must pass: {errors:?}")
        });
        let errors = MirVerifier::new().verify_module(&module_for(wrong.clone())).unwrap_err();
        assert!(
            format!("{errors:?}").contains("call-result-type-drift"),
            "{kind:?} against {wrong:?}: {errors:?}"
        );
    }
}

#[test]
fn cataloged_call_checks_length_result_type_without_metadata() {
    for mode in [0, 1, 2] {
    let mut module = call_module(cataloged_callee(if mode == 2 { crate::mir::MirType::Integer } else { crate::mir::MirType::Bool }));
    let caller = module.functions.get_mut("invoke_control_test").unwrap();
    caller.blocks.get_mut(&BasicBlockId(0)).unwrap().instructions[1] =
        if mode == 2 { MirInstruction::StringCompare { dst: ValueId(1), op: crate::mir::CompareOp::Eq,
 left: crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() },
 right: crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() } } }
 else if mode == 1 { MirInstruction::StringIndexOf { dst: ValueId(1),
            value: crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() },
            needle: crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() } } }
        else { MirInstruction::StringLength { dst: ValueId(1), value:
            crate::mir::instruction::StringInvokeOperand::StaticText { utf8: "x".into() } } };
    assert!(!caller.metadata.value_types.contains_key(&ValueId(1)));
    let errors = MirVerifier::new().verify_module(&module).unwrap_err();
    assert!(format!("{errors:?}").contains("call-argument-type-drift"), "{errors:?}");
    }
}
