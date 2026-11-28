//! Source-to-selected-consumer dependency; ordinary package install stays stopped.
use super::*;
use crate::mir::builder::SelectedNormalCallableKeyV1;
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation, MapInvokeOperation};
use crate::mir::{MirBuilder, MirInstruction, MirModule, ValueId};

#[test]
fn terminal_call_probe_is_scoped_to_its_source_owner() {
    let package = issue(
        "box Page {} static box Main {
            main() { return helper(30, 5) }
            helper(value: i64, other: i64): i64 {
                local m = %{\"v\" => value}
                return 30
            }
        }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let root_owner = ledger.root_completion_for_test().owner();
    let child_owner = package
        .batch()
        .declarations()
        .find(|row| row.owner() != root_owner)
        .expect("ordinary child completion")
        .owner();

    assert!(ledger.terminal_call_arguments().is_some());
    assert!(ledger
        .terminal_call_arguments_for_owner(root_owner)
        .is_some());
    assert!(ledger
        .terminal_call_arguments_for_owner(child_owner)
        .is_none());
}

#[test]
fn local_map_call_then_terminal_map_call_reaches_physical_lowering() {
    let mut package = issue(
        r#"static box Main {
            main() { local first = helper(10) return helper(20) }
            helper(value: i64): i64 { local m = %{"first" => value} return 30 }
        }"#,
    )
    .expect("bounded local plus terminal Map package");
    let mut loans = package.direct_call_loans.take().unwrap();
    let main = package
        .declaration_catalog()
        .source_backed_app_main()
        .unwrap();
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.identity().same_as(main.parser_identity()))
        .unwrap();
    let mut builder = MirBuilder::new();
    let function = package
        .batch()
        .with_lowering_input_and_source_identity(declaration.batch_slot(), |input, identity| {
            builder.lower_map_dependency_for_test(
                input,
                SelectedNormalCallableKeyV1::Cataloged(main.catalog_key().clone()),
                main.parser_identity(),
                identity.method_source_observation().cloned(),
                std::rc::Rc::clone(&package.ordinary_new_claim_ledger),
                Some(&mut loans),
            )
        })
        .unwrap()
        .expect("physical Main lowering");
    loans.finish_empty().expect("both Call rows consumed");
    crate::mir::verification::MirVerifier::new_strict()
        .verify_function(&function)
        .expect("local and terminal Call CFG");
    let calls = function
        .blocks
        .values()
        .filter(|block| {
            matches!(
                block.terminator,
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::Call {
                        result: InvokeCallResultKind::I64,
                        ..
                    },
                    ..
                })
            )
        })
        .count();
    assert_eq!(
        calls, 2,
        "local and terminal direct calls are both physical"
    );
}

#[test]
fn source_terminal_call_preserves_both_cleanup_paths_through_finishing() {
    for prefix in [
        "",
        "local a = new Page()",
        "local a = new Page() local b = new Page()",
    ] {
        for optimize in [false, true] {
            let mut package = issue(&format!(
                "box Page {{}} static box Main {{
                main() {{ {prefix} return helper(30, 5) }}
                helper(value: i64, other: i64): i64 {{ local m = %{{\"v\" => value}} return 30 }}
            }}"
            ))
            .unwrap();
            let mut loans = package.direct_call_loans.take().unwrap();
            let main = package
                .declaration_catalog()
                .source_backed_app_main()
                .unwrap();
            let declaration = package
                .batch()
                .declarations()
                .find(|row| row.identity().same_as(main.parser_identity()))
                .unwrap();
            let mut builder = MirBuilder::new();
            let mut function = package
                .batch()
                .with_lowering_input_and_source_identity(
                    declaration.batch_slot(),
                    |input, identity| {
                        builder.lower_map_dependency_for_test(
                            input,
                            SelectedNormalCallableKeyV1::Cataloged(main.catalog_key().clone()),
                            main.parser_identity(),
                            identity.method_source_observation().cloned(),
                            std::rc::Rc::clone(&package.ordinary_new_claim_ledger),
                            Some(&mut loans),
                        )
                    },
                )
                .unwrap()
                .unwrap_or_else(|e| panic!("{prefix}: {e}"));
            loans.finish_empty().unwrap();
            let ledger = &package.ordinary_new_claim_ledger;
            crate::mir::verification::MirVerifier::new_strict()
                .verify_function(&function)
                .unwrap();
            let observation = ledger
                .validate_finalized_new_root(&function)
                .unwrap_or_else(|e| panic!("{prefix}: {e}"));
            function
                .install_root_ordinary_new_observation(observation)
                .unwrap();
            let mut module = MirModule::new("call-cleanup-dependency".into());
            module.functions.insert("Main.main/0".into(), function);
            if optimize {
                crate::mir::passes::simplify_cfg::simplify(&mut module);
            }
            let function = &module.functions["Main.main/0"];
            crate::mir::verification::MirVerifier::new_strict()
                .verify_function(function)
                .unwrap();
            for mutation in 0..5 {
                let mut changed = function.clone();
                let mut found = false;
                for block in changed.blocks.values_mut() {
                    if let Some(MirInstruction::Invoke {
                        operation:
                            InvokeOperation::Call {
                                call,
                                result: InvokeCallResultKind::I64,
                            },
                        fault_frame,
                        normal_landing,
                        fault_landing,
                    }) = &mut block.terminator
                    {
                        match mutation {
                            0 => std::mem::swap(normal_landing, fault_landing),
                            1 => *fault_landing = *normal_landing,
                            2 => *fault_frame = ValueId(999),
                            3 => call.args.swap(0, 1),
                            _ => call.dst = Some(ValueId(999)),
                        }
                        found = true;
                        break;
                    }
                }
                assert!(found);
                assert!(
                    ledger.validate_after_compiler_finishing(&changed).is_err(),
                    "mutation {mutation}"
                );
            }
            let (call_id, normal, fault) = function
                .blocks
                .iter()
                .find_map(|(id, block)| match &block.terminator {
                    Some(MirInstruction::Invoke {
                        operation: InvokeOperation::Call { .. },
                        normal_landing,
                        fault_landing,
                        ..
                    }) => Some((*id, *normal_landing, *fault_landing)),
                    _ => None,
                })
                .unwrap();
            for mutation in 0..3 {
                let mut changed = function.clone();
                match mutation {
                    0 => {
                        let mut foreign =
                            crate::mir::BasicBlock::new(crate::mir::BasicBlockId(999));
                        foreign.set_terminator(MirInstruction::Jump {
                            target: normal,
                            edge_args: None,
                        });
                        changed.add_block(foreign);
                    }
                    1 => changed.blocks.get_mut(&fault).unwrap().add_instruction(
                        MirInstruction::InvokeNormalResult {
                            invoke_block: call_id,
                            dst: ValueId(999),
                        },
                    ),
                    _ => {
                        let terminal = changed
                            .blocks
                            .values_mut()
                            .find_map(|block| {
                                matches!(block.terminator, Some(MirInstruction::ReturnFault { .. }))
                                    .then_some(&mut block.terminator)
                            })
                            .unwrap();
                        *terminal = Some(MirInstruction::Return {
                            value: Some(ValueId(999)),
                        });
                    }
                }
                assert!(
                    ledger.validate_after_compiler_finishing(&changed).is_err(),
                    "cleanup mutation {mutation}"
                );
            }
            let pending_head = follow_jumps(function, fault);
            if let Some(MirInstruction::Invoke {
                operation: InvokeOperation::HomeRelease { .. },
                normal_landing: next,
                ..
            }) = &function.blocks[&pending_head].terminator
            {
                let next = *next;
                for mutation in 0..3 {
                    let mut changed = function.clone();
                    let block = changed.blocks.get_mut(&pending_head).unwrap();
                    if mutation == 0 {
                        block.set_terminator(MirInstruction::Jump {
                            target: next,
                            edge_args: None,
                        });
                    } else if let Some(MirInstruction::Invoke {
                        operation,
                        normal_landing,
                        ..
                    }) = &mut block.terminator
                    {
                        if mutation == 1 {
                            *normal_landing = normal;
                        } else if let InvokeOperation::HomeRelease { value, .. } = operation {
                            *value = ValueId(999);
                        }
                    }
                    assert!(
                        ledger.validate_after_compiler_finishing(&changed).is_err(),
                        "pending Home mutation {mutation}"
                    );
                }
                let next_head = follow_jumps(function, next);
                if matches!(
                    function.blocks[&next_head].terminator,
                    Some(MirInstruction::Invoke {
                        operation: InvokeOperation::HomeRelease { .. },
                        ..
                    })
                ) {
                    let mut changed = function.clone();
                    let Some(MirInstruction::Invoke {
                        operation: second, ..
                    }) = function.blocks[&next_head].terminator.as_ref()
                    else {
                        unreachable!()
                    };
                    let Some(MirInstruction::Invoke {
                        operation: first, ..
                    }) = function.blocks[&pending_head].terminator.as_ref()
                    else {
                        unreachable!()
                    };
                    for (id, replacement) in [(pending_head, second), (next_head, first)] {
                        let Some(MirInstruction::Invoke { operation, .. }) =
                            &mut changed.blocks.get_mut(&id).unwrap().terminator
                        else {
                            unreachable!()
                        };
                        *operation = replacement.clone();
                    }
                    assert!(
                        ledger.validate_after_compiler_finishing(&changed).is_err(),
                        "reordered Homes"
                    );
                }
            }
            ledger
                .validate_after_compiler_finishing(function)
                .unwrap_or_else(|e| panic!("{prefix}, optimize={optimize}: {e}"));
        }
    }
}

#[test]
fn source_terminal_call_payload_moves_into_final_root_handoff() {
    let mut package = issue(
        "static box Main { main() { return helper(30, 5) } helper(value: i64, other: i64): i64 { local m = %{\"v\" => value} return 30 } }",
    )
    .unwrap();
    let mut loans = package.direct_call_loans.take().unwrap();
    let main = package
        .declaration_catalog()
        .source_backed_app_main()
        .unwrap();
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.identity().same_as(main.parser_identity()))
        .unwrap();
    let mut builder = MirBuilder::new();
    let mut function = package
        .batch()
        .with_lowering_input_and_source_identity(declaration.batch_slot(), |input, identity| {
            builder.lower_map_dependency_for_test(
                input,
                SelectedNormalCallableKeyV1::Cataloged(main.catalog_key().clone()),
                main.parser_identity(),
                identity.method_source_observation().cloned(),
                std::rc::Rc::clone(&package.ordinary_new_claim_ledger),
                Some(&mut loans),
            )
        })
        .unwrap()
        .unwrap();
    loans.finish_empty().unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let observation = ledger.validate_finalized_new_root(&function).unwrap();
    function
        .install_root_ordinary_new_observation(observation)
        .unwrap();
    ledger.validate_after_compiler_finishing(&function).unwrap();
    let mut module = MirModule::new("final-direct-root-cleanup".into());
    module
        .functions
        .insert(function.signature.name.clone(), function);
    let foreign_root = ledger
        .seal_finalized_root_birth_handoff(
            "Other.main/0".into(),
            &module,
            &std::collections::BTreeSet::new(),
            None, Vec::new())
        .unwrap_err();
    assert!(foreign_root.contains("artifact-root-finished-identity"));
    let handoff = ledger
        .seal_finalized_root_birth_handoff(
            "Main.main/0".into(),
            &module,
            &std::collections::BTreeSet::new(),
            None, Vec::new())
        .unwrap();
    let root = handoff
        .root_source()
        .expect("retained Call source relation");
    assert!(matches!(
        handoff.root_result(&module).unwrap(),
        Some(
            crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { .. }
        )
    ));
    assert!(root.call_entry().is_some(), "Call payload is retained");
    assert!(root.call_entry().unwrap().call_invoke().is_some());
    assert!(
        root.call_cleanup()
            .is_some_and(|cleanup| !cleanup.is_empty()),
        "Call bindings stay retained"
    );
    root.validate_finalized_root_cleanup_v1(&module).unwrap();
    // No lexical nodes: the public consumer must still validate root cleanup.
    root.visit_finalized_lexical_call_nodes_v1(&module, |_, _, _, _, _, _, _| {
        panic!("direct root has no lexical nodes")
    })
    .unwrap();
    let duplicate = ledger
        .seal_finalized_root_birth_handoff(
            "Main.main/0".into(),
            &module,
            &std::collections::BTreeSet::new(),
            None, Vec::new())
        .expect_err("a finalized Call payload cannot be taken twice");
    assert!(
        duplicate.contains("artifact-root-already-finalized"),
        "{duplicate}"
    );
}

#[test]
fn map_result_local_call_installs_lease_and_releases_at_exit() {
    // `local m = make_map()` receives the callee's map lease: the commit row
    // installs the binding, the exit chain releases it with `Map::End`, and
    // the plain `return 30` entry carries no call-frame evidence.
    let mut package = issue(
        r#"static box Main {
            main() { local m = make_map() return 30 }
            make_map() { return %{"a" => 1} }
        }"#,
    )
    .expect("map-result local call package");
    let mut loans = package.direct_call_loans.take().unwrap();
    let main = package
        .declaration_catalog()
        .source_backed_app_main()
        .unwrap();
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.identity().same_as(main.parser_identity()))
        .unwrap();
    let mut builder = MirBuilder::new();
    let mut function = package
        .batch()
        .with_lowering_input_and_source_identity(declaration.batch_slot(), |input, identity| {
            builder.lower_map_dependency_for_test(
                input,
                SelectedNormalCallableKeyV1::Cataloged(main.catalog_key().clone()),
                main.parser_identity(),
                identity.method_source_observation().cloned(),
                std::rc::Rc::clone(&package.ordinary_new_claim_ledger),
                Some(&mut loans),
            )
        })
        .unwrap()
        .expect("map-result local call lowering");
    loans.finish_empty().expect("the map Call row is consumed");
    // Exactly one Call{result:Map} invoke feeding one InvokeNormalResult.
    let received: Vec<ValueId> = function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            MirInstruction::InvokeNormalResult { invoke_block, dst }
                if function.blocks[invoke_block].all_instructions().any(|i| {
                    matches!(
                        i,
                        MirInstruction::Invoke {
                            operation: InvokeOperation::Call {
                                result: InvokeCallResultKind::Map,
                                ..
                            },
                            ..
                        }
                    )
                }) =>
            {
                Some(*dst)
            }
            _ => None,
        })
        .collect();
    let [map] = received.as_slice() else {
        panic!("exactly one map-result projection expected")
    };
    let map = *map;
    assert!(
        matches!(builder.value_type_for_test(map), Some(crate::mir::MirType::Box(name)) if name == "MapBox"),
        "the received value carries the MapBox type"
    );
    // The caller's exit cleanup releases the received lease exactly once.
    let ends = function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter(|instruction| {
            matches!(
                instruction,
                MirInstruction::Invoke {
                    operation: InvokeOperation::Map(MapInvokeOperation::End { map: released }),
                    ..
                } if *released == map
            )
        })
        .count();
    assert_eq!(ends, 1, "exactly one Map::End on the received lease");
    // The receiving local reuses the call result; no Copy re-binds it.
    assert!(!function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .any(|i| matches!(i, MirInstruction::Copy { src, .. } if *src == map)));
    let ledger = &package.ordinary_new_claim_ledger;
    // The commit row installed the call result as the receiving local.
    let completion = ledger.root_completion_for_test();
    let flow = completion.cleanup().root_flow().unwrap();
    let call = flow
        .local_calls()
        .iter()
        .find(|call| {
            call.result()
                == crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Map
        })
        .expect("sealed map-result local call");
    assert!(ledger.permits_installed_opaque_alias_v1(
        call.local_binding()
            .expect("map result requires local binding")
            .1,
        map
    ).unwrap());
    crate::mir::verification::MirVerifier::new_strict()
        .verify_function(&function)
        .expect("map-receive CFG verifies");
    let observation = ledger
        .validate_finalized_new_root(&function)
        .expect("finalized map-receive root");
    function
        .install_root_ordinary_new_observation(observation)
        .unwrap();
    // Result-kind drift: the Map call result reclassified as I64.
    let mut drifted = function.clone();
    let mut changed = false;
    for block in drifted.blocks.values_mut() {
        if let Some(MirInstruction::Invoke {
            operation:
                InvokeOperation::Call {
                    result: result @ InvokeCallResultKind::Map,
                    ..
                },
            ..
        }) = &mut block.terminator
        {
            *result = InvokeCallResultKind::I64;
            changed = true;
            break;
        }
    }
    assert!(changed);
    assert!(
        ledger.validate_after_compiler_finishing(&drifted).is_err(),
        "result-kind drift must reject"
    );
    // Cleanup drift: the exit release targets a different value.
    let mut drifted = function.clone();
    let mut changed = false;
    for block in drifted.blocks.values_mut() {
        if let Some(MirInstruction::Invoke {
            operation: InvokeOperation::Map(MapInvokeOperation::End { map: released }),
            ..
        }) = &mut block.terminator
        {
            *released = ValueId(999);
            changed = true;
            break;
        }
    }
    assert!(changed);
    assert!(
        ledger.validate_after_compiler_finishing(&drifted).is_err(),
        "cleanup-value drift must reject"
    );
    ledger
        .validate_after_compiler_finishing(&function)
        .expect("finished map-receive artifact");
}

#[test]
fn map_result_call_commit_row_rejects_foreign_and_duplicate_sites() {
    let mut package = issue(
        r#"static box Main {
            main() { local m = make_map() return 30 }
            make_map() { return %{"a" => 1} }
        }"#,
    )
    .expect("map-result local call package");
    let ledger = &package.ordinary_new_claim_ledger;
    let completion = ledger.root_completion_for_test();
    let flow = completion.cleanup().root_flow().unwrap();
    let call_site = flow.local_calls()[0].site().clone();
    // An unbegun map call leaves its lifecycle demand unconsumed.
    assert!(!ledger.map_demands_consumed());
    // A literal Map site is not a call source.
    let literal =
        issue("static box Main { main() { local m = %{\"a\" => 1} return 30 } }").unwrap();
    let literal_site = literal
        .ordinary_new_claim_ledger
        .root_completion_for_test()
        .cleanup()
        .root_flow()
        .unwrap()
        .maps()[0]
        .site()
        .clone();
    assert!(ledger
        .begin_map_call_emission(&literal_site)
        .unwrap_err()
        .contains("map-call-source-missing"));
    ledger.begin_map_call_emission(&call_site).unwrap();
    assert!(ledger
        .begin_map_call_emission(&call_site)
        .unwrap_err()
        .contains("map-duplicate-emission"));
    let _ = package.direct_call_loans.take();
}

pub(super) fn follow_jumps(
    function: &crate::mir::MirFunction,
    mut id: crate::mir::BasicBlockId,
) -> crate::mir::BasicBlockId {
    for _ in 0..=function.blocks.len() {
        match function.blocks[&id].terminator.as_ref() {
            Some(MirInstruction::Jump { target, .. }) => id = *target,
            _ => return id,
        }
    }
    panic!("cyclic source cleanup");
}

/// Walk one cleanup path from `head` following Jumps and Invoke normal
/// landings until a `Return`/`ReturnFault` exit, collecting every
/// `HomeRelease` operand in path order.
pub(super) fn cleanup_path_releases(
    function: &crate::mir::MirFunction,
    mut head: crate::mir::BasicBlockId,
) -> Vec<ValueId> {
    let mut released = Vec::new();
    for _ in 0..=function.blocks.len() {
        let block = &function.blocks[&head];
        let mut next = None;
        for instruction in block.all_instructions() {
            match instruction {
                MirInstruction::Jump { target, .. } => next = Some(*target),
                MirInstruction::Invoke {
                    operation,
                    normal_landing,
                    ..
                } => {
                    if let InvokeOperation::HomeRelease { value, .. } = operation {
                        released.push(*value);
                    }
                    next = Some(*normal_landing);
                }
                MirInstruction::Return { .. } | MirInstruction::ReturnFault { .. } => {
                    next = None;
                    break;
                }
                _ => {}
            }
        }
        match next {
            Some(target) => head = target,
            None => return released,
        }
    }
    panic!("cyclic source cleanup");
}

#[path = "direct_object_return_physical_tests.rs"]
mod object_return;
