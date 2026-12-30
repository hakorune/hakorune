//! Whole real module finishing and failure atomicity at the original collector seam.
use super::*;
#[path = "return_producer_tests.rs"]
mod return_producers;
#[path = "root_object_abi_tests.rs"]
mod root_object_abi;
use crate::mir::builder::{
    CompletedNormalDefaultRootCatalogLifecycleV1, SelectedNormalCallableKeyV1,
};
use crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1;

fn completed(text: &str) -> CompletedNormalDefaultRootCatalogLifecycleV1 {
    let (completed, original) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(text);
    drop(original);
    completed
}

fn source(received: bool, opaque: bool, nullable: bool, zero: bool) -> String {
    let formal = if zero {
        ""
    } else if opaque {
        "size"
    } else {
        "size: i64"
    };
    let actual = if zero { "" } else { "7" };
    let make = if nullable {
        format!(
            "if {} > 0 {{ return new Token() }} return null",
            if zero { "1" } else { "size" }
        )
    } else {
        "return new Token()".into()
    };
    let tail = if received {
        format!("local item = maker.make({actual}) return item")
    } else {
        format!("return maker.make({actual})")
    };
    // Both ordinary children really lower; Received child Plain is an independent obligation.
    format!("box Spare {{}} box Token {{}} box Maker {{ make({formal}) {{ {make} }} direct() {{ local spare = new Spare() return me.make({actual}) }} received() {{ local spare = new Spare() local item = me.make({actual}) return item }} }} static box Main {{ main() {{ local maker = new Maker() local spare = new Spare() {tail} }} }}")
}

type Fixture = (
    String,
    crate::mir::MirModule,
    Rc<OrdinaryNewClaimLedgerV1>,
    BTreeSet<CanonicalSameModuleCallableKeyV1>,
    Option<VerifiedCallableResultContractCohortV1>,
);

fn fixture(received: bool) -> Fixture {
    completed(&source(received, false, false, false))
        .document_preflight_parts_for_test(true)
        .expect("typed Direct/Received document finishing")
}

fn snapshot(ledger: &OrdinaryNewClaimLedgerV1) -> (String, String) {
    (
        format!("{:?}", ledger.root_exits.borrow()),
        format!("{:?}", ledger.root_local_call_bindings.borrow()),
    )
}

#[test]
fn original_main_and_real_children_document_handoff_survive_contraction() {
    for received in [false, true] {
        for (opaque, zero) in [(false, false), (true, false), (false, true)] {
            for nullable in [false, true] {
                let label =
                    format!("received={received},opaque={opaque},zero={zero},nullable={nullable}");
                let (completed, ledger) =
                    crate::mir::builder::lexical_call_projection_document_completion_fixture(
                        &source(received, opaque, nullable, zero),
                    );
                let original = Rc::downgrade(&ledger);
                let child_key = SelectedNormalCallableKeyV1::Cataloged(
                    CanonicalSameModuleCallableKeyV1::test_instance_box_method(
                        "Maker", "received", 0,
                    ),
                );
                let (key, module, same, keys, cohort) = completed
                    .document_preflight_parts_for_test(true)
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                assert!(Rc::ptr_eq(&same, &ledger));
                let maker_key = CanonicalSameModuleCallableKeyV1::instance_box_method(
                    "Maker",
                    "make",
                    if zero { 0 } else { 1 },
                );
                for witness in ledger
                    .callable_result_classes
                    .outcomes(&maker_key)
                    .unwrap()
                    .iter()
                    .flat_map(|row| row.witnesses())
                {
                    assert!(!ledger.unacquired_new.result.rows_for_test().contains_key(witness.site()));
                    assert!(ledger
                        .checked_object_return_leaf_v1(&maker_key, witness)
                        .unwrap_or_else(|error| panic!("{label}: {error}"))
                        .is_some());
                }
                for function in module.functions.values() {
                    crate::mir::verification::MirVerifier::new_strict()
                        .verify_function(function)
                        .unwrap_or_else(|error| panic!("{label}: {error:?}"));
                }
                let child = cohort
                    .as_ref()
                    .unwrap()
                    .completed_result(&child_key)
                    .unwrap();
                let before = child.completion() as *const _;
                let child_owner = child.owner();
                assert_ne!(Some(child_owner), ledger.root_owner());
                let handoff = ledger
                    .seal_finalized_root_birth_handoff(key.clone(), &module, &keys, cohort, Vec::new(), false)
                    .unwrap_or_else(|error| panic!("{label}: {error}"));
                let expected_kind = if nullable {
                    crate::mir::instruction::InvokeCallResultKind::NullableHandle
                } else {
                    crate::mir::instruction::InvokeCallResultKind::Handle
                };
                assert_eq!(
                    handoff.root_result(&module).unwrap(),
                    Some(FinalizedRootResultAbiV1::ObjectReturn {
                        owner: ledger.root_owner().unwrap(),
                        kind: expected_kind
                    })
                );
                let retained = handoff.root_source().unwrap();
                let descriptor = ledger
                    .checked_root_object_result_v1()
                    .unwrap_or_else(|error| panic!("{label}: {error}"))
                    .unwrap();
                assert_eq!(descriptor.owner, ledger.root_owner().unwrap());
                assert_eq!(descriptor.class, "Token");
                assert_eq!(
                    descriptor.kind,
                    if nullable {
                        crate::mir::instruction::InvokeCallResultKind::NullableHandle
                    } else {
                        crate::mir::instruction::InvokeCallResultKind::Handle
                    }
                );
                assert_eq!(descriptor.terminals.len(), 1);

                assert_eq!(retained.owner(), ledger.root_owner());
                let root_key = ledger.app_main_catalog_key.as_ref().unwrap();
                let root_outcomes = ledger.callable_result_classes.outcomes(root_key).unwrap();
                assert!(root_outcomes
                    .iter()
                    .all(|row| row.site().owner() == retained.owner().unwrap()));
                assert!(root_outcomes.iter().all(|row| {
                    ledger
                        .callable_result_classes
                        .object_return_qualification(row.site())
                        .is_some_and(|loan| loan.key() != root_key)
                }));
                assert_eq!(
                    handoff
                        .callables()
                        .unwrap()
                        .completed_result(&child_key)
                        .unwrap()
                        .completion() as *const _,
                    before
                );
                assert!(
                    ledger
                        .root_exits
                        .borrow()
                        .iter()
                        .any(|((owner, _), progress)| *owner == child_owner
                            && matches!(
                                progress,
                                RootHomeExitProgress::Emitted {
                                    entry: RootHomeExitEntry::Plain { .. },
                                    ..
                                }
                            )),
                    "real Received child remains original Emitted Plain"
                );
                retained
                    .validate_finalized_root_cleanup_v1(&module)
                    .unwrap();
                assert!(ledger
                    .seal_finalized_root_birth_handoff(key, &module, &keys, None, Vec::new(), false)
                    .unwrap_err()
                    .contains("artifact-root-already-finalized"));
                assert!(ledger
                    .validate_no_pending_object_returns_v1()
                    .unwrap_err()
                    .contains("object-return-handoff-unavailable"));
                drop(same);
                drop(ledger);
                assert!(original.upgrade().is_some());
            }
        }
    }
    // The returned child moves only on Normal; the same committed source must
    // still corroborate after result claims have moved into local commits.
    let text = "box Token {} box Wrap { child: Token birth(child) { me.child = child } }
        box Maker { make() { local sibling = new Token() local child = new Token() return new Wrap(child) } }
        static box Main { main() { local maker = new Maker() return maker.make() } }";
    let (completed, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(text);
    let (key, module, same, keys, cohort) = completed.document_preflight_parts_for_test(true).unwrap();
    assert!(Rc::ptr_eq(&ledger, &same));
    let target = CanonicalSameModuleCallableKeyV1::instance_box_method("Maker", "make", 0);
    let witness = Rc::clone(&ledger.callable_result_classes.outcomes(&target).unwrap()[0].witnesses()[0]);
    assert!(!ledger.unacquired_new.result.rows_for_test().contains_key(witness.site()));
    ledger.with_result_new_source_v1(witness.site(), |source| {
        let prefix = source.prefix.as_ref().unwrap();
        assert_eq!(prefix.prior_homes().len(), 2, "Fault retains the owned child and sibling");
        assert_eq!(prefix.normal_homes().len(), 1, "Normal retains only the sibling");
        assert_eq!(prefix.normal_homes(), &prefix.prior_homes()[1..], "the exact sibling binding survives");
        Ok(())
    }).unwrap().unwrap();
    assert!(ledger.checked_object_return_leaf_v1(&target, &witness).unwrap().is_some());
    let handoff = ledger.seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new(), false).unwrap();
    handoff.root_source().unwrap().validate_finalized_root_cleanup_v1(&module).unwrap();
}

#[test]
fn late_child_entry_or_projection_failure_leaves_root_calls_and_local_pool_unconsumed() {
    checked_finished_leaf_source_failures();
    for received_child in [false, true] {
        for foreign_projection in [false, true] {
            let (key, module, ledger, keys, cohort) = fixture(false);
            let owner = cohort
                .as_ref()
                .unwrap()
                .completed_result(&SelectedNormalCallableKeyV1::Cataloged(
                    CanonicalSameModuleCallableKeyV1::test_instance_box_method(
                        "Maker",
                        if received_child { "received" } else { "direct" },
                        0,
                    ),
                ))
                .unwrap()
                .owner();
            if foreign_projection {
                let other = cohort
                    .as_ref()
                    .unwrap()
                    .completed_result(&SelectedNormalCallableKeyV1::Cataloged(
                        CanonicalSameModuleCallableKeyV1::test_instance_box_method(
                            "Maker",
                            if received_child { "direct" } else { "received" },
                            0,
                        ),
                    ))
                    .unwrap()
                    .owner();
                let mut states = ledger.child_physical_validation.borrow_mut();
                let ChildPhysicalValidation::FinishingChecked { symbol, projection } =
                    states.remove(&other).unwrap()
                else {
                    panic!("finished sibling")
                };
                let ChildPhysicalValidation::FinishingChecked {
                    projection: selected,
                    ..
                } = states.get_mut(&owner).unwrap()
                else {
                    panic!("finished selected child")
                };
                let original = std::mem::replace(selected, projection);
                states.insert(
                    other,
                    ChildPhysicalValidation::FinishingChecked {
                        symbol,
                        projection: original,
                    },
                );
            } else {
                let exit = ledger.completion_for_owner(owner).unwrap().explicit_sites()[0].clone();
                ledger.root_exits.borrow_mut().remove(&(owner, exit.into()));
            }
            let before = snapshot(&ledger);
            assert!(ledger
                .seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new(), false)
                .is_err());
            assert_eq!(snapshot(&ledger), before);
            assert!(matches!(
                *ledger.root_validation.borrow(),
                RootNewValidation::FinishingChecked { .. }
            ));
        }
    }
}

#[test]
fn late_birth_and_identity_failures_precede_root_batch_take() {
    for failure in 0..5 {
        let birth_source = source(false, false, false, false).replace(
            "box Spare {}",
            "box Spare { tag: i64 birth() { me.tag = 0 } }",
        );
        let document = || {
            completed(&birth_source)
                .document_preflight_parts_for_test(true)
                .expect("real Birth document finishing")
        };
        let (key, module, mut ledger, mut keys, cohort) = document();
        match failure {
            0 => {
                assert!(keys.pop_last().is_some());
            }
            1 => Rc::get_mut(&mut ledger).unwrap().app_main_identity = None,
            2 => Rc::get_mut(&mut ledger).unwrap().app_main_catalog_key = None,
            // Losing both halves is not a different kind of root.
            3 => {
                let ledger = Rc::get_mut(&mut ledger).unwrap();
                ledger.app_main_identity = None;
                ledger.app_main_catalog_key = None;
            }
            // The same shape from another compilation differs only by owner.
            4 => {
                let (_, _, mut other, _, _) = document();
                std::mem::swap(
                    &mut Rc::get_mut(&mut ledger).unwrap().root_completion,
                    &mut Rc::get_mut(&mut other).unwrap().root_completion,
                );
            }
            _ => unreachable!(),
        }
        let before = snapshot(&ledger);
        let error = ledger
            .seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new(), false)
            .unwrap_err();
        assert!(
            error.contains(match failure {
                0 => "artifact-birth-construction-missing",
                1 => "artifact-root-identity-unavailable",
                2 | 3 => "artifact-root-catalog-key-unavailable",
                4 => "artifact-root-finished-identity",
                _ => unreachable!(),
            }),
            "{error}"
        );
        assert_eq!(snapshot(&ledger), before);
    }
}

#[test]
fn received_source_missing_and_unregistered_exit_fail_before_move() {
    for foreign in [false, true] {
        let (key, module, mut ledger, keys, cohort) = fixture(false);
        let child_key = CanonicalSameModuleCallableKeyV1::test_instance_box_method(
            "Maker",
            if foreign { "direct" } else { "received" },
            0,
        );
        let child = cohort
            .as_ref()
            .unwrap()
            .completed_result(&SelectedNormalCallableKeyV1::Cataloged(child_key))
            .unwrap()
            .owner();
        if foreign {
            ledger.child_physical_validation.borrow_mut().remove(&child);
        } else {
            // Preserve the original Normal proof while removing its terminal index.
            Rc::get_mut(&mut ledger)
                .unwrap()
                .terminal_relation_index
                .remove(&child);
        }
        let before = snapshot(&ledger);
        let error = ledger
            .seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new(), false)
            .unwrap_err();
        assert!(
            error.contains(if foreign {
                "artifact-exit-owner-not-finished"
            } else {
                "artifact-object-return-source-unavailable"
            }),
            "{error}"
        );
        assert_eq!(snapshot(&ledger), before);
    }
}

#[test]
fn joint_mir_and_recorded_fault_omission_is_rejected_before_take() {
    return_producers::null_return_joint_drift_and_missing_finished_binding();
    return_producers::received_return_joint_drift_and_missing_producer();
    return_producers::fresh_return_exact_exit_and_finished_producer();
    root_object_abi::mixed_fresh_null_abi_preserves_source_and_physical_producers();
    let (key, mut module, ledger, keys, cohort) = fixture(false);
    let owner = ledger.root_owner().unwrap();
    let exit = ledger.completion_for_owner(owner).unwrap().explicit_sites()[0].clone();
    let removed = {
        let mut exits = ledger.root_exits.borrow_mut();
        let RootHomeExitProgress::Emitted {
            entry, bindings, ..
        } = exits.get_mut(&(owner, exit.into())).unwrap()
        else {
            panic!("original Emitted Root");
        };
        let RootHomeExitEntry::Call { projection, .. } = entry else {
            panic!("Direct Root Call");
        };
        let result = projection.1.dst_value().unwrap();
        let index = bindings
            .iter()
            .position(|(_, instruction)| {
                matches!(instruction,
            MirInstruction::Invoke { operation: InvokeOperation::HomeRelease { value, .. }, .. }
                if *value == result)
            })
            .expect("post-success Fault owns result release");
        bindings.remove(index)
    };
    let MirInstruction::Invoke { normal_landing, .. } = removed.1 else {
        unreachable!();
    };
    module
        .functions
        .get_mut(&key)
        .unwrap()
        .blocks
        .get_mut(&removed.0)
        .unwrap()
        .terminator = Some(MirInstruction::Jump {
        target: normal_landing,
        edge_args: None,
    });
    let before = snapshot(&ledger);
    assert!(ledger
        .seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new(), false)
        .is_err());
    assert_eq!(
        snapshot(&ledger),
        before,
        "source order rejects even jointly omitted physical evidence"
    );
}

#[test]
fn named_array_owner_and_coverage_are_checked_on_borrowed_original_rows() {
    let text = "box Holder { init { items } birth() { me.items = new ArrayBox() } seed() { local items = me.items local i = 0 loop(i < 2) { items.push(i) i = i + 1 } } } static box Main { main() { local holder = new Holder() return 0 } }";
    let (key, module, ledger, keys, cohort) = completed(text)
        .document_preflight_parts_for_test(true)
        .unwrap();
    let cohort = cohort.unwrap();
    let rows = cohort.named_array_emissions();
    assert!(
        !rows.is_empty(),
        "real original cohort owes named-array writes"
    );
    let pointer = rows.as_ptr();
    let count = rows.len();
    let before = snapshot(&ledger);
    let checker = crate::mir::finalized_root_handoff::validate_named_array_handoff_inputs;
    checker(&module, Some(&cohort), rows, &mut |_, _| Ok(false)).unwrap();
    assert!(checker(&module, None, rows, &mut |_, _| Ok(false))
        .unwrap_err()
        .contains("handoff-source-owner-mismatch"));
    let mut missing = module.clone();
    let marker = rows[0].marker().expect("write fixture retains a write observation");
    let symbol = missing
        .canonical_callable_definition_symbol(rows[0].caller())
        .unwrap()
        .to_owned();
    missing
        .functions
        .get_mut(&symbol)
        .unwrap()
        .metadata
        .named_array_write_obligations
        .retain(|row| row.write != marker.write);
    assert!(checker(&missing, Some(&cohort), rows, &mut |_, _| Ok(false)).is_err());
    assert_eq!(cohort.named_array_emissions().as_ptr(), pointer);
    assert_eq!(cohort.named_array_emissions().len(), count);
    assert_eq!(snapshot(&ledger), before);
    let error = ledger
        .seal_finalized_root_birth_handoff(key, &missing, &keys, Some(cohort), Vec::new(), false)
        .unwrap_err();
    assert!(error.contains("named-array"), "{error}");
    assert_eq!(snapshot(&ledger), before);
}

// Independent source refusal at a real finished claim->commit seam.
fn checked_finished_leaf_source_failures() {
    for failure in 0..6 {
        let (_, _, ledger, _, _) = fixture(false);
        let key = CanonicalSameModuleCallableKeyV1::instance_box_method("Maker", "make", 1);
        let witness =
            Rc::clone(&ledger.callable_result_classes.outcomes(&key).unwrap()[0].witnesses()[0]);
        assert!(!ledger.unacquired_new.result.rows_for_test().contains_key(witness.site()));
        assert!(ledger
            .checked_object_return_leaf_v1(&key, &witness)
            .unwrap()
            .is_some());
        let expected = match failure {
            0 => {
                ledger
                    .local_commits
                    .borrow_mut()
                    .remove(witness.site())
                    .unwrap();
                None
            }
            1 => {
                let mut rows = ledger.local_commits.borrow_mut();
                let LocalCommitV1::Result(row) = rows.get_mut(witness.site()).unwrap() else {
                    panic!("exact result")
                };
                row.arity += 1;
                Some("leaf-prefix-identity")
            }
            2 => {
                let mut rows = ledger.local_commits.borrow_mut();
                let LocalCommitV1::Result(row) = rows.get_mut(witness.site()).unwrap() else {
                    panic!("exact result")
                };
                row.home_prefix = Err(HomePrefixUnavailableV1::TerminalNotCovered);
                None
            }
            3 => {
                let mut rows = ledger.local_commits.borrow_mut();
                let other = rows
                    .keys()
                    .find(|site| *site != witness.site())
                    .unwrap()
                    .clone();
                let LocalCommitV1::Result(row) = rows.get_mut(witness.site()).unwrap() else {
                    panic!("exact result")
                };
                row.site = other;
                Some("result-source/commit-identity")
            }
            4 => {
                let mut rows = ledger.local_commits.borrow_mut();
                let other = rows
                    .iter()
                    .find(|(_, row)| matches!(row, LocalCommitV1::Ordinary(_)))
                    .map(|(site, _)| site.clone())
                    .unwrap();
                let wrong = rows.remove(&other).unwrap();
                rows.insert(witness.site().clone(), wrong);
                Some("result-source/commit-kind")
            }
            5 => {
                let foreign = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
                    "box Token {} static box Work { make() { return new Token() } } static box Main { main() { return 0 } }"
                ).unwrap();
                let mut claim = foreign
                    .ordinary_new_claim_ledger
                    .unacquired_new
                    .result
                    .rows_mut_for_test()
                    .pop_first()
                    .unwrap()
                    .1;
                // Corrupt exact duplicate: take must not overwrite the held Result.
                claim.core.site = witness.site().clone();
                ledger
                    .unacquired_new
                    .result
                    .rows_mut_for_test()
                    .insert(witness.site().clone(), claim);
                let held = format!("{:?}", ledger.local_commits.borrow());
                let births = format!("{:?}", ledger.birth_abi_handoffs.borrow());
                let claims = ledger.unacquired_new.result.rows_for_test().len();
                assert!(ledger.try_take_result(witness.site(), "Token", 0).is_err());
                assert_eq!(format!("{:?}", ledger.local_commits.borrow()), held);
                assert_eq!(format!("{:?}", ledger.birth_abi_handoffs.borrow()), births);
                assert_eq!(ledger.unacquired_new.result.rows_for_test().len(), claims);
                Some("result-source/duplicate-store")
            }
            _ => unreachable!(),
        };
        let before = snapshot(&ledger);
        let result = ledger.checked_object_return_leaf_v1(&key, &witness);
        match expected {
            Some(reason) => assert!(result.unwrap_err().contains(reason), "failure {failure}"),
            None => assert!(result.unwrap().is_none(), "failure {failure}"),
        }
        assert_eq!(snapshot(&ledger), before);
    }
}
