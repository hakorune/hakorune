//! Received-call source identity and invalidation; no acquired Home is issued.
use super::*;
use crate::mir::compiler::VerifiedResolvedSourceUnitV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

fn unit() -> VerifiedResolvedSourceUnitV1 {
    source_unit("static box Fixture { probe(token) { local first = token.make() local second = token.make() local number = 7 token.consume(first.child) return first } }")
}

fn source_unit(text: &str) -> VerifiedResolvedSourceUnitV1 {
    let function = crate::tests::helpers::parser::parse_fixture_method(text, "Fixture", "probe");
    VerifiedResolvedSourceUnitV1::resolve_function(function).unwrap()
}

fn initializers(
    input: ResolvedOwnerLoweringInputV1<'_>,
) -> Vec<(BindingRefV1, OwnedExprSiteV1)> {
    input
        .core()
        .expression_source()
        .initializers()
        .map(|row| {
            (
                row.binding(),
                OwnedExprSiteV1::new(input.owner(), row.initializer_site().unwrap().clone()),
            )
        })
        .collect()
}

#[test]
fn home_transfer_rejects_foreign_owner_and_duplicate_source_without_consuming() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut flow = PrefixLocalFlow::new(input);
    flow.install_selected_normal_home(rows[0].0, rows[0].1.clone(), None);
    let foreign = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation().unwrap().issue().unwrap();
    let foreign_destination = BindingRefV1::new(foreign, rows[1].0.binding());
    let mut homes = crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(vec![LiveHomeV1::Stable(rows[0].0)]);
    assert!(!flow.move_alias(rows[0].0, foreign_destination, &mut homes));
    let mut duplicate = crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(vec![LiveHomeV1::Stable(rows[0].0), LiveHomeV1::Stable(rows[0].0)]);
    assert!(!flow.move_alias(rows[0].0, rows[1].0, &mut duplicate));
    let mut duplicate_flow = flow.clone();
    duplicate_flow.install_selected_normal_home(rows[1].0, rows[0].1.clone(), None);
    let mut duplicate_token = crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(vec![LiveHomeV1::Stable(rows[0].0), LiveHomeV1::Stable(rows[1].0)]);
    assert!(!duplicate_flow.move_alias(rows[0].0, rows[2].0, &mut duplicate_token));
    assert_eq!(duplicate_flow.home_acquisition(rows[0].0), Some(&rows[0].1));
    assert_eq!(flow.home_acquisition(rows[0].0), Some(&rows[0].1));
    assert!(flow.move_alias(rows[0].0, rows[1].0, &mut homes));
    assert_eq!(homes[0].stable_origin(), Some(rows[0].0));
}

#[test]
fn received_call_identity_preserves_both_classes_without_direct_new_home() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut flow = PrefixLocalFlow::new(input);
    flow.install_received_handle(rows[0].0, &rows[0].1);
    flow.install_received_nullable(rows[1].0, &rows[1].1);
    assert_eq!(
        flow.received_call_acquisition(rows[0].0),
        Some((&rows[0].1, false))
    );
    assert_eq!(
        flow.received_call_acquisition(rows[1].0),
        Some((&rows[1].1, true))
    );
    assert!(flow.home_acquisition(rows[0].0).is_none());
    assert!(flow.home_acquisition(rows[1].0).is_none());
    assert!(flow.direct_available_home(rows[0].1.site()).is_none());

    // A field argument needs the original definite parent in the actual
    // pre-call Home set; the source spelling cannot repair missing liveness.
    use super::super::local_call_flow::BorrowedCallActualValueV1 as Actual;
    let call = input
        .core()
        .method_calls()
        .find(|(_, call)| call.selector() == "consume")
        .unwrap()
        .0;
    let call = OwnedExprSiteV1::new(input.owner(), call.clone());
    let observe = |flow: &PrefixLocalFlow<'_>, known, homes: &[LiveHomeV1]| {
        let rows = super::super::local_call_flow::observe_borrowed_call_actuals(
            input, &call, flow, known, homes,
        );
        rows.into_iter().find(|(site, _)| site == &call).unwrap().1[0]
            .value
            .clone()
    };
    assert_eq!(
        observe(&flow, true, &[LiveHomeV1::Stable(rows[0].0)]),
        Actual::ReceivedField {
            parent: rows[0].0,
            acquisition: rows[0].1.clone(),
        }
    );
    for (known, homes) in [
        (false, vec![LiveHomeV1::Stable(rows[0].0)]),
        (true, vec![]),
        (true, vec![LiveHomeV1::Stable(rows[1].0)]),
    ] {
        assert_eq!(observe(&flow, known, &homes), Actual::FieldAccess);
    }
    flow.install_received_nullable(rows[0].0, &rows[0].1);
    assert_eq!(
        observe(&flow, true, &[LiveHomeV1::Stable(rows[0].0)]),
        Actual::FieldAccess
    );
    flow.install_received_handle(rows[0].0, &rows[0].1);
    flow.consume_home(rows[0].0);
    assert_eq!(
        observe(&flow, true, &[LiveHomeV1::Stable(rows[0].0)]),
        Actual::FieldAccess
    );
}

#[test]
fn received_call_identity_rejects_foreign_wrong_initializer_and_noncall_sources() {
    let source = unit();
    let foreign = unit();
    let input = source.root_function_input().unwrap();
    let foreign_input = foreign.root_function_input().unwrap();
    let rows = initializers(input);
    let other = initializers(foreign_input);
    let mut flow = PrefixLocalFlow::new(input);
    flow.install_received_handle(rows[0].0, &other[0].1);
    assert!(flow.received_call_acquisition(rows[0].0).is_none());
    flow.install_received_nullable(rows[0].0, &rows[1].1);
    assert!(flow.received_call_acquisition(rows[0].0).is_none());
    flow.install_received_handle(rows[2].0, &rows[2].1);
    assert!(flow.received_call_acquisition(rows[2].0).is_none());
}

#[test]
fn received_call_identity_is_invalidated_by_consumption_and_rebinding() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut flow = PrefixLocalFlow::new(input);
    flow.install_received_nullable(rows[0].0, &rows[0].1);
    flow.mark_nonnull(rows[0].0);
    assert!(flow.is_received_nullable(rows[0].0));
    flow.consume_home(rows[0].0);
    assert!(flow.received_call_acquisition(rows[0].0).is_none());
    assert!(!flow.is_received_nullable(rows[0].0));
    flow.install_received_nullable(rows[0].0, &rows[0].1);
    flow.install_uninitialized(rows[0].0);
    assert!(flow.received_call_acquisition(rows[0].0).is_none());
}

#[test]
fn received_call_branch_join_requires_same_exact_acquisition() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut first = PrefixLocalFlow::new(input);
    first.install_received_nullable(rows[0].0, &rows[0].1);
    let same = first.clone();
    assert!(first.join_branch_at(&same, None));
    assert_eq!(
        first.received_call_acquisition(rows[0].0),
        Some((&rows[0].1, true))
    );
    let mut drifted = same.clone();
    drifted.install_received_nullable(rows[0].0, &rows[1].1);
    assert!(!first.join_branch_at(&drifted, None));
    assert_eq!(
        first.received_call_acquisition(rows[0].0),
        Some((&rows[0].1, true))
    );
}

#[test]
fn received_return_borrows_original_call_row_and_fault_snapshot() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut flow = PrefixLocalFlow::new(input);
    flow.install_received_nullable(rows[0].0, &rows[0].1);
    let initializer = input
        .core()
        .expression_source()
        .initializers()
        .find(|row| row.binding() == rows[0].0)
        .unwrap();
    let super::super::SourceBindingSiteV1::Local { statement, .. } = initializer.declaration_site()
    else {
        panic!("local initializer")
    };
    let make_call = |result| {
        super::super::LocalCallObservationV1::issue(
            input.owner(),
            statement.clone(),
            rows[0].1.clone(),
            initializer.declaration_site().clone(),
            rows[0].0,
            vec![LiveHomeV1::Stable(rows[1].0)].into_boxed_slice(),
            vec![super::super::LocalCallArgumentV1::Integer(29)].into_boxed_slice(),
            result,
        )
    };
    let calls = vec![make_call(super::super::LocalCallResultClassV1::Nullable)];
    let mut covered = std::collections::BTreeSet::from([rows[0].1.clone()]);
    let original = flow
        .received_call_observation(rows[0].0, &calls, &covered)
        .unwrap();
    assert!(std::ptr::eq(original, &calls[0]));
    assert_eq!(original.prior_homes(), &[LiveHomeV1::Stable(rows[1].0)]);
    assert_eq!(
        original.arguments(),
        &[super::super::LocalCallArgumentV1::Integer(29)]
    );
    assert!(flow
        .received_call_observation(rows[1].0, &calls, &covered)
        .is_none());
    let wrong = vec![make_call(super::super::LocalCallResultClassV1::Handle)];
    assert!(flow
        .received_call_observation(rows[0].0, &wrong, &covered)
        .is_none());
    let other_declaration = input
        .core()
        .expression_source()
        .initializers()
        .find(|row| row.binding() == rows[1].0)
        .unwrap()
        .declaration_site();
    let super::super::SourceBindingSiteV1::Local {
        statement: other_statement,
        ..
    } = other_declaration
    else {
        panic!("other local initializer")
    };
    for (bad_statement, bad_declaration) in [
        (other_statement, initializer.declaration_site()),
        (statement, other_declaration),
    ] {
        let forged = vec![super::super::LocalCallObservationV1::issue(
            input.owner(),
            bad_statement.clone(),
            rows[0].1.clone(),
            bad_declaration.clone(),
            rows[0].0,
            calls[0].prior_homes().into(),
            calls[0].arguments().into(),
            super::super::LocalCallResultClassV1::Nullable,
        )];
        assert!(flow
            .received_call_observation(rows[0].0, &forged, &covered)
            .is_none());
    }
    let duplicate = vec![calls[0].clone(), calls[0].clone()];
    assert!(flow
        .received_call_observation(rows[0].0, &duplicate, &covered)
        .is_none());
    covered.clear();
    assert!(flow
        .received_call_observation(rows[0].0, &calls, &covered)
        .is_none());
    covered.insert(rows[0].1.clone());
    flow.consume_home(rows[0].0);
    assert!(flow
        .received_call_observation(rows[0].0, &calls, &covered)
        .is_none());
}

#[test]
fn take_pending_move_invalidates_direct_and_aliased_uses_before_entry() {
    use super::super::{BorrowedCallActualRequestV1 as Request, BorrowedCallArgumentsV1 as Arguments,
        HomePrefixUnavailableV1 as Unavailable, LocalCallObservationV1, LocalCallResultClassV1,
        ResolvedLexicalRefV1, SourceBindingSiteV1};
    for argument in ["7", "p.value", "move p", "token.inspect(alias)"] {
        let source = source_unit(&format!("static box Fixture {{ probe(token) {{ local p = token.make() local alias = p local result = token.consume(move p, {argument}) local follow = token.inspect(alias) return result }} }}"));
        let input = source.root_function_input().unwrap();
        let rows = initializers(input);
        let (p, acquisition) = &rows[0];
        let mut flow = PrefixLocalFlow::new(input);
        flow.install_selected_normal_home(*p, acquisition.clone(), None);
        flow.install_observed(rows[1].0, OrdinaryObservation::Handle(*p));
        let result = input.core().expression_source().initializers()
            .find(|row| row.binding() == rows[2].0).unwrap();
        let SourceBindingSiteV1::Local { statement, .. } = result.declaration_site() else { panic!("local") };
        let call = LocalCallObservationV1::issue(input.owner(), statement.clone(), rows[2].1.clone(),
            result.declaration_site().clone(), rows[2].0, vec![LiveHomeV1::Stable(*p)].into_boxed_slice(),
            Box::new([]), LocalCallResultClassV1::I64);
        let mut homes = crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(vec![LiveHomeV1::Stable(*p)]);
        let mut unavailable = None;
        flow.commit_statement_takes_v1(statement, &[call], &mut homes, &mut unavailable,
            &mut |site, request| -> Result<_, ()> {
                assert_eq!(site, &rows[2].1);
                assert!(matches!(request, Request::CallEntryHomes(_)));
                Ok(Some(Arguments::CallEntryHomes { contract_proved: true, fresh: Box::new([]), arguments: Box::new([]), taken: vec![(*p, *p, acquisition.clone())].into_boxed_slice(), preserves_reads: false, instance_input: false }))
            }).unwrap();
        if argument == "7" {
            assert!(unavailable.is_none());
            assert!(flow.was_moved_out(*p));
            assert!(homes.is_empty());
            let follow = input.core().expression_source().initializers()
                .find(|row| row.binding() == rows[3].0).unwrap();
            let SourceBindingSiteV1::Local { statement, .. } = follow.declaration_site() else { panic!("local") };
            let call = LocalCallObservationV1::issue(input.owner(), statement.clone(), rows[3].1.clone(),
                follow.declaration_site().clone(), rows[3].0, Box::new([]), Box::new([]), LocalCallResultClassV1::I64);
            flow.commit_statement_takes_v1(statement, &[call], &mut homes, &mut unavailable,
                &mut |_, request| -> Result<_, ()> {
                    assert!(matches!(request, Request::CallEntryHomes(_)));
                    Ok(Some(Arguments::CallEntryHomes { contract_proved: true, fresh: Box::new([]), arguments: Box::new([]), taken: Box::new([]), preserves_reads: false, instance_input: false }))
                }).unwrap();
            assert!(matches!(unavailable, Some(Unavailable::UseAfterMove(site))
                if input.core().variable_ref(&site) == Some(ResolvedLexicalRefV1::Local(rows[1].0))));
        } else {
            let Some(Unavailable::UseAfterMove(site)) = unavailable else { panic!("expected pending use refusal: {unavailable:?}") };
            assert!(matches!(input.core().variable_ref(&site), Some(ResolvedLexicalRefV1::Local(binding))
                if binding == *p || binding == rows[1].0));
            assert_eq!(&*homes, &[LiveHomeV1::Stable(*p)][..], "argument Fault retains caller responsibility");
            assert!(!flow.was_moved_out(*p), "failed admission does not commit call entry");
        }
    }
}

#[test]
fn null_guard_narrows_only_the_value_the_surviving_path_still_holds() {
    let source = unit();
    let input = source.root_function_input().unwrap();
    let rows = initializers(input);
    let mut guard = PrefixLocalFlow::new(input);
    guard.install_received_nullable(rows[0].0, &rows[0].1);
    let mut kept = guard.clone();
    kept.mark_nonnull_if_unchanged_v1(&guard, rows[0].0);
    assert!(kept.nonnull.contains(&rows[0].0));
    // The surviving arm stored another nullable result into the binding.
    let mut stored_again = guard.clone();
    stored_again.install_received_nullable(rows[0].0, &rows[1].1);
    stored_again.mark_nonnull_if_unchanged_v1(&guard, rows[0].0);
    assert!(!stored_again.nonnull.contains(&rows[0].0));
}
