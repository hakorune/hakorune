//! A declaration with no call keeps its borrowed formals; a lost census row is
//! never read as zero calls.
use super::*;
use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_fixture;

/// Whether the one-formal method of `text` owns its entry by declaration.
fn declaration_only(text: &str) -> (bool, FunctionOwnerIdV1) {
    let package = issue_fixture(text);
    let owner = package
        .parameter_contracts
        .iter()
        .find(|row| row.parameters.len() == 1)
        .expect("one-formal method")
        .owner;
    let ingress = package.ordinary_new_claim_ledger.ingress_for_test();
    (ingress.declaration_only_entry_v1(owner).unwrap(), owner)
}

#[test]
fn only_an_uncalled_static_method_of_an_app_owns_its_entry_by_declaration() {
    let main = "static box Main { main() { return 0 } }";
    let read = "m(x) { if x == 1 { return 1 } return 2 }";
    assert!(declaration_only(&format!("static box Q {{ {read} }} {main}")).0);
    for text in [
        format!("static box Q {{ {read} }} static box Main {{ main() {{ local r = Q.m(1) return 0 }} }}"),
        format!("static box Q {{ m(x) {{ local y = x if 1 == 2 {{ local r = Q.m(y) }} return 2 }} }} {main}"),
        format!("box Q {{ {read} }} {main}"),
        format!("static box Q {{ {read} }}"),
        format!("box P {{ v }} static box Q {{ m(x: P) {{ return 2 }} }} {main}"),
    ] {
        assert!(!declaration_only(&text).0, "{text}");
    }
}

#[test]
fn a_registered_owner_without_a_census_row_is_lost_rather_than_empty() {
    let (_, owner) = declaration_only(
        "static box Q { m(x) { return 2 } } static box Main { main() { return 0 } }",
    );
    let inventory = BorrowedIncomingInventoryV1 {
        owners: Default::default(),
        unsupported_static_spelling: Default::default(),
        unsupported_static_context: Default::default(),
        static_observations: Default::default(),
        observations: Vec::new(),
        revision: Default::default(),
        source_owners: std::collections::BTreeSet::from([owner]),
    };
    assert!(inventory.lost_source_census_v1(owner));
    assert!(!inventory.has_completed_empty_source_v1(owner));
}
