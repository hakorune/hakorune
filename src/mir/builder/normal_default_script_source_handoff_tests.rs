//! Real Script source through both completed-root finishing consumers.
use super::super::normal_default_root_catalog_lifecycle_tests::{callable_source, session};
use super::script_result::FinalizedScriptNormalResultV1;
use super::*;
use crate::mir::builder::{CallableMainMaterializationPolicyV1, NormalRuntimeInputSnapshotV1};
use crate::mir::finalized_root_handoff::FinalizedRootHandoffV1;
use crate::mir::{BasicBlockId, ConstValue, MirInstruction, ValueId};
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
fn both_finishing_consumers_reject_missing_or_foreign_retained_root() {
    for artifact in [false, true] {
        for (mutation, expected) in [
            ("missing", "root-missing"),
            ("entry", "script-root-owner-drift"),
            ("key", "root-key-drift"),
            ("signature", "root-owner-drift"),
            ("value", "normal-value-drift"),
            ("unit-value", "normal-value-drift"),
            ("integer-null", "normal-value-drift"),
            ("foreign-value", "normal-definition-drift"),
            ("definition", "normal-value-drift"),
            ("duplicate-definition", "normal-definition-drift"),
            ("frame", "definition-count-drift"),
            ("double-frame", "definition-count-drift"),
            ("fault", "normal-value-drift"),
        ] {
            let completed = completed(if mutation == "unit-value" {
                // A body which holds a Map stays on the Script route.
                "local m = %{ \"k\" => 1 }\nlocal a = 10\nlocal b = a + 1"
            } else {
                "local m = %{ \"k\" => 1 }\nlocal a = 10\nlocal b = a + 1\n30"
            });
            let key = completed.root_validation.key().unwrap().to_owned();
            let error = check(completed, artifact, |module| {
                if mutation == "missing" {
                    module.functions.remove(&key);
                    return;
                }
                let foreign_value = ValueId::new(u32::MAX - 2);
                if mutation == "foreign-value" {
                    let mut other = module.functions[&key].clone();
                    other.signature.name = "foreign".to_string();
                    let entry = other.entry_block;
                    other.blocks.get_mut(&entry).unwrap().instructions.push(
                        MirInstruction::Const {
                            dst: foreign_value,
                            value: ConstValue::Integer(30),
                        },
                    );
                    module.functions.insert(other.signature.name.clone(), other);
                }
                let function = module.functions.get_mut(&key).unwrap();
                let body = function.blocks.get_mut(&function.entry_block).unwrap();
                match mutation {
                    "entry" => function.entry_block = BasicBlockId::new(u32::MAX),
                    "key" => function.signature.name = "foreign".into(),
                    "signature" => function.signature.return_type = crate::mir::MirType::Bool,
                    "value" | "unit-value" => {
                        let earlier_integer = body
                            .instructions
                            .iter()
                            .find_map(|row| match row {
                                MirInstruction::Const {
                                    dst,
                                    value: ConstValue::Integer(10),
                                } => Some(*dst),
                                _ => None,
                            })
                            .expect("other same-type result");
                        body.terminator = Some(MirInstruction::Return {
                            value: Some(earlier_integer),
                        });
                    }
                    "integer-null" => {
                        body.terminator = Some(MirInstruction::Return { value: None });
                    }
                    "foreign-value" => {
                        body.terminator = Some(MirInstruction::Return {
                            value: Some(foreign_value),
                        });
                    }
                    "definition" | "duplicate-definition" => {
                        let row = body
                            .instructions
                            .iter_mut()
                            .find(|row| {
                                matches!(
                                    row,
                                    MirInstruction::Const {
                                        value: ConstValue::Integer(30),
                                        ..
                                    }
                                )
                            })
                            .expect("selected result definition");
                        if mutation == "definition" {
                            let MirInstruction::Const { value, .. } = row else {
                                unreachable!()
                            };
                            *value = ConstValue::Bool(true);
                        } else {
                            let duplicate = row.clone();
                            body.instructions.push(duplicate);
                        }
                    }
                    "frame" | "double-frame" => {
                        use crate::mir::instruction::FaultFrameMode;
                        let modes = if mutation == "frame" {
                            &[FaultFrameMode::Borrowed][..]
                        } else {
                            &[FaultFrameMode::RootOwned, FaultFrameMode::RootOwned][..]
                        };
                        for (index, mode) in modes.iter().copied().enumerate() {
                            body.instructions.push(MirInstruction::FaultFrameEnter {
                                dst: ValueId::new(u32::MAX - index as u32),
                                mode,
                            });
                        }
                    }
                    "fault" => {
                        body.terminator = Some(MirInstruction::ReturnFault {
                            fault_frame: ValueId::new(u32::MAX),
                        });
                    }
                    _ => unreachable!(),
                }
            })
            .unwrap_err();
            assert!(error.contains(expected), "{artifact} {mutation}: {error}");
        }
    }
}

#[test]
fn rootless_and_scalar_script_keep_module_callable_contracts() {
    use FinalizedScriptNormalResultV1::{Outside, Unit, I64};
    for artifact in [false, true] {
        // A declaration-only source still has an empty Script wrapper.
        // Exercise the Module seal with the callable cohort and no root.
        let mut rootless = completed("static box Api { run() { return 7 } }");
        let wrapper = rootless.root_validation.key().unwrap().to_owned();
        rootless.root_validation = RootValidation::Absent;
        let module = check(rootless, artifact, |module| {
            assert!(module.functions.remove(&wrapper).is_some());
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

        // A body with nothing to settle and no tail value is the ledger's
        // root: it seals as a callable root, not as a Script result.
        for source in ["local a = 1", "local a = null", "30"] {
            let handoff = check(completed(source), artifact, |_| {}).unwrap().unwrap();
            assert!(matches!(handoff, FinalizedRootHandoffV1::Callable { .. }), "{source}");
            assert!(handoff.births().unwrap().is_empty());
        }

        for (source, result, keep_cohort) in [
            ("void", Unit, true),
            ("local a = void\na", Unit, true),
            ("local a = null\na", Outside, true),
            ("local m = %{ \"k\" => 1 }\nlocal a = 10\n30", I64, true),
            ("null", Outside, true),
        ] {
            let mut script = completed(source);
            assert!(script.callables.is_some(), "{source}");
            if !keep_cohort {
                // Exercise the same final seal without a cohort or named-array obligations.
                script.callables = None;
            }
            let handoff = check(script, artifact, |_| {}).unwrap().unwrap();
            assert!(handoff.root_key().is_none() && handoff.births().is_none());
            assert!(handoff.root_source().is_none() && handoff.birth_actuals().is_none());
            assert_eq!(handoff.callables().is_some(), keep_cohort);
            let FinalizedRootHandoffV1::Script { root, .. } = handoff else {
                panic!("Script entry must survive: {source}");
            };
            assert_eq!(root.normal_result(), result, "{source}");
        }
    }
    assert_script_process_physical_results();
}

fn assert_script_process_physical_results() {
    use crate::mir::compiler::{
        MirCompiler, NormalCompileRequestV1, NormalPublishedCompileOutcome,
    };

    for input in [None, Some(-1_i64), Some(0), Some(70), Some(255), Some(256)] {
        // A proven Integer tail ends the ledger's root; the held Array gives
        // that root something to check, so it takes the stored V4 route. A
        // negative literal is outside the proof and stays on the Script route.
        let source = input.map_or_else(
            || "void".to_string(),
            |value| {
                let held = if value < 0 { "" } else { "local b = [1]\n" };
                format!("{held}local a = {value}\na")
            },
        );
        let source =
            crate::mir::test_support::callable_source(&source, ParserBuildConfig::default());
        let request =
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default());
        let selection = MirCompiler::with_options(true)
            .compile_normal_with_published(request, |view, verification| {
                assert!(verification.is_ok());
                let input = view.fit_input_v1().expect("Script Fit decided")?;
                assert!(input.entry().births().is_empty());
                let json = crate::mir::emit_lifecycle_physical_abi_json(&input)?;
                Ok(serde_json::from_str::<serde_json::Value>(&json).unwrap())
            })
            .unwrap();
        let NormalPublishedCompileOutcome::Consumed(physical) = selection else {
            panic!("Script result {input:?} should use the stored V4 Fit");
        };
        let root = &physical["functions"][0];
        let blocks = root["blocks"].as_array().unwrap();
        let returned = blocks.iter()
            .map(|block| &block["terminator"]["instruction"])
            .find(|row| row["op"] == "return")
            .map(|row| &row["value"])
            .expect("root return");
        if let Some(value) = input {
            assert_eq!(root["role"], "root_i64");
            // The returned value is a copy chain of the local's constant.
            let rows = blocks.iter()
                .flat_map(|block| block["instructions"].as_array().unwrap())
                .collect::<Vec<_>>();
            let mut current = returned.clone();
            while let Some(row) = rows.iter().find(|row| row["instruction"]["dst"] == current) {
                if row["instruction"]["src"].is_null() {
                    break;
                }
                current = row["instruction"]["src"].clone();
            }
            assert!(
                rows.iter().any(|row| {
                    row["instruction"]["dst"] == current && row["instruction"]["value"] == value
                }),
                "{physical}"
            );
        } else {
            assert_eq!(root["role"], "root_unit");
            assert!(returned.is_null());
        }
    }
}
