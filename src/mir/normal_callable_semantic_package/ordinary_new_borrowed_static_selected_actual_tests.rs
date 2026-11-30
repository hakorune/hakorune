use super::*;

#[test]
fn selected_static_cohort_forwarded_actuals_reject_staged_candidate_drift() {
    let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
        "static box Size { norm(size) { if size <= 0 { return 1 } return size } run(size) { local n = me.norm(size) return 0 } } static box Layout { pass(size) { return Size.norm(size) } } static box Main { main() { return 0 } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let ingress = ledger
        .borrowed_formal_source
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap();
    let original = ingress
        .source_incoming
        .static_observations()
        .values()
        .filter_map(|row| row.as_ref().ok())
        .find(|row| row.target().name() == "norm" && row.current_owner_source().is_some())
        .unwrap();
    let cohort = ingress.static_incoming_cohort_v1(original).unwrap();
    assert_eq!(cohort.len(), 2);
    let rows = ingress.static_input_rows_v1(original.callee_owner()).unwrap();
    for source in &cohort {
        let fact = ingress.static_arguments
            .get(&(source.call_site().clone(), 0)).unwrap();
        let call = rows.iter().find(|row| &row.call == source.call_site()).unwrap();
        let staged = ledger.borrowed_formal_actuals[&call.call].as_ref().unwrap();
        let snapshot = staged.source_static_snapshot_v1().unwrap();
        let actuals = ledger.checked_static_expression_actuals_v1(ingress, call, snapshot).unwrap();
        let [witness] = actuals.as_slice() else { panic!("one borrowed input"); };
        assert_eq!(witness.ordinal, 0);
        assert_eq!(witness.site, source.argument_sites()[0]);
        assert_eq!(witness.formal, source.parameters()[0].binding);
        assert!(matches!(&witness.source,
            BorrowedFormalActualSourceV1::Forwarded { binding, formal }
                if *binding == fact.binding() && *formal == fact.formal()));
    }

    let sibling = cohort.iter().find(|row| row.qualified_scalar_result_v1().is_some()).unwrap();
    let call = rows.iter().find(|row| &row.call == sibling.call_site()).unwrap();
    let mut changed = ledger.borrowed_formal_actuals[&call.call].as_ref().unwrap()
        .source_static_snapshot_v1().unwrap().clone();
    let BorrowedCallActualEvidencePhaseV1::SourceStatic(identity) = &mut changed.phase else {
        panic!("original source phase");
    };
    identity.candidates[0].value = BorrowedCallActualValueV1::Bool(true);
    assert!(ledger.checked_static_expression_actuals_v1(ingress, call, &changed).is_err());
}
