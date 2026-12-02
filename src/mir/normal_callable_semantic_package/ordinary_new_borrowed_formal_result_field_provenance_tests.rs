#[test]
fn original_return_field_requests_keep_nested_expression_plans_before_qualification() {
    for (body, requested) in [
        ("return me.child.n", true),
        ("return me.child.n + me.child.n", true),
        ("if true { return me.child.n + 1 } return me.child.n", true),
        ("return 1 + 2", false),
        ("local other = new Leaf() return other.n", false),
    ] {
        // A Bool Birth store deliberately prevents numeric qualification.
        // Passive original source requests must survive that refusal.
        let text = format!("box Leaf {{ n: i64 birth() {{ me.n = true }} }}
            box Parent {{ child: Leaf = new Leaf() birth() {{ }} read() {{ {body} }} }}
            static box Main {{ main() {{ return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let contract = package.parameter_contracts.iter().find(|row| matches!(
            package.selected.key_for_batch_slot(row.batch_slot),
            Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key))
                if key.owner() == "Parent" && key.name() == "read")).unwrap();
        let originals = original::prepare_original_returns_v1(package.batch(), &package.selected, &package.parameter_contracts);
        let loan = originals[&contract.owner].as_ref().unwrap();
        // Computed non-field Returns also retain passive plans now; only
        // the original field request belongs to this field-authority test.
        let field_loan = loan.as_ref().filter(|loan| loan.field_plans().next().is_some());
        assert_eq!(field_loan.is_some(), requested, "{body}");
        if let Some(loan) = field_loan {
            assert_eq!(loan.field_plans().count(), if body.contains("if true") { 2 } else { 1 });
            for plan in loan.field_plans() {
                assert!(Rc::ptr_eq(loan.plan(plan.nodes()[0].site()).unwrap(), plan));
            }
            assert!(package.ordinary_new_claim_ledger.borrowed_i64_results[&contract.owner].is_err(),
                "passive source request cannot grant numeric result: {body}");
        }
    }
    for (body, class) in [
        ("if true { return false } return true", BorrowedResultClassV1::Bool),
        ("if true { return 7 } return 1", BorrowedResultClassV1::I64),
    ] {
        let text = format!("box Counter {{ birth() {{ }} read(p) {{ {body} }} }}
            static box Main {{ main() {{ local c = new Counter() local s = \"text\" c.read(s.substring(0, s.length())) return 0 }} }}");
        let mut package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let owner = package.parameter_contracts.iter().find(|row| matches!(
            package.selected.key_for_batch_slot(row.batch_slot),
            Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) if key.name() == "read")).unwrap().owner;
        let results = &mut Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap().borrowed_i64_results;
        let proof = results.get_mut(&owner).unwrap().as_mut().unwrap();
        assert_eq!(proof.class, class);
        assert_eq!(proof.returns.len(), 2);
        assert!(proof.original_return.as_ref().unwrap().is_literal_scalar_v1());
        proof.verify_original_return_v1().unwrap();
        // A shared original loan must not make a lost Return invisible merely
        // because this source has no field expressions to corroborate.
        proof.source_facts = Rc::new((*proof.source_facts).clone());
        proof.source_facts_mut_for_test().returns = proof.returns[..1].to_vec().into_boxed_slice();
        assert!(proof.verify_original_return_v1().is_err());
    }
}

#[test]
fn canonical_field_return_rejects_lost_or_substituted_original_source() {
    use crate::mir::resolved_semantics::OwnedExprSiteV1;
    let mut package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
        "box Counter { n: i64 m: i64 birth() { me.n = 0 me.m = 1 } }
         static box Main { main() { local c = new Counter() if true { return c.n } return c.m } }").unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    let (owner, canonical) = ledger.terminal_relation_index.iter()
        .find(|(_, relations)| relations.len() == 2).map(|(owner, relations)| (*owner, Rc::clone(relations))).unwrap();
    let exits: Vec<_> = canonical.keys().cloned().collect();
    let slot = package.parameter_contracts.iter().find(|row| row.owner == owner).unwrap().batch_slot;
    package.with_function_source_facts(slot, owner, |facts| {
        for exit in &exits {
            let original = ledger.borrow_return_expression_evaluation_v1(owner, exit).unwrap().unwrap();
            let root = OwnedExprSiteV1::new(owner, original.source().nodes()[0].site().clone());
            let evaluation = facts.evaluation(&root).unwrap();
            assert!(std::ptr::eq(evaluation, original.as_ref()));
            assert_eq!(evaluation.ordered_nodes(), original.ordered_nodes());
            for (node, source) in original.source().nodes().iter().enumerate() {
                let read = OwnedExprSiteV1::new(owner, source.site().clone());
                let queried = facts.borrow_support(&root, &read);
                match original.references().get(&node) {
                    Some(reference) => assert!(std::ptr::eq(queried.unwrap(), reference)),
                    None => assert!(matches!(queried, Err(crate::mir::normal_callable_semantic_package::
                        function_facts::SourceFactMissV1::Absent))),
                }
            }
        }
    }).unwrap();
    let ledger = Rc::get_mut(&mut package.ordinary_new_claim_ledger).unwrap();
    Rc::make_mut(ledger.terminal_relation_index.get_mut(&owner).unwrap()).remove(&exits[0]);
    assert!(ledger.return_expression_evaluation_v1(owner, &exits[0]).unwrap().is_none(),
        "a missing indexed exit cannot use a sibling or root receipt");
    ledger.terminal_relation_index.insert(owner, Rc::clone(&canonical));
    Rc::make_mut(ledger.terminal_relation_index.get_mut(&owner).unwrap())
        .insert(exits[0].clone(), canonical[&exits[1]].clone());
    assert!(ledger.return_expression_evaluation_v1(owner, &exits[0]).unwrap_err()
        .contains("expression/residence-original-pair"));
    assert!(ledger.return_expression_evaluation_v1(owner, &exits[1]).unwrap().is_some());
}

#[test]
fn nested_result_fields_keep_object_identity_separate_from_numeric_writers() {
    for (body, text_only, nullable_text) in [
        ("local out = \"雪\" return out", true, false),
        ("local out = \"雪\" out = \"🐱\" return out", true, false),
        ("local out = \"\" local i = 0 loop(i < 2) { out = out + \"x\" i = i + 1 } return out", true, false),
        ("local out = 7 return out", false, false),
        ("local out = \"雪\" out = 7 return out", false, false),
        ("if true { return null } return \"x\"", false, true),
        ("if true { return null } return 7", false, false),
    ] {
        let text = format!("box Counter {{ birth() {{ }} read() {{ {body} }} }} static box Main {{ main() {{ return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let owner = package.parameter_contracts.iter().find(|row| matches!(
            package.selected.key_for_batch_slot(row.batch_slot),
            Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) if key.owner() == "Counter" && key.name() == "read")).unwrap().owner;
        let original = ledger.borrowed_i64_results.original_return_source_v1(&owner).unwrap().unwrap();
        assert_eq!(original.is_text_return_v1(ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap()), text_only, "{body}");
        assert_eq!(original.is_nullable_text_return_request_v1(ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap()), nullable_text, "{body}");
        let foreign = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        assert!(!original.is_text_return_v1(foreign.ordinary_new_claim_ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap()),
            "an equal-shaped foreign flow cannot lend this local Return class");
    }
    // All original writer RHSs, rather than only Birth, decide this class.
    for (replacement, expected) in [("\"雪\"", true), ("7", false)] {
        let text = format!("box Page {{ init {{ value }} birth() {{ me.value = \"\" }}
            change() {{ me.value = {replacement} }} }}
            static box Main {{ main() {{ local page = new Page() return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let field = ledger.field_value_source("Page", "value").unwrap().as_ref().unwrap();
        assert_eq!(field.writers().count(), 2);
        let ingress = ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap();
        let sum = ingress.source_field_value_sum_v1(&ledger.field_write_claims, field).expect("all writer RHSs close");
        assert_eq!(sum.text_only(), expected, "replacement={replacement}: {sum:?}");
        let text_source = crate::mir::normal_callable_semantic_package::TextFieldValueSourceV1::lend(
            ingress, &ledger.field_write_claims, field);
        assert_eq!(text_source.is_some(), expected);
        if let Some(source) = &text_source {
            assert_eq!(source.field(), field.field());
            assert!(source.recheck(ingress, &ledger.field_write_claims, "value"));
            assert!(!source.recheck(ingress, &ledger.field_write_claims, "other"));
        }
        if expected {
            let foreign = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
            let other = &foreign.ordinary_new_claim_ledger;
            assert!(!text_source.as_ref().unwrap().recheck(ingress, &other.field_write_claims, "value"));
            let catalog = crate::mir::callable_parameter_contract::issue_callable_parameter_contract_v1(package.batch()).unwrap();
            let entries = crate::mir::resolved_semantics::CallableHomeAbiIssuerV1::issue_source_entry_home_catalog_v1(package.batch(), &catalog).unwrap();
            let contract = package.parameter_contracts.iter().find(|row| matches!(
                package.selected.key_for_batch_slot(row.batch_slot),
                Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key))
                    if key.owner() == "Page" && key.name() == "change")).unwrap();
            let home = entries.for_batch_slot(contract.batch_slot).unwrap();
            let receiver = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::entry_receiver_box_proof(
                &package.selected, package.batch(), Some(home), contract.batch_slot).unwrap();
            let entry = package.batch().with_lowering_input(contract.batch_slot, |input| {
                let assignment = &input.body_shape().unwrap().assignment_sources()[0];
                let original = ledger.field_write_claims.original_write_source_v1(input.owner(), assignment.target_site()).unwrap().unwrap();
                let root = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::ExpressionFieldRootSourceV1::issue_entry_v1(
                    package.instance_constructors(), receiver, home, input.owner(), receiver.0, field.field()).unwrap();
                crate::mir::normal_callable_semantic_package::EntryFieldWriteSourceV1::issue(
                    input, original, root, field.field(), None,
                    crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_write_claim::EntryFieldWriteValueSourceV1::Text(
                        text_source.as_ref().unwrap().clone())).unwrap()
            }).unwrap();
            entry.recheck(ledger).unwrap();
            assert!(entry.recheck(other).is_err());
            let completion = ledger.completion_source_for_owner_v1(contract.owner).unwrap();
            let plan = completion.cleanup().root_flow().unwrap().expression_plans().iter()
                .find(|plan| plan.field_write_frame().is_some()).unwrap();
            assert!(plan.field_write_frame().unwrap().entry().unwrap().text_value().is_some());
            assert!(plan.field_write_rhs().unwrap().is_consistent(entry.source()));
            assert!(std::ptr::eq(plan.evaluation().unwrap(), plan.field_write_rhs().unwrap().evaluation().unwrap()));
            assert!(ingress.source_field_value_sum_v1(&other.field_write_claims,
                other.field_value_source("Page", "value").unwrap().as_ref().unwrap()).is_none());
        }
    }
    for (birth, extra, returned, expected) in [
        ("0", "", "me.child.n + me.child.n", true),
        ("0", "me.child.seed()", "me.child.n + me.child.n", true),
        ("true", "", "me.child.n + me.child.n", false),
        ("0", "", "me.child + 1", false),
    ] {
        let text = format!("box Leaf {{ n: i64 birth() {{ me.n = {birth} }} seed() {{ return 0 }} }}
            box Parent {{ child: Leaf = new Leaf() birth() {{ {extra} }}
                read() {{ return {returned} }} }}
            static box Main {{ main() {{ local leaf = new Leaf() return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let owner = package.parameter_contracts.iter().find(|row| matches!(
            package.selected.key_for_batch_slot(row.batch_slot),
            Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key))
                if key.owner() == "Parent" && key.name() == "read")).unwrap().owner;
        let context = package.ordinary_new_claim_ledger.borrowed_i64_results.field_candidates.as_ref().unwrap();
        let original_objects = context.object_sources();
        assert!(Rc::ptr_eq(original_objects, package.ordinary_new_claim_ledger.field_write_claims.object_sources()));
        assert!(original_objects[&("Parent".into(), "child".into())].field().is_some());
        if !extra.is_empty() {
            assert!(package.instance_constructors().rows().iter().find(|row| row.box_name() == "Parent")
                .unwrap().construction().is_err(), "source class is independent of whole Birth admission");
        }
        let result = &package.ordinary_new_claim_ledger.borrowed_i64_results[&owner];
        assert_eq!(result.is_ok(), expected, "{birth}/{extra}: {result:?}");
        if expected {
            let proof = result.as_ref().unwrap();
            proof.require_source_i64_v1().unwrap();
            let expression = &proof.expressions[0];
            let ingress = package.ordinary_new_claim_ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap();
            assert!(ingress.source_field_value_sum_v1(&package.ordinary_new_claim_ledger.field_write_claims,
                &context.sources()[&("Leaf".into(), "n".into())]).is_some_and(|sum| sum.signed_only()));
            assert_eq!(expression.fields().cloned().collect::<BTreeSet<_>>(),
                BTreeSet::from([("Leaf".into(), "n".into())]));
            assert!(!proof.field_component.as_ref().unwrap().fields.contains(&("Parent".into(), "child".into())),
                "intermediate object Identity must never enter numeric closure");
            assert!(expression.fields_match(context.sources(), original_objects));
            let foreign = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
            assert!(!expression.fields_match(context.sources(),
                foreign.ordinary_new_claim_ledger.field_write_claims.object_sources()),
                "equal-shaped foreign object source cannot replace original proof");
            let mut erased = original_objects.as_ref().clone();
            erased.remove(&("Parent".into(), "child".into()));
            assert!(!expression.fields_match(context.sources(), &Rc::new(erased)),
                "an erased original object edge cannot retain numeric result credit");
        }
    }
    // The same admitted Map-local result cannot borrow an equal-shaped foreign field source.
    let map_source = r#"
        box Item { value: i64 birth() { me.value = 1 } }
        box Holder {
            init { stats }
            birth() { me.stats = new MapBox() }
            add(key) { local value = new Item() me.stats.set(key, value) return 0 }
            probe() { local key = "seed" local item = me.stats.get(key) if item == null { return 0 } return item.value + 1 }
        }
        static box Main { main() { return 0 } }
    "#;
    let map_package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(map_source).unwrap();
    let map_owner = map_package.parameter_contracts.iter().find(|row| matches!(
        map_package.selected.key_for_batch_slot(row.batch_slot),
        Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key))
            if key.owner() == "Holder" && key.name() == "probe")).unwrap().owner;
    let results = &map_package.ordinary_new_claim_ledger.borrowed_i64_results;
    let context = results.field_candidates.as_ref().unwrap();
    let expression = &results[&map_owner].as_ref().unwrap().expressions[0];
    assert!(expression.fields_match(context.sources(), context.object_sources()));
    let foreign = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(map_source).unwrap();
    let foreign_context = foreign.ordinary_new_claim_ledger.borrowed_i64_results.field_candidates.as_ref().unwrap();
    let mut sources = context.sources().clone();
    let field = ("Holder".into(), "stats".into());
    sources.insert(field.clone(), Rc::clone(&foreign_context.sources()[&field]));
    assert!(!expression.fields_match(&sources, context.object_sources()));
    // A get keeps its Null alternative unless the same original count guard
    // proves the constant index on the surviving path. This is source proof,
    // independent of whether an unused helper has a physical Return packet.
    for (body, expected) in [
        ("if me.values.length() == 0 { return \"\" } return me.values.get(0)", true),
        ("if me.values.length() <= 2 { return \"\" } return me.values.get(2)", true),
        ("return me.values.get(0)", false),
        ("if me.other.length() == 0 { return \"\" } return me.values.get(0)", false),
        ("if me.values.length() == 0 { local unused = 0 } return me.values.get(0)", false),
        ("if me.values.length() == 0 { return \"\" } me.values.push(\"y\") return me.values.get(0)", false),
        ("if me.values.length() == 0 { return \"\" } return me.values.get(1)", false),
        ("if me.values.length() == 0 { return \"\" } local i = 0 loop(i < 1) { local v = me.values.get(0) me.values.push(\"y\") i = i + 1 } return \"\"", true),
    ] {
        let text = format!("box Page {{ init {{ values, other }} birth() {{ me.values = new ArrayBox() me.other = new ArrayBox() }}
            seed() {{ me.values.push(\"x\") me.other.push(\"x\") }} read() {{ {body} }} }}
            static box Main {{ main() {{ return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(&text).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let owner = package.parameter_contracts.iter().find(|row| matches!(
            package.selected.key_for_batch_slot(row.batch_slot),
            Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) if key.owner() == "Page" && key.name() == "read")).unwrap().owner;
        let ingress = ledger.borrowed_formal_source.as_ref().unwrap().as_ref().unwrap();
        let original = ledger.borrowed_i64_results.original_return_source_v1(&owner).unwrap().unwrap();
        assert_eq!(original.is_text_return_v1(ingress), expected, "{body}");
        for (site, method) in package.batch().with_lowering_input(
            package.parameter_contracts.iter().find(|row| row.owner == owner).unwrap().batch_slot,
            |input| input.function().method_calls().map(|(site, method)| (site.clone(), method.selector().to_owned())).collect::<Vec<_>>(),
        ).unwrap() {
            if method != "get" { continue; }
            if body.contains("loop(") {
                let core = ingress.ordinary_core_source_v1(&OwnedExprSiteV1::new(owner, site)).unwrap();
                assert!(!core.operands().field_array_access_v1().unwrap().get_is_in_bounds_v1(),
                    "a guard outside a repeated container does not certify each iteration");
            }
        }
    }
}
