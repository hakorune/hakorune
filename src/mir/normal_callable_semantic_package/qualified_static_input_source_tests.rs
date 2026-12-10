//! One original index lends exact input contracts and a stable publication brand.
use super::*;
use crate::mir::callable_result_representation::{
    StaticCallResultPublicationTakeV1, VerifiedSameModuleCallableResultCatalogV1,
    VerifiedStaticCallResultPublicationOwnerV1,
};
use crate::mir::normal_callable_semantic_package::model::parameter_catalog_for_drift_test as mutable_catalog;
use crate::mir::normal_callable_semantic_package::qualified_static_call_claim::{
    caller_key_for_function, incoming_source::StaticIncomingSourceV1,
};
use crate::mir::source_call_target::{
    VerifiedStaticImportAliasViewV1, VerifiedWholeSourceStaticCallTargetInventoryV1,
};
use std::rc::Rc;

type Package =
    crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1;
const MAIN: &str = "static box Layout { class_id(p) { return 0 } }
    static box Main { main() { local k = Layout.class_id(7) return 0 } }";
const HEAP: &str = "static box Layout { need(p) { return p + 1 } }
    box Heap { lookup(size) { local k = Layout.need(size) return 0 } }
    static box Main { main() { local heap = new Heap() local k = heap.lookup(7) return 0 } }";

fn issue(text: &str) -> Package {
    crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
        text,
    )
    .expect("original source-issued package")
}

fn input_source(package: &Package, allow_main: bool) -> Result<Rc<StaticIncomingSourceV1>, String> {
    let main = borrow_app_main_source_v1(
        package.batch(),
        package.catalog.catalog().source_backed_app_main(),
    )
    .expect("original Main identity");
    for declaration in package.batch().declarations() {
        let answer = package
            .batch()
            .with_lowering_input(declaration.batch_slot(), |input| {
                let Some((site, call)) = input.function().method_calls().find(|(_, call)| {
                    call.receiver() == ResolvedMethodCallReceiverSourceV1::QualifiedUnbound
                }) else {
                    return None;
                };
                let contract = package
                    .parameter_contracts
                    .iter()
                    .find(|row| row.owner == input.owner());
                let main = main
                    .as_ref()
                    .filter(|main| contract.is_some_and(|row| main.matches_contract(row)));
                let caller = caller_key_for_function(
                    &package.selected,
                    declaration.batch_slot(),
                    main.is_some(),
                    main.map(|main| main.catalog_key()),
                );
                let caller = caller.expect("key from original selected row or Main loan");
                let site = OwnedExprSiteV1::new(input.owner(), site.clone());
                Some(
                    package
                        .source_static_claims_for_test
                        .incoming_source(
                            &caller,
                            &site,
                            call,
                            &package.selected,
                            &package.parameter_contracts,
                            None,
                            main.filter(|_| allow_main),
                        )
                        .and_then(|loan| {
                            loan.ok_or_else(|| "original source absent".to_owned())?
                                .retain(input)
                        }),
                )
            })
            .unwrap();
        if let Some(answer) = answer {
            return answer;
        }
    }
    panic!("qualified source call");
}

fn publications(package: &Package) -> VerifiedStaticCallResultPublicationOwnerV1 {
    let declarations = package.catalog.catalog();
    let imports = VerifiedStaticImportAliasViewV1::seal(declarations, []).unwrap();
    let targets = VerifiedWholeSourceStaticCallTargetInventoryV1::verify(declarations, &imports)
        .unwrap()
        .into_targets();
    let results =
        VerifiedSameModuleCallableResultCatalogV1::verify(declarations, &targets).unwrap();
    let source = input_source(package, false).unwrap();
    assert!(
        results
            .call_result(source.caller(), source.call_site().site())
            .is_none(),
        "exercise original exact requirement, not the general result path"
    );
    VerifiedStaticCallResultPublicationOwnerV1::issue(declarations, &targets, &results).unwrap()
}

#[test]
fn qualified_static_input_source_keeps_unselected_main_and_opaque_full_formal() {
    let package = issue(MAIN);
    let source = input_source(&package, true).unwrap();
    let main = borrow_app_main_source_v1(
        package.batch(),
        package.catalog.catalog().source_backed_app_main(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(source.caller(), main.catalog_key());
    let caller = package.parameter_contracts.iter().find(|row| main.matches_contract(row)).unwrap();
    for view in [main.caller_source_ref_v1(), package.ordinary_new_claim_ledger.app_main_caller_source_ref_v1().unwrap()] {
        assert_eq!(view.checked_caller_key(package.batch(), &package.parameter_contracts,
            caller.owner, caller.batch_slot).unwrap(), main.catalog_key());
        assert!(view.checked_caller_key(package.batch(), &package.parameter_contracts,
            caller.owner, u32::MAX).unwrap_err().contains("app-main-identity"));
        let mut changed = mutable_catalog(&package.parameter_contracts);
        changed.iter_mut().find(|row| row.owner == caller.owner).unwrap().mode =
            crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod;
        let changed = changed.into_iter().collect();
        assert!(view.checked_caller_key(package.batch(), &changed, caller.owner, caller.batch_slot)
            .unwrap_err().contains("app-main-contract"));
    }
    assert!(package
        .selected
        .batch_slot(&SelectedNormalCallableKeyV1::Cataloged(
            main.catalog_key().clone()
        ))
        .is_none());
    assert_eq!(source.target().owner(), "Layout");
    assert_eq!(source.target().name(), "class_id");
    assert_eq!(source.parameters().len(), 1);
    assert_eq!(source.parameters()[0].ordinal, 0);
    assert_eq!(
        source.parameters()[0].binding.owner(),
        source.callee_owner()
    );
    assert_eq!(
        source.parameters()[0].kind,
        crate::mir::callable_parameter_contract::CallableParameterContractKindV1::OpaqueHandle
    );
    assert!(source.required_i64_arguments().is_empty());
    assert!(input_source(&package, false)
        .unwrap_err()
        .contains("incoming-source-identity"));
    use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1 as ResultKind;
    for (body, arity, kind) in [("return \"text\"", 1, 0), ("return true", 1, 1), ("return null", 1, 2), ("return \"text\"", 0, 0)] {
        let (parameters, actuals) = if arity == 1 { ("p", "7") } else { ("", "") };
        let text = format!("static box Layout {{ class_id({parameters}) {{ {body} }} }} static box Main {{ main() {{ local k = Layout.class_id({actuals}) return 0 }} }}");
        let package = issue(&text);
        let source = input_source(&package, true).unwrap();
        match kind {
            0 => assert_eq!(source.source_result(), &ResultKind::ExactString),
            1 => assert_eq!(source.source_result(), &ResultKind::ExactBool { required_i64_arguments: Box::new([]) }),
            _ => assert!(matches!(source.source_result(), ResultKind::Unavailable(_))),
        }
        // R12: the qualified scalar lane names the callee's result kind; only the Bool row is scalar here.
        assert_eq!(
            source.qualified_scalar_result_v1(),
            (kind == 1).then_some(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Bool)
        );
        assert_eq!(source.require_qualified_scalar_source_v1().is_ok(), kind == 1);
        assert!(!source.is_zeroarg_i64_v1(), "zero arguments cannot change the result class");
        assert!(!source.is_current_owner_i64_source_v1());
        assert_eq!(source.argument_sites().len(), arity);
        let main = borrow_app_main_source_v1(package.batch(), package.catalog.catalog().source_backed_app_main()).unwrap().unwrap();
        package.batch().with_lowering_input(main.batch_slot(), |input| {
            let canonical = input.function().method_call_source_v1(source.call_site().site()).unwrap();
            assert!(std::sync::Arc::ptr_eq(source.method_source(), canonical));
        }).unwrap();
        // Participation belongs to the SAME solver, including a genuine Main
        // row when it exists. Do not infer presence/absence from caller spelling.
        let catalog_row = package.source_static_claims_for_test.call_result_source(source.caller(), source.call_site().site());
        match (source.call_result_evidence(), catalog_row) {
            (Some(retained), Some(original)) => assert!(std::ptr::eq(retained, original)),
            (None, None) => {},
            _ => panic!("source must preserve the exact original call-result membership"),
        }
    }
    let foreign = issue(MAIN);
    let foreign_view = borrow_app_main_source_v1(foreign.batch(),
        foreign.catalog.catalog().source_backed_app_main()).unwrap().unwrap();
    assert!(foreign_view.caller_source_ref_v1().checked_caller_key(package.batch(),
        &package.parameter_contracts, caller.owner, caller.batch_slot)
        .unwrap_err().contains("app-main-identity"));
    let foreign_main = borrow_app_main_source_v1(
        package.batch(),
        foreign.catalog.catalog().source_backed_app_main(),
    );
    assert!(matches!(
        foreign_main,
        Err(OrdinaryNewCoSealIssueV1::AppMainIdentityMissing)
    ));
}

#[test]
fn qualified_static_input_source_matches_real_publication_after_catalog_move() {
    let package = issue(HEAP);
    let source = input_source(&package, false).unwrap();
    assert_eq!(source.caller().owner(), "Heap");
    assert_eq!(source.required_i64_arguments(), &[0]);
    let mut owner = publications(&package);
    let StaticCallResultPublicationTakeV1::Selected(handoff) = owner
        .take_for_source(
            package.catalog.catalog(),
            source.caller(),
            source.call_site().site(),
        )
        .unwrap()
    else {
        panic!("selected");
    };
    assert!(source.corroborates_publication_handoff(&handoff));
    assert!(owner
        .take_for_source(
            package.catalog.catalog(),
            source.caller(),
            source.call_site().site()
        )
        .is_err());
    let original_address = package.catalog.catalog() as *const _ as usize;
    let moved = Box::new(package);
    assert_ne!(
        original_address,
        moved.catalog.catalog() as *const _ as usize
    );
    let mut owner = publications(&moved);
    let StaticCallResultPublicationTakeV1::Selected(handoff) = owner
        .take_for_source(
            moved.catalog.catalog(),
            source.caller(),
            source.call_site().site(),
        )
        .unwrap()
    else {
        panic!("selected moved");
    };
    assert!(source.corroborates_publication_handoff(&handoff));
    let foreign = issue(HEAP);
    let mut owner = publications(&foreign);
    let StaticCallResultPublicationTakeV1::Selected(handoff) = owner
        .take_for_source(
            foreign.catalog.catalog(),
            source.caller(),
            source.call_site().site(),
        )
        .unwrap()
    else {
        panic!("foreign selected");
    };
    assert!(!source.corroborates_publication_handoff(&handoff));
}

#[test]
fn current_owner_loop_handoff_matches_only_its_original_catalog() {
    let text = "static box Size { norm(size) { if size <= 0 { return 1 } return size } run(size) { local n = me.norm(size) return 0 } } static box Main { main() { return 0 } }";
    let package = issue(text);
    let source = package
        .ordinary_new_claim_ledger
        .borrowed_formal_source
        .as_ref()
        .unwrap()
        .as_ref()
        .unwrap()
        .source_incoming
        .static_observations()
        .values()
        .filter_map(|row| row.as_ref().ok())
        .find(|row| row.target().name() == "norm" && row.current_owner_source().is_some())
        .unwrap();
    let declarations = package.declaration_catalog();
    let aliases = VerifiedStaticImportAliasViewV1::seal(declarations, []).unwrap();
    let targets = VerifiedWholeSourceStaticCallTargetInventoryV1::verify(declarations, &aliases)
        .unwrap()
        .into_targets();
    let results =
        VerifiedSameModuleCallableResultCatalogV1::verify(declarations, &targets).unwrap();
    let owner = VerifiedStaticCallResultPublicationOwnerV1::issue(declarations, &targets, &results)
        .unwrap();
    let handoff = owner
        .selected_handoff_for_source(source.caller(), source.call_site().site())
        .unwrap();
    assert!(!source.corroborates_publication_handoff(handoff));
    assert!(source.matches_publication_handoff_identity(handoff));

    let foreign = issue(text);
    let foreign_declarations = foreign.declaration_catalog();
    let foreign_aliases = VerifiedStaticImportAliasViewV1::seal(foreign_declarations, []).unwrap();
    let foreign_targets = VerifiedWholeSourceStaticCallTargetInventoryV1::verify(
        foreign_declarations,
        &foreign_aliases,
    )
    .unwrap()
    .into_targets();
    let foreign_results =
        VerifiedSameModuleCallableResultCatalogV1::verify(foreign_declarations, &foreign_targets)
            .unwrap();
    let foreign_owner = VerifiedStaticCallResultPublicationOwnerV1::issue(
        foreign_declarations,
        &foreign_targets,
        &foreign_results,
    )
    .unwrap();
    let foreign_handoff = foreign_owner
        .selected_handoff_for_source(source.caller(), source.call_site().site())
        .unwrap();
    assert!(!source.matches_publication_handoff_identity(foreign_handoff));
}

#[test]
fn qualified_static_input_source_rejects_missing_duplicate_slot_and_ordinal_contracts() {
    for drift in 0..7 {
        let mut package = issue(HEAP);
        let source = input_source(&package, false).unwrap();
        let mut contracts = mutable_catalog(&package.parameter_contracts);
        let owner = if drift >= 5 {
            source.call_site().owner()
        } else {
            source.callee_owner()
        };
        let index = contracts.iter().position(|row| row.owner == owner).unwrap();
        let caller_binding = contracts
            .iter()
            .find(|row| row.owner == source.call_site().owner())
            .unwrap()
            .parameters[0]
            .binding;
        match drift {
            0 | 5 => {
                contracts.remove(index);
            }
            1 | 6 => {
                let row = &contracts[index];
                let duplicate = OwnedCallableParameterContractDeclarationV1 {
                    batch_slot: row.batch_slot, owner: row.owner, mode: row.mode,
                    parameters: row.parameters.iter().map(|formal|
                        crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractV1 {
                            ordinal: formal.ordinal, binding: formal.binding, kind: formal.kind.clone(),
                            nullable_object: formal.nullable_object,
                            demand: formal.demand,
                        }).collect(),
                };
                contracts.push(duplicate);
            }
            2 => contracts[index].batch_slot += 100,
            3 => contracts[index].parameters[0].ordinal += 1,
            _ => contracts[index].parameters[0].binding = caller_binding,
        }
        package.parameter_contracts = std::rc::Rc::new(contracts.into_iter().collect());
        assert!(
            input_source(&package, false)
                .unwrap_err()
                .contains("incoming-source-identity"),
            "drift={drift}"
        );
    }
}

#[test]
fn qualified_static_input_source_rejects_foreign_owner_and_absent_caller_or_site() {
    let package = issue(HEAP);
    let source = input_source(&package, false).unwrap();
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.owner() == source.call_site().owner())
        .unwrap();
    package
        .batch()
        .with_lowering_input(declaration.batch_slot(), |input| {
            let (_, call) = input
                .function()
                .method_calls()
                .find(|(site, _)| *site == source.call_site().site())
                .unwrap();
            let index = &package.source_static_claims_for_test;
            let foreign =
                OwnedExprSiteV1::new(source.callee_owner(), source.call_site().site().clone());
            assert!(index
                .incoming_source(
                    source.caller(),
                    &foreign,
                    call,
                    &package.selected,
                    &package.parameter_contracts,
                    None,
                    None
                )
                .is_err());
            let absent_site =
                OwnedExprSiteV1::new(input.owner(), source.argument_sites()[0].clone());
            assert!(index
                .incoming_source(
                    source.caller(),
                    &absent_site,
                    call,
                    &package.selected,
                    &package.parameter_contracts,
                    None,
                    None
                )
                .unwrap()
                .is_none());
            assert!(index
                .incoming_source(
                    source.target(),
                    source.call_site(),
                    call,
                    &package.selected,
                    &package.parameter_contracts,
                    None,
                    None
                )
                .unwrap()
                .is_none());
            let original = index
                .incoming_source(
                    source.caller(),
                    source.call_site(),
                    call,
                    &package.selected,
                    &package.parameter_contracts,
                    None,
                    None,
                )
                .unwrap()
                .unwrap();
            assert!(original.corroborates_retained(&source));
            assert!(std::sync::Arc::ptr_eq(source.method_source(), input.function().method_call_source_v1(call.site()).unwrap()));
            let mut issued = crate::mir::resolved_semantics::issue_resolved_method_call_sources_v1(
                input.body_shape().unwrap(),
                input.function().expression_source().value_flow().map(std::sync::Arc::as_ref),
            ).unwrap();
            let reissued = issued.remove(call.site()).unwrap();
            assert_eq!(&reissued, call);
            let reissued_loan = index.incoming_source(source.caller(), source.call_site(), &reissued,
                &package.selected, &package.parameter_contracts, None, None).unwrap().unwrap();
            assert!(!reissued_loan.corroborates_retained(&source), "equal-content reissue is not original source");
            assert!(reissued_loan.retain(input).unwrap_err().contains("original-method-source"));

            let foreign_package = issue(HEAP);
            let foreign_source = input_source(&foreign_package, false).unwrap();
            assert!(!original.corroborates_retained(&foreign_source));
        })
        .unwrap();
}

#[test]
fn main_argument_source_retains_original_policy_and_refuses_foreign_or_changed_declarations() {
    fn copied(source: &MainArgumentsSourceV1) -> MainArgumentsSourceV1 {
        MainArgumentsSourceV1 {
            identity: source.identity.clone(), key: source.key.clone(), brand: source.brand.clone(),
            owner: source.owner, batch_slot: source.batch_slot,
            parameters: source.parameters.iter().map(|row| MainArgumentParameterV1 {
                ordinal: row.ordinal, binding: row.binding, name: row.name.clone(), kind: row.kind,
            }).collect(),
        }
    }
    for (parameters, resource) in [("", None), ("args", Some(0)), ("other, args", Some(1))] {
        let text = format!("static box Main {{ main({parameters}) {{ return 0 }} }}");
        let package = issue(&text);
        let main = borrow_app_main_source_v1(package.batch(), package.catalog.catalog().source_backed_app_main())
            .unwrap().unwrap();
        let source = main.arguments_source_v1(package.batch(), &package.parameter_contracts).unwrap();
        assert_eq!(source.resource_ordinal(), resource);
        assert_eq!(source.requires_lifecycle(), resource.is_some());
        assert!(source.matches_catalog_v1(package.catalog.catalog().source_backed_app_main().unwrap()));
        let foreign = issue(&text);
        assert!(!source.matches_catalog_v1(foreign.catalog.catalog().source_backed_app_main().unwrap()));
        assert!(source.require_original_v1(foreign.batch(), &foreign.parameter_contracts).is_err());
        let mut foreign_brand = copied(&source);
        foreign_brand.brand = foreign.catalog.catalog().source_backed_app_main().unwrap().catalog_brand().clone();
        assert!(!foreign_brand.matches_catalog_v1(package.catalog.catalog().source_backed_app_main().unwrap()),
            "same identity/key cannot substitute catalog brand");
        package.batch().with_lowering_input(main.batch_slot(), |input| {
            let retained = package.ordinary_new_claim_ledger.main_arguments_source_v1(input, main.source.parser_identity()).unwrap();
            let again = package.ordinary_new_claim_ledger.main_arguments_source_v1(input, main.source.parser_identity()).unwrap();
            assert!(Rc::ptr_eq(&retained, &again), "one retained source policy");
        }).unwrap();
        for mutation in 0..8 {
            if source.parameters.is_empty() && mutation >= 3 { continue; }
            let mut changed = copied(&source);
            match mutation {
                0 => changed.identity = foreign.catalog.catalog().source_backed_app_main().unwrap().parser_identity().clone(),
                1 => changed.batch_slot = u32::MAX,
                2 => changed.owner = foreign.batch().declarations().next().unwrap().owner(),
                3 => changed.parameters[0].ordinal = u32::MAX,
                4 => changed.parameters[0].binding = foreign.parameter_contracts[0].parameters[0].binding,
                5 => changed.parameters[0].name.push_str("_drift"),
                6 => changed.parameters = Box::new([]),
                7 => changed.parameters.reverse(),
                _ => unreachable!(),
            }
            // A singleton reversal is identical, so it is not a negative case.
            if mutation == 7 && source.parameters.len() < 2 { continue; }
            assert!(changed.require_original_v1(package.batch(), &package.parameter_contracts).is_err(),
                "mutation {mutation}, parameters {parameters}");
        }
    }
    let (_, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(
        "static box Main { main(args) { return 0 } }");
    let source = ledger.main_arguments_source.as_ref().unwrap();
    let emission_slot = ledger.main_arguments.borrow();
    let emission = emission_slot.as_ref().unwrap();
    assert!(emission.corroborates_source(emission.owner(), source));
    assert!(!emission.corroborates_source(emission.owner(), &Rc::new(copied(source))),
        "same contents cannot replace the retained source Rc");

}
