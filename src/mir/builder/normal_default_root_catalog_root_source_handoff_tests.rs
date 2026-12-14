use super::normal_default_root_catalog_lifecycle_tests::{callable_source, session};
use crate::mir::builder::{CallableMainMaterializationPolicyV1, NormalRuntimeInputSnapshotV1};
use crate::parser::ParserBuildConfig;

#[test]
fn final_handoff_retains_exact_source_for_alias_and_multiple_homes() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for body in [
        "local pair = new Pair(10, 20) local alias = pair return alias.left + alias.right",
        "local first = new Pair(10, 20) local alias = first local second = new Pair(30, 40) return alias.left + alias.right",
    ] {
        let source = callable_source(
            &format!(
                "box Pair {{ left: i64 right: i64
                    birth(left, right) {{ me.left = left me.right = right }} }}
                 static box Main {{ main() {{ {body} }} }}"
            ),
            ParserBuildConfig::default(),
        );
        let completed = session()
            .complete_normal_default_program_root_catalog_lifecycle(
                source,
                CallableMainMaterializationPolicyV1::Omitted,
                NormalRuntimeInputSnapshotV1::empty(),
            )
            .expect("selected Pair source must lower");
        let (_, module, validate) = completed.into_artifact_parts();
        let handoff = validate(&module).map(|(handoff, _)| handoff)
            .expect("final artifact validation")
            .expect("selected Pair root handoff");
        let source = handoff.root_source().expect("retained source relation");
        assert!(matches!(
            handoff.root_result(&module).unwrap(),
            Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { owner })
                if source.owner() == owner
        ));
        let crate::mir::finalized_root_handoff::FinalizedRootHandoffV1::Births { keys, .. } = &handoff else {
            panic!("expected callable keys");
        };
        assert_eq!(
            keys.as_ref(),
            [hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor("Pair", 2)],
            "several New sites retain one canonical Birth definition"
        );
        assert_eq!(handoff.births().expect("callable births").len(), 1);
        assert_eq!(handoff.births().expect("callable births")[0].object().declaration_index(), 0);
    }
}

#[test]
fn artifact_validation_retains_issued_root_birth_handoff() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        include_str!("../../../apps/typed-object-birth-min/main.hako"),
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("source-backed Pair must lower");
    let (_, module, validate) = completed.into_artifact_parts();
    let root = module.functions.get("main").expect("main root");
    let fields = root
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            crate::mir::MirInstruction::ObjectFieldGet { dst, .. } => Some(*dst),
            _ => None,
        })
        .collect::<Vec<_>>();
    let adds = root
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            crate::mir::MirInstruction::BinOp {
                dst,
                op: crate::mir::BinaryOp::Add,
                lhs,
                rhs,
            } => Some((*dst, *lhs, *rhs)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(fields.len(), 2, "terminal consumer owns two field reads");
    assert_eq!(adds.len(), 1, "terminal consumer owns one Add");
    assert_eq!([adds[0].1, adds[0].2], [fields[0], fields[1]]);
    assert!(root.blocks.values().flat_map(|block| block.all_instructions()).any(|instruction|
        matches!(instruction, crate::mir::MirInstruction::Return { value: Some(value) } if *value == adds[0].0)));
    let handoff = validate(&module).map(|(handoff, _)| handoff)
        .expect("artifact handoff must validate")
        .expect("Pair root has a handoff");
    assert_eq!(handoff.root_key(), Some("main"));
    let root_source = handoff
        .root_source()
        .expect("Pair root retains its issued source relation");
    assert!(matches!(
        handoff.root_result(&module).unwrap(),
        Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { owner })
            if root_source.owner() == owner
    ));
    let crate::mir::finalized_root_handoff::FinalizedRootHandoffV1::Births { keys, .. } = &handoff else {
        panic!("expected callable keys");
    };
    assert_eq!(
        keys.as_ref(),
        [hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor("Pair", 2)],
    );
}

#[test]
fn selected_bare_return_emits_value_free_root_terminator() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        "box Pair { left: i64 right: i64 birth(left, right) { me.left = left me.right = right } } static box Main { main() { local pair = new Pair(10, 20) return } }",
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("selected bare return must lower");
    let (_, module, validate) = completed.into_artifact_parts();
    let root = module.functions.get("main").expect("root");
    assert_eq!(
        root.blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter(|instruction| matches!(
                instruction,
                crate::mir::MirInstruction::Return { value: None }
            ))
            .count(),
        1
    );
    assert!(!root
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .any(|instruction| matches!(
            instruction,
            crate::mir::MirInstruction::Return { value: Some(_) }
        )));
    let handoff = validate(&module).map(|(handoff, _)| handoff)
        .expect("artifact validation")
        .expect("Pair handoff");
    let source = handoff.root_source().expect("Unit source relation");
    assert!(matches!(handoff.root_result(&module).unwrap(),
        Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::UnitReturn { owner })
            if source.terminal_unit_return().is_some_and(|terminal| terminal.owner() == owner)));
}

#[test]
fn selected_bare_return_rejects_value_bearing_terminal_drift() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        "box Pair { left: i64 right: i64 birth(left, right) { me.left = left me.right = right } } static box Main { main() { local pair = new Pair(10, 20) return } }",
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("selected bare return must lower");
    let (_, mut module, validate) = completed.into_artifact_parts();
    let root = module.functions.get_mut("main").expect("root");
    let terminator = root
        .blocks
        .values_mut()
        .find_map(|block| {
            matches!(
                block.terminator,
                Some(crate::mir::MirInstruction::Return { value: None })
            )
            .then_some(&mut block.terminator)
        })
        .expect("value-free return");
    *terminator = Some(crate::mir::MirInstruction::Return {
        value: Some(crate::mir::ValueId::new(0)),
    });
    let error = validate(&module).map(|(handoff, _)| handoff).expect_err("value-bearing drift must reject");
    assert!(error.contains("[ordinary-new/local-commit/physical-boundary/finished-sequence]"), "{error}");
}

#[test]
fn ordinary_result_survives_real_lowering_and_artifact_handoff() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        "box Page {} static box Main { main() { local page = new Page() return 30 } helper(value: i64): i64 { return value } }",
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("ordinary source lowering");
    let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::test_static_box_method(
            "Main", "helper", 1,
        ),
    );
    let before = completed
        .callables
        .as_ref()
        .unwrap()
        .completed_result(&key)
        .unwrap()
        .completion() as *const _ as usize;
    let (_, module, validate) = completed.into_artifact_parts();
    let handoff = validate(&module).map(|(handoff, _)| handoff)
        .expect("artifact validation")
        .expect("root handoff");
    let result = handoff.callables().unwrap().completed_result(&key).unwrap();
    assert_eq!(result.completion() as *const _ as usize, before);
    assert_eq!(
        result.result(),
        Some(crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1::I64)
    );
}

#[test]
fn scalar_app_main_keeps_its_source_integer_result_through_artifact_handoff() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        "static box Main { main() { return 0 } }",
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("source-backed scalar AppMain must lower");
    let (_, module, validate) = completed.into_artifact_parts();
    let root = module.functions.get("main").expect("main root");
    let return_value = root
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .find_map(|instruction| match instruction {
            crate::mir::MirInstruction::Return { value: Some(value) } => Some(*value),
            _ => None,
        })
        .expect("source return 0 emits a physical result");
    assert!(
        root.blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .any(|instruction| matches!(
                instruction,
                crate::mir::MirInstruction::Const {
                    dst,
                    value: crate::mir::ConstValue::Integer(0),
                } if *dst == return_value
            )),
        "the physical return value must match the source integer literal"
    );
    let handoff = validate(&module).map(|(handoff, _)| handoff)
        .expect("artifact validation")
        .expect("scalar AppMain source handoff");
    let root_source = handoff.root_source().expect("exact root terminal source");
    let terminal = root_source
        .terminal_integer_literal()
        .expect("source-issued integer literal relation");
    assert_eq!(terminal.value(), 0);
    assert!(matches!(
        handoff.root_result(&module).unwrap(),
        Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { owner })
            if owner == terminal.owner()
    ));
}

#[test]
fn scalar_app_main_artifact_rejects_physical_literal_drift() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        "static box Main { main() { return 0 } }",
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("source-backed scalar AppMain must lower");
    let (_, mut module, validate) = completed.into_artifact_parts();
    let root = module.functions.get_mut("main").expect("main root");
    let return_value = root
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .find_map(|instruction| match instruction {
            crate::mir::MirInstruction::Return { value: Some(value) } => Some(*value),
            _ => None,
        })
        .expect("source return 0 emits a physical result");
    let mut changed = false;
    for block in root.blocks.values_mut() {
        for instruction in &mut block.instructions {
            if matches!(
                instruction,
                crate::mir::MirInstruction::Const {
                    dst,
                    value: crate::mir::ConstValue::Integer(0),
                } if *dst == return_value
            ) {
                *instruction = crate::mir::MirInstruction::Const {
                    dst: return_value,
                    value: crate::mir::ConstValue::Integer(9),
                };
                changed = true;
            }
        }
    }
    assert!(
        changed,
        "source result is backed by its exact integer constant"
    );
    let error = validate(&module).map(|(handoff, _)| handoff).expect_err("physical result drift must reject");
    assert!(error.contains("[ordinary-new/local-commit/physical-boundary/finished-sequence]"), "{error}");
}
