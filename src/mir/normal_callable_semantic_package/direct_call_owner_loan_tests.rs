//! The per-owner call inventory is affine: one take per site, by its own owner,
//! and no residual row.
use super::brand_catalog_tests::issue_with_brand_catalog as issue;
use super::direct_call_loan::DirectCallLoanErrorV1;

/// Two local-bound static calls: `main` holds one loan with two rows.
fn two_row_main_loan() -> (
    super::direct_call_loan::DirectCallDispositionLoansV1,
    crate::mir::resolved_semantics::FunctionOwnerIdV1,
    crate::mir::resolved_semantics::SourceExprSiteV1,
) {
    let mut package = issue(
        "static box Main { main() { local a = me.h(1) local b = me.h(2) return 0 }
         h(value: i64): i64 { return value } }",
    )
    .expect("two local static calls");
    let completion = package.ordinary_new_claim_ledger.root_completion_for_test();
    let owner = completion.owner();
    let site = completion.cleanup().root_flow().unwrap().local_calls()[0]
        .site()
        .site()
        .clone();
    let loans = package.direct_call_loans.take().expect("owner loans");
    (loans, owner, site)
}

#[test]
fn a_call_row_is_taken_once_by_its_own_owner() {
    let (mut loans, owner, site) = two_row_main_loan();
    let other = crate::mir::resolved_semantics::FunctionOwnerIssuerV1::new_for_compilation()
        .unwrap()
        .issue()
        .unwrap();
    let loan = loans.get_mut(owner).expect("main loan");
    assert_eq!(
        loan.take_once(other, site.clone()).err(),
        Some(DirectCallLoanErrorV1::OwnerMismatch)
    );
    loan.take_once(owner, site.clone())
        .expect("the foreign take consumed nothing");
    assert_eq!(
        loan.take_once(owner, site).err(),
        Some(DirectCallLoanErrorV1::SiteAlreadyTaken)
    );
}

#[test]
fn a_residual_call_row_rejects_at_finish() {
    let (loans, ..) = two_row_main_loan();
    assert_eq!(loans.finish_empty(), Err(DirectCallLoanErrorV1::ResidualRows));
    let (mut loans, owner, site) = two_row_main_loan();
    loans
        .get_mut(owner)
        .unwrap()
        .take_once(owner, site)
        .expect("first row");
    assert_eq!(loans.finish_empty(), Err(DirectCallLoanErrorV1::ResidualRows));
}

#[test]
fn app_main_root_consumption_keeps_source_identity_and_is_one_shot() {
    use super::NormalCallableSemanticPackageInstallIssueV1 as Issue;
    use crate::mir::builder::{CanonicalSameModuleCallableKeyV1, CompilationContext};

    let package = issue("static box Main { main() { return 0 } }").unwrap();
    let mut context = CompilationContext::new();
    let installed = package.prepare_install(&mut context).unwrap().commit();
    let root = context
        .callable_declaration_catalog()
        .unwrap()
        .source_backed_app_main()
        .unwrap();
    let key = root.catalog_key().clone();
    let identity = root.parser_identity().clone();
    let mut port = installed.begin_lowering(&context).unwrap();
    let wrong_arity = CanonicalSameModuleCallableKeyV1::test_static_box_method("Main", "main", 1);
    assert!(matches!(
        port.with_app_main_root_lowering_input(&wrong_arity, &identity, |_, _| panic!(
            "foreign relation callback"
        )),
        Err(Issue::MainRootRelationMismatch)
    ));
    port.with_app_main_root_lowering_input(&key, &identity, |input, source| {
        assert_eq!(input.owner(), source.owner());
        assert!(source.identity().same_as(&identity));
    })
    .unwrap();
    assert!(matches!(
        port.with_app_main_root_lowering_input(&key, &identity, |_, _| ()),
        Err(Issue::MainRootAlreadyConsumed)
    ));
}
