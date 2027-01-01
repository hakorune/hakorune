//! Counted ownership in a source-issued DirectV0 program.
use super::super::super::super::lifecycle_admission::{admit_lifecycle_contract, admit_lifecycle_gate};
use crate::mir::function::PublishedMirBackendView;
use crate::mir::instruction::{
    CountedBoxInvokeOperation as Counted, InvokeOperation, ObjectEndStepV1,
    OwnedArrayInvokeOperation as Array,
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

            let source = crate::mir::test_support::callable_source(source_text, Default::default());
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
                        admit_lifecycle_gate(&bound).map_err(|error| format!("admission: {error}"))?;
                        let admitted = admit_lifecycle_contract(bound, profile)
                            .map_err(|error| format!("admission: {}", String::from(error)))?;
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
                            // Keep the malformed path separate from the valid Fault
                            // inlets, so their merge does not fail before this exit.
                            redirect_fault(f, g.original_end, g.fresh_block);
                            put(f, g.fresh_block, vec![], MirInstruction::ReturnFault { fault_frame: g.frame });
                            f.prune_unreachable_blocks();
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
    let source = crate::mir::test_support::callable_source(source_text, Default::default());
    MirCompiler::with_options(false).compile_normal_with_published(
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
        |view, verification| -> Result<(), String> {
            assert!(verification.is_ok(), "{verification:?}");
            let module = view.module();
            let original = &module.functions["main"];
            let owner = view.retained_handoff.unwrap().root_source().unwrap().owner().unwrap();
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

const FAULT_PENDING_SHARE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"), "/apps/tests/corpus/counted-array-map/fault-pending-share.hako",
));
const REPEATED_SLOT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"), "/apps/tests/corpus/counted-array-map/repeated-slot.hako",
));

fn with_counted_array_program(text: &str, check: impl FnOnce(&PublishedMirBackendView<'_>)) {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = crate::mir::test_support::callable_source(text, Default::default());
        MirCompiler::with_options(false).compile_normal_with_published(
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                check(view);
                Ok(())
            },
        ).unwrap();
    });
}

fn array_appends(function: &MirFunction) -> Vec<(BasicBlockId, ValueId)> {
    function.blocks.values().filter_map(|block| match block.terminator.as_ref()? {
        MirInstruction::Invoke {
            operation: InvokeOperation::OwnedArray(Array::Append { candidate, .. }), ..
        } => Some((block.id, *candidate)),
        _ => None,
    }).collect()
}

#[test]
fn counted_array_ownership_ssa_rejects_double_transfer_and_unacquired_release() {
    use crate::mir::ownership_ssa::{
        verify_published_object_homes_v1, OwnershipSsaErrorV1, PublishedHomeVerdictV1,
    };
    use std::collections::BTreeMap;

    with_counted_array_program(FAULT_PENDING_SHARE, |view| {
        let module = view.module();
        let owner = view.retained_handoff.unwrap().root_source().unwrap().owner().unwrap();
        let verify = |module: &MirModule| verify_published_object_homes_v1(
            &module.functions["main"], owner, &BTreeMap::new(), &BTreeMap::new(), Some(module),
        );
        assert_eq!(verify(module), Ok(PublishedHomeVerdictV1::Verified));

        let original = &module.functions["main"];
        let [(_, transferred), (second_append, _)] = array_appends(original).try_into().unwrap();
        let mut reused = module.clone();
        let function = reused.functions.get_mut("main").unwrap();
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::OwnedArray(Array::Append { candidate, .. }), ..
        }) = function.blocks.get_mut(&second_append).unwrap().terminator.as_mut()
        else { panic!("second Append"); };
        *candidate = transferred;
        assert_eq!(verify(&reused), Err(OwnershipSsaErrorV1::OwnedUseAfterConsume {
            block: second_append, value: transferred,
        }));

        let (retain, pending, retain_fault, frame) = original.blocks.values().find_map(|block| {
            match block.terminator.as_ref()? {
                MirInstruction::Invoke {
                    operation: InvokeOperation::CountedBox(Counted::Retain { value, .. }),
                    fault_landing, fault_frame, ..
                } => Some((block.id, *value, *fault_landing, *fault_frame)),
                _ => None,
            }
        }).expect("first Retain");
        let mut cleanup = next_invoke(original, retain_fault);
        let operation = (0..original.blocks.len()).find_map(|_| {
            match original.blocks[&cleanup].terminator.as_ref().unwrap() {
                MirInstruction::Invoke {
                    operation: InvokeOperation::CountedBox(release @ Counted::Release { .. }), ..
                } => Some(release.clone()),
                MirInstruction::Invoke { normal_landing, .. } => {
                    cleanup = next_invoke(original, *normal_landing);
                    None
                }
                other => panic!("expected cleanup Invoke, got {other:?}"),
            }
        }).expect("Retain Fault cleanup must reach Map Release");
        let Counted::Release { object, nullable, end, .. } = operation else { unreachable!() };
        let mut released = module.clone();
        let function = released.functions.get_mut("main").unwrap();
        let next = function.blocks.keys().map(|id| id.0).max().unwrap() + 1;
        let [forged, normal, fault] = [next, next + 1, next + 2].map(BasicBlockId::new);
        // The original cleanup may also be entered before pending is defined.
        // Exercise an unacquired slot on the Retain Fault edge alone.
        redirect_fault(function, retain, forged);
        put(function, forged, vec![], invoke(
            InvokeOperation::CountedBox(Counted::Release { object, value: pending, nullable, end }),
            frame, normal, fault,
        ));
        put(function, normal, vec![], jump(retain_fault));
        put(function, fault, vec![], jump(retain_fault));
        function.update_cfg();
        assert_eq!(verify(&released), Err(OwnershipSsaErrorV1::InvalidCountedSlot {
            block: forged, value: pending,
        }));
    });
    let with_birth = r#"
        box P { birth() {} }
        static box Main { main() {
            local p = new P()
            local a = [1]
            print(a.get(0))
            return 0
        } }
    "#;
    with_counted_array_program(with_birth, |view| {
        let owner = view.retained_handoff.unwrap().root_source().unwrap().owner().unwrap();
        let verify = |module: &MirModule| verify_published_object_homes_v1(
            &module.functions["main"], owner, &BTreeMap::new(), &BTreeMap::new(), Some(module),
        );
        assert_eq!(verify(view.module()), Ok(PublishedHomeVerdictV1::Verified));

        let mut premature = view.module().clone();
        let function = premature.functions.get_mut("main").unwrap();
        let object = function.blocks.values().find_map(|block| match &block.terminator {
            Some(MirInstruction::Invoke { operation: InvokeOperation::NewBox { object }, .. }) => Some(*object),
            _ => None,
        }).expect("source NewBox");
        // Release the allocation on the edge where Birth would have run.
        let (block, value) = function.blocks.values_mut().find_map(|block| {
            let Some(MirInstruction::Invoke { operation, .. }) = &mut block.terminator else { return None; };
            let InvokeOperation::Birth(birth) = operation else { return None; };
            let value = birth.receiver;
            *operation = InvokeOperation::HomeRelease { object, value };
            Some((block.id, value))
        }).expect("source Birth");
        assert_eq!(verify(&premature), Err(OwnershipSsaErrorV1::InvalidObjectLifecycle { block, value }));
    });
    counted_map_residence_checks();
}

fn assert_holder_rejected(module: &MirModule, reason: &str) {
    let errors = crate::mir::MirVerifier::new_strict().verify_module(module)
        .expect_err("forged holder must be rejected");
    let expected = format!("[freeze:contract][mir/invoke/{reason}]");
    assert!(errors.iter().any(|error| matches!(error,
        crate::mir::VerificationError::ControlFlowError { reason, .. } if reason == &expected
    )), "expected {expected}, got {errors:?}");
}

#[test]
fn counted_array_invoke_verifier_rejects_descriptor_drift_and_expired_borrow() {
    with_counted_array_program(FAULT_PENDING_SHARE, |view| {
        let module = view.module();
        assert_eq!(crate::mir::MirVerifier::new_strict().verify_module(module), Ok(()));
        let mut drifted = module.clone();
        let function = drifted.functions.get_mut("main").unwrap();
        let (first_append, _) = array_appends(function)[0];
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::OwnedArray(Array::Append { descriptor, .. }), ..
        }) = function.blocks.get_mut(&first_append).unwrap().terminator.as_mut()
        else { panic!("first Append"); };
        assert!(!descriptor.nullable());
        *descriptor = descriptor.with_nullable(true);
        assert_holder_rejected(&drifted, "owned-array-descriptor-or-holder-drift");
    });

    with_counted_array_program(REPEATED_SLOT, |view| {
        let module = view.module();
        assert_eq!(crate::mir::MirVerifier::new_strict().verify_module(module), Ok(()));
        let mut expired = module.clone();
        let function = expired.functions.get_mut("main").unwrap();
        let (array, descriptor, borrowed, get_fault, frame) =
            function.blocks.values().find_map(|block| match block.terminator.as_ref()? {
                MirInstruction::Invoke {
                    operation: InvokeOperation::OwnedArray(Array::Get { array, descriptor, .. }),
                    normal_landing, fault_landing, fault_frame,
                } => Some((*array, *descriptor, *normal_landing, *fault_landing, *fault_frame)),
                _ => None,
            }).expect("first borrowed Get");

        // Split Retain off the Get landing so the borrowed result is defined before End.
        let next = function.blocks.keys().map(|block| block.0).max().unwrap() + 1;
        let [retaining, cleanup, cleanup_normal, cleanup_fault, exit] =
            std::array::from_fn(|offset| BasicBlockId::new(next + offset as u32));
        let landing = function.blocks.get_mut(&borrowed).unwrap();
        let copy = landing.instructions.pop().expect("retained slot Copy");
        landing.instruction_spans.pop().expect("Copy span");
        assert!(matches!(copy, MirInstruction::Copy { .. }));
        let retain = landing.terminator.take().expect("Retain terminator");
        assert!(matches!(retain, MirInstruction::Invoke {
            operation: InvokeOperation::CountedBox(Counted::Retain { .. }), ..
        }));
        landing.set_terminator(invoke(
            InvokeOperation::OwnedArray(Array::End { array, descriptor }), frame, retaining, cleanup,
        ));
        put(function, retaining, vec![copy], retain);

        // End consumes the holder on both edges. Its Fault cleanup still owes Map End.
        let get_cleanup = next_invoke(function, get_fault);
        let Some(MirInstruction::Invoke {
            operation: release @ InvokeOperation::CountedBox(Counted::Release { .. }), ..
        }) = function.blocks[&get_cleanup].terminator.as_ref()
        else { panic!("Get Fault cleanup must begin with Map Release"); };
        put(function, cleanup, vec![], invoke(release.clone(), frame, cleanup_normal, cleanup_fault));
        put(function, cleanup_normal, vec![], jump(exit));
        put(function, cleanup_fault, vec![], jump(exit));
        put(function, exit, vec![], MirInstruction::ReturnFault { fault_frame: frame });
        function.update_cfg();
        assert_holder_rejected(&expired, "owned-array-borrow-not-live");
    });
}

fn counted_map_residence_checks() {
    use crate::mir::instruction::MapInvokeOperation as Map;
    use crate::mir::ownership_ssa::{
        verify_published_object_homes_v1, OwnershipSsaErrorV1, PublishedHomeVerdictV1,
    };
    use std::collections::BTreeMap;

    const REPLACE_KEY: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"), "/apps/tests/corpus/counted-map-residence/replace-key.hako",
    ));
    with_counted_array_program(REPLACE_KEY, |view| {
        let module = view.module();
        let owner = view.retained_handoff.unwrap().root_source().unwrap().owner().unwrap();
        let verify = |module: &MirModule| verify_published_object_homes_v1(
            &module.functions["main"], owner, &BTreeMap::new(), &BTreeMap::new(), Some(module),
        );
        assert_eq!(verify(module), Ok(PublishedHomeVerdictV1::Verified));
        let original = &module.functions["main"];
        let installs: Vec<_> = original.blocks.values().filter_map(|block| {
            match block.terminator.as_ref()? {
                MirInstruction::Invoke {
                    operation: InvokeOperation::Map(Map::InstallCounted { value, .. }),
                    normal_landing, ..
                } => Some((block.id, *value, *normal_landing)),
                _ => None,
            }
        }).collect();
        let [(_, first_share, _), (second, _, outcome)] = installs.try_into().unwrap();
        let (get, borrowed) = original.blocks.values().find_map(|block| {
            match block.terminator.as_ref()? {
                MirInstruction::Invoke {
                    operation: InvokeOperation::Map(Map::BorrowCounted { .. }),
                    normal_landing, ..
                } => Some((block.id, *normal_landing)),
                _ => None,
            }
        }).expect("first counted child Get");
        let (lender, failed) = original.blocks.values().find_map(|block| {
            let MirInstruction::Invoke {
                operation: InvokeOperation::CountedBox(Counted::Retain { value, .. }),
                fault_landing, ..
            } = block.terminator.as_ref()? else { return None; };
            if *value != first_share { return None; }
            block.instructions.iter().find_map(|row| match row {
                MirInstruction::Copy { dst, src } if dst == value => Some((*src, *fault_landing)),
                _ => None,
            })
        }).expect("first install acquisition");

        let mut double = module.clone();
        let function = double.functions.get_mut("main").unwrap();
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::Map(Map::InstallCounted { value, .. }), ..
        }) = function.blocks.get_mut(&second).unwrap().terminator.as_mut()
        else { panic!("replacement install"); };
        *value = first_share;
        assert_eq!(verify(&double), Err(OwnershipSsaErrorV1::OwnedUseAfterConsume {
            block: second, value: first_share,
        }));

        let mut unretained = module.clone();
        let function = unretained.functions.get_mut("main").unwrap();
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::Map(Map::InstallCounted { value, .. }), ..
        }) = function.blocks.get_mut(&second).unwrap().terminator.as_mut()
        else { panic!("replacement install"); };
        *value = lender;
        assert_eq!(verify(&unretained), Err(OwnershipSsaErrorV1::InvalidCountedSlot {
            block: second, value: lender,
        }));

        let mut unacquired = module.clone();
        let function = unacquired.functions.get_mut("main").unwrap();
        let cleanup = next_invoke(function, failed);
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::Map(Map::End { .. }), ..
        }) = function.blocks[&cleanup].terminator.as_ref()
        else { panic!("expected outer Map cleanup"); };
        let Some(MirInstruction::Invoke { operation, .. }) =
            function.blocks.get_mut(&cleanup).unwrap().terminator.as_mut()
        else { unreachable!(); };
        *operation = InvokeOperation::CountedBox(Counted::release_share(
            crate::mir::instruction::CountedBoxTargetV1::Map, first_share, false,
        ));
        let error = verify(&unacquired).expect_err("release before Retain's Normal");
        assert!(matches!(error, OwnershipSsaErrorV1::InvalidCountedSlot { value, .. } if value == first_share));

        let mut no_end = module.clone();
        let function = no_end.functions.get_mut("main").unwrap();
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::Map(Map::EndOutcome { .. }), normal_landing, ..
        }) = function.blocks[&outcome].terminator.as_ref()
        else { panic!("expected detached old-value End"); };
        let after = *normal_landing;
        function.blocks.get_mut(&outcome).unwrap().set_terminator(jump(after));
        function.update_cfg();
        assert_holder_rejected(&no_end, "map-temporary-consumption");

        let mut stale = module.clone();
        let function = stale.functions.get_mut("main").unwrap();
        let later = function.blocks.values().find_map(|block| match block.terminator.as_ref()? {
            MirInstruction::Invoke {
                operation: InvokeOperation::Map(Map::BorrowCounted { .. }), normal_landing, ..
            } if block.id != get => Some(*normal_landing),
            _ => None,
        }).expect("Get after replacement");
        let first = function.blocks.get_mut(&borrowed).unwrap();
        let MirInstruction::InvokeNormalResult { dst: original_loan, .. } = first.instructions[0]
            else { panic!("borrowed child projection"); };
        let MirInstruction::Copy { src, .. } = &mut first.instructions[1]
            else { panic!("borrowed child Copy"); };
        *src = lender;
        let later = function.blocks.get_mut(&later).unwrap();
        let MirInstruction::Copy { src, .. } = &mut later.instructions[1]
            else { panic!("second child Copy"); };
        *src = original_loan;
        assert_holder_rejected(&stale, "map-counted-borrow-not-immediate");

        let mut wrong_edge = module.clone();
        let function = wrong_edge.functions.get_mut("main").unwrap();
        let Some(MirInstruction::Invoke { fault_landing, .. }) =
            function.blocks.get_mut(&get).unwrap().terminator.as_mut()
        else { unreachable!(); };
        *fault_landing = borrowed;
        function.update_cfg();
        assert!(crate::mir::MirVerifier::new_strict().verify_module(&wrong_edge).is_err());
    });
}

#[test]
fn counted_array_does_not_hide_a_missing_dynamic_call_end() {
    use crate::mir::instruction::InvokeCallResultKind;

    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = crate::mir::test_support::callable_source(
        r#"
        static box Main {
            f(a) { return a }
            main() {
                local a = [1, 2]
                if Main.f(3) { print("Y") }
                print(a.get(1))
                return 0
            }
        }
        "#,
        Default::default(),
    );
    MirCompiler::with_options(false)
        .compile_normal_with_published(
            NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()),
            |view, verification| -> Result<(), String> {
                assert!(verification.is_ok(), "{verification:?}");
                let handoff = view.retained_handoff.expect("original finalized source");
                let verify = |module: &MirModule| {
                    crate::mir::MirVerifier::new_strict()
                        .verify_module_with_finalized_root(module, Some(handoff))
                };
                verify(view.module()).expect("valid counted Array and carrier lifetimes");

                let mut module = view.module().clone();
                let main = module.functions.get_mut("main").unwrap();
                let call = main.blocks.values().find(|block| {
                    matches!(&block.terminator, Some(MirInstruction::Invoke {
                        operation: InvokeOperation::Call { result: InvokeCallResultKind::OwnedDynamicCarrier, .. }, ..
                    }))
                }).expect("ordinary call issues an owned carrier").id;
                let carrier = main.blocks.values().flat_map(|block| &block.instructions)
                    .find_map(|row| match row {
                        MirInstruction::InvokeNormalResult { invoke_block, dst } if *invoke_block == call => Some(*dst),
                        _ => None,
                    })
                    .expect("owned call result projection");
                let (cleanup, next) = main.blocks.values().find_map(|block| match &block.terminator {
                    Some(MirInstruction::Invoke {
                        operation: InvokeOperation::DynamicCarrierEnd { carrier: ended },
                        normal_landing, ..
                    }) if *ended == carrier => Some((block.id, *normal_landing)),
                    _ => None,
                }).expect("owned call result cleanup");

                main.blocks.get_mut(&cleanup).unwrap().set_terminator(jump(next));
                main.prune_unreachable_blocks();
                main.update_cfg();
                let errors = verify(&module).expect_err("the final verifier must reject missing End");
                assert!(errors.iter().any(|error| matches!(error,
                    crate::mir::verification_types::VerificationError::ControlFlowError { reason, .. }
                        if reason.contains("control-finished-sequence")
                )), "{errors:?}");
                Ok(())
            },
        )
        .expect("source lowers to verified MIR");
}
