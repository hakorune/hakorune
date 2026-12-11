//! Counted ownership in a source-issued DirectV0 program.
use super::super::super::super::lifecycle_admission::admit_lifecycle;
use crate::mir::function::PublishedMirBackendView;
use crate::mir::instruction::{
    CountedBoxInvokeOperation as Counted, InvokeOperation, ObjectEndStepV1,
};
use crate::mir::{
    BasicBlock, BasicBlockId, ConstValue, MirCompiler, MirFunction, MirInstruction, MirModule,
    MirType, NormalCompileRequestV1, ValueId,
};
use hakorune_mir_defs::CanonicalObjectIdV1;
use std::path::Path;

#[derive(Clone, Copy)]
struct Graph {
    acquire: BasicBlockId,
    retain_again: BasicBlockId,
    retained_fault_end: BasicBlockId,
    split: BasicBlockId,
    left: BasicBlockId,
    right: BasicBlockId,
    joined: BasicBlockId,
    original_end: BasicBlockId,
    fault_end: BasicBlockId,
    fault_exit: BasicBlockId,
    fresh_block: BasicBlockId,
    slot: ValueId,
    renamed: ValueId,
    fresh_value: ValueId,
    frame: ValueId,
    home: ValueId,
    object: CanonicalObjectIdV1,
}

fn jump(target: BasicBlockId) -> MirInstruction {
    MirInstruction::Jump {
        target,
        edge_args: None,
    }
}

fn invoke(
    operation: InvokeOperation,
    frame: ValueId,
    normal_landing: BasicBlockId,
    fault_landing: BasicBlockId,
) -> MirInstruction {
    MirInstruction::Invoke {
        operation,
        fault_frame: frame,
        normal_landing,
        fault_landing,
    }
}

fn release(g: Graph, slot: ValueId, normal: BasicBlockId, fault: BasicBlockId) -> MirInstruction {
    invoke(
        InvokeOperation::CountedBox(Counted::Release {
            object: g.object.into(),
            value: slot,
            nullable: false,
            end: vec![ObjectEndStepV1::ReleaseOuter].into_boxed_slice(),
        }),
        g.frame,
        normal,
        fault,
    )
}

fn put(
    f: &mut MirFunction,
    id: BasicBlockId,
    instructions: Vec<MirInstruction>,
    terminator: MirInstruction,
) {
    let mut block = BasicBlock::new(id);
    for instruction in instructions {
        block.add_instruction(instruction);
    }
    block.set_terminator(terminator);
    assert!(f.blocks.insert(id, block).is_none());
}

/// Keep the original New, Birth, release and return. Splice before the
/// cleanup entry so its existing bindings and paths are still verified.
fn graft(f: &mut MirFunction) -> Graph {
    let (original_end, object, home, frame) = f
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref() {
            Some(MirInstruction::Invoke {
                operation: InvokeOperation::HomeRelease { object, value },
                fault_frame,
                ..
            }) => Some((block.id, *object, *value, *fault_frame)),
            _ => None,
        })
        .expect("original direct Home End");
    let start = f.blocks.keys().map(|block| block.0).max().unwrap() + 1;
    let block = |offset| BasicBlockId::new(start + offset);
    let slot = f.next_value_id();
    let renamed = f.next_value_id();
    let extra = f.next_value_id();
    let cond = f.next_value_id();
    let fresh_value = f.next_value_id();
    let g = Graph {
        acquire: block(0),
        split: block(1),
        left: block(2),
        right: block(3),
        joined: block(4),
        fault_end: block(5),
        fault_exit: block(8),
        retain_again: block(9),
        retained_fault_end: block(10),
        fresh_block: block(20),
        original_end,
        slot,
        renamed,
        fresh_value,
        frame,
        home,
        object,
    };
    let entry = f.blocks.values_mut().find(|block| {
        matches!(block.terminator, Some(MirInstruction::Jump { target, .. }) if target == original_end)
    }).expect("source edge entering the original cleanup");
    entry.set_terminator(jump(g.acquire));
    let object_ty = MirType::Box("Pair".into());
    for value in [slot, renamed, extra, fresh_value] {
        f.metadata.value_types.insert(value, object_ty.clone());
    }
    f.metadata.value_types.insert(cond, MirType::Bool);
    put(
        f,
        g.acquire,
        vec![MirInstruction::Copy {
            dst: slot,
            src: home,
        }],
        invoke(
            InvokeOperation::CountedBox(Counted::Retain {
                object: object.into(),
                value: slot,
                nullable: false,
            }),
            frame,
            g.retain_again,
            g.fault_end,
        ),
    );
    let extra_end = block(12);
    // The first retained slot remains live if the second Retain faults.
    put(
        f,
        g.retain_again,
        vec![MirInstruction::Copy {
            dst: extra,
            src: slot,
        }],
        invoke(
            InvokeOperation::CountedBox(Counted::Retain {
                object: object.into(),
                value: extra,
                nullable: false,
            }),
            frame,
            extra_end,
            g.retained_fault_end,
        ),
    );
    put(
        f,
        extra_end,
        vec![],
        release(g, extra, g.split, g.retained_fault_end),
    );
    put(
        f,
        g.split,
        vec![MirInstruction::Const {
            dst: cond,
            value: ConstValue::Bool(true),
        }],
        MirInstruction::Branch {
            condition: cond,
            then_bb: g.left,
            else_bb: g.right,
            then_edge_args: None,
            else_edge_args: None,
        },
    );
    put(f, g.left, vec![], jump(g.joined));
    put(f, g.right, vec![], jump(g.joined));
    put(
        f,
        g.joined,
        vec![MirInstruction::Phi {
            dst: renamed,
            inputs: vec![(g.left, slot), (g.right, slot)],
            type_hint: Some(object_ty),
        }],
        release(g, renamed, original_end, g.fault_end),
    );
    put(
        f,
        g.retained_fault_end,
        vec![],
        release(g, slot, block(11), g.fault_end),
    );
    put(f, block(11), vec![], jump(g.fault_end));
    put(
        f,
        g.fault_end,
        vec![],
        invoke(
            InvokeOperation::HomeRelease {
                object,
                value: home,
            },
            frame,
            block(6),
            block(7),
        ),
    );
    put(f, block(6), vec![], jump(g.fault_exit));
    put(f, block(7), vec![], jump(g.fault_exit));
    put(
        f,
        g.fault_exit,
        vec![],
        MirInstruction::ReturnFault { fault_frame: frame },
    );
    f.update_cfg();
    g
}

fn redirect_fault(f: &mut MirFunction, block: BasicBlockId, target: BasicBlockId) {
    let row = f.blocks.get_mut(&block).unwrap();
    let mut terminator = row.terminator.clone().unwrap();
    let MirInstruction::Invoke { fault_landing, .. } = &mut terminator else {
        panic!("Invoke required");
    };
    *fault_landing = target;
    row.set_terminator(terminator);
}

fn save(directory: Option<&Path>, name: &str, content: impl AsRef<[u8]>) {
    if let Some(directory) = directory {
        std::fs::write(directory.join(name), content).unwrap();
    }
}

pub(super) fn direct_counted_publication_and_mutations() {
    hakorune_runtime::test_support::with_env_vars(
        &[
            ("NYASH_MACRO_DISABLE", Some("1")),
            ("HAKO_TYPED_OBJECT_STORE", Some("direct_v0:Pair")),
        ],
        || {
            let source_text = "
                box Pair {
                    left: i64
                    right: i64
                    birth(left, right) { me.left = left me.right = right }
                }
                static box Helpers {
                    probe(): i64 { local pair = new Pair(10, 20) return 30 }
                }
                static box Main { main() { return Helpers.probe() } }";

            let parsed =
                crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
                    source_text,
                    Default::default(),
                )
                .unwrap();
            let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
                crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
            else {
                panic!("source");
            };
            MirCompiler::with_options(false).compile_normal_with_published(
                NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
                |view, verification| -> Result<(), String> {
                    assert!(verification.is_ok(), "{verification:?}");
                    let control = view.issue_lifecycle_physical_abi_input()
                        .map_err(|error| format!("original ABI: {error}"))?;
                    let control_wire = super::super::super::physical_program_json::emit_lifecycle_physical_abi_json(&control)
                        .map_err(|error| format!("original JSON: {error}"))?;
                    let handoff = view.retained_handoff.expect("original handoff");
                    let profile = view.lifecycle_storage_profile.expect("original direct placement");
                    let publish = |module: &MirModule, check_backend: bool| {
                        let bound = PublishedMirBackendView::try_new(module)
                            .map_err(|error| format!("view: {error}"))?
                            .bind_finalized_root_handoff(Some(handoff))
                            .map_err(|error| format!("handoff: {error}"))?;
                        let admitted = admit_lifecycle(bound, profile).map_err(|error| format!("admission: {error}"))?;
                        let input = admitted.issue_lifecycle_physical_abi_input().map_err(|error| format!("ABI: {error}"))?;
                        if check_backend {
                            crate::mir::backend_capability::enforce_published_lifecycle_backend_supported(&admitted, &input)
                                .map_err(|error| format!("C backend ingress: {error}"))?;
                        }
                        super::super::super::physical_program_json::emit_lifecycle_physical_abi_json(&input)
                            .map_err(|error| format!("serializer: {error}"))
                    };
                    let mut healthy = view.module().clone();
                    let symbol = "Helpers.probe/0";
                    let g = graft(healthy.functions.get_mut(symbol).unwrap());
                    let directory = std::env::var_os("HAKO_RC_WIRE_A_RECEIPTS").map(std::path::PathBuf::from);
                    let directory = directory.as_deref();
                    save(directory, "original.json", control_wire);
                    save(directory, "original.mir.txt", format!("{:#?}\n", view.module().functions[symbol]));
                    save(directory, "source.hako", source_text);
                    save(directory, "valid.mir.txt", format!("{:#?}\n", healthy.functions[symbol]));
                    let wire = publish(&healthy, true).map_err(|error| format!("counted positive: {error}"))?;
                    let decoded: serde_json::Value = serde_json::from_str(&wire).unwrap();
                    assert_eq!(decoded["storage_profile"], 3);
                    assert_eq!(decoded["layouts"].as_array().unwrap().len(), 1);
                    assert!(decoded["functions"].as_array().unwrap().len() >= 2);
                    let kinds: Vec<_> = decoded["functions"].as_array().unwrap().iter()
                        .flat_map(|function| function["blocks"].as_array().unwrap())
                        .filter_map(|block| block["terminator"]["instruction"]["operation"]["kind"].as_str())
                        .collect();
                    assert!(kinds.contains(&"counted_box_retain") && kinds.contains(&"counted_box_release"));
                    save(directory, "valid.json", wire);

                    let cases: [(&str, &str, fn(&mut MirFunction, Graph)); 7] = [
                        ("retain-to-copy", "CopyOnOwned", |f, g| {
                            f.blocks.get_mut(&g.acquire).unwrap().add_instruction_before_terminator(
                                MirInstruction::Copy { dst: g.fresh_value, src: g.slot });
                            f.blocks.get_mut(&g.acquire).unwrap().set_terminator(jump(g.retain_again));
                        }),
                        ("before-acquire", "InvalidCountedSlot", |f, g| {
                            let acquire = f.blocks.get_mut(&g.acquire).unwrap();
                            let retain = acquire.terminator.clone().unwrap();
                            acquire.set_terminator(release(g, g.slot, g.fresh_block, g.fault_end));
                            put(f, g.fresh_block, vec![], retain);
                        }),
                        ("double-release", "InvalidCountedSlot", |f, g| {
                            f.blocks.get_mut(&g.joined).unwrap().set_terminator(
                                release(g, g.renamed, g.fresh_block, g.fault_end));
                            put(f, g.fresh_block, vec![], release(g, g.renamed, g.original_end, g.fault_end));
                        }),
                        ("missing-release", "MissingDispositionAtExit", |f, g| {
                            f.blocks.get_mut(&g.joined).unwrap().set_terminator(jump(g.original_end));
                        }),
                        ("missing-mid-fault-cleanup", "MissingDispositionAtExit", |f, g| {
                            let normal = BasicBlockId::new(g.retained_fault_end.0 + 1);
                            let fault = g.fresh_block;
                            let exit = BasicBlockId::new(fault.0 + 1);
                            f.blocks.get_mut(&g.retained_fault_end).unwrap().set_terminator(invoke(
                                InvokeOperation::HomeRelease { object: g.object, value: g.home },
                                g.frame, normal, fault,
                            ));
                            f.blocks.get_mut(&normal).unwrap().set_terminator(jump(exit));
                            put(f, fault, vec![], jump(exit));
                            put(f, exit, vec![], MirInstruction::ReturnFault { fault_frame: g.frame });
                        }),
                        ("normal-slot-on-fault", "InvalidCountedSlot", |f, g| {
                            redirect_fault(f, g.acquire, g.fresh_block);
                            let normal = BasicBlockId::new(g.fresh_block.0 + 1);
                            let fault = BasicBlockId::new(g.fresh_block.0 + 2);
                            put(f, g.fresh_block, vec![], release(g, g.slot, normal, fault));
                            put(f, normal, vec![], jump(g.fault_end));
                            put(f, fault, vec![], jump(g.fault_end));
                        }),
                        ("duplicate-phi-transfer", "DuplicateConsumeOnEdge", |f, g| {
                            f.blocks.get_mut(&g.joined).unwrap().add_instruction_before_terminator(
                                MirInstruction::Phi {
                                    dst: g.fresh_value, inputs: vec![(g.left, g.slot), (g.right, g.slot)],
                                    type_hint: Some(MirType::Box("Pair".into())),
                                });
                        }),
                    ];
                    let mut defects = String::new();
                    let mut unexpected = Vec::new();
                    for (kind, expected, mutate) in cases {
                        let mut changed = healthy.clone();
                        let function = changed.functions.get_mut(symbol).unwrap();
                        mutate(function, g);
                        function.update_cfg();
                        save(directory, &format!("{kind}.mir.txt"), format!("{function:#?}\n"));
                        let result = publish(&changed, false);
                        let outcome = match &result {
                            Ok(_) => "published",
                            Err(error) => error,
                        };
                        if result.is_ok() || !outcome.contains("[ownership/counted-box]") || !outcome.contains(expected) {
                            unexpected.push(format!("{kind}: expected {expected}, got {outcome}"));
                        }
                        defects.push_str(&format!("{kind}\t{outcome}\n"));
                    }
                    save(directory, "rust-refusals.tsv", defects);
                    assert!(unexpected.is_empty(), "{}", unexpected.join("\n"));
                    Ok(())
                },
            ).unwrap();
        },
    );
}

fn next_invoke(function: &MirFunction, mut block: BasicBlockId) -> BasicBlockId {
    let mut seen = std::collections::BTreeSet::new();
    while seen.insert(block) {
        match function.blocks[&block].terminator.as_ref() {
            Some(MirInstruction::Invoke { .. }) => return block,
            Some(MirInstruction::Jump { target, .. }) => block = *target,
            other => panic!("expected a cleanup Invoke after jumps, found {other:?}"),
        }
    }
    panic!("cycle before cleanup Invoke");
}

pub(super) fn counted_map_rejects_invalid_slots_independently_of_source_emission() {
    use crate::mir::instruction::{CountedBoxTargetV1, MapInvokeOperation as Map};
    use crate::mir::ownership_ssa::{verify_published_object_homes_v1, PublishedHomeVerdictV1};
    use std::collections::BTreeMap;

    let source_text = r#"
        static box Main {
            main(): i64 {
                local m = %{"value" => 13}
                local saved = m
                return saved.get("value")
            }
        }
    "#;
    let parsed = crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
        source_text, Default::default(),
    ).unwrap();
    let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
        crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
    else { panic!("source"); };
    MirCompiler::with_options(false).compile_normal_with_published(
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
        |view, verification| -> Result<(), String> {
            assert!(verification.is_ok(), "{verification:?}");
            let module = view.module();
            let original = &module.functions["main"];
            let owner = view.retained_handoff.unwrap().root_source().unwrap().owner();
            let verify = |module: &MirModule| verify_published_object_homes_v1(
                &module.functions["main"], owner, &BTreeMap::new(), &BTreeMap::new(), Some(module),
            );
            assert_eq!(verify(module), Ok(PublishedHomeVerdictV1::Verified));
            let (retaining, frame, alias, read, retain_fault) = original.blocks.values().find_map(|block| {
                match block.terminator.as_ref()? {
                    MirInstruction::Invoke {
                        operation: InvokeOperation::CountedBox(Counted::Retain {
                            object: CountedBoxTargetV1::Map, value, ..
                        }),
                        normal_landing, fault_landing, fault_frame,
                    } => Some((block.id, *fault_frame, *value, *normal_landing, *fault_landing)),
                    _ => None,
                }
            }).unwrap();
            let MirInstruction::Invoke {
                operation: InvokeOperation::Map(Map::CheckedGetI64 { map, .. }),
                normal_landing: end_alias, ..
            } = original.blocks[&read].terminator.as_ref().unwrap()
            else { panic!("checked read"); };
            assert_eq!(*map, alias);
            let end_alias = next_invoke(original, *end_alias);
            let MirInstruction::Invoke {
                operation: release_alias @ InvokeOperation::CountedBox(Counted::Release { value, .. }),
                normal_landing: end_original, ..
            } = original.blocks[&end_alias].terminator.as_ref().unwrap()
            else { panic!("release alias"); };
            assert_eq!(*value, alias);
            let end_original = next_invoke(original, *end_original);
            let fault_cleanup = next_invoke(original, retain_fault);
            let fresh = BasicBlockId::new(original.blocks.keys().map(|id| id.0).max().unwrap() + 1);
            for (case, block, expected) in [
                ("double release", end_original, "InvalidCountedSlot"),
                ("expired read", retaining, "OwnedUseAfterConsume"),
                ("unacquired slot on Fault", fault_cleanup, "InvalidCountedSlot"),
            ] {
                let mut changed = module.clone();
                let f = changed.functions.get_mut("main").unwrap();
                let mut terminator = f.blocks[&block].terminator.clone().unwrap();
                if block == retaining {
                    let MirInstruction::Invoke { normal_landing, .. } = &mut terminator
                    else { panic!("expected Retain"); };
                    *normal_landing = fresh;
                    put(f, fresh, vec![], invoke(release_alias.clone(), frame, read, retain_fault));
                } else {
                    let MirInstruction::Invoke {
                        operation: InvokeOperation::CountedBox(Counted::Release { value, .. }), ..
                    } = &mut terminator else { panic!("expected Release"); };
                    *value = alias;
                }
                f.blocks.get_mut(&block).unwrap().set_terminator(terminator);
                f.update_cfg();
                let error = verify(&changed).expect_err(case);
                assert!(format!("{error:?}").contains(expected), "{case}: {error:?}");
            }
            Ok(())
        },
    ).unwrap();
}
