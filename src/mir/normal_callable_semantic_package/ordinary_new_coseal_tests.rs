use super::*;
use crate::mir::resolved_semantics::{
    FunctionOwnerIssuerV1, SourceNodeSiteV1, SourcePathSegmentV1,
};

fn test_site() -> OwnedExprSiteV1 {
    let mut issuer = FunctionOwnerIssuerV1::new_for_compilation().expect("owner issuer");
    let owner = issuer.issue().expect("owner");
    OwnedExprSiteV1::new(
        owner,
        SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
            SourcePathSegmentV1::Initializer(0),
        ])),
    )
}

fn claim(site: OwnedExprSiteV1, arity: usize) -> OrdinaryNewAdmissionClaimV1 {
    let package =
        super::super::brand_catalog_tests::issue_with_brand_catalog("box Page {}").unwrap();
    let box_source = package
        .batch()
        .ordinary_box_coverage()
        .row_for("Page")
        .unwrap()
        .unwrap()
        .clone();
    let construction = package
        .instance_constructors
        .construction_for(&box_source, 0)
        .unwrap()
        .clone();
    let (object, destruction) = package
        .instance_constructors
        .destruction_for(&box_source)
        .unwrap();
    let destination = BindingRefV1::new(site.owner(), hakorune_mir_core::BindingId::new(0));
    let declaration = SourceBindingSiteV1::Local {
        statement: crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(
            crate::mir::resolved_semantics::SourceNodeSiteV1::from_segments(vec![
                SourcePathSegmentV1::Body(0),
            ]),
        ),
        ordinal: 0,
    };
    let argument_rows = Err(SelectedNewArgumentUnavailableV1::SourceMismatch {
        new_site: site.clone(),
    });
    let construction_source = package
        .instance_constructors
        .construction_source_for(&box_source, 0)
        .unwrap()
        .clone();
    OrdinaryNewAdmissionClaimV1 {
        core: OrdinaryNewClaimCoreV1 {
            allocation_execution: None,
            site,
            box_source,
            class: "Page".into(),
            arity,
            constructor: OrdinaryNewConstructorDispositionV1::NoBirthZero,
            original: Rc::new(NewClaimOriginalV1 { argument_rows, construction }),
            construction_source,
            object,
            destruction,
            children: None,
        },
        destination,
        declaration,
        home_prefix: Err(HomePrefixUnavailableV1::SourceMismatch),
    }
}

#[test]
fn exact_claim_is_consumed_once() {
    let site = test_site();
    let ledger = OrdinaryNewClaimLedgerV1::issue(
        vec![claim(site.clone(), 0)].into_boxed_slice(),
        Box::new([]),
        vec!["Page".into()].into_boxed_slice(), Default::default(),
    );

    let taken = ledger
        .try_take(&site, "Page", 0)
        .expect("exact claim should be available")
        .expect("ordinary class should return a claim");
    assert_eq!(taken.core().class(), "Page");
    assert_eq!(taken.core().arity(), 0);
    assert_eq!(
        ledger
            .local_commits
            .borrow()
            .get(&site)
            .unwrap()
            .construction(),
        taken.core().construction()
    );
    assert!(taken
        .core().construction()
        .as_ref()
        .unwrap()
        .reclaims_unpublished_outer_storage());
    assert!(!ledger.is_empty(), "target take is not local completion");
    assert!(
        ledger.prepare_new_emission(&taken).unwrap().is_err(),
        "unavailable prefix stays fenced"
    );
    let SourceBindingSiteV1::Local { statement, ordinal } = &taken.declaration else {
        panic!("local claim");
    };
    ledger
        .complete_new_expression(&site, "Page", crate::mir::ValueId(0))
        .unwrap();
    assert!(!ledger.is_empty(), "whole New is not local installation");
    ledger
        .complete_local_installation(
            site.owner(),
            statement.node(),
            &[(
                taken.destination,
                *ordinal,
                crate::mir::ValueId(0),
                crate::mir::ValueId(1),
            )],
        )
        .unwrap();
    assert!(
        ledger.is_empty(),
        "ValueId zero is a valid completed initializer"
    );
    assert_eq!(
        ledger.try_take(&site, "Page", 0),
        Err(OrdinaryNewClaimTakeErrorV1::Unavailable)
    );
    use crate::mir::function::{RootOrdinaryNewObservation as O, RootOrdinaryNewUnavailable as U};
    let physical = crate::mir::test_support::function(
        "observation_only".into(),
        vec![],
        crate::mir::MirType::Void,
        crate::mir::EffectMask::CONTROL,
        crate::mir::BasicBlockId::new(0),
    );
    ledger.register_new_root(site.owner()).unwrap();
    assert_eq!(
        ledger.validate_finalized_new_root(&physical).unwrap(),
        O::Unavailable(U::CompletionMissing)
    );
    let mut ledger = ledger;
    ledger.root_completion = Some(Err(crate::mir::resolved_control_flow::FunctionCompletionVerificationErrorV1::BodyLengthOverflow));
    *ledger.root_validation.borrow_mut() = local_commit::RootNewValidation::Pending(site.owner());
    assert_eq!(
        ledger.validate_finalized_new_root(&physical).unwrap(),
        O::Unavailable(U::CompletionRejected)
    );
    let empty = OrdinaryNewClaimLedgerV1::issue(Box::new([]), Box::new([]), Box::new([]), Default::default());
    assert_eq!(
        empty.validate_finalized_new_root(&physical).unwrap(),
        O::NotIssued
    );
    empty.register_new_root(site.owner()).unwrap();
    assert_eq!(
        empty.validate_finalized_new_root(&physical).unwrap(),
        O::NoSelectedLocalNew
    );
}

#[test]
fn pending_construction_retains_constructor_identity_after_target_take() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Page { value: i64\nbirth(value) { me.value = value } }
         static box Main { main() { local page = new Page(7)\nreturn 0 } }",
    )
    .unwrap();
    let claims = package.ordinary_new_claim_ledger.pending_claims_for_test();
    assert_eq!(claims.len(), 1);
    let claim = claims.values().next().unwrap();
    let site = claim.core().site().clone();
    let expected = claim
        .core().construction()
        .as_ref()
        .unwrap()
        .constructor()
        .unwrap()
        .clone();
    drop(claims);
    let ledger = package.ordinary_new_claim_ledger;
    drop(
        ledger
            .try_take(&site, "Page", 1)
            .unwrap()
            .unwrap()
            .into_core().constructor(),
    );
    let rows = ledger.local_commits.borrow();
    let plan = rows.get(&site).unwrap().construction().as_ref().unwrap();
    assert_eq!(plan.constructor(), Some(&expected));
    assert_eq!(plan.stores().len(), 1);
}

#[test]
fn take_moves_the_row_from_unacquired_to_its_commit() {
    let (site, ledger) = ordinary_page_claim_at_test_site();
    assert!(ledger.unacquired_new.has_local_v1(&site));
    assert!(ledger.unacquired_new.has_owner_v1(site.owner()));
    assert_eq!(
        ledger.try_take(&site, "Page", 1),
        Err(OrdinaryNewClaimTakeErrorV1::Mismatch)
    );
    assert!(ledger.unacquired_new.has_local_v1(&site), "a refused take keeps the row");
    assert!(ledger.local_commits.borrow().get(&site).is_none());
    assert!(ledger.try_take(&site, "Page", 0).unwrap().is_some());
    assert!(!ledger.unacquired_new.has_local_v1(&site));
    assert!(!ledger.unacquired_new.has_owner_v1(site.owner()));
    assert!(ledger.has_local_new_commit_v1(&site), "its commit follows it");
    assert_eq!(
        ledger.try_take(&site, "Page", 0),
        Err(OrdinaryNewClaimTakeErrorV1::Unavailable)
    );
}

fn ordinary_page_claim_at_test_site() -> (OwnedExprSiteV1, OrdinaryNewClaimLedgerV1) {
    let site = test_site();
    let ledger = OrdinaryNewClaimLedgerV1::issue(
        vec![claim(site.clone(), 0)].into_boxed_slice(),
        Box::new([]),
        vec!["Page".into()].into_boxed_slice(),
        Default::default(),
    );

    (site, ledger)
}
#[test]
fn nonordinary_class_does_not_consume_claim() {
    let (site, ledger) = ordinary_page_claim_at_test_site();
    assert_eq!(ledger.try_take(&site, "Plugin", 0), Ok(None));
    assert!(!ledger.is_empty());
    assert!(ledger.try_take(&site, "Page", 0).unwrap().is_some());
    assert!(!ledger.is_empty(), "target take is not local completion");
}

#[test]
fn mismatched_shape_preserves_claim_for_the_correct_consumer() {
    let (site, ledger) = ordinary_page_claim_at_test_site();
    assert_eq!(
        ledger.try_take(&site, "Page", 1),
        Err(OrdinaryNewClaimTakeErrorV1::Mismatch)
    );
    assert!(!ledger.is_empty());
    assert!(ledger.try_take(&site, "Page", 0).unwrap().is_some());
    assert!(!ledger.is_empty(), "target take is not local completion");
}

#[test]
fn ordinary_new_recipe_preserves_exact_birth_source() {
    let source_id = crate::parser::ConstructorSourceIdV1::test_new(7);
    let abi = InstanceConstructorAbiV1::issue(2).expect("constructor ABI");
    let target = CanonicalSameModuleCallableKeyV1::birth_constructor("Page", 2);
    let recipe = VerifiedOrdinaryNewBirthRecipeV1 {
        source_id: source_id.clone(),
        target: target.clone(),
        effect: DeclaredInstanceCallSemanticEffectV1::OpaqueObservable,
        abi,
    };
    let OrdinaryNewConstructorDispositionV1::Birth(recipe) =
        OrdinaryNewConstructorDispositionV1::Birth(recipe)
    else {
        unreachable!()
    };
    assert!(recipe.source_id().same_as(&source_id));
    assert_eq!(recipe.abi(), abi);
    assert_eq!(
        recipe.effect,
        DeclaredInstanceCallSemanticEffectV1::OpaqueObservable
    );
    assert_eq!(
        recipe.physical_effect_mask(),
        crate::mir::canonical_direct_call::materialize_direct_call_effect_v1(
            crate::mir::canonical_direct_call_contract::VerifiedDirectCallEffectV1::ConservativeBarrier,
        ),
        "physical barrier bit policy must not drift; target issuers remain separate"
    );
    assert_eq!(recipe.target(), target);
}

#[test]
fn ordinary_new_recipe_target_is_selected_before_consumption() {
    let source_id = crate::parser::ConstructorSourceIdV1::test_new(8);
    let abi = InstanceConstructorAbiV1::issue(1).expect("constructor ABI");
    let target = CanonicalSameModuleCallableKeyV1::birth_constructor("Pair", 1);
    let recipe = VerifiedOrdinaryNewBirthRecipeV1 {
        source_id,
        target: target.clone(),
        effect: DeclaredInstanceCallSemanticEffectV1::OpaqueObservable,
        abi,
    };

    assert_eq!(&recipe.target, &target);
    assert_eq!(recipe.target(), target);
}

#[test]
fn ordinary_new_constructor_disposition_accepts_zero_arity_without_birth() {
    let site = test_site();
    let disposition = no_birth_constructor_disposition(&site, "Page", 0)
        .expect("zero-arity allocation may omit birth");
    assert!(matches!(
        disposition,
        OrdinaryNewConstructorDispositionV1::NoBirthZero
    ));
}

#[test]
fn ordinary_new_constructor_disposition_rejects_nonzero_without_birth() {
    let site = test_site();
    let error = no_birth_constructor_disposition(&site, "Page", 1)
        .expect_err("nonzero allocation requires an exact birth row");
    assert!(matches!(
        error,
        OrdinaryNewCoSealIssueV1::BirthConstructorMissing {
            class,
            arity: 1,
            ..
        } if class.as_ref() == "Page"
    ));
}

#[test]
fn ordinary_new_local_commit_rejects_drift_without_consuming_pending_installation() {
    use crate::mir::ValueId;
    let site = test_site();
    let claim = claim(site.clone(), 0);
    let destination = claim.destination;
    let SourceBindingSiteV1::Local { statement, ordinal } = claim.declaration.clone() else {
        panic!("local claim");
    };
    let ledger = OrdinaryNewClaimLedgerV1::issue(
        vec![claim].into_boxed_slice(),
        Box::new([]),
        vec!["Page".into(), "Other".into()].into_boxed_slice(), Default::default(),
    );
    let good = (destination, ordinal, ValueId(8), ValueId(9));
    assert!(ledger
        .complete_local_installation(site.owner(), statement.node(), &[good])
        .unwrap_err()
        .contains("local-before-target-take"));
    assert!(ledger
        .complete_new_expression(&site, "Page", ValueId(8))
        .unwrap_err()
        .contains("expression-without-target-take"));
    let taken = ledger.try_take(&site, "Page", 0).unwrap().unwrap();
    assert!(ledger
        .complete_new_expression(&site, "Page", ValueId(8))
        .unwrap_err()
        .contains("expression-before-emission"));
    assert!(ledger.prepare_new_emission(&taken).unwrap().is_err());
    assert!(ledger
        .complete_new_expression(&site, "Other", ValueId(8))
        .unwrap_err()
        .contains("expression-parent-mismatch"));
    assert!(ledger
        .complete_local_installation(site.owner(), statement.node(), &[good])
        .unwrap_err()
        .contains("local-initializer-mismatch"));
    ledger
        .complete_new_expression(&site, "Page", ValueId(8))
        .unwrap();
    assert!(ledger
        .complete_new_expression(&site, "Page", ValueId(8))
        .unwrap_err()
        .contains("duplicate-expression-completion"));
    for bad in [
        (destination, ordinal + 1, ValueId(8), ValueId(9)),
        (
            BindingRefV1::new(site.owner(), hakorune_mir_core::BindingId::new(1)),
            ordinal,
            ValueId(8),
            ValueId(9),
        ),
        (destination, ordinal, ValueId(7), ValueId(9)),
        (destination, ordinal, ValueId(8), ValueId(8)),
    ] {
        assert!(ledger
            .complete_local_installation(site.owner(), statement.node(), &[bad])
            .is_err());
        assert!(!ledger.is_empty());
    }
    let foreign = test_site().owner();
    assert!(ledger
        .complete_local_installation(foreign, statement.node(), &[good])
        .unwrap_err()
        .contains("foreign-or-duplicate-local"));
    assert!(ledger
        .complete_local_installation(site.owner(), statement.node(), &[good, good])
        .unwrap_err()
        .contains("foreign-or-duplicate-local"));
    let wrong_statement = SourceNodeSiteV1::from_segments(vec![SourcePathSegmentV1::Body(1)]);
    ledger
        .complete_local_installation(site.owner(), &wrong_statement, &[good])
        .unwrap();
    assert!(
        !ledger.is_empty(),
        "unrelated local cannot discharge selected obligation"
    );
    ledger
        .complete_local_installation(site.owner(), statement.node(), &[good])
        .unwrap();
    assert!(ledger.is_empty());
    assert!(ledger
        .complete_local_installation(site.owner(), statement.node(), &[good])
        .unwrap_err()
        .contains("duplicate-local-installation"));
}

#[test]
fn local_batch_rejection_does_not_install_an_earlier_row() {
    use crate::mir::ValueId;
    let first_site = test_site();
    let second_site = OwnedExprSiteV1::new(
        first_site.owner(),
        SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(0),
            SourcePathSegmentV1::Initializer(1),
        ])),
    );
    let first = claim(first_site.clone(), 0);
    let mut second = claim(second_site.clone(), 0);
    second.destination =
        BindingRefV1::new(first_site.owner(), hakorune_mir_core::BindingId::new(1));
    let SourceBindingSiteV1::Local { ordinal, .. } = &mut second.declaration else {
        unreachable!()
    };
    *ordinal = 1;
    let SourceBindingSiteV1::Local { statement, .. } = first.declaration.clone() else {
        unreachable!()
    };
    let completed = [
        (first.destination, 0, ValueId(8), ValueId(9)),
        (second.destination, 1, ValueId(10), ValueId(11)),
    ];
    let ledger = OrdinaryNewClaimLedgerV1::issue(
        vec![first, second].into_boxed_slice(),
        Box::new([]),
        vec!["Page".into()].into_boxed_slice(), Default::default(),
    );
    for (site, value) in [(&first_site, ValueId(8)), (&second_site, ValueId(10))] {
        let taken = ledger.try_take(site, "Page", 0).unwrap().unwrap();
        assert!(ledger.prepare_new_emission(&taken).unwrap().is_err());
        ledger.complete_new_expression(site, "Page", value).unwrap();
    }
    let mut bad = completed;
    bad[1].2 = ValueId(99);
    assert!(ledger
        .complete_local_installation(first_site.owner(), statement.node(), &bad)
        .is_err());
    assert!(ledger
        .local_commits
        .borrow()
        .values()
        .all(|row| !row.is_complete()));
    ledger
        .complete_local_installation(first_site.owner(), statement.node(), &completed)
        .unwrap();
    assert!(
        ledger.is_empty(),
        "retained unavailable consumption still completes"
    );
}

#[test]
fn installed_home_precedes_checked_and_failed_validation_preserves_progress() {
    let fixture = super::super::ordinary_new_emission_validation_tests::fixture();
    let ledger = &fixture.ledger;
    {
        let rows = ledger.local_commits.borrow();
        let home = local_commit::installed_home(&rows, fixture.binding).unwrap();
        assert!(!home.is_complete(), "installed does not imply checked");
    }
    let mut bad = fixture.function.clone();
    for block in bad.blocks.values_mut() {
        block
            .instructions
            .retain(|instruction| !matches!(instruction, crate::mir::MirInstruction::Copy { .. }));
    }
    assert!(ledger
        .complete_new_emissions(fixture.owner, &bad)
        .unwrap_err()
        .contains("emission-local-copy-drift"));
    assert!(ledger
        .local_commits
        .borrow()
        .values()
        .all(|row| !row.is_complete()));
    ledger
        .complete_new_emissions(fixture.owner, &fixture.function)
        .unwrap();
    assert!(ledger
        .local_commits
        .borrow()
        .values()
        .all(|row| row.is_complete()));
    // Revalidation keeps checking the graph even when its progress is Checked.
    assert!(ledger
        .validate_new_emissions(fixture.owner, &bad, None)
        .is_err());
}

#[test]
fn birth_site_index_covers_field_assign_sites_while_return_position_claims() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Inner { v: i64\nbirth(v) { me.v = v } }\n\
         box Outer { init { inner }\nbirth() { me.inner = new Inner(7) } }\n\
         static box Maker { make() { return new Inner(3) } }\n\
         static box Main { main() { local o = new Outer()\nlocal f = Maker.make()\nreturn 0 } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let claims = ledger.pending_claims_for_test();
    let result_claims = ledger.pending_result_claims_for_test();
    let index = ledger.birth_site_index.borrow();
    // `return new Inner(3)` leaves the destination-less index: the result
    // claim lane owns it now. The field-assign site still has no claim
    // family, so the index keeps authorizing its `Birth` call edge only.
    assert_eq!(index.len(), 1, "field-assign sites only");
    assert_eq!(result_claims.len(), 1, "return-position site is claimed");
    for (site, (recipe, handoff)) in index.iter() {
        assert_eq!(recipe.target_ref().owner(), "Inner");
        assert_eq!(recipe.target_ref().arity(), 1);
        assert_eq!(handoff.target(), recipe.target_ref());
        assert!(
            !matches!(
                site.site().node().segments(),
                [
                    SourcePathSegmentV1::Body(_),
                    SourcePathSegmentV1::Initializer(_)
                ]
            ),
            "the index never admits local-initializer sites"
        );
        assert!(
            !claims.contains_key(site) && !result_claims.contains_key(site),
            "claim sites stay exclusively on the claim lane"
        );
    }
    let result_site = result_claims.keys().next().unwrap();
    assert!(
        !index.contains_key(result_site),
        "claimed return-position sites stay out of the index"
    );
    assert!(
        matches!(
            result_site.site().node().segments().last(),
            Some(SourcePathSegmentV1::Value)
        ),
        "the result claim sits on the return `Value` position"
    );
    drop(index);
    drop(result_claims);
    drop(claims);
}

#[test]
fn birth_site_index_skips_builtin_and_missing_birth_classes() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Bare { v: i64 }\n\
         box Outer { init { a, b }\nbirth() { me.a = new Bare()\nme.b = new MapBox() } }\n\
         static box Main { main() { local o = new Outer()\nreturn 0 } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    assert!(
        ledger.birth_site_index.borrow().is_empty(),
        "bare/no-birth and builtin classes keep their existing terminals"
    );
}

#[test]
fn birth_site_take_enforces_class_arity_and_is_affine() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Inner { v: i64\nbirth(v) { me.v = v } }\n\
         box Outer { init { inner }\nbirth() { me.inner = new Inner(7) } }\n\
         static box Main { main() { local o = new Outer()\nreturn 0 } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let site = ledger
        .birth_site_index
        .borrow()
        .keys()
        .next()
        .expect("one indexed site")
        .clone();
    assert_eq!(
        ledger.take_birth_site_recipe(&site, "Inner", 0),
        Err(OrdinaryNewClaimTakeErrorV1::Mismatch)
    );
    assert_eq!(
        ledger.take_birth_site_recipe(&site, "Other", 1),
        Err(OrdinaryNewClaimTakeErrorV1::Mismatch)
    );
    let (recipe, handoff) = ledger
        .take_birth_site_recipe(&site, "Inner", 1)
        .unwrap()
        .expect("verified recipe");
    assert_eq!(recipe.target_ref().owner(), "Inner");
    assert_eq!(handoff.target(), recipe.target_ref());
    assert_eq!(
        ledger.take_birth_site_recipe(&site, "Inner", 1),
        Ok(None),
        "the take is affine"
    );
    let missing = OwnedExprSiteV1::new(
        site.owner(),
        SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(9),
        ])),
    );
    assert_eq!(
        ledger.take_birth_site_recipe(&missing, "Inner", 1),
        Ok(None),
        "absence is never an error"
    );
}

#[test]
fn repeated_claim_sites_are_refused_where_the_claim_would_be_added() {
    use coseal_issue::source_claims::refuse_repeated_claim_site_v1 as refuse;
    let site = test_site();
    let other = OwnedExprSiteV1::new(
        site.owner(),
        SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(vec![
            SourcePathSegmentV1::Body(1),
            SourcePathSegmentV1::Initializer(0),
        ])),
    );
    let local = claim(site.clone(), 0);
    let result = OrdinaryNewResultClaimV1 {
        core: claim(site.clone(), 0).core,
        home_prefix: Err(HomePrefixUnavailableV1::SourceMismatch),
    };
    let refused = |outcome: Result<(), OrdinaryNewCoSealIssueV1>| {
        matches!(outcome, Err(OrdinaryNewCoSealIssueV1::DuplicateSite { site: refused }) if refused == site)
    };
    // A local site repeating a local claim (a return site sees the same
    // local claims), and a return site repeating a return claim.
    assert!(refused(refuse(std::slice::from_ref(&local), &[], &site)));
    assert!(refused(refuse(&[], std::slice::from_ref(&result), &site)));
    // Another site is free in every family.
    assert!(refuse(std::slice::from_ref(&local), std::slice::from_ref(&result), &other).is_ok());
}

#[test]
fn late_constructor_plan_refusals_keep_every_claim_and_abi_row() {
    let mut package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Pair { a: i64 = 0 birth(x: i64) { me.a = x } }
         static box Main { main() { local p = new Pair(1) local q = new Pair(2) return 0 } }",
    )
    .unwrap();
    let row = package
        .instance_constructors
        .rows()
        .iter()
        .find(|row| row.box_name() == "Pair" && row.construction().is_ok())
        .expect("executable Pair birth");
    let plan = row.construction().as_ref().unwrap();
    let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
    let snapshot = |ledger: &OrdinaryNewClaimLedgerV1| {
        format!(
            "{:?}{:?}{:?}{:?}",
            *ledger.pending_claims_for_test(),
            *ledger.pending_result_claims_for_test(),
            ledger.birth_abi_handoffs.borrow(),
            ledger.birth_site_index.borrow()
        )
    };
    let sites: Vec<_> = ledger.pending_claims_for_test().keys().cloned().collect();
    assert_eq!(sites.len(), 2);
    let (first, second) = (sites[0].clone(), sites[1].clone());
    // The same plan again: accepted, nothing changes.
    let before = snapshot(ledger);
    ledger.install_late_constructor_plan_v1(row, plan).unwrap();
    assert_eq!(snapshot(ledger), before);
    // A matching claim without Birth; the first claim decides.
    let birth = std::mem::replace(
        &mut ledger.unacquired_new.local_mut_for_test().get_mut(&first).unwrap().core.constructor,
        OrdinaryNewConstructorDispositionV1::NoBirthZero,
    );
    let before = snapshot(ledger);
    assert_eq!(
        ledger.install_late_constructor_plan_v1(row, plan).unwrap_err(),
        "[freeze:contract][constructor-unit/new-birth-missing]"
    );
    assert_eq!(snapshot(ledger), before, "a refused plan rewrites no claim or ABI row");
    ledger.unacquired_new.local_mut_for_test().get_mut(&first).unwrap().core.constructor = birth;
    // A drifted second claim: refused before the first matching claim changes.
    ledger.unacquired_new.local_mut_for_test().get_mut(&second).unwrap().core.arity += 1;
    let before = snapshot(ledger);
    assert_eq!(
        ledger.install_late_constructor_plan_v1(row, plan).unwrap_err(),
        "[freeze:contract][constructor-unit/new-source-drift]"
    );
    assert_eq!(snapshot(ledger), before, "a refused plan rewrites no claim or ABI row");
    ledger.unacquired_new.local_mut_for_test().get_mut(&second).unwrap().core.arity -= 1;
    // After any take the plan is refused first, whatever the claims hold.
    ledger.unacquired_new.local_mut_for_test().get_mut(&second).unwrap().core.arity += 1;
    ledger.try_take(&first, "Pair", 1).unwrap().expect("first Pair claim taken");
    let before = snapshot(ledger);
    assert_eq!(
        ledger.install_late_constructor_plan_v1(row, plan).unwrap_err(),
        "[freeze:contract][constructor-unit/late-after-take]"
    );
    assert_eq!(snapshot(ledger), before);
}

/// Answer rn1rest §4-1: a local claim takes its Birth ABI out before the
/// target check. A foreign ABI is refused as Mismatch and stays consumed; the
/// claim itself stays unacquired, and another site keeps its own ABI.
#[test]
fn claim_target_mismatch_consumes_the_birth_abi() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box A { v: i64\nbirth(v) { me.v = v } }\n\
         box B { v: i64\nbirth(v) { me.v = v } }\n\
         static box Main { main() { local a = new A(1)\nlocal b = new B(2)\nreturn 0 } }",
    )
    .unwrap();
    let mut package = package;
    let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
    let sites: Vec<_> = ledger.birth_abi_handoffs.borrow().keys().cloned().collect();
    let [first, second] = sites.as_slice() else { panic!("two Birth ABIs: {sites:?}") };
    let (first_class, second_class) = {
        let abis = ledger.birth_abi_handoffs.borrow();
        (abis[first].target().owner().to_owned(), abis[second].target().owner().to_owned())
    };
    assert_ne!(first_class, second_class, "two different Birth targets");
    let foreign = ledger.birth_abi_handoffs.borrow()[second].clone();
    ledger.birth_abi_handoffs.borrow_mut().insert(first.clone(), foreign);
    assert_eq!(ledger.try_take(first, &first_class, 1), Err(OrdinaryNewClaimTakeErrorV1::Mismatch));
    assert!(!ledger.birth_abi_handoffs.borrow().contains_key(first), "the ABI was taken out before the check");
    assert!(ledger.unacquired_new.has_local_v1(first), "a refused take keeps the claim");
    assert!(ledger.birth_abi_handoffs.borrow().contains_key(second), "another site keeps its ABI");
}

/// The provider record keeps its own refusals: a site in the callee's owner,
/// and an argument whose ordinal, New site or owner drifted.
#[test]
fn provider_birth_record_refuses_owner_and_argument_drift() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Inner { v: i64\nbirth(v) { me.v = v } }\n\
         box Outer { init { inner }\nbirth() { me.inner = new Inner(7) } }\n\
         static box Main { main() { local o = new Outer()\nreturn 0 } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let site = ledger.birth_site_index.borrow().keys().next().expect("one indexed site").clone();
    let (_, handoff) = ledger.take_birth_site_recipe(&site, "Inner", 1).unwrap().expect("verified recipe");
    let object = handoff.object();
    let receiver = crate::mir::ValueId::new(1);
    let callee_site = OwnedExprSiteV1::new(handoff.owner(), site.site().clone());
    let error = ledger.record_provider_birth(callee_site, object, handoff.clone(), receiver, Vec::new()).unwrap_err();
    assert!(error.contains("provider-birth-owner-drift"), "{error}");
    let argument = |ordinal, new_site: &OwnedExprSiteV1| OrdinaryNewTrivialArgumentV1::new(
        new_site.owner(), new_site.clone(), ordinal, site.site().clone(),
        crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentKindV1::Integer(7),
    );
    let foreign = OwnedExprSiteV1::new(site.owner(), SourceExprSiteV1::from_node(
        SourceNodeSiteV1::from_segments(vec![SourcePathSegmentV1::Body(9)])));
    for arguments in [vec![argument(1, &site)], vec![argument(0, &foreign)]] {
        let arguments = arguments.into_iter().map(|row| (row, crate::mir::ValueId::new(2))).collect();
        let error = ledger.record_provider_birth(site.clone(), object, handoff.clone(), receiver, arguments).unwrap_err();
        assert!(error.contains("provider-birth-argument-drift"), "{error}");
    }
    assert!(ledger.provider_births.borrow().is_empty(), "no refused record is kept");
    ledger.record_provider_birth(site.clone(), object, handoff, receiver, vec![(argument(0, &site), crate::mir::ValueId::new(2))]).unwrap();
    assert_eq!(ledger.provider_births.borrow().len(), 1);
}
