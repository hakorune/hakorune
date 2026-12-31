//! Focused tests for `return <map>.get("<key>")` — the bounded readable-Map
//! terminal. The relation records owner, sites, receiver binding/class, and
//! the sealed literal key; it owns no physical value, kernel symbol, ABI, or
//! backend authority.
//!
//! Owned locals keep their End obligation after the read; `: MapBox` formals
//! are caller-owned storage borrowed read-only — they must never gain an End
//! obligation, ride the map-local return lane, or transfer ownership back.
use super::brand_catalog_tests::issue_with_brand_catalog as issue;
use crate::mir::resolved_semantics::home_new_prefix::{
    HomePrefixUnavailableV1, TerminalMapGetReceiverClassV1, TerminalRelationV1,
};

/// Covered obligations admit install; the physical execution boundary
/// stays downstream at lowering.
fn assert_install_admits(package: super::VerifiedNormalCallableSemanticPackageV1) {
    let mut context = crate::mir::builder::CompilationContext::new();
    assert!(package.prepare_install(&mut context).is_ok());
}

fn contract_for<'a>(
    package: &'a super::VerifiedNormalCallableSemanticPackageV1,
    parameters: u32,
) -> super::result_contract::CallableResultContractRefV1<'a> {
    let owner = package
        .batch()
        .declarations()
        .find(|row| row.parameter_count() == parameters)
        .expect("declaration row")
        .owner();
    package
        .result_contracts
        .rows()
        .find(|row| row.borrow().owner() == owner)
        .expect("contract row")
        .borrow()
}

#[test]
fn qualified_static_call_argument_stays_on_parked_opaque_lane() {
    // `Helpers.read_k(...)` spells a qualified call: OpaqueCall terminal,
    // no loan edge, no Invoke lane — the OpaqueCall Decision's parked
    // non-claim. The CallArgument obligation still describes, so
    // preflight's reverse sweep refuses it with the named issue rather
    // than materializing an edge downstream.
    let package = issue(
        "static box Helpers { read_k(m: MapBox): i64 { return m.get(\"k\") } } \
         static box Main { main() { return Helpers.read_k(%{\"k\" => 7}) } }",
    )
    .expect("opaque-call package issues");
    let mut context = crate::mir::builder::CompilationContext::new();
    assert!(matches!(
        package.prepare_install(&mut context),
        Err((
            _,
            super::NormalCallableSemanticPackageInstallIssueV1::MapLifecycleConsumerMissing
        ))
    ));
}

/// A named local built by a sealed Map construction returns its checked `get`
/// through the shared Core scalar evaluation, not the dedicated MapGet
/// relation (that one stays for borrowed and call-returned receivers). The
/// Home still owes its End on the one exit.
#[test]
fn owned_local_map_get_returns_through_the_shared_core_and_keeps_cleanup() {
    let package =
        issue("static box Main { main() { local m = %{\"k\" => 7} return m.get(\"k\") } }")
            .expect("owned map-get package");
    let ledger = &package.ordinary_new_claim_ledger;
    let completion = ledger.root_completion_for_test();
    let owner = completion.owner();
    assert!(
        matches!(
            ledger.sole_terminal_relation_for_owner(owner),
            Some(TerminalRelationV1::Scalar(_))
        ),
        "the shared Core scalar return owns the checked get"
    );
    let flow = completion.cleanup().root_flow().expect("root flow");
    assert_eq!(flow.terminal_homes().unwrap().len(), 1, "the Map Home owes its End");
    assert_install_admits(package);
}

#[test]
fn owned_local_map_get_in_child_owner_keeps_cleanup() {
    let package = issue(
        "static box Work { read() { local m = %{\"k\" => 7} return m.get(\"k\") } }
         static box Main { main() { return 0 } }",
    )
    .expect("child-owned map-get package");
    let contract = package
        .result_contracts
        .rows()
        .map(|row| row.borrow())
        .find(|row| {
            matches!(
                row.sole_terminal_relation(),
                Some(TerminalRelationV1::Scalar(_))
            ) && row.completion().cleanup().root_flow().is_some_and(|flow| {
                flow.terminal_homes().is_ok_and(|homes| homes.len() == 1)
            })
        })
        .expect("child contract row: shared Core scalar return with the Map Home");
    drop(contract);
}

#[test]
fn borrowed_map_parameter_map_get_issues_terminal_relation_without_cleanup() {
    let package = issue(
        "static box Work { read_k(m: MapBox): i64 { return m.get(\"k\") } }
         static box Main { main() { return 0 } }",
    )
    .expect("borrowed map-get package");
    let contract = contract_for(&package, 1);
    let Some(TerminalRelationV1::MapGet(relation)) = contract.sole_terminal_relation() else {
        panic!("borrowed terminal map-get issues the MapGet relation");
    };
    assert_eq!(relation.owner(), contract.owner());
    assert_eq!(
        relation.receiver_class(),
        TerminalMapGetReceiverClassV1::BorrowedParameter
    );
    assert_eq!(relation.key(), "k");
    // Caller-owned storage: the callee owes no End for the borrowed formal.
    let flow = contract
        .completion()
        .cleanup()
        .root_flow()
        .expect("root flow");
    assert!(flow.terminal_homes().unwrap().is_empty());
}

#[test]
fn unproved_map_terminal_routes_stay_uncovered() {
    for (case_name, source_text, description, arity, relation_description, coverage_description) in [
        (
            "borrowed_map_parameter_return_stays_uncovered",
            "static box Work { read_k(m: MapBox) { return m } }
         static box Main { main() { return 0 } }",
            "borrowed-map return package",
            1,
            "borrowed-map return issues no relation",
            "borrowed-map return stays uncovered",
        ),
        (
            "map_get_with_non_literal_key_stays_uncovered",
            "static box Work { read_k(m: MapBox, k) { return m.get(k) } }
         static box Main { main() { return 0 } }",
            "non-literal key package",
            2,
            "non-literal key issues no relation",
            "non-literal key stays uncovered",
        ),
        (
            "map_terminal_with_non_get_selector_stays_uncovered",
            "static box Work { write_k(m: MapBox) { return m.set(\"k\", 1) } }
         static box Main { main() { return 0 } }",
            "non-get selector package",
            1,
            "non-get selector issues no relation",
            "non-get selector stays uncovered",
        ),
    ] {
        println!("case: {case_name}");
        let package = issue(source_text).expect(description);
        let contract = contract_for(&package, arity);
        assert!(
            contract.terminal_relations().is_empty(),
            "{relation_description}"
        );
        assert!(
            matches!(
                contract
                    .completion()
                    .cleanup()
                    .root_flow()
                    .expect("root flow")
                    .terminal_homes(),
                Err(HomePrefixUnavailableV1::ReturnValueNotCovered(_))
            ),
            "{coverage_description}"
        );
    }
}

/// A map carrying a `Borrowed` handle entry is readable now that the entry
/// installs under the `BorrowedHandle` payload tag: the seal admits the
/// combination, and a checked get on the tagged entry records Fault 104 at
/// runtime instead of silently misreading handle bits as a scalar.
#[test]
fn owned_local_map_get_with_borrowed_handle_entry_reads_as_tagged_fault() {
    let package = issue(
        "static box Work { read_k(h) { local m = %{\"k\" => h} return m.get(\"k\") } }
         static box Main { main() { return 0 } }",
    )
    .expect("borrowed-entry map-get package");
    let contract = contract_for(&package, 1);
    assert!(
        matches!(
            contract.sole_terminal_relation(),
            Some(TerminalRelationV1::Scalar(_))
        ),
        "the shared Core scalar return owns the checked get"
    );
    let flow = contract
        .completion()
        .cleanup()
        .root_flow()
        .expect("root flow");
    assert_eq!(flow.terminal_homes().unwrap().len(), 1, "the Map Home owes its End");
    assert_install_admits(package);
}

#[test]
fn borrowed_handle_entry_in_a_map_argument_stays_refused() {
    // A Map literal that holds a borrowed handle has no call edge that can
    // carry it, whether the call is a local initializer or the terminal.
    for body in [
        "local r = Work.read_a(%{\"k\" => h, \"a\" => 9}) return r",
        "return Work.read_a(%{\"k\" => h, \"a\" => 9})",
    ] {
        let source = format!(
            "static box Work {{ read_a(m: MapBox): i64 {{ return m.get(\"a\") }} }}
             static box Main {{ main() {{ return 0 }} drive(h) {{ {body} }} }}"
        );
        let result = issue(&source).map(|package| {
            let mut context = crate::mir::builder::CompilationContext::new();
            package.prepare_install(&mut context).map(|_| ()).map_err(|(_, issue)| issue)
        });
        use super::NormalCallableSemanticPackageInstallIssueV1 as Issue;
        assert!(
            matches!(
                result,
                Ok(Err(Issue::MapLifecycleConsumerMissing | Issue::MapObligationDescribe(_)))
            ),
            "{source}: {result:?}"
        );
    }
}
