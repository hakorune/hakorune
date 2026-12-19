//! Real Script source through both completed-root finishing consumers.
use super::super::normal_default_root_catalog_lifecycle_tests::{callable_source, session};
use super::*;
use crate::mir::builder::{CallableMainMaterializationPolicyV1, NormalRuntimeInputSnapshotV1};
use crate::parser::ParserBuildConfig;

fn completed(source: &str) -> CompletedNormalDefaultRootCatalogLifecycleV1 {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    session()
        .complete_normal_default_program_root_catalog_lifecycle(
            callable_source(source, ParserBuildConfig::default()),
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("source-backed Script completion")
}

#[test]
fn both_finishing_consumers_reject_missing_or_foreign_retained_root() {
    for artifact in [false, true] {
        for mutation in 0..3 {
            let completed = completed("local a = 10\n30");
            let key = completed.root_validation.key().unwrap().to_owned();
            let mutate = |module: &mut MirModule| match mutation {
                0 => {
                    module.functions.remove(&key);
                }
                1 => {
                    module.functions.get_mut(&key).unwrap().entry_block =
                        crate::mir::BasicBlockId::new(u32::MAX);
                }
                2 => {
                    module.functions.get_mut(&key).unwrap().signature.name = "foreign".into();
                }
                _ => unreachable!(),
            };
            let error = if artifact {
                let (_, mut module, validate) = completed.into_artifact_parts();
                mutate(&mut module);
                validate(&module).map(|(handoff, _)| handoff).unwrap_err()
            } else {
                let (_, mut module, validate) = completed.into_parts();
                mutate(&mut module);
                validate(&module).map(|(handoff, _)| handoff).unwrap_err()
            };
            assert!(
                error.contains(match mutation {
                    0 => "root-missing",
                    1 => "script-root-owner-drift",
                    2 => "root-key-drift",
                    _ => unreachable!(),
                }),
                "{error}"
            );
        }
    }
}

#[test]
fn rootless_and_scalar_script_keep_module_callable_contracts() {
    for suffix in ["", "local scalar = 1\n30"] {
        let source = format!("static box Api {{ run() {{ return 7 }} }}\n{suffix}");
        let completed = completed(&source);
        assert!(completed.callables.is_some());
        let (_, module, validate) = completed.into_artifact_parts();
        let handoff = validate(&module).map(|(handoff, _)| handoff)
            .unwrap()
            .expect("module contract must survive");
        assert!(handoff.callables().is_some());
        assert!(
            handoff.root_key().is_none(),
            "module retention cannot invent a root"
        );
        assert!(handoff.births().is_none());
    }
}
