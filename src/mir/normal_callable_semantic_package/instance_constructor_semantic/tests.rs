use super::*;
use crate::mir::instance_constructor_abi::InstanceConstructorAbiV1;
use super::super::instance_construction::{ConstructionCompletionV1, ConstructionPlanV1};
use crate::mir::normal_callable_semantic_package::{BirthAbiHandoffV1, ConstructionStoreRhsV1};

#[test]
fn birth_formal_contracts_keep_declarations_separate_from_i64_store_requirements() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Pair { left: i64\nright: i64\nbirth(left: i64, right) { me.left = left\nme.right = right } }",
    )
    .unwrap();
    let row = package
        .instance_constructors()
        .rows()
        .iter()
        .find(|row| row.box_name() == "Pair")
        .unwrap();
    let [left, right] = row.formal_contracts() else {
        panic!("two source-issued formal contracts");
    };
    assert_eq!(left.ordinal(), 0);
    assert_eq!(left.declaration(), BirthFormalDeclarationClassV1::ExactI64);
    assert!(matches!(
        left.uses(),
        BirthFormalUseCoverageV1::I64FieldStores { sites } if sites.len() == 1
    ));
    assert_eq!(
        left.disposition(),
        BirthFormalPhysicalDispositionV1::DeferredActualBinding
    );
    assert_eq!(right.ordinal(), 1);
    assert_eq!(
        right.declaration(),
        BirthFormalDeclarationClassV1::Unannotated,
        "an i64 field store is a use requirement, not a formal declaration"
    );
    assert!(matches!(
        right.uses(),
        BirthFormalUseCoverageV1::I64FieldStores { sites } if sites.len() == 1
    ));
    assert_eq!(
        right.disposition(),
        BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
    );
}

#[test]
fn birth_formal_contracts_preserve_unused_and_uncovered_source_without_specializing_actuals() {
    let unused = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Pair { birth(left: i64, right) {} }",
    )
    .unwrap();
    let unused = unused.instance_constructors().rows()[0].formal_contracts();
    assert!(matches!(unused[0].uses(), BirthFormalUseCoverageV1::NoUse));
    assert!(matches!(unused[1].uses(), BirthFormalUseCoverageV1::NoUse));
    assert!(unused.iter().all(|contract| {
        contract.disposition() == BirthFormalPhysicalDispositionV1::DeferredActualBinding
    }));

    let uncovered = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Page { value: i64\nbirth(value) { local saved = value } }",
    )
    .unwrap();
    let contract = &uncovered.instance_constructors().rows()[0].formal_contracts()[0];
    assert_eq!(
        contract.declaration(),
        BirthFormalDeclarationClassV1::Unannotated
    );
    assert!(matches!(
        contract.uses(),
        BirthFormalUseCoverageV1::UncoveredSelectedBody
    ));
    assert_eq!(
        contract.disposition(),
        BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
    );

    let repeated = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Repeat { first: i64\nsecond: i64\nbirth(value) { me.first = value\nme.second = value } }",
    )
    .unwrap();
    let contract = &repeated.instance_constructors().rows()[0].formal_contracts()[0];
    assert!(matches!(
        contract.uses(),
        BirthFormalUseCoverageV1::I64FieldStores { sites } if sites.len() == 2
    ));
}

#[test]
fn birth_formal_usize_declaration_stays_explicit_unsupported_not_exact_i64() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Page { value: i64\nbirth(value: usize) { me.value = value } }",
    )
    .unwrap();
    let contract = &package.instance_constructors().rows()[0].formal_contracts()[0];
    assert_eq!(
        contract.declaration(),
        BirthFormalDeclarationClassV1::ExplicitUnsupported,
        "usize is admitted by the parameter contract, but the birth i64 formal lane must not alias it"
    );
}

#[test]
fn birth_handoff_rejects_retained_formal_contract_drift() {
    let mut package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Pair { birth(left, right) {} }",
    )
    .unwrap();
    let row = &mut package.instance_constructors.rows[0];
    row.formal_contracts.swap(0, 1);
    let target = row.published_birth_key().unwrap().clone();
    assert_eq!(
        BirthAbiHandoffV1::issue(row, target, InstanceConstructorAbiV1::issue(2).unwrap(),),
        Err("formal-contract")
    );
}

#[test]
fn definition_transfer_rejects_foreign_context_and_missing_empty_payload() {
    use super::super::NormalCallableSemanticPackageInstallIssueV1;
    use crate::mir::builder::CompilationContext;
    let issue =
        || super::super::brand_catalog_tests::issue_with_brand_catalog("box Empty {}").unwrap();
    let mut own_context = CompilationContext::new();
    let own = issue().prepare_install_with_consumer(&mut own_context, None).unwrap().commit();
    let mut foreign_context = CompilationContext::new();
    let _foreign = issue()
        .prepare_install_with_consumer(&mut foreign_context, None)
        .unwrap()
        .commit();
    let mut port = own.begin_lowering(&own_context).unwrap();
    assert!(port
        .take_object_definitions(&foreign_context)
        .unwrap_err()
        .contains("object-definitions/foreign-package"));
    assert!(own.instance_constructors().has_pending_object_definitions());
    let payload = port.take_object_definitions(&own_context).unwrap();
    assert_eq!(payload.len(), 1);
    assert!(payload[0].fields().is_empty());
    assert!(port.take_object_definitions(&own_context).is_err());
    port.complete().unwrap();

    let mut pending_context = CompilationContext::new();
    let pending = issue()
        .prepare_install_with_consumer(&mut pending_context, None)
        .unwrap()
        .commit();
    assert_eq!(
        pending.begin_lowering(&pending_context).unwrap().complete(),
        Err(NormalCallableSemanticPackageInstallIssueV1::ObjectDefinitionsNotConsumed)
    );
}

#[test]
fn object_identity_covers_distinct_boxes_and_rejects_foreign_same_index() {
    let text = "box First { value: i64\nbirth(x) { me.value = x } }\nbox Second { value: i64\nbirth(x) { me.value = x } }\nbox Empty {}";
    let own = super::super::brand_catalog_tests::issue_with_brand_catalog(text).unwrap();
    let foreign = super::super::brand_catalog_tests::issue_with_brand_catalog(text).unwrap();
    let batch = &own.instance_constructors;
    let mut ids = std::collections::BTreeSet::new();
    for (index, name) in ["First", "Second", "Empty"].into_iter().enumerate() {
        let source = batch.box_sources.row_for(name).unwrap().unwrap();
        let id = batch.object_for(source).unwrap();
        assert_eq!(id.declaration_index() as usize, index);
        assert!(ids.insert(id));
        let arity = if name == "Empty" { 0 } else { 1 };
        let plan = batch
            .construction_for(source, arity)
            .unwrap()
            .as_ref()
            .unwrap();
        assert_eq!(plan.object(), id);
        assert!(plan
            .stores()
            .iter()
            .all(|store| store.field().object() == id));
        let foreign_source = foreign
            .instance_constructors
            .box_sources
            .row_for(name)
            .unwrap()
            .unwrap();
        assert_eq!(
            foreign
                .instance_constructors
                .object_for(foreign_source)
                .unwrap(),
            id,
            "the raw number is module-local, not a membership proof"
        );
        assert_eq!(
            batch.object_for(foreign_source),
            Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)
        );
        assert_eq!(
            batch.with_source_object_definition(foreign_source, |_, _| ()),
            Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)
        );
    }
    assert_eq!(ids.len(), 3);
    let definitions = batch.take_object_definitions().unwrap();
    assert_eq!(definitions.len(), 3);
    assert_eq!(definitions[0].diagnostic_name(), "First");
    assert_eq!(
        definitions[1].fields()[0].declared_type_name.as_deref(),
        Some("i64")
    );
    assert!(definitions[2].fields().is_empty());
    assert!(batch.take_object_definitions().is_none());
    let source = batch.box_sources.row_for("First").unwrap().unwrap();
    assert_eq!(
        batch.with_source_object_definition(source, |_, _| ()),
        Err(InstanceConstructorBirthLookupErrorV1::ObjectDefinitionsTransferred)
    );
    assert_eq!(
        batch.object_sources.len(),
        3,
        "taking payload preserves exact claim linkage"
    );
}

#[test]
fn construction_plan_retains_declaration_order_and_source_store_cutpoints() {
    for (fields, body, expected) in [
        (
            "left: i64\nright: i64",
            "me.left = value\nme.right = 2",
            vec![0, 1],
        ),
        (
            "east: i64\nwest: i64",
            "me.west = 2\nme.east = value",
            vec![1, 0],
        ),
    ] {
        let source = format!("box Page {{ {fields}\nbirth(value) {{ {body} }} }}");
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(&source).unwrap();
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
        let plan = batch.construction_for(parent, 1).unwrap().as_ref().unwrap();
        let original = batch.construction_source_for(parent, 1).unwrap().as_ref().unwrap();
        assert_eq!(original.completion(), &ConstructionCompletionV1::InitializedFields);
        assert!(std::rc::Rc::ptr_eq(original, batch.construction_source_for(parent, 1).unwrap().as_ref().unwrap()));
        assert_eq!(
            plan.field_demands(),
            &[crate::mir::resolved_semantics::HomeDemandV1::Trivial; 2]
        );
        assert_eq!(
            plan.stores()
                .iter()
                .map(|store| store.field().declaration_ordinal())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(plan.object(), batch.object_for(parent).unwrap());
        assert!(plan
            .stores()
            .iter()
            .all(|store| store.field().object() == plan.object()));
        assert_ne!(
            plan.stores()[0].assignment().unwrap().statement_site(),
            plan.stores()[1].assignment().unwrap().statement_site()
        );
        assert_eq!(
            plan.stores()
                .iter()
                .map(|store| store.rhs().clone())
                .collect::<Vec<_>>(),
            match expected.as_slice() {
                [0, 1] => vec![
                    plan.stores()[0].rhs().clone(),
                    ConstructionStoreRhsV1::LiteralI64(2),
                ],
                [1, 0] => vec![
                    ConstructionStoreRhsV1::LiteralI64(2),
                    plan.stores()[1].rhs().clone(),
                ],
                _ => unreachable!(),
            }
        );
        let parameter_index = if expected == [0, 1] { 0 } else { 1 };
        let parameter = &plan.stores()[parameter_index];
        let ConstructionStoreRhsV1::Parameter { site, .. } = parameter.rhs() else {
            panic!("expected parameter RHS at field index {parameter_index}");
        };
        assert_eq!(site, parameter.assignment().unwrap().value_site());
        assert_ne!(parameter.receiver_site(), Some(site));
        assert!(plan.reclaims_unpublished_outer_storage());
        let row = batch.birth_for(parent, 1).unwrap().unwrap();
        assert_eq!(
            plan.constructor(),
            Some(&(row.source_id().clone(), row.source.forest.roots()[0]))
        );
    }
    let package =
        super::super::brand_catalog_tests::issue_with_brand_catalog("box Empty {}").unwrap();
    let batch = &package.instance_constructors;
    let parent = batch.box_sources.row_for("Empty").unwrap().unwrap();
    let plan = batch.construction_for(parent, 0).unwrap().as_ref().unwrap();
    assert!(plan.field_demands().is_empty() && plan.stores().is_empty());
    assert!(plan.constructor().is_none());
    assert_eq!(batch.construction_source_for(parent, 0).unwrap().as_ref().unwrap().completion(),
        &ConstructionCompletionV1::InitializedFields);
    for declaration in ["box Pair { left: i64\nright: i64 }", "box Pair { east: i64\nwest: i64 }"] {
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(declaration).unwrap();
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Pair").unwrap().unwrap();
        let source = batch.construction_source_for(parent, 0).unwrap();
        let original = source.as_ref().unwrap();
        assert!(std::rc::Rc::ptr_eq(original,
            batch.construction_source_for(parent, 0).unwrap().as_ref().unwrap()));
        let ConstructionCompletionV1::AllocationOnly { fields } = original.completion() else {
            panic!("no-Birth declared scalar source must retain allocation-only completion");
        };
        assert_eq!(fields.iter().map(|source| source.field().declaration_ordinal()).collect::<Vec<_>>(), [0, 1]);
        assert!(fields.iter().all(|source| source.field().object() == batch.object_for(parent).unwrap()));
        for source in fields {
            assert_eq!(original.allocation_only_i64_field(source.name()), Some(source.field()));
        }
        assert!(original.allocation_only_i64_field("absent").is_none());
        assert!(original.constructor().is_none() && original.stores().is_empty() && original.steps().is_empty());
        assert_eq!(batch.construction_for(parent, 0).unwrap(),
            &Err(super::super::instance_construction::ConstructionUnavailableV1::InitializationContractMissing));
        assert!(ConstructionPlanV1::without_child_calls(source).is_err());
        assert!(ConstructionPlanV1::qualify_ordered_unit_calls_v1(source,
            |_, _| panic!("allocation-only cannot qualify through child calls")).unwrap().is_err());
        assert_eq!(batch.construction_source_for(parent, 1),
            Err(InstanceConstructorBirthLookupErrorV1::BirthArityMismatch));
    }
    assert!(
        plan.reclaims_unpublished_outer_storage(),
        "no fields is not no construction cleanup"
    );
}

#[test]
fn construction_plan_keeps_unavailable_dependencies_out_of_empty_cleanup() {
    use super::super::instance_construction::ConstructionUnavailableV1 as U;
    let mut failures = Vec::new();
    for (source, expected) in [
        ("box Page { value: i64 }", U::InitializationContractMissing),
        ("box Page { value: usize }", U::InitializationContractMissing),
        ("box Page { value: ArrayBox }", U::InitializationContractMissing),
        ("box Page { value }", U::InitializationContractMissing),
        (
            "box Page { value: i64\nbirth() {} }",
            U::InitializationContractMissing,
        ),
        (
            "box Page { value: i64\nbirth() { return } }",
            U::InitializationContractMissing,
        ),
        (
            "box Page { value: i64\nbirth() { me.value = [1] } }",
            U::StoreValueUnsupported,
        ),
        (
            "box Page { value: i64\nbirth(other) { other.value = 1 } }",
            U::BodyFormUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.value = new Page() } }",
            U::FieldContractUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.value = fn() { return 1 } } }",
            U::BodyFormUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.value = 1 + 2 } }",
            U::StoreValueUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.value += 1 } }",
            U::BodyFormUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.value = 1\nme.value = 2 } }",
            U::ReplacementStoreUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { local x = 1\nme.value = x } }",
            U::BodyFormUnsupported,
        ),
        (
            "box Page { value: i64\nbirth() { me.other = 1 } }",
            U::SourceRelationMissing,
        ),
    ] {
        let package = match super::super::brand_catalog_tests::issue_with_brand_catalog(source) {
            Ok(package) => package,
            Err(error) => {
                failures.push(format!("source {source}: {error:?}"));
                continue;
            }
        };
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
        let arity = batch
            .rows
            .iter()
            .find(|row| row.kind() == ConstructorSourceKindV1::Birth)
            .map_or(0, |row| row.source_arity() as usize);
        let retained = batch.construction_source_for(parent, arity).unwrap();
        if matches!(source, "box Page { value: i64 }" | "box Page { value }") {
            assert!(matches!(retained.as_ref().unwrap().completion(),
                ConstructionCompletionV1::AllocationOnly { .. }));
            if source == "box Page { value }" {
                assert!(!retained.as_ref().unwrap().allocation_only_fields().is_some_and(|fields| {
                    fields.iter().all(|field| field.storage() == crate::mir::function::TypedObjectFieldStorage::I64)
                }));
                assert!(retained.as_ref().unwrap().allocation_only_i64_field("value").is_none());
            }
        } else {
            assert!(retained.is_err(), "unsupported source must not gain allocation-only completion: {source}");
        }
        let actual = batch.construction_for(parent, arity).unwrap();
        if actual != &Err(expected) {
            failures.push(format!("{source}: expected {expected:?}, got {actual:?}"));
        }
    }
    // An untyped field with one literal store is a supported Dynamic construction:
    // the Birth store survives as an initialized-fields source and a one-store plan
    // (`box Page { value\nbirth() { me.value = 1 } }` compiles to an EXE, and
    // `print(p.value)` prints `1`).
    {
        let source = "box Page { value\nbirth() { me.value = 1 } }";
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(source)
            .unwrap_or_else(|error| panic!("source {source}: {error:?}"));
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
        let retained = batch.construction_source_for(parent, 0).unwrap();
        let retained = retained.as_ref().expect("the original scalar Birth store is retained");
        assert_eq!(retained.completion(), &ConstructionCompletionV1::InitializedFields);
        assert!(retained.constructor().is_some() && retained.allocation_only_fields().is_none());
        assert_eq!(retained.stores().len(), 1);
        match batch.construction_for(parent, 0).unwrap() {
            Ok(plan) if plan.stores().len() == 1 => {}
            other => failures.push(format!("{source}: expected one literal store plan, got {other:?}")),
        }
    }
    // Declared initializers on supported scalar shapes now lower through the
    // same LiteralI64 arm instead of rejecting on the sealed trigger alone.
    for source in [
        "box Page { value: i64 = 1\nbirth() {} }",
        "box Page { value: i64 = 1 }",
    ] {
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(source)
            .unwrap_or_else(|error| panic!("source {source}: {error:?}"));
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
        let arity = batch
            .rows
            .iter()
            .find(|row| row.kind() == ConstructorSourceKindV1::Birth)
            .map_or(0, |row| row.source_arity() as usize);
        let actual = batch.construction_for(parent, arity).unwrap();
        let Ok(plan) = actual else {
            failures.push(format!("{source}: decl-init scalar must be eligible, got {actual:?}"));
            continue;
        };
        let [store] = plan.stores() else {
            failures.push(format!("{source}: expected one store, got {:?}", plan.stores()));
            continue;
        };
        if !matches!(
            store.rhs(),
            super::super::instance_construction::ConstructionStoreRhsV1::LiteralI64(1)
        ) {
            failures.push(format!("{source}: expected LiteralI64 store, got {store:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A `take` formal handed over by `me.f = move x` is gone: a later store, read or second
/// move of it is a named construction refusal, not a generic uncovered body.
#[test]
fn construction_refuses_a_take_formal_used_after_its_move() {
    use super::super::instance_construction::ConstructionUnavailableV1 as U;
    for (label, birth) in [
        ("second-move", "me.a = move x\nme.b = move x"),
        ("read-after-move", "me.a = move x\nme.n = x.v"),
    ] {
        let source = format!("box Leaf {{ v: i64 }}\nbox Page {{ a: Leaf\nb: Leaf\nn: i64\nbirth(take x: Leaf) {{ {birth} }} }}");
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(&source).unwrap();
        let batch = &package.instance_constructors;
        let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
        assert_eq!(batch.construction_source_for(parent, 1).unwrap(), &Err(U::UseAfterMove), "{label}");
    }
}

#[test]
fn construction_plan_rejects_foreign_parent_and_birth_arity_not_as_no_birth() {
    let source = "box Page { value: i64\nbirth(value) { me.value = value } }";
    let own = super::super::brand_catalog_tests::issue_with_brand_catalog(source).unwrap();
    let foreign = super::super::brand_catalog_tests::issue_with_brand_catalog(source).unwrap();
    let batch = &own.instance_constructors;
    let foreign_parent = foreign
        .instance_constructors
        .box_sources
        .row_for("Page")
        .unwrap()
        .unwrap();
    assert_eq!(
        batch.construction_for(foreign_parent, 1),
        Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)
    );
    assert_eq!(batch.construction_source_for(foreign_parent, 1),
        Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch));
    let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
    assert_eq!(batch.construction_source_for(parent, 0),
        Err(InstanceConstructorBirthLookupErrorV1::BirthArityMismatch));
    assert_eq!(
        batch.construction_for(parent, 0),
        Err(InstanceConstructorBirthLookupErrorV1::BirthArityMismatch)
    );
}

#[test]
fn constructor_lookup_rejects_foreign_or_mismatched_parent_not_as_no_birth() {
    for source in ["box Page { birth() {} }", "box Page {}"] {
        let own = super::super::brand_catalog_tests::issue_with_brand_catalog(source).unwrap();
        let foreign = super::super::brand_catalog_tests::issue_with_brand_catalog(source).unwrap();
        let row = foreign
            .batch()
            .ordinary_box_coverage()
            .row_for("Page")
            .unwrap()
            .unwrap();
        assert!(matches!(
            own.instance_constructors.birth_for(row, 0),
            Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)
        ));
    }
    let mut package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        "box Page { birth() {} } box Other { birth() {} }",
    )
    .unwrap();
    let batch = &mut package.instance_constructors;
    let page = batch.box_sources.row_for("Page").unwrap().unwrap().clone();
    let other = batch.box_sources.row_for("Other").unwrap().unwrap().clone();
    batch.rows[0].source.box_source = other;
    assert!(matches!(
        batch.birth_for(&page, 0),
        Err(InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch)
    ));
}

#[test]
fn ordinary_new_constructor_lookup_reports_missing_nonzero_birth() {
    let package =
        super::super::brand_catalog_tests::issue_with_brand_catalog("box Page {}").unwrap();
    let batch = &package.instance_constructors;
    let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
    assert!(matches!(batch.birth_for(parent, 1), Ok(None)));
}

#[test]
fn ordinary_new_constructor_lookup_rejects_source_arity_overflow() {
    let package =
        super::super::brand_catalog_tests::issue_with_brand_catalog("box Page {}").unwrap();
    let batch = &package.instance_constructors;
    let parent = batch.box_sources.row_for("Page").unwrap().unwrap();
    assert!(matches!(
        batch.birth_for(parent, usize::MAX),
        Err(InstanceConstructorBirthLookupErrorV1::SourceArityOverflow)
    ));
}

#[test]
fn constructor_loan_rejects_lost_shape_and_completion() {
    for fault in [
        "missing-shape",
        "foreign-shape",
        "missing-completion",
        "foreign-completion",
    ] {
        let mut package = super::super::brand_catalog_tests::issue_with_brand_catalog(
            "box Page { birth(value) { local saved = value } }
                 box Other { birth(value) { return 1 } }",
        )
        .unwrap();
        let (first, rest) = package.instance_constructors.rows.split_at_mut(1);
        let row = &mut first[0];
        let foreign = &mut rest[0];
        assert!(!row.source.birth_completion().unwrap().returns_value());
        assert!(foreign.source.birth_completion().unwrap().returns_value());
        let expected = match fault {
            "missing-shape" => {
                row.source.body_shapes.clear();
                "body-shape"
            }
            "foreign-shape" => {
                let shape = foreign.source
                    .body_shapes
                    .remove(&foreign.source.forest.roots()[0])
                    .unwrap();
                row.source.body_shapes.insert(row.source.forest.roots()[0], shape);
                "body-shape-owner"
            }
            "missing-completion" => {
                row.source.birth_completion = None;
                "completion-owner"
            }
            "foreign-completion" => {
                row.source.birth_completion = foreign.source.birth_completion.take();
                "completion-owner"
            }
            _ => unreachable!(),
        };
        package
            .with_normal_program_source_loan(|loan| {
                let error = package.instance_constructors().rows()[0]
                    .lowering_input(loan.program())
                    .unwrap_err();
                assert_eq!(
                    error,
                    format!("[freeze:contract][mir/instance-constructor-semantic/{expected}]")
                );
            })
            .unwrap();
    }
}
