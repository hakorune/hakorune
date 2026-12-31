//! Real source through both completed-root finishing consumers.
use super::super::normal_default_root_catalog_lifecycle_tests::{callable_source, session};
use super::*;
use crate::mir::builder::{CallableMainMaterializationPolicyV1, NormalRuntimeInputSnapshotV1};
use crate::mir::finalized_root_handoff::FinalizedRootHandoffV1;
use crate::mir::MirInstruction;
use crate::parser::ParserBuildConfig;

fn completed(source: &str) -> CompletedNormalDefaultRootCatalogLifecycleV1 {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    session()
        .complete_normal_default_program_root_catalog_lifecycle(
            callable_source(source, ParserBuildConfig::default()),
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("source-backed completion")
}

fn check(
    completed: CompletedNormalDefaultRootCatalogLifecycleV1,
    artifact: bool,
    mutate: impl FnOnce(&mut MirModule),
) -> Result<Option<FinalizedRootHandoffV1>, String> {
    let (_, mut module, validate) = if artifact {
        let (_, mut module, validate) = completed.into_artifact_parts();
        mutate(&mut module);
        return validate(&module).map(|(handoff, _)| handoff);
    } else {
        completed.into_document_parts()
    };
    mutate(&mut module);
    validate(&module).map(|(handoff, _)| handoff)
}

#[test]
fn both_finishing_consumers_reject_a_missing_or_renamed_root() {
    for artifact in [false, true] {
        for (mutation, expected) in [("missing", "root-missing"), ("key", "root-key-drift")] {
            let completed = completed("static box Main { main() { return 0 } }");
            let RootValidation::OrdinaryNew { key: Some(ref key), .. } = completed.root_validation
            else {
                panic!("main root fixture")
            };
            let key = key.clone();
            let error = check(completed, artifact, |module| {
                if mutation == "missing" {
                    module.functions.remove(&key);
                    return;
                }
                module.functions.get_mut(&key).unwrap().signature.name = "foreign".into();
            })
            .unwrap_err();
            assert!(error.contains(expected), "{artifact} {mutation}: {error}");
        }
    }
}

#[test]
fn rootless_and_callable_roots_keep_module_callable_contracts() {
    for artifact in [false, true] {
        // A component has no wrapper: its ledger seals with no root key.
        let component = check(completed("static box Api { run() { return 7 } }"), artifact, |module| {
            assert!(!module.functions.contains_key("main"));
        })
        .unwrap()
        .unwrap();
        assert!(matches!(component, FinalizedRootHandoffV1::Callable { root_key: None, .. }));
        assert!(component.root_source().is_some_and(|source| source.owner().is_none()));

        // Exercise the Module seal with the callable cohort and no root.
        let mut rootless = completed("static box Api { run() { return 7 } }");
        rootless.root_validation = RootValidation::Absent;
        let module = check(rootless, artifact, |module| {
            assert!(!module.functions.contains_key("main"));
        })
        .unwrap()
        .unwrap();
        assert!(matches!(module, FinalizedRootHandoffV1::Module { .. }));
        assert!(module.callables().is_some());
        assert!(module.root_key().is_none() && module.births().is_none());

        let callable = check(
            completed("static box Main { main() { return 0 } }"),
            artifact,
            |_| {},
        )
        .unwrap()
        .unwrap();
        assert!(matches!(callable, FinalizedRootHandoffV1::Callable { .. }));
        assert!(callable.root_key().is_some());
        assert!(callable.births().unwrap().is_empty());

    }
}

#[test]
fn birth_with_fallible_stores_has_no_shared_fault_table() {
    let source = include_str!("../../../apps/typed-object-birth-min/main.hako");
    for artifact in [false, true] {
        // Both finishing consumers reject even an empty table for an owner
        // outside the selected root and children. Birth must finish its own
        // two fallible stores with its private ReturnFault.
        let handoff = check(completed(source), artifact, |module| {
            use crate::mir::instruction::InvokeOperation;
            let birth = &module.functions["Pair.birth/2"];
            let stores = birth.blocks.values().filter(|block| matches!(
                block.terminator.as_ref(),
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::FieldSet { .. },
                    ..
                })
            )).count();
            assert_eq!(stores, 2);
            assert!(birth.blocks.values().any(|block|
                matches!(block.terminator.as_ref(), Some(MirInstruction::ReturnFault { .. }))));
        })
        .unwrap()
        .unwrap();
        assert_eq!(handoff.births().unwrap().len(), 1);
    }
}
