#[test]
fn final_entry_loan_retains_original_targets_and_rechecks_recorded_values() {
    let mut package = package(
        "return 0",
        "local recv = new Transport() local a = recv.probe(0) local b = recv.probe(true) return 0",
    );
    let (owner, parameters) = target(&package);
    let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
    assert!(ledger
        .finalized_borrowed_ordinary_entry_source_v1(owner)
        .unwrap_err()
        .contains("entry-values-missing"));
    let values = vec![(0, parameters[0].1, crate::mir::ValueId::new(72))].into_boxed_slice();
    ledger
        .record_borrowed_ordinary_entry_values_v1(owner, Ok(values.clone()))
        .unwrap();
    for _ in 0..2 {
        let loan = ledger
            .finalized_borrowed_ordinary_entry_source_v1(owner)
            .unwrap();
        assert_eq!(loan.formals(), &[(0, parameters[0].1)]);
        assert_eq!(loan.incoming_targets().count(), 2);
        // The retained set is lent for this formal even where none is published.
        let (ordinal, binding) = loan.formals()[0];
        let set = loan.formal_input_set_v1(ordinal, binding).unwrap().unwrap();
        assert!(loan.formal_domain_v1(ordinal, binding).unwrap().is_none_or(|published| *published == set));
        assert!(set.finite_alternatives_v1().is_some());
        assert!(loan.formal_input_set_v1(ordinal + 1, binding).unwrap_err().contains("domain-formal"));
        let foreign = crate::mir::resolved_semantics::BindingRefV1::new(binding.owner(), crate::mir::BindingId::new(99));
        assert!(loan.formal_input_set_v1(ordinal, foreign).unwrap_err().contains("domain-formal"));
        let source = ledger.ingress_for_test();
        for (target, original) in loan.incoming_targets().zip(source.incoming.iter()) {
            let super::super::borrowed_formal_uses::BorrowedIncomingCallLoanV1::Instance(target) =
                target.unwrap()
            else {
                panic!("original Instance loan");
            };
            assert!(std::ptr::eq(
                target,
                original.source.require_instance().unwrap()
            ));
        }
    }
    assert!(ledger
        .record_borrowed_ordinary_entry_values_v1(owner, Ok(values))
        .unwrap_err()
        .contains("duplicate-entry-values"));
    ledger
        .borrowed_entry_values
        .borrow_mut()
        .get_mut(&owner)
        .unwrap()
        .values
        .as_mut()
        .unwrap()[0]
        .0 = 1;
    assert!(ledger
        .finalized_borrowed_ordinary_entry_source_v1(owner)
        .unwrap_err()
        .contains("entry-values-source-drift"));
}

#[test]
fn final_entry_loan_does_not_hide_pending_or_changed_incoming() {
    for pending in [false, true] {
        let mut package = package(
            "return 0",
            "local recv = new Transport() local a = recv.probe(0) return 0",
        );
        let (owner, parameters) = target(&package);
        let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
        ledger
            .record_borrowed_ordinary_entry_values_v1(
                owner,
                if pending {
                    Err("pending-entry".into())
                } else {
                    Ok(vec![(0, parameters[0].1, crate::mir::ValueId::new(72))].into_boxed_slice())
                },
            )
            .unwrap();
        *ledger.borrowed_formal_actuals.values_mut().next().unwrap() =
            Err("changed-incoming".into());
        assert_eq!(
            ledger
                .finalized_borrowed_ordinary_entry_source_v1(owner)
                .unwrap_err(),
            if pending {
                "pending-entry"
            } else {
                "changed-incoming"
            }
        );
    }
}

#[test]
fn static_entry_loan_requires_original_successful_completion() {
    for rejected in 0..3 {
        let mut package = issue_fixture("static box Layout { pick(p) { return 0 } } static box Main { main() { local a = Layout.pick(7) return 0 } }");
        let owner = package
            .ordinary_new_claim_ledger
            .ingress_for_test()
            .incoming[0]
            .callee;
        let slot = package
            .parameter_contracts.for_owner(owner).next()
            .unwrap()
            .batch_slot;
        let key = package.selected.key_for_batch_slot(slot).unwrap().clone();
        let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
        if rejected == 1 {
            ledger.completion_index.insert(owner, Err(crate::mir::resolved_control_flow::FunctionCompletionVerificationErrorV1::OwnerClosureMismatch));
        } else if rejected == 2 {
            let foreign = issue_fixture("static box Foreign { pick(p) { return 0 } } static box Main { main() { local a = Foreign.pick(7) return 0 } }");
            let completion = foreign
                .ordinary_new_claim_ledger
                .completion_index
                .values()
                .find_map(|row| row.as_ref().ok())
                .unwrap();
            assert_ne!(completion.owner(), owner);
            ledger
                .completion_index
                .insert(owner, Ok(Rc::clone(completion)));
        } else {
            ledger.completion_index.remove(&owner);
        }
        let ledger = Rc::clone(&package.ordinary_new_claim_ledger);
        let mut context = crate::mir::builder::CompilationContext::new();
        let installed = package.prepare_install_with_consumer(&mut context, None).unwrap().commit();
        installed
            .begin_lowering(&context)
            .unwrap()
            .with_selected_lowering_input(&key, |input| {
                assert!(ledger
                    .borrowed_ordinary_entry_source_v1(&input)
                    .unwrap_err()
                    .contains("foreign-source-loan"));
            })
            .unwrap();
    }
}
