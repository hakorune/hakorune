use crate::parser::{ParserBuildConfig};

#[path = "brand_catalog_test_support.rs"]
mod fixture;
pub(in crate::mir) use fixture::{issue_fixture, issue_with_brand_catalog, issue_with_brand_catalog_selection, lower_app_main_for_test};

#[test]
fn ordinary_new_claims_match_exact_local_initializers_without_effect_discovery() {
    use crate::mir::resolved_semantics::{BindingKindV1, SourceBindingSiteV1};
    for body in [
        "local first = new Page() local second = new Page() return 0",
        "local unused local scalar = 7 local first = new Page() local second = new Page() return scalar",
    ] {
        let source = format!(
            "box Page {{ birth() {{ }} }} static box Main {{ main() {{ {body} }} }}"
        );
        let package = issue_with_brand_catalog(&source).expect("exact local New source");
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        assert_eq!(claims.len(), 2);
        let mut bindings = std::collections::BTreeSet::new();
        for claim in &claims {
            let declaration = package.batch().declarations()
                .find(|row| row.owner() == claim.core().site().owner()).expect("exact owner");
            let binding = package.batch().with_lowering_input(declaration.batch_slot(), |input| {
                let function = input.function();
                let initializer = function.expression_source().initializers()
                    .find(|row| row.initializer_site() == Some(claim.core().site().site()))
                    .expect("claim retains its source initializer relation");
                assert!(matches!(initializer.declaration_site(), SourceBindingSiteV1::Local { .. }));
                assert_eq!(function.declaration_binding(initializer.declaration_site()),
                    Some(initializer.binding()));
                assert!(matches!(function.binding(initializer.binding()).unwrap().kind(),
                    BindingKindV1::Local { .. }));
                initializer.binding()
            }).expect("same-source initializer loan");
            assert!(bindings.insert(binding), "distinct destinations");
        }
    }
}

#[test]
fn ordinary_new_retains_unavailable_descriptors_through_candidate_co_seal() {
    let package = issue_with_brand_catalog(
        "box Page { value } static box Main { main() { local page = new Page() return 0 } }",
    )
    .expect("unavailable construction is retained, not a failed lookup");
    let rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    assert_eq!(rows.len(), 1);
    let claim = rows.values().next().unwrap();
    assert!(claim.core().construction().is_err());
    // The Dynamic field keeps its retained allocation-only source (no initialized plan).
    assert!(matches!(
        claim.core().construction_source().as_ref().expect("allocation-only source retained").completion(),
        super::instance_construction::ConstructionCompletionV1::AllocationOnly { .. }
    ));
    // Dynamic fields tear down through the Dynamic residence requirement.
    assert_eq!(
        claim.core().destruction(),
        crate::mir::function::ObjectDestructionDispositionV1::no_hook_fields(false, false, true)
    );
    assert_eq!(
        package
            .instance_constructors
            .destruction_for(claim.core().box_source())
            .unwrap(),
        (claim.core().object(), claim.core().destruction())
    );
}

#[test]
fn ordinary_new_descriptor_errors_follow_candidate_source_order() {
    for (first, second) in [("First", "Second"), ("Second", "First")] {
        let source = format!(
            "box First {{}} box Second {{}} static box Main {{ main() {{
             local a = new {first}(1) local b = new {second}(2) return 0 }} }}"
        );
        match issue_with_brand_catalog(&source) {
            Err(super::NormalCallableSemanticPackageIssueV1::OrdinaryNew {
                _error:
                    super::ordinary_new_coseal::OrdinaryNewCoSealIssueV1::BirthConstructorMissing {
                        class,
                        arity,
                        ..
                    },
            }) => {
                assert_eq!(class.as_ref(), first);
                assert_eq!(arity, 1);
            }
            other => panic!("expected first candidate's missing Birth: {other:?}"),
        }
    }
}

#[test]
fn ordinary_new_claim_keeps_source_construction_plan_and_override_dependency() {
    use super::instance_construction::ConstructionUnavailableV1;
    for (declaration, first, second, prefix, rhs) in [("box Pair { left: i64 right: i64 }", "left", "right", "", "10"),
        ("box Pair { east: i64 west: i64 }", "east", "west", "local n = 5", "n + 5"),
        ("box Pair { east west }", "east", "west", "local n = 5", "n + 5")] {
        let source = format!("{declaration} static box Main {{ main() {{ local pair = new Pair() {prefix} pair.{first} = {rhs} pair.{second} = 20 pair.{first} = 30 return 0 }} }}");
        let package = issue_with_brand_catalog(&source).unwrap();
        let rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claim = rows.values().next().unwrap();
        let retained = claim.core().construction_source().as_ref().unwrap();
        let original = package.instance_constructors
            .construction_source_for(claim.core().box_source(), 0).unwrap().as_ref().unwrap();
        assert!(std::rc::Rc::ptr_eq(original, retained));
        assert!(matches!(retained.completion(),
            super::instance_construction::ConstructionCompletionV1::AllocationOnly { .. }));
        assert_eq!(claim.core().construction(), &Err(ConstructionUnavailableV1::InitializationContractMissing));
        // The typed `i64` and the Dynamic (untyped) allocation-only source both hold
        // exactly the one retained AllocationOnly lease (the Dynamic program compiles
        // and runs end to end; no other profile exists for either).
        assert!(matches!(claim.core().execution_profile().unwrap(),
            super::instance_construction::NewExecutionProfileRefV1::AllocationOnly(lease)
                if std::rc::Rc::ptr_eq(lease.source(), retained)),
            "{declaration}");
        let completion = package.ordinary_new_claim_ledger.completion_for_owner(claim.core().site().owner()).unwrap();
        let flow = completion.cleanup().root_flow().expect("retained original source flow");
        let writes: Vec<_> = flow.expression_plans().iter().filter_map(|plan| {
            assert!(plan.borrowed_field_write_frame().is_none(), "LOCAL cannot borrow a formal frame");
            plan.field_write_frame()
        }).collect();
        assert_eq!(writes.len(), 3, "preserve both stores and the overwrite");
        assert_eq!(writes.iter().map(|frame| frame.owned_local().unwrap().field().declaration_ordinal()).collect::<Vec<_>>(), [0, 1, 0]);
        for frame in &writes {
            let plan = flow.expression_plans().iter().find(|plan| plan.field_write_frame()
                .is_some_and(|original| std::rc::Rc::ptr_eq(original, frame))).unwrap();
            let source = package.ordinary_new_claim_ledger.field_write_source_at_v1(frame.source().owner(), frame.source().root().statement())
                .unwrap().expect("source-origin loan before physical activation");
            source.validate_source(&package.ordinary_new_claim_ledger).unwrap();
            // Typed and Dynamic allocation-only sources both hold current execution
            // (the Dynamic program compiles and runs; checked against the CLI).
            assert!(source.require_current_execution(super::CallValidationContextV1::Lowering(&package.ordinary_new_claim_ledger)).is_ok(), "{declaration}");
            assert!(source.borrowed().is_none());
            let rhs = plan.field_write_rhs().expect("same qualified whole-RHS source");
            assert!(std::rc::Rc::ptr_eq(source.qualified_rhs().unwrap(), rhs));
            assert!(rhs.is_consistent(frame.source()));
            assert_eq!(rhs.ordered_nodes(), frame.source().ordered_postorder_v1().unwrap());
            assert!(std::rc::Rc::ptr_eq(rhs.source(), frame.source()));
            let local = frame.owned_local().unwrap();
            assert_eq!(local.acquisition(), claim.core().site());
            assert_eq!(local.root(), claim.home_prefix().unwrap().destination());
            assert!(std::rc::Rc::ptr_eq(local.construction(), retained));
            assert!(std::rc::Rc::ptr_eq(local.source(), frame.source()));
            assert_eq!(frame.prior_homes(), &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Stable(local.root())]);
        }
        assert_eq!(flow.lifecycle_prefixes(&[]).unwrap().len(), flow.expression_plans().iter().filter_map(|plan| plan.field_write_frame()).count());
        let foreign = issue_with_brand_catalog(&source).unwrap();
        let foreign_rows = foreign.ordinary_new_claim_ledger.pending_claims_for_test();
        assert!(!std::rc::Rc::ptr_eq(retained,
            foreign_rows.values().next().unwrap().core().construction_source().as_ref().unwrap()));
        let source = package.ordinary_new_claim_ledger.field_write_source_at_v1(writes[0].source().owner(), writes[0].source().root().statement()).unwrap().unwrap();
        assert!(source.validate_source(&foreign.ordinary_new_claim_ledger).is_err());
    }
    for (declaration, initializer, allocation_only) in [
        ("box Pair { left: i64 right: i64 }", "new Pair()", true),
        ("box Pair { left: i64 right: i64 birth() { me.left = 1 me.right = 2 } }", "new Pair()", false),
    ] {
        let source = format!("{declaration} static box Main {{ main() {{ local pair = {initializer} return 0 }} }}");
        let package = issue_with_brand_catalog(&source).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let (site, root, original) = {
            let rows = ledger.pending_claims_for_test();
            let claim = rows.values().next().unwrap();
            (claim.core().site().clone(), claim.home_prefix().unwrap().destination(),
                std::rc::Rc::clone(claim.core().construction_source().as_ref().unwrap()))
        };
        for taken in [false, true] {
            if taken { ledger.try_take(&site, "Pair", 0).unwrap().expect("same affine claim"); }
            ledger.with_local_new_source_v1(&site, root, |view| {
                assert!(std::rc::Rc::ptr_eq(view.construction_source.as_ref().unwrap(), &original));
                assert_eq!(view.construction.is_err(), allocation_only, "allocation is never an initialized plan");
                assert_eq!(view.allocation_execution.is_some(), allocation_only);
                if let Some(lease) = view.allocation_execution { assert!(std::rc::Rc::ptr_eq(lease.source(), &original)); }
                Ok(())
            }).unwrap().expect("source view survives take");
        }
        assert!(ledger.try_take(&site, "Pair", 0).is_err(), "take stays affine");
    }
    for (declaration, body, fields) in [
        ("left: i64 right: i64", "pair.left = 10 return pair.left", 1),
        ("left: i64 right: i64", "pair.left = 10 pair.right = 20 pair.left = 30 return pair.left + pair.right", 2),
        ("left right", "pair.left = 10 return pair.left", 1),
        ("left right", "pair.left = 10 pair.right = 20 pair.left = 30 return pair.left + pair.right", 2),
    ] {
        let source = format!("box Pair {{ {declaration} }} static box Main {{ main() {{ local pair = new Pair() {body} }} }}");
        let package = issue_with_brand_catalog(&source).expect("source-ready terminal");
        let ledger = &package.ordinary_new_claim_ledger;
        let flow = ledger.root_completion_for_test().cleanup().root_flow().unwrap();
        let requests: Vec<_> = flow.source_expression_fields().map(|required| required.request()).collect();
        assert_eq!(requests.len(), fields, "complete original Return requests");
        for request in requests {
            let ready = request.owned_ready.as_ref().expect("exact successful LOCAL store").frame();
            let local = ready.owned_local().unwrap();
            let latest = flow.expression_plans().iter().filter_map(|plan| plan.field_write_frame())
                .filter(|frame| frame.owned_local().is_some_and(|write| write.field() == local.field())).last().unwrap();
            assert!(std::rc::Rc::ptr_eq(ready, latest), "retain latest original frame, including overwrite");
            assert_eq!(request.receiver, local.root());
        }
        assert_eq!(flow.lifecycle_prefixes(&[]).unwrap().len(), flow.expression_plans().iter().filter_map(|plan| plan.field_write_frame()).count());
    }
    let shadow = issue_with_brand_catalog("box ArrayBox { value: i64 } static box Main { main() { local item = new ArrayBox() item.value = 7 return item.value } }")
        .expect("user declaration stays with its ordinary New owner");
    assert!(has_return_fields(&shadow.ordinary_new_claim_ledger),
        "bare builtin qualification cannot reject an ordinary shadow");
    let sentinel = include_str!("../../../apps/typed-object-untyped-field-min/main.hako");
    let package = issue_with_brand_catalog(sentinel).expect("unchanged Array-to-Dynamic source");
    let ledger = &package.ordinary_new_claim_ledger;
    let completion = ledger.root_completion_for_test();
    let flow = completion.cleanup().root_flow().unwrap();
    let transfer = flow.expression_plans().iter().find_map(|plan| plan.field_write_plan()
        .filter(|writer| writer.rhs().is_some_and(|rhs| rhs.owned_array().is_some())))
        .expect("exact owning Array transfer");
    let array = transfer.rhs().unwrap().owned_array().unwrap();
    assert!(!array.has_element_contract(), "empty acquisition invents no get/element proof");
    let local = transfer.frame().owned_local().unwrap();
    assert!(array.proves_empty_transfer(local.original().write().assignment(), local.root(),
        local.original().write().field()), "End contents come from the original full source uses");
    assert!(transfer.frame().prior_homes().iter().any(|home| home.binding() == array.binding()));
    let exit = flow.exit_row(completion.explicit_sites().first().unwrap()).unwrap().unwrap();
    assert_eq!(exit.homes().iter().map(|home| home.binding()).collect::<Vec<_>>(), [local.root()],
        "Normal moves the Array Home into its holder; no second local End");
    assert!(has_return_fields(ledger), "unrelated Array acquisition preserves count writer kind");
    let original = ledger.field_write_source_at_v1(transfer.frame().source().owner(),
        transfer.frame().source().root().statement()).unwrap().unwrap();
    original.validate_source(ledger).unwrap();
    let mode = original.require_current_execution(super::CallValidationContextV1::Lowering(ledger)).unwrap();
    let crate::mir::instruction::FieldSetModeV1::DynamicValue(contract) = mode else {
        panic!("exact Array Home transfer selects a tagged dynamic-field write");
    };
    assert_eq!(contract.intent(), crate::mir::instruction::DynamicFieldWriteIntentV1::Initialize);
    assert_eq!(contract.value_tag(), crate::mir::instruction::DynamicFieldValueTagV1::Array);
    assert_eq!(contract.residence(), crate::mir::instruction::DynamicFieldResidenceV1::EmptyArrayHome);
    for replacement in ["local alias = items holder.items = alias", "items.push(1) holder.items = items",
        "holder.items = items holder.items = items", "holder.count = items",
        "holder.items = items holder.items.push(1)",
        "holder.items = items local alias = holder.items",
        "holder.items = items local alias = holder",
        "holder.items = items local closure = fn() { return items }",
        "holder.items = items local closure = fn() { holder = null return 0 }"] {
        // Every alias/mutation/reuse/payload replacement is refused by the array-holder
        // append source (stronger than a descriptive package that lends no Integer).
        let error = issue_with_brand_catalog(&sentinel.replace("holder.items = items", replacement))
            .expect_err("unproved Array source is refused");
        let reason = if replacement == "items.push(1) holder.items = items" { "ValueSourceMissing" } else { "HolderEscape" };
        assert!(
            format!("{error:?}").contains(&format!("[array-holder/append-source]: {reason}")),
            "alias/mutation/reuse or Array payload cannot lend Integer: {replacement}: {error:?}"
        );
    }
    for body in ["return pair.left", "pair.right = 10 return pair.left",
        "pair.left = 10 pair.touch() return pair.left",
        "pair.left = 10 Main.observe(pair) pair.left = 20 return pair.left",
        "pair.left = 10 local alias = pair Main.observe(alias) return pair.left",
        "pair.left = 10 loop false { pair.touch() break } return pair.left"] {
        let text = format!("box Pair {{ left right touch() {{ return 0 }} }} static box Main {{ observe(value: Pair) {{ return 0 }} main() {{ local pair = new Pair() {body} }} }}");
        let package = issue_with_brand_catalog(&text).expect("unproved Dynamic source stays closed");
        assert!(!has_return_fields(&package.ordinary_new_claim_ledger), "no kind after missing writer or exposed root: {body}");
    }
    for body in ["return pair.left", "pair.left = 10 return pair.right",
        "pair.left = 10 if true { pair.left = 20 } else {} return pair.left"] {
        let source = format!("box Pair {{ left: i64 right: i64 }} static box Main {{ main() {{ local pair = new Pair() {body} }} }}");
        let package = issue_with_brand_catalog(&source).expect("unready source stays descriptive");
        let ledger = &package.ordinary_new_claim_ledger;
        assert!(!has_return_fields(ledger), "no ready terminal loan: {body}");
        assert!(ledger.root_completion_for_test().cleanup().terminal_homes().unwrap().is_err());
    }
    for (body, frames) in [("pair.left = true", 0), ("pair.missing = 1", 0),
        ("pair.left = pair.left", 0), ("pair.left = 1 local x = pair.right", 1),
        ("pair.left += 1", 0),
        ("if true { pair.left = 1 } else { pair.left = 2 }", 2),
        ("pair.left = 1 if true { pair.left = 2 } else {}", 2)] {
        let source = format!("box Pair {{ left: i64 right: i64 }} static box Main {{ main() {{ local pair = new Pair() {body} return 0 }} }}");
        let package = issue_with_brand_catalog(&source).unwrap();
        let rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claim = rows.values().next().unwrap();
        let completion = package.ordinary_new_claim_ledger.completion_for_owner(claim.core().site().owner()).unwrap();
        let flow = completion.cleanup().root_flow().unwrap();
        assert_eq!(flow.expression_plans().iter().filter_map(|plan| plan.field_write_frame()).count(), frames, "{body}");
        assert!(completion.cleanup().terminal_homes().unwrap().is_err(), "unproved suffix stays unavailable: {body}");
    }
    let source = "box Page { value: i64\nbirth(value) { me.value = value } }
        static box Main { main() { local page = new Page(7)\nreturn 0 } }";
    let package = issue_with_brand_catalog(source).unwrap();
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    let [claim] = claims.as_slice() else {
        panic!("one exact New");
    };
    let plan = claim.core().construction().as_ref().unwrap();
    let original_source = package.instance_constructors
        .construction_source_for(claim.core().box_source(), claim.core().arity()).unwrap().as_ref().unwrap();
    assert!(std::rc::Rc::ptr_eq(original_source, claim.core().construction_source().as_ref().unwrap()));
    assert!(matches!(claim.core().execution_profile().unwrap(), super::instance_construction::NewExecutionProfileRefV1::Initialized(original)
        if std::ptr::eq(original, plan)));
    assert_eq!(plan.stores().len(), 1);
    assert!(plan.reclaims_unpublished_outer_storage());
    let source_field = package.ordinary_new_claim_ledger.field_value_source("Page", "value")
        .expect("original declared field").as_ref().expect("complete original writer/store correspondence");
    assert_eq!(source_field.field(), plan.stores()[0].field());
    assert_eq!(source_field.declared_type_name(), Some("i64"));
    let [original_write] = package.ordinary_new_claim_ledger.field_write_sources_for_test() else {
        panic!("one original Page store");
    };
    assert!(std::ptr::eq(source_field.writers().next().unwrap(), original_write));
    assert_eq!(source_field.writers().count(), 1);
    let actual_store = source_field.birth_store(&package.instance_constructors, 0)
        .unwrap().expect("original Birth store");
    let constructor = package.instance_constructors.rows().iter()
        .find(|row| Some(row.source_id()) == original_write.birth_source()).unwrap();
    assert!(std::ptr::eq(actual_store, &constructor.construction().as_ref().unwrap().stores()[0]));
    assert!(matches!(actual_store.rhs(), super::instance_construction::ConstructionStoreRhsV1::Parameter { .. }),
        "parameter initialization stays an input requirement, not an Integer literal proof");
    let foreign = issue_with_brand_catalog(source).unwrap();
    assert!(source_field.birth_store(&foreign.instance_constructors, 0).is_err(),
        "equal constructor spelling with foreign parser brand cannot lend a base");

    let source = source.replace("new Page(7)", "new Page(7) { value: 8 }");
    let package = issue_with_brand_catalog(&source).unwrap();
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    assert_eq!(
        claims[0].core().construction(),
        &Err(ConstructionUnavailableV1::OverrideUnsupported)
    );
    let claim = &claims[0];
    assert_eq!(claim.core().construction_source(), &Err(ConstructionUnavailableV1::OverrideUnsupported));
    assert!(claim.core().execution_profile().is_err());
    let batch = &package.instance_constructors;
    let projected = batch.destruction_for(claim.core().box_source()).unwrap();
    assert_eq!(projected, (claim.core().object(), claim.core().destruction()));
    assert_eq!(
        claim.core().destruction(),
        crate::mir::function::ObjectDestructionDispositionV1::NUMERIC_NO_HOOK
    );
    let foreign = issue_with_brand_catalog(&source).unwrap();
    let foreign_claims = foreign.ordinary_new_claim_ledger.pending_claims_for_test();
    assert!(matches!(batch.destruction_for(foreign_claims.values().next().unwrap().core().box_source()),
        Err(super::instance_constructor_semantic::InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)));
    let definitions = batch.take_object_definitions().unwrap();
    assert_eq!(
        definitions[claim.core().object().declaration_index() as usize].destruction_disposition(),
        claim.core().destruction()
    );
    assert!(matches!(batch.destruction_for(claim.core().box_source()),
        Err(super::instance_constructor_semantic::InstanceConstructorBirthLookupErrorV1::ObjectDefinitionsTransferred)));
    assert_eq!(
        batch.object_for(claim.core().box_source()).unwrap(),
        claim.core().object()
    );
    assert_eq!(
        projected,
        (claim.core().object(), claim.core().destruction()),
        "retained claim survives transfer"
    );
    assert!(batch.take_object_definitions().is_none());
}

#[test]
fn ordinary_new_claims_retain_exact_parent_with_and_without_birth() {
    for birth in ["birth() {}", ""] {
        let source = format!(
            "box Page {{ {birth} }} static box Main {{ main() {{
            local first = new Page() local second = new Page() return 0
        }} }}"
        );
        let package = issue_with_brand_catalog(&source).unwrap();
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        let parent = package
            .batch()
            .ordinary_box_coverage()
            .row_for("Page")
            .unwrap()
            .unwrap();
        assert_eq!(claims.len(), 2);
        assert_ne!(claims[0].core().site(), claims[1].core().site());
        for claim in &claims {
            assert!(claim.core().box_source().same_source_as(parent));
        }
    }
}

#[path = "brand_catalog_new_completion_tests.rs"]
mod new_completion_tests;


#[test]
fn ordinary_new_claim_records_parameter_handle_argument() {
    use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1;
    use crate::mir::resolved_semantics::SourceBindingSiteV1;
    let package = issue_with_brand_catalog(
        "box Page { birth(value) { } } static box Main { helper(value) { local item = new Page(value) return 0 } main() { return 0 } }"
    ).expect("parameter handle argument claim");
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    assert_eq!(claims.len(), 1);
    assert!(claims[0].home_prefix().is_ok());
    let rows = claims[0]
        .core().argument_rows()
        .expect("declared parameter installs as a handle observation");
    let [row] = rows else {
        panic!("one argument row, got {rows:?}")
    };
    let SelectedNewArgumentKindV1::Handle { binding } = row.kind() else {
        panic!(
            "parameter argument must be a Handle row, got {:?}",
            row.kind()
        )
    };
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.owner() == claims[0].core().site().owner())
        .expect("exact owner");
    let parameter = package
        .batch()
        .with_lowering_input(declaration.batch_slot(), |input| {
            input
                .function()
                .declaration_binding(&SourceBindingSiteV1::Parameter { index: 0 })
        })
        .expect("lowering input");
    assert_eq!(Some(*binding), parameter);
}

include!("brand_catalog_receiver_field_tests.rs");

#[test]
fn normal_home_completion_observes_suffix_and_does_not_reuse_last_new_prefix() {
    for (suffix, available) in [
        ("return 0", true),
        ("local answer = 7 return answer", true),
        ("first = second return 0", false),
        ("return first.left + second.right", true),
        ("local alias = first return alias.right + 7", true),
        ("return first.missing", false),
        ("return first.left + true", false),
        ("return false + first.left", false),
        // Subtraction of two field reads is a supported suffix: a negative result
        // Faults at run time (exit 70) while the cleanup stays the two stable Homes.
        ("return first.left - second.right", true),
        ("return first.left.right", false),
        ("local value = first.left return value", true),
    ] {
        let source = format!(
            "box Page {{ left: i64 right: i64
            birth() {{ me.left = 4 me.right = 9 }} }} static box Main {{ main() {{
            local first = new Page() local second = new Page() {suffix}
        }} }}"
        );
        let package = issue_with_brand_catalog(&source).unwrap();
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        let owner = claims[0].core().site().owner();
        {
            let completion = package.ordinary_new_claim_ledger.root_completion_for_test();
            assert_eq!(completion.owner(), owner);
            assert!(
                claims.iter().all(|claim| claim.home_prefix().is_ok()),
                "New-failure prefixes are unchanged"
            );
            let homes = completion
                .cleanup()
                .terminal_homes()
                .expect("terminal analysis is explicit");
            let exit = completion.explicit_sites().first().unwrap();
            let flow = completion.cleanup().root_flow().unwrap();
            match homes {
                Ok(original) => assert_eq!(flow.exit_row(exit).unwrap().unwrap().homes(), original),
                Err(original) => assert_eq!(flow.exit_row(exit).unwrap().unwrap_err(), original),
            }
            if available {
                let expected: Vec<_> = claims
                    .iter()
                    .rev()
                    .map(|claim| crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Stable(claim.home_prefix().unwrap().destination()))
                    .collect();
                assert_eq!(homes.unwrap(), expected.as_slice(), "{suffix}");
            } else {
                assert!(
                    homes.is_err(),
                    "unsupported suffix must not become empty cleanup: {suffix}"
                );
            }
        }
    }
    // A returned Home local leaves with the caller: the Value relation records
    // the exact binding, and terminal cleanup keeps only the sibling home.
    for suffix in ["return first", "local alias = first return alias"] {
        let source = format!(
            "box Page {{ left: i64 right: i64
            birth() {{ me.left = 4 me.right = 9 }} }} static box Main {{ main() {{
            local first = new Page() local second = new Page() {suffix}
        }} }}"
        );
        let package = issue_with_brand_catalog(&source).unwrap();
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        let completion = package.ordinary_new_claim_ledger.root_completion_for_test();
        let homes = completion
            .cleanup()
            .terminal_homes()
            .expect("terminal analysis is explicit")
            .unwrap();
        assert_eq!(
            homes,
            [crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Stable(claims[1].home_prefix().unwrap().destination())].as_slice(),
            "{suffix}"
        );
    }
    for declaration in [
        "slot: i64 birth() {}",
        "slot: i64 birth() { me.slot = 1 me.slot = 2 }",
        "slot: bool birth() { me.slot = true }",
        "slot: i64",
    ] {
        let source = format!(
            "box Page {{ {declaration} }} static box Main {{ main() {{
            local page = new Page() return page.slot
        }} }}"
        );
        let package = issue_with_brand_catalog(&source).unwrap();
        let completion = package.ordinary_new_claim_ledger.root_completion_for_test();
        assert!(completion.cleanup().terminal_homes().unwrap().is_err(),
            "field declaration without supported initialization is not a return proof: {declaration}");
    }
}

#[test]
fn ordinary_new_fault_continuation_is_source_owned_and_not_normal_completion() {
    use crate::mir::resolved_control_flow::issue_new_fault_continuation_v1;
    use crate::mir::resolved_semantics::{FunctionOwnerIssuerV1, OwnedExprSiteV1};
    let package = issue_with_brand_catalog(
        "box Page { birth() { } } static box Main { main() { local scalar = 0 local first = new Page() local second = new Page() return 0 } }"
    ).unwrap();
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    let mut owners = FunctionOwnerIssuerV1::new_for_compilation().unwrap();
    let foreign = owners.issue().unwrap();
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.owner() == claims[0].core().site().owner())
        .unwrap();
    package
        .batch()
        .with_lowering_input(declaration.batch_slot(), |input| {
            for claim in &claims {
                let fault = claim.home_prefix().unwrap().outward_fault();
                assert_eq!(fault.site(), claim.core().site());
                assert_eq!(fault.target_function(), input.function().function_region());
                assert_eq!(
                    issue_new_fault_continuation_v1(
                        input,
                        &OwnedExprSiteV1::new(foreign, claim.core().site().site().clone())
                    ),
                    Err("foreign-source-owner")
                );
            }
            assert_ne!(
                claims[0].home_prefix().unwrap().outward_fault().site(),
                claims[1].home_prefix().unwrap().outward_fault().site()
            );
            let scalar = input
                .function()
                .expression_source()
                .initializers()
                .find(|row| {
                    row.initializer_site().is_some_and(|site| {
                        input.function().expression_source().literal(site).is_some()
                    })
                })
                .unwrap();
            assert_eq!(
                issue_new_fault_continuation_v1(
                    input,
                    &OwnedExprSiteV1::new(
                        input.owner(),
                        scalar.initializer_site().unwrap().clone()
                    )
                ),
                Err("source-not-new")
            );
        })
        .unwrap();
}

#[test]
fn ordinary_new_local_completion_reaches_package_finish_for_two_destinations() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        for text in [
            "box Page { birth() { } } static box Main { main() { local first = new Page() local second = new Page() return 0 } }",
            "box Page { left: i64\nright: i64\nbirth(a, b) { me.left = a\nme.right = b } } static box Main { main() { local a = 7\nlocal b = 9\nlocal first = new Page(a, b)\nlocal second = new Page(b, a)\nreturn 0 } }",
        ] {
        let source = crate::mir::test_support::callable_source(text, ParserBuildConfig::default());
        let result = crate::mir::MirCompiler::with_options(false).compile_normal(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                source, None, Default::default()),
        ).expect("both target takes must complete through their exact locals");
        assert!(result.verification_result.is_ok());
        let main = result.module.get_function("main").unwrap();
        assert_eq!(main.root_ordinary_new_observation(),
            crate::mir::function::RootOrdinaryNewObservation::SourceCompleteAtFinalization);
        assert_eq!(main.blocks.values().flat_map(|block| block.all_instructions()).filter(|inst|
            matches!(inst, crate::mir::MirInstruction::Invoke {
                operation: crate::mir::instruction::InvokeOperation::Birth(_), .. })
        ).count(), 2);
        assert!(!main.blocks.values().flat_map(|block| block.all_instructions()).any(|inst|
            matches!(inst, crate::mir::MirInstruction::NewBox { .. }
                | crate::mir::MirInstruction::Call(_))));
        assert_normal_home_exit_paths(main);
        let view = crate::mir::function::PublishedMirBackendView::try_new(&result.module).unwrap();
        assert_eq!(view.route(), crate::mir::function::PublishedStaticMethodRouteV1::UnsupportedBeforeObject);
        }
    });
}

#[test]
fn birth_receiver_non_escape_preserves_field_access_and_local_aliases() {
    for body in [
        "me.value = value",
        "local saved = me.value",
        "local alias = me alias.value = value",
        "local alias = value alias = me alias.value = value",
        "local alias = me local copy = alias copy.value = value",
    ] {
        let source = format!("box Page {{ value: i64 birth(value) {{ {body} }} }}");
        let package = issue_with_brand_catalog(&source).expect("non-escaping Birth body");
        assert_eq!(package.instance_constructors().rows().len(), 1);
    }
}

fn assert_normal_home_exit_paths(function: &crate::mir::MirFunction) {
    use crate::mir::instruction::InvokeOperation;
    use crate::mir::{BasicBlockId, MirInstruction, ValueId};
    fn walk(
        function: &crate::mir::MirFunction,
        id: BasicBlockId,
        mut allocations: Vec<ValueId>,
        mut homes: Vec<ValueId>,
        mut released: Vec<ValueId>,
        pending_fault: bool,
        depth: usize,
    ) -> usize {
        assert!(depth < 64, "selected straight-line cleanup cannot cycle");
        for instruction in function.blocks[&id].all_instructions() {
            match instruction {
                MirInstruction::InvokeNormalResult { dst, .. } => allocations.push(*dst),
                MirInstruction::Copy { dst, src } if allocations.contains(src) => homes.push(*dst),
                MirInstruction::Invoke {
                    operation: InvokeOperation::HomeRelease { value, .. },
                    normal_landing,
                    fault_landing,
                    ..
                } => {
                    released.push(*value);
                    let normal = walk(
                        function,
                        *normal_landing,
                        allocations.clone(),
                        homes.clone(),
                        released.clone(),
                        pending_fault,
                        depth + 1,
                    );
                    let fault = walk(
                        function,
                        *fault_landing,
                        allocations,
                        homes,
                        released,
                        true,
                        depth + 1,
                    );
                    return normal + fault;
                }
                MirInstruction::Invoke {
                    operation: InvokeOperation::ReclaimUnpublished { .. },
                    ..
                } => panic!("successful construction must not reclaim unpublished storage"),
                MirInstruction::Invoke { normal_landing, .. } => {
                    return walk(
                        function,
                        *normal_landing,
                        allocations,
                        homes,
                        released,
                        pending_fault,
                        depth + 1,
                    )
                }
                MirInstruction::Jump { target, .. } => {
                    return walk(
                        function,
                        *target,
                        allocations,
                        homes,
                        released,
                        pending_fault,
                        depth + 1,
                    )
                }
                MirInstruction::Return { .. } | MirInstruction::ReturnFault { .. } => {
                    assert_eq!(homes.len(), 2);
                    homes.reverse();
                    assert_eq!(
                        released, homes,
                        "each completed Home releases once in reverse order"
                    );
                    assert_eq!(
                        matches!(instruction, MirInstruction::ReturnFault { .. }),
                        pending_fault,
                        "later successful cleanup cannot swallow an earlier Fault"
                    );
                    return 1;
                }
                _ => {}
            }
        }
        panic!("cleanup path must end in a typed terminal")
    }
    assert_eq!(
        walk(
            function,
            function.entry_block,
            vec![],
            vec![],
            vec![],
            false,
            0
        ),
        4,
        "both outcomes of both releases must reach a terminal"
    );
}

include!("brand_catalog_owned_children_tests.rs");

include!("brand_catalog_tail_tests.rs");
include!("brand_catalog_selected_new_argument_tests.rs");
include!("brand_catalog_mixed_result_class_tests.rs");

#[path = "brand_catalog_construction_fault_tests.rs"]
mod construction_fault_tests;
include!("brand_catalog_array_i64_tests.rs");

pub(in crate::mir) const STORED_BORROWED_LOCAL_SOURCE: &str = "box Item { value: i64 birth() { me.value = 5 } }
        box Leaf { flag: i64 birth() { me.flag = 0 }
            maybe(p: Item) { if p == null { return null } return p } }
        box Parent { child: Leaf birth() { me.child = new Leaf() }
            run(p: Item) { local same = me.child.maybe(p) return 0 } }
        static box Main { main() { local parent = new Parent() local item = new Item()
            return parent.run(item) } }";

fn has_return_fields(ledger: &crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1) -> bool {
    ledger.root_completion_for_test().cleanup().root_flow().is_some_and(|flow|
        flow.source_expression_fields().any(|required| matches!(required.plan().root(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue, .. })))
}

/// A counted local Array of proved I64 pushes lowers each Push once as a
/// checked Scalar write, and the closed executable issues its V4 input. Text
/// and I64 never share one holder; an escaping holder stays refused.
#[test]
fn counted_local_integer_pushes_lower_as_checked_scalar_writes() {
    use crate::mir::instruction::{ArrayElementWriteValueV1, InvokeOperation};
    use crate::mir::{ArrayElementWriteKind, MirInstruction};
    let compile = |text: &str| {
        let source = crate::mir::test_support::callable_source(text, ParserBuildConfig::default());
        crate::mir::MirCompiler::with_options(false).compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .for_closed_app_executable(),
            |view, verification| {
                verification.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let main = view.module().functions.get("main").ok_or("main")?;
                let pushes = main.blocks.values().filter_map(|block| block.terminator.as_ref()).filter(|terminator| matches!(terminator,
                    MirInstruction::Invoke { operation: InvokeOperation::ArrayElementWrite {
                        kind: ArrayElementWriteKind::Push, index: None, value: ArrayElementWriteValueV1::Scalar(_), .. }, .. })).count();
                Ok((pushes, view.issue_lifecycle_physical_abi_input().is_ok()))
            },
        ).map(|outcome| match outcome {
            crate::mir::NormalPublishedCompileOutcome::Consumed(seen) => seen,
            crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(_) => (0, false),
        })
    };
    let checked = compile("static box Main { main() { local a = new ArrayBox() a.push(10) a.push(20) print(a.length()) return 0 } }")
        .expect("plain I64 holder");
    assert_eq!(checked, (2, true), "two checked Scalar pushes and a V4 input");
    let mixed = compile("static box Main { main() { local a = new ArrayBox() a.push(1) a.push(\"x\") return 0 } }");
    assert!(!matches!(mixed, Ok((count, _)) if count > 0), "Text and I64 never share one holder: {mixed:?}");
    let escaped = compile("static box Main { take(a) { return 0 } main() { local a = new ArrayBox() a.push(1) me.take(a) return 0 } }");
    assert!(format!("{escaped:?}").contains("array-holder/append-source"), "{escaped:?}");
    // No consumer takes a plain read as Main's return value: Resolve refuses
    // that use by name instead of leaving an unconsumed package row.
    for element in ["3", "\"x\""] {
        let returned = compile(&format!(
            "static box Main {{ main() {{ local a = new ArrayBox() a.push({element}) return a.get(0) }} }}"));
        let text = format!("{returned:?}");
        assert!(returned.is_err() && !text.contains("callable-semantic-package/port"), "{element}: {text}");
    }
}
