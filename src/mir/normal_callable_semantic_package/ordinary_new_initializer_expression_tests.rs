//! Original initializer source contracts through the production argument port.
use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Read;
use super::*;

#[path = "ordinary_new_initializer_scalar_tests.rs"]
mod scalar_tests;

fn compile_initializer_source(text: &str) -> Result<crate::mir::MirModule, String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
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
    crate::mir::MirCompiler::with_options(false)
        .compile_normal(request)
        .map_err(|error| error.to_string())?
        .into_verified_module()
        .map_err(|error| error.to_string())
}

fn assert_checked_string_add_retains_the_original_bool_formal() {
    use crate::mir::{
        instruction::{InvokeOperation, StringInvokeOperand, StringInvokeOperation},
        MirInstruction,
    };

    let module = compile_initializer_source(
        r#"static box Values {
            caller(key) { local needle = "x" + key print(needle) return 0 }
        } static box Main { main() { return Values.caller(true) } }"#,
    ).unwrap();
    let function = &module.functions["Values.caller/1"];
    let add_count = function.blocks.values().flat_map(|block| block.all_instructions())
        .filter(|instruction| matches!(instruction, MirInstruction::Invoke {
            operation: InvokeOperation::String(StringInvokeOperation::Add {
                left: StringInvokeOperand::StaticText { utf8 },
                right: StringInvokeOperand::Dynamic(rhs),
            }),
            ..
        } if utf8 == "x" && *rhs == function.params[0]))
        .count();
    assert_eq!(add_count, 1, "one checked Add borrows the original Bool-capable formal");
}

#[test]
fn initializer_text_entry_read_retains_all_incoming_and_original_alias_provenance() {
    use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
    use crate::mir::resolved_value_profile::expression_plan::{
        local_expression_source_plan_v1, ExpressionNodeSourceV1,
    };
    assert_checked_string_add_retains_the_original_bool_formal();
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
            let error = compile_initializer_source(&text).unwrap_err();
            assert!(error.contains("[ordinary-new/borrowed-entry/original-input-not-ready]"), "{error}");
            assert!(error.contains("call=OwnedExprSiteV1"), "{error}");
            assert!(error.contains("arguments=[(0,") && error.contains("(1, SourceExprSiteV1"), "{error}");
            assert!(error.contains("missing=actual-row"), "{error}");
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
            let error = compile_initializer_source(&text).unwrap_err();
            assert!(error.contains("[ordinary-new/borrowed-entry/source-use-completion-pending]"), "{error}");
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
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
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
