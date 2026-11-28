//! Original initializer source contracts through the production argument port.
use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Read;
use super::*;

#[path = "ordinary_new_initializer_scalar_tests.rs"]
mod scalar_tests;

fn assert_bool_text_entry_refused(text: &str) {
    crate::runtime::ring0::ensure_global_ring0_initialized();
    let parsed = crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
        text,
        crate::parser::ParserBuildConfig::default(),
    ).unwrap();
    let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
        crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
    else { panic!("original source"); };
    let request = crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
        source, None, Default::default(),
    );
    let error = crate::mir::MirCompiler::with_options(false)
        .compile_normal(request).expect_err("Bool source does not qualify for a Text entry read");
    assert!(error.to_string().contains(
        "[ordinary-new/local-commit/expression/reference-execution-pending/text-entry-domain]"
    ), "{error}");
}

#[test]
fn initializer_text_entry_read_retains_all_incoming_and_original_alias_provenance() {
    use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
    use crate::mir::resolved_value_profile::expression_plan::{
        local_expression_source_plan_v1, ExpressionNodeSourceV1,
    };
    for (prefix, actual, sibling, accepted) in [
        ("", "\"field\"", "", true),
        ("local alias = key", "\"field\"", "", true),
        ("key = other", "\"field\"", "", false),
        ("", "null", "", true),
        ("", "true", "", true),
        ("", "7", "", true),
        (
            "",
            "\"field\"",
            "second() { return Values.caller(true, \"spare\") }",
            true,
        ),
        (
            "",
            "\"field\"",
            "relay(p) { return Values.caller(p, \"spare\") }",
            false,
        ),
    ] {
        let read_name = if prefix.contains("local alias") {
            "alias"
        } else {
            "key"
        };
        let returned = if actual == "7" { read_name } else { "0" };
        let condition = if actual == "7" {
            "if key == 7 { print(0) }"
        } else {
            ""
        };
        let text = format!(
            r#"static box Values {{
            caller(key, other) {{ {prefix} local needle = "x" + {read_name} {condition} return {returned} }}
            seed() {{ return Values.caller({actual}, "spare") }} {sibling}
        }} static box Main {{ main() {{ return 0 }} }}"#
        );
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            &text, crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable,
        ).unwrap();
        let bool_input = actual == "true" || sibling.starts_with("second(");
        if bool_input {
            assert_bool_text_entry_refused(&text);
        }
        let ledger = &package.ordinary_new_claim_ledger;
        let source = ledger.borrowed_formal_source.as_ref().unwrap();
        let contract = package
            .parameter_contracts
            .iter()
            .find(|row| row.parameters.len() == 2)
            .unwrap();
        package.batch().with_lowering_input(contract.batch_slot, |input| {
            let initializer = input.function().expression_source().initializers().last().unwrap();
            let original = input.forest().callable_source_ledger(input.owner()).unwrap();
            let plan = local_expression_source_plan_v1(&original, input.body_shape(), initializer).unwrap();
            let mut pending = ledger.borrowed_formal_actuals.clone();
            let before = pending.clone();
            let mut ask = |plan: &Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>, root| {
                let read = plan.nodes().iter().find_map(|node| match node.source() {
                    ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding)) => Some((node.site(), *binding)), _ => None,
                }).unwrap();
                let site = OwnedExprSiteV1::new(input.owner(), plan.nodes()[0].site().clone());
                borrowed_call_arguments_callback_v1(package.batch(), &package.selected, &Ok(Vec::new()), &[],
                    &package.parameter_contracts, &[], None, source, &Ok(Default::default()), &mut pending,
                    &ledger.borrowed_i64_results, &mut |_| None, &site,
                    BorrowedCallActualRequestV1::FiniteEntryRead { input, plan, read: read.0, binding: read.1, root },
                    &ledger.callable_result_classes, &ledger.receiver_call_observations, &ledger.field_write_claims, None).unwrap()
            };
            let row = ask(&plan, contract.parameters[0].binding);
            assert_eq!(row.is_some(), accepted, "{prefix:?}/{actual}");
            if let Some(BorrowedCallArgumentsV1::FiniteEntryRead(loan)) = row {
                assert!(Rc::ptr_eq(loan.requirement().source_plan(), &plan));
                assert_eq!(loan.leaf_class(None).is_some(), actual != "null", "source Null still requires the real terminating branch");
                assert_eq!(loan.requirement().formal(), (0, contract.parameters[0].binding));
                if bool_input {
                    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::{Bool, String};
                    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
                    let classes = std::iter::once(Bool).chain((actual != "true").then_some(String));
                    assert_eq!(loan.leaf_class(None), ExpressionLeafClassV1::from_classes(classes));
                }
                if actual == "7" {
                    let shape = input.body_shape().unwrap();
                    let statement = shape.statements().iter().find(|row| matches!(row,
                        crate::mir::resolved_semantics::BodyStatementShapeV1::Return { .. })).unwrap();
                    let returned = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                        &original, shape, statement.site()).unwrap().unwrap();
                    let Some(BorrowedCallArgumentsV1::FiniteEntryRead(terminal)) = ask(&returned, contract.parameters[0].binding) else {
                        panic!("direct Return retains the original finite source read");
                    };
                    assert!(terminal.signed_only());
                    assert_eq!(terminal.requirement().formal(), loan.requirement().formal());
                    assert_ne!(terminal.requirement().read(), loan.requirement().read());
                    let condition_site = input.function().if_region_sites().next().unwrap();
                    let condition = crate::mir::resolved_value_profile::expression_plan::condition_expression_source_plan_v1(
                        input, condition_site).unwrap();
                    let Some(BorrowedCallArgumentsV1::FiniteEntryRead(condition)) = ask(&condition, contract.parameters[0].binding) else {
                        panic!("condition keeps its original finite read independently of Return");
                    };
                    assert!(condition.signed_only());
                    assert_eq!(condition.requirement().formal(), loan.requirement().formal());
                    assert_ne!(condition.requirement().read(), terminal.requirement().read());
                }
                assert_eq!(Some(BorrowedCallArgumentsV1::FiniteEntryRead(loan.clone())), ask(&plan, contract.parameters[0].binding));
                let reissued = local_expression_source_plan_v1(&original, input.body_shape(), initializer).unwrap();
                assert_ne!(Some(BorrowedCallArgumentsV1::FiniteEntryRead(loan)), ask(&reissued, contract.parameters[0].binding));
            }
            assert_eq!(ask(&plan, contract.parameters[1].binding).is_some(), prefix == "key = other", "only the original current entry can supply provenance");
            assert_eq!(before, pending, "source demand does not arm execution or stage actuals");
        }).unwrap();
    }
}

#[test]
fn text_initializer_frame_requires_original_text_signed_source_and_current_prefix() {
    for (annotation, actual, mutation, accepted) in [
        (": i64", "\"text\"", 0, true),
        (": usize", "\"text\"", 0, false),
        ("", "\"text\"", 0, true),
        (": i64", "true", 0, true),
        (": i64", "\"text\"", 1, false),
        (": i64", "\"text\"", 2, false),
        (": i64", "\"text\"", 3, false),
        (": i64", "\"text\"", 4, false),
    ] {
        let text = format!(
            r#"static box Values {{
            caller(line, count{annotation}) {{ local needle = "x" + line + count
                local alias = needle local next = alias + "!" return 0 }}
            seed() {{ return Values.caller({actual}, 7) }}
        }} static box Main {{ main() {{ return Values.seed() }} }}"#
        );
        if actual == "true" {
            assert_bool_text_entry_refused(&text);
        }
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            &text, crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let source = ledger.borrowed_formal_source.as_ref().unwrap();
        let contract = package
            .parameter_contracts
            .iter()
            .find(|row| row.parameters.len() == 2)
            .unwrap();
        package.batch().with_lowering_input(contract.batch_slot, |input| {
            let parameters = contract.parameters.iter().map(|row| (row.ordinal, row.binding, row.kind.clone())).collect();
            let mut pending = ledger.borrowed_formal_actuals.clone();
            let mut batches = 0;
            let mut requests = 0;
            let (plans, homes) = crate::mir::resolved_semantics::home_new_prefix::observe_local_initializers_for_test(
                input, parameters, mutation != 1,
                match mutation { 2 => Some(contract.parameters[0].binding), 4 => Some(contract.parameters[1].binding), _ => None },
                &mut |fields: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| -> Result<_, OrdinaryNewCoSealIssueV1> { batches += 1; assert!(fields.is_empty()); Ok((mutation != 3).then(Vec::new)) },
                &mut |site, request| {
                    if matches!(request, BorrowedCallActualRequestV1::FiniteEntryRead { .. }) { requests += 1; }
                    borrowed_call_arguments_callback_v1(package.batch(), &package.selected, &Ok(Vec::new()), &[], &package.parameter_contracts,
                        &[], None, source, &Ok(Default::default()), &mut pending, &ledger.borrowed_i64_results,
                        &mut |_| None, site, request, &ledger.callable_result_classes, &ledger.receiver_call_observations, &ledger.field_write_claims, None)
                }).unwrap();
            assert_eq!(plans.len(), if accepted { 2 } else { 0 }, "{annotation}/{actual}/{mutation}");
            assert_eq!(homes.len(), if accepted { 2 } else { 0 });
            assert_eq!(batches, if accepted { 2 } else { usize::from(mutation == 3) });
            if mutation == 1 { assert_eq!(requests, 0, "unknown prefix cannot qualify current state"); }
            if accepted {
                let first = plans[0].initializer_frame().unwrap();
                let second = plans[1].initializer_frame().unwrap();
                assert_eq!(first.entry_reads().len(), if annotation.is_empty() { 2 } else { 1 });
                assert_eq!(first.evaluation().references().values().filter_map(|read| match read { Read::Scalar(read) => Some(read), _ => None }).count(), usize::from(!annotation.is_empty()));
                assert_eq!(first.evaluation().owned_result_nodes().len(), 2);
                let reads: Vec<_> = second.evaluation().references().values().filter_map(|read| match read { Read::Residence(read) => Some(read), _ => None }).collect();
                let [read] = reads.as_slice() else { panic!("one residence read") };
                assert!(Rc::ptr_eq(read.acquisition().initializer_origin_v1().unwrap(), first));
                assert_eq!(read.root(), first.binding());
                assert_ne!(read.binding(), first.binding(), "alias is a read, not a second owner");
                assert_eq!(second.prior_homes(), [crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Text(first.text_acquisition_v1())]);
                crate::mir::resolved_semantics::home_new_prefix::assert_text_residence_identity_for_test(input, Rc::clone(first), second);
                // The actual production scan retains the same complete frame,
                // not just this test's independent pre-evaluation walk.
                let flow = ledger.completion_for_owner(input.owner()).unwrap().cleanup().root_flow().unwrap();
                let retained = flow.expression_plans().iter().find_map(|plan| plan.initializer_frame()).unwrap();
                let selected = ledger.initializer_expression_frame_v1(input.owner(), retained.source().root().statement().node()).unwrap().unwrap();
                assert!(Rc::ptr_eq(retained, &selected));
            }
        }).unwrap();
    }
}

#[test]
fn owned_text_initializer_publishes_the_same_physical_packet_and_home() {
    let _ring0 = crate::runtime::ring0::ensure_global_ring0_initialized();
    for (methods, prefix, initializer, suffix, selected) in [
        ("", "", "\"hello\"", "", 0),
        ("", "", "\"he\" + \"llo\"", "", 1),
        ("", "", "(\"h\" + \"e\") + \"llo\"", "", 1),
        ("", "", "\"a\" + 12", "", 1),
        (
            "",
            "local first = \"ab\"",
            "\"c\" + \"d\"",
            "first = first + text first = first.substring(0, 1) print(first)",
            3,
        ),
        (
            "static box Values { run(count: i64): i64 { local text = \"a\" + \"b\" return 0 } }",
            "",
            "Values.run(1)",
            "",
            1,
        ),
        ("", "local first = \"a\" + \"b\"", "first.length()", "", 1),
        (
            "",
            "local first = \"a\" + \"b\"",
            "first + \"!\"",
            "text = text + first print(text)",
            3,
        ),
        (
            "",
            "local first = \"a\" + \"b\" local alias = first",
            "alias.length()",
            "first = \"xyz\" print(first)",
            2,
        ),
        (
            "",
            "local first = \"a\" + \"b\" local alias = first local second = alias",
            "second + \"!\"",
            "first = second print(first)",
            3,
        ),
        (
            "",
            "local first = \"a\" + \"b\"",
            "first.length()",
            "print(text)",
            1,
        ),
        (
            "",
            "local first = \"a\" + \"b\" local alias = first",
            "alias.length()",
            "print(text) print(alias)",
            1,
        ),
        (
            "",
            "local first = \"a\" + \"b\" local alias = first",
            "alias + \"!\"",
            "local n = text.length() print(n) print(text)",
            2,
        ),
    ] {
        let parameters = if methods.is_empty() { "" } else { "args" };
        let text = format!("{methods} static box Main {{ main({parameters}) {{ {prefix} local text = {initializer} {suffix} return 0 }} }}");
        for optimize in [false, true] {
            let parsed =
                crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
                    &text,
                    crate::parser::ParserBuildConfig::default(),
                )
                .unwrap();
            let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
                crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
            else {
                panic!("original source")
            };
            let result = crate::mir::MirCompiler::with_options(optimize).compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default()).for_closed_app_executable(),
            |view, verification| {
                verification.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let input = view.issue_lifecycle_physical_abi_input()?;
                crate::mir::emit_lifecycle_physical_abi_json(&input)?;
                let root = view.retained_root_source().ok_or_else(|| "missing initializer source".to_owned())?;
                root.visit_finalized_lexical_call_nodes_v1(view.module(), |_, _, _, _, _, _, _| Ok(()))?;
                let mut count = 0;
                for function in view.module().functions.values() {
                    let installs = root.finished_initializer_installs_v1(view.module(), function)?;
                    count += installs.len();
                    for (block, original) in installs {
                        for mutation in ["missing", "duplicate", "foreign-root", "acquisition", "end"] {
                            let mut changed = view.module().clone();
                            let changed_function = changed.functions.get_mut(&function.signature.name).unwrap();
                            let body = changed_function.blocks.get_mut(&block).unwrap();
                            let index = body.instructions.iter().position(|row| row == &original).unwrap();
                            match mutation {
                                "missing" => { body.instructions.remove(index); }
                                "duplicate" => body.instructions.push(original.clone()),
                                "foreign-root" => body.instructions[index] = crate::mir::MirInstruction::StringResidenceInstall { value: crate::mir::ValueId(99999), replaces: None, returning: false },
                                "acquisition" => {
                                    let crate::mir::MirInstruction::StringResidenceInstall { value, .. } = original else { unreachable!() };
                                    let producer = changed_function.blocks.values_mut().flat_map(|body| body.instructions.iter_mut())
                                        .find(|row| matches!(row, crate::mir::MirInstruction::InvokeNormalResult { dst, .. } if *dst == value)).unwrap();
                                    let crate::mir::MirInstruction::InvokeNormalResult { invoke_block, .. } = producer else { unreachable!() };
                                    *invoke_block = crate::mir::BasicBlockId(99999);
                                }
                                "end" => {
                                    let mut changed_end = false;
                                    for body in changed_function.blocks.values_mut() {
                                        if let Some(crate::mir::MirInstruction::Invoke { operation: crate::mir::instruction::InvokeOperation::String(
                                            crate::mir::instruction::StringInvokeOperation::End { value }), .. }) = &mut body.terminator {
                                            if matches!(original, crate::mir::MirInstruction::StringResidenceInstall { value: root, .. } if root == *value) {
                                                *value = crate::mir::ValueId(99999); changed_end = true;
                                            }
                                        }
                                    }
                                    assert!(changed_end);
                                }
                                _ => unreachable!(),
                            }
                            assert!(root.finished_initializer_installs_v1(&changed, changed.get_function(&function.signature.name).unwrap()).is_err(), "{methods} {prefix} {initializer} / {} / {mutation}", function.signature.name);
                            assert!(root.visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| Ok(())).is_err(), "{mutation}");
                        }
                    }
                }
                assert_eq!(count, selected);
                Ok(())
            });
            result.unwrap_or_else(|error| panic!("optimize={optimize} {initializer}: {error}"));
        }
    }
}

#[test]
fn finite_initializer_entry_uses_the_original_terminating_null_arm_and_both_add_envelopes() {
    for (guard, middle, accepted) in [
        ("if value == null { return 0 }", "", true),
        ("if null == value { return 0 }", "local alias = value", true),
        ("if value != null { } else { return 0 }", "", true),
        ("if value == null { local ignored = 0 }", "", false),
        (
            "if value == null { local ignored = \"\" + true return 0 }",
            "",
            false,
        ),
        ("if value != null { return 0 }", "", false),
        ("if value == null { return 0 }", "value = other", false),
    ] {
        let read = if middle.starts_with("local alias") {
            "alias"
        } else {
            "value"
        };
        let text = format!(
            r#"static box Values {{
            parse(value, other) {{ {guard} {middle} local out = "" + {read} return 0 }}
            textSeed() {{ return Values.parse("bytes", null) }}
            integerSeed() {{ return Values.parse(7, null) }}
            nullSeed() {{ return Values.parse(null, null) }}
        }} static box Main {{ main() {{
            local text = Values.textSeed() local integer = Values.integerSeed()
            local absent = Values.nullSeed() return 0
        }} }}"#
        );
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            &text, crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let contract = package
            .parameter_contracts
            .iter()
            .find(|row| row.parameters.len() == 2)
            .unwrap();
        let frame = ledger
            .completion_for_owner(contract.owner)
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| {
                flow.expression_plans()
                    .iter()
                    .find_map(|plan| plan.initializer_frame())
            });
        assert_eq!(
            frame.is_some(),
            accepted,
            "{guard}/{middle}; role={:?}; completion={:?}",
            package.selected.role_for_batch_slot(contract.batch_slot),
            ledger
                .completion_for_owner(contract.owner)
                .map(|completion| completion.cleanup().root_flow())
        );
        if let Some(frame) = frame {
            assert!(frame.evaluation().reference_coverage_is_exact());
            assert_eq!(frame.entry_reads().len(), 1);
            let refinements: Vec<_> = frame.evaluation().references().values().filter_map(|reference| match reference {
                Read::FiniteEntry { exclusion: Some(proof), .. } => Some(proof),
                _ => None,
            }).collect();
            let [proof] = refinements.as_slice() else { panic!("one entry refinement") };
            assert!(
                frame.entry_reads()[0].leaf_class(None).is_none(),
                "original SUM still contains Null"
            );
            assert!(frame.entry_reads()[0].leaf_class(Some(proof)).is_some());
            let operation = frame
                .evaluation()
                .operations()
                .iter()
                .find(|operation| operation.node() == 0)
                .unwrap();
            assert_eq!(operation.envelopes().len(), 2);
            assert!(
                operation.single_envelope().is_none(),
                "physical writer must not select one alternative"
            );
            assert!(operation.envelopes().iter().all(|envelope| envelope.normal_result() ==
                crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::OwnedStringValue));
            assert!(frame.owns_root());
            let selected = ledger
                .initializer_expression_frame_v1(
                    contract.owner,
                    frame.source().root().statement().node(),
                )
                .unwrap()
                .unwrap();
            assert!(
                Rc::ptr_eq(frame, &selected),
                "the real production selector retains this SAME complete frame"
            );
            package
                .batch()
                .with_lowering_input(contract.batch_slot, |input| {
                    let formals = contract
                        .parameters
                        .iter()
                        .filter(|row| row.kind.is_ordinary_borrowed_handle())
                        .map(|row| (row.ordinal, row.binding))
                        .collect();
                    crate::mir::MirBuilder::assert_finite_initializer_entry_for_test(
                        input,
                        package.ordinary_new_claim_ledger_for_test(),
                        frame,
                        formals,
                    );
                })
                .unwrap();
        }
    }
}

#[test]
fn original_text_argument_product_keeps_static_residence_entry_and_core_distinct() {
    for (prefix, argument, incoming, expected, static_reads, residence_reads, entry_reads, owned) in [
        ("", "\"bytes\"", "\"seed\"", true, 0, 0, 0, false),
        ("", "Values.text_result()", "\"seed\"", true, 0, 0, 0, true),
        (
            "local key = \"bytes\"",
            "key",
            "\"seed\"",
            true,
            1,
            0,
            0,
            false,
        ),
        (
            "local key = \"bytes\" local alias = key",
            "alias",
            "\"seed\"",
            true,
            1,
            0,
            0,
            false,
        ),
        (
            "local key = \"bytes\" key = 7",
            "key",
            "\"seed\"",
            false,
            0,
            0,
            0,
            false,
        ),
        (
            "local key = \"bytes\" key = \"bytes\"",
            "key",
            "\"seed\"",
            false,
            0,
            0,
            0,
            false,
        ),
        (
            "local key = \"a\" + \"b\"",
            "key",
            "\"seed\"",
            true,
            0,
            1,
            0,
            false,
        ),
        (
            "local key = \"a\" + \"b\" local alias = key",
            "alias",
            "\"seed\"",
            true,
            0,
            1,
            0,
            false,
        ),
        ("", "line", "\"seed\"", true, 0, 0, 1, false),
        (
            "local alias = line",
            "alias",
            "\"seed\"",
            true,
            0,
            0,
            1,
            false,
        ),
        ("", "line", "7", false, 0, 0, 0, false),
        ("", "line", "null", false, 0, 0, 0, false),
        (
            "local key = \"bytes\"",
            "key.substring(0,1)",
            "\"seed\"",
            true,
            1,
            0,
            0,
            true,
        ),
        (
            "local key = \"bytes\" local alias = key",
            "alias.substring(0,1)",
            "\"seed\"",
            true,
            1,
            0,
            0,
            true,
        ),
        (
            "local key = \"a\" + \"b\"",
            "key.substring(0,1)",
            "\"seed\"",
            true,
            0,
            1,
            0,
            true,
        ),
        ("", "line.substring(0,1)", "\"seed\"", true, 0, 0, 1, true),
        (
            "",
            "\"aé界z\".substring(0,1)",
            "\"seed\"",
            true,
            0,
            0,
            0,
            true,
        ),
        (
            "",
            "\"abc\".substring(0,2).substring(0,1)",
            "\"seed\"",
            true,
            0,
            0,
            0,
            true,
        ),
        (
            "",
            "\"aé界z\".substring(\"aé界z\".indexOf(\"é\"),\"aé界\".length())",
            "\"seed\"",
            true,
            0,
            0,
            0,
            true,
        ),
        (
            "local key = \"bytes\" local needle = \"bytes\"",
            "key.substring(needle.length(),1)",
            "\"seed\"",
            true,
            2,
            0,
            0,
            true,
        ),
        (
            "local key = \"bytes\"",
            "key.substring(key.indexOf(\"y\"),key.length())",
            "\"seed\"",
            true,
            3,
            0,
            0,
            true,
        ),
    ] {
        let (caller_parameters, caller_actual) = if static_reads > 0 {
            ("", String::new())
        } else if entry_reads > 0 {
            ("line, count: i64", format!("{incoming}, 7"))
        } else {
            ("line", incoming.to_owned())
        };
        let ordinary = argument == "Values.text_result()";
        let extra_result = if ordinary {
            "text_result() { local out = \"a\" + \"b\" out = out + \"c\" return out }"
        } else {
            ""
        };
        let extra_seed = if entry_reads > 0 {
            "text_seed() { return Values.caller(\"seed\", 7) }"
        } else {
            ""
        };
        let text = format!("static box Values {{ sink(p) {{ return 0 }} caller({caller_parameters}) {{ {prefix} local n = Values.sink({argument}) return 0 }} seed() {{ return Values.caller({caller_actual}) }} {extra_seed} {extra_result} }} static box Main {{ main() {{ return 0 }} }}");
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            &text, crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let source = ledger.borrowed_formal_source.as_ref().unwrap();
        let declaration = package
            .batch()
            .declarations()
            .find(|row| {
                package
                    .batch()
                    .with_lowering_input(row.batch_slot(), |input| {
                        input
                            .function()
                            .method_calls()
                            .any(|(_, call)| call.selector() == "sink")
                    })
                    .unwrap()
            })
            .unwrap();
        package.batch().with_lowering_input(declaration.batch_slot(), |input| {
            let contract = package.parameter_contracts.iter().find(|row| row.owner == input.owner()).unwrap();
            let parameters = contract.parameters.iter().map(|row| (row.ordinal, row.binding, row.kind.clone())).collect();
            let call_site = input.function().method_calls().find(|(_, call)| call.selector() == "sink")
                .map(|(site, _)| OwnedExprSiteV1::new(input.owner(), site.clone())).unwrap();
            let mut before_qualification = None;
            let mut pending = ledger.borrowed_formal_actuals.clone();
            let (plans, _) = crate::mir::resolved_semantics::home_new_prefix::observe_local_initializers_for_test(
                input, parameters, true, None,
                &mut |fields: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| -> Result<_, OrdinaryNewCoSealIssueV1> { assert!(fields.is_empty()); Ok(Some(Vec::new())) },
                &mut |site, request| {
                    if site == &call_site && matches!(request, BorrowedCallActualRequestV1::CompleteArgumentExpression { .. }) {
                        before_qualification.get_or_insert_with(|| pending.clone());
                    }
                    borrowed_call_arguments_callback_v1(package.batch(), &package.selected, &Ok(Vec::new()), &[],
                    &package.parameter_contracts, &[], None, source, &Ok(Default::default()), &mut pending,
                    &ledger.borrowed_i64_results, &mut |_| None, site, request,
                    &ledger.callable_result_classes, &ledger.receiver_call_observations, &ledger.field_write_claims, None)
                }).unwrap();
            let caller = CanonicalSameModuleCallableKeyV1::static_box_method("Values", "caller", contract.parameters.len() as u32);
            let (claim, _) = package.source_static_claims_for_test.claim_target(&caller, call_site.site()).unwrap();
            let frames: Vec<_> = plans.iter().filter_map(|plan| plan.argument_frame()).collect();
            assert_eq!(frames.len(), usize::from(expected), "{prefix}/{argument}/{incoming}");
            if let Some(frame) = frames.first() {
                let projected = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::project_pending_static_source_arguments_v1(
                    source, &pending, &call_site, claim).unwrap().expect("qualified original Text source projection");
                assert_eq!(projected.as_ref(), &[LocalCallArgumentV1::BorrowedActual { ordinal: 0,
                    site: frame.source().nodes()[0].site().clone() }], "same source tuple across all Text roles");
                assert!(Rc::ptr_eq(frame.source(), frame.source_loan().plan()));
                assert!(frame.evaluation().reference_coverage_is_exact());
                let actual_source = crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::retain_expression_frame_v1(Rc::clone(frame)).unwrap();
                let crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::Expression(actual) = &actual_source else { unreachable!() };
                assert!(Rc::ptr_eq(actual.frame(), frame));
                assert_eq!(actual_source, crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::retain_expression_frame_v1(Rc::clone(frame)).unwrap());
                assert_ne!(actual_source, crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::retain_expression_frame_v1(Rc::new(frame.as_ref().clone())).unwrap(),
                    "an equal reissued frame is not the observed argument qualification");
                assert_eq!(frame.evaluation().references().len(), static_reads + residence_reads + entry_reads + frame.references().len());
                let static_rows: Vec<_> = frame.evaluation().references().values().filter_map(|read| match read { Read::StaticText(read) => Some(read), _ => None }).collect();
                let residence_rows: Vec<_> = frame.evaluation().references().values().filter_map(|read| match read { Read::Residence(read) => Some(read), _ => None }).collect();
                let entry_rows: Vec<_> = frame.evaluation().references().values().filter_map(|read| match read { Read::ArgumentEntry(read) => Some(read), _ => None }).collect();
                if entry_reads > 0 && !owned {
                    let mut unqualified = before_qualification.as_ref().unwrap().clone();
                    let read = entry_rows[0];
                    let actuals = [BorrowedCallActualCandidateV1 { ordinal: 0, site: read.read().clone(),
                        value: BorrowedCallActualValueV1::SelfRooted { binding: read.binding(), root: read.formal().1 } }];
                    borrowed_call_arguments_callback_v1(package.batch(), &package.selected, &Ok(Vec::new()), &[], &package.parameter_contracts,
                        &[], None, source, &Ok(Default::default()), &mut unqualified, &ledger.borrowed_i64_results,
                        &mut |_| None, &call_site, BorrowedCallActualRequestV1::Observe(input, &actuals, None),
                        &ledger.callable_result_classes, &ledger.receiver_call_observations, &ledger.field_write_claims, None).unwrap();
                    assert!(crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::project_pending_static_source_arguments_v1(
                        source, &unqualified, &call_site, claim).unwrap().is_none(), "unqualified SelfRooted does not gain selection");
                }
                assert_eq!(static_rows.len(), static_reads);
                assert_eq!(residence_rows.len(), residence_reads);
                assert_eq!(entry_rows.len(), entry_reads);
                assert_eq!(frame.evaluation().owned_result_nodes().contains(&0), owned);
                if argument.matches(".substring(").count() == 2 { assert_eq!(frame.evaluation().owned_result_nodes().len(), 2); }
                assert_eq!(frame.source_loan().resolver_source().is_some(), owned && !ordinary);
                assert_eq!(frame.evaluation().calls().len(), usize::from(ordinary));
                assert_eq!(frame.evaluation().cores().len(), if !owned || ordinary { 0 } else if argument.contains("indexOf") { 3 } else if argument.contains("length") || argument.matches(".substring(").count() == 2 { 2 } else { 1 });
                for (node, core) in frame.evaluation().cores() {
                    assert!(core.matches_plan(frame.source(), *node));
                    let original = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::lend_expression_core_source_v1(
                        input, source.as_ref().unwrap(), &package.parameter_contracts, frame.source(),
                        &OwnedExprSiteV1::new(input.owner(), frame.source().nodes()[*node].site().clone())).unwrap().unwrap();
                    assert_eq!(core, &original, "SAME canonical Core Rc, plan and node");
                    assert!(!frame.evaluation().transfers_node(*node));
                }
                if owned && !ordinary {
                    assert!(std::ptr::eq(frame.evaluation().cores()[&0].source(), frame.source_loan().resolver_source().unwrap()));
                }
                if owned && !ordinary {
                    crate::mir::MirBuilder::assert_checked_expression_core_for_test(input, package.ordinary_new_claim_ledger_for_test(), frame);
                }
                let parameters = contract.parameters.iter().map(|row| (row.ordinal, row.binding, row.kind.clone())).collect();
                // Start both qualifications from the same staged, original source plan.
                let mut pending = before_qualification.expect("staged argument before completion");
                let (repeated, _) = crate::mir::resolved_semantics::home_new_prefix::observe_local_initializers_for_test(
                    input, parameters, true, None,
                    &mut |fields: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| -> Result<_, OrdinaryNewCoSealIssueV1> { assert!(fields.is_empty()); Ok(Some(Vec::new())) },
                    &mut |site, request| borrowed_call_arguments_callback_v1(package.batch(), &package.selected, &Ok(Vec::new()), &[],
                        &package.parameter_contracts, &[], None, source, &Ok(Default::default()), &mut pending,
                        &ledger.borrowed_i64_results, &mut |_| None, site, request,
                        &ledger.callable_result_classes, &ledger.receiver_call_observations, &ledger.field_write_claims, None)).unwrap();
                let repeated = repeated.iter().find_map(|plan| plan.argument_frame()).unwrap();
                assert!(Rc::ptr_eq(frame.source(), repeated.source()), "source identity survives a fresh Home walk");
                if let Some(read) = repeated.evaluation().references().values().filter_map(|read| match read { Read::Residence(read) => Some(read), _ => None }).next() {
                    assert!(!read.acquisition().same_source(residence_rows[0].acquisition()),
                        "a new Home walk has its own actual acquisition proof");
                }
                if let Some(read) = static_rows.first() { assert_eq!(read.utf8(), "bytes"); }
            }
        }).unwrap();
    }
}

#[test]
fn initializer_core_i64_reads_require_original_producers_in_the_real_home_walk() {
    scalar_tests::initializer_core_i64_reads_require_original_producers_in_the_real_home_walk();
}

#[test]
fn initializer_core_i64_reaches_the_normal_compiler_with_original_reads_and_cleanup() {
    scalar_tests::initializer_core_i64_reaches_the_normal_compiler_with_original_reads_and_cleanup();
}

#[test]
fn original_loop_header_body_break_and_backedge_keep_one_basis_and_exact_home_scopes() {
    scalar_tests::original_loop_header_body_break_and_backedge_keep_one_basis_and_exact_home_scopes();
}
