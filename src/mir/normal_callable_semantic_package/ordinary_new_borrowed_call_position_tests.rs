//! The call position never picks a different input road: a value-position call
//! finishes the same original static input cohort as its declaration asks.
use super::*;
use crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_fixture;

const CALLEE: &str = "static box Q { m(x) { local y = x return 2 } }";

fn package_of(
    body: &str,
) -> crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1 {
    issue_fixture(&format!(
        "{CALLEE} static box Main {{ main() {{ {body} return 0 }} }}"
    ))
}

#[test]
fn a_value_position_call_closes_the_original_static_input() {
    for body in [
        "print(Q.m(1))",
        "local a = 1 print(Q.m(a))",
        "print(Q.m(true))",
        "print(Q.m(null) + 1)",
    ] {
        let package = package_of(body);
        let ledger = &package.ordinary_new_claim_ledger;
        let source = ledger.ingress_for_test();
        let mut calls = 0;
        for row in source.source_incoming.entry_rows_v1() {
            let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) =
                &row.source
            else {
                panic!("static call: {body}");
            };
            assert!(ledger.is_static_expression_input_owner_v1(source, row.callee), "{body}");
            assert!(
                ledger
                    .checked_completed_static_expression_input_v1(original)
                    .unwrap()
                    .is_some(),
                "{body}"
            );
            calls += 1;
        }
        assert_eq!(calls, 1, "{body}");
    }
}

#[test]
fn a_literal_sibling_of_a_text_call_keeps_the_same_input_in_a_local() {
    package_of(r#"local a = Q.m(1) local b = Q.m("a")"#);
}
