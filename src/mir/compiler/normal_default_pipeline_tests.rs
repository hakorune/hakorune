use super::*;
use crate::ast::{LiteralValue, Span};
use crate::mir::function::PublishedStaticMethodRouteV1;
use crate::mir::MirPrinter;
use crate::parser::NyashParser;

#[path = "normal_default_pipeline_loop_tests.rs"]
mod callable_loop_tests;

#[path = "normal_default_pipeline_a3_tests.rs"]
mod a3_package_admission_tests;


#[path = "normal_default_pipeline_runtime_inputs_tests.rs"]
mod runtime_inputs_tests;

fn program() -> ASTNode {
    ASTNode::Program {
        statements: Vec::new(),
        span: Span::unknown(),
    }
}

fn non_program() -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(1),
        span: Span::unknown(),
    }
}

pub(super) fn published_request(source: &str) -> NormalCompileRequestV1 {
    let source = crate::mir::test_support::callable_source(
        source,
        crate::parser::ParserBuildConfig::default(),
    );
    NormalCompileRequestV1::for_mir_mode_callable_source(source, None, HashMap::new())
}

#[test]
fn published_consumer_runs_once_and_propagates_failure_without_retry() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = "static box Main { main() { return me.helper(2) } helper(value: i64): i64 { return value } }";
        let mut compiler = MirCompiler::with_options(false);
        let mut calls = 0;
        let failure = compiler.compile_normal_with_published(
            published_request(source),
            |view, verification| {
                calls += 1;
                assert!(verification.is_ok());
                let root = view
                    .retained_root()
                    .expect("source validator retained the exact root");
                let targets: Vec<_> = root
                    .blocks
                    .values()
                    .flat_map(|block| block.all_instructions())
                    .filter_map(|instruction| match instruction {
                        crate::mir::MirInstruction::Invoke {
                            operation: crate::mir::instruction::InvokeOperation::Call { call, .. },
                            ..
                        } => Some(&call.callee),
                        _ => None,
                    })
                    .collect();
                let target =
                    hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::test_static_box_method(
                        "Main", "helper", 1,
                    )
                    .canonical_global_target_v1()
                    .expect("static helper target");
                assert_eq!(targets, vec![&crate::mir::Callee::Global(target)]);
                assert!(view
                    .module()
                    .functions
                    .values()
                    .any(|function| std::ptr::eq(root, function)));
                let generic =
                    published_backend_view::PublishedMirBackendView::try_new(view.module())
                        .unwrap();
                assert!(
                    generic.retained_root().is_none(),
                    "generic readmission carries no source root"
                );
                super::super::MirVerifier::new_strict()
                    .verify_module(view.module())
                    .unwrap();
                Err::<(), _>("selected-consumer-failed".to_owned())
            },
        );
        assert!(matches!(failure, Err(ref error) if error == "selected-consumer-failed"));
        assert_eq!(calls, 1);
        let success = compiler
            .compile_normal_with_published(published_request(source), |_, _| {
                calls += 1;
                Ok(17)
            })
            .expect("same compiler remains usable after aborted consumer");
        assert!(matches!(
            success,
            NormalPublishedCompileOutcome::Consumed(17)
        ));
        assert_eq!(calls, 2);
    });
}

#[test]
fn private_root_binding_preserves_exact_identity_without_changing_admission() {
    use crate::mir::{MirFunction, MirType};
    let mut module = MirModule::new("retained-root-projection".into());
    module.add_function(crate::mir::test_support::pure_function(
        "renamed-root-physical-key".into(),
        vec![],
        MirType::Void,
    ));
    let view = published_backend_view::PublishedMirBackendView::try_new(&module).unwrap();
    let route = view.route();
    let bound = view
        .bind_retained_root(Some("renamed-root-physical-key"))
        .unwrap();
    assert!(std::ptr::eq(
        bound.retained_root().unwrap(),
        &module.functions["renamed-root-physical-key"]
    ));
    assert_eq!(
        bound.route(),
        route,
        "root identity cannot promote compatibility"
    );
    let absent = published_backend_view::PublishedMirBackendView::try_new(&module)
        .unwrap()
        .bind_retained_root(None)
        .unwrap();
    assert!(absent.retained_root().is_none());
    assert_eq!(absent.route(), route);
    let error = published_backend_view::PublishedMirBackendView::try_new(&module)
        .unwrap()
        .bind_retained_root(Some("missing-root"))
        .unwrap_err();
    assert_eq!(
        error,
        published_backend_view::PublishedMirBackendViewErrorV1::RetainedRootMissing
    );
}

#[test]
fn published_consumer_does_not_consume_explicit_compatibility() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        // A compatibility program the whole-program Fit does not make Ready
        // keeps its observed owner.
        let result = compiler
            .compile_normal_with_published(
                published_request(
                    "static box Main { main() { if \"あい\".length() > 2 { return 7 } return 0 } }",
                ),
                |_, _| -> Result<(), String> {
                    panic!("compatibility must not enter selected consumer")
                },
            )
            .expect("explicit compatibility disposition");
        assert!(matches!(
            result,
            NormalPublishedCompileOutcome::ExplicitCompatibility(_)
        ));
    });
}

#[test]
fn published_consumer_takes_a_ready_compatibility_program_as_v4() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        // The same request with a Ready program: V4 owns it, whoever asked.
        let result = compiler
            .compile_normal_with_published(
                published_request("static box Main { main() { return 0 } }"),
                |view, _| -> Result<_, String> { Ok(view.selected_consumer_v1()) },
            )
            .expect("Ready program reaches the selected consumer");
        assert!(matches!(
            result,
            NormalPublishedCompileOutcome::Consumed(
                published_backend_view::PublishedConsumerV1::LifecycleV4
            )
        ));
    });
}

#[test]
fn published_consumer_admits_lifecycle_only_after_final_artifact_preparation() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let mut compiler = MirCompiler::with_options(false);
        let callbacks = std::cell::Cell::new(0);
        let result = compiler.compile_normal_with_published(
            published_request(include_str!(
                "../../../apps/typed-object-birth-min/main.hako"
            )),
            |view, _| -> Result<(), String> {
                callbacks.set(callbacks.get() + 1);
                assert_eq!(view.route(), PublishedStaticMethodRouteV1::CanonicalTyped);
                assert!(view.has_lifecycle_instructions());
                let root_source = view
                    .retained_root_source()
                    .expect("final lifecycle view retains its source relation");
                assert!(matches!(
                    view.retained_root_result().unwrap(),
                    Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { owner })
                        if root_source.owner() == Some(owner)
                ));
                let input = view.issue_lifecycle_physical_abi_input()?;
                assert_eq!(input.entry().root_result(), published_backend_view::CompiledEntryRootResultV1::I64);
                assert!(!input.entry().births().is_empty());
                assert!(!input.entry().birth_calls().is_empty());
                assert!(!input.entry().cleanup().is_empty());
                assert!(!input.layouts().is_empty());
                assert!(!input.diagnostic_sites().is_empty());
                let generic =
                    published_backend_view::PublishedMirBackendView::try_new(view.module())
                        .unwrap();
                assert_eq!(
                    generic.route(),
                    PublishedStaticMethodRouteV1::UnsupportedBeforeObject
                );
                Err("[freeze:contract][published-lifecycle/consumer-pending]".into())
            },
        );
        assert!(
            matches!(result, Err(ref error) if error.contains("[published-lifecycle/consumer-pending]")),
            "source-complete Pair must reach only the final artifact consumer: {:?}",
            result.as_ref().err()
        );
        assert_eq!(
            callbacks.get(),
            1,
            "final lifecycle consumer must not retry"
        );
    });
}

#[test]
fn callable_source_requests_preserve_program_and_caller() {
    for (case_name, make_request, expected_caller) in [
        (
            "callable_source_request_retains_atomic_final_program_owner",
            NormalCompileRequestV1::for_mir_mode_callable_source as fn(_, Option<&str>, _) -> _,
            NormalPreparedSourceCallerV1::MirMode,
        ),
        (
            "llvm_callable_source_request_keeps_llvm_caller_identity",
            NormalCompileRequestV1::for_llvm_callable_source,
            NormalPreparedSourceCallerV1::LlvmSourceCompiler,
        ),
    ] {
        println!("case: {case_name}");
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            let source = crate::mir::test_support::callable_source(
                "static box Scan { run(x) { return x } }",
                crate::parser::ParserBuildConfig::default(),
            );
            let request = make_request(source, Some("scan.hako"), HashMap::new());
            let (program, source, imports, admission, _, target_capability) = request.into_parts();
            assert!(program.is_callable_source_backed());
            assert_eq!(source.source_file(), Some("scan.hako"));
            assert!(imports.is_empty());
            assert_eq!(
                admission,
                NormalCompileAdmissionV1::PreparedSourceWithImports(expected_caller)
            );
            assert!(target_capability.is_none());
        });
    }
}

#[test]
fn callable_source_request_carries_parser_composite_ready_token() {
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = crate::mir::test_support::callable_source(
            "static box Helpers { run(value) { return value } }\nHelpers.run(1)",
            crate::parser::ParserBuildConfig::default(),
        );
        assert!(source.composite_source_is_ready());
        let request = NormalCompileRequestV1::for_mir_mode_callable_source(
            source,
            Some("helpers.hako"),
            HashMap::new(),
        );
        let (program, _, _, _, _, _) = request.into_parts();
        assert!(program.is_callable_source_backed());
    });
}

#[test]
fn compatibility_origin_moves_through_request_and_prepared_root() {
    hakorune_runtime::test_support::with_env_vars(
        &[
            ("NYASH_MACRO_DISABLE", Some("0")),
            ("NYASH_MACRO_ENABLE", Some("1")),
        ],
        || {
            let origin = match crate::runner::modes::common_util::normal_callable::materialize_normal_callable_program_with_identity_v1(
                    "record Pair { left: i64, right: i64 }",
                    crate::parser::ParserBuildConfig::default(),
                    "compat.hako",
                )
                .expect("compatibility materialization")
            {
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationOutcomeV1::Compatibility(origin) => origin,
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationOutcomeV1::SourceBacked(_) => {
                    panic!("compatibility source must not become SourceBacked")
                }
            };

            let request = NormalCompileRequestV1::for_mir_mode_compatibility(
                origin,
                Some("compat.hako"),
                HashMap::new(),
            );
            let (program, source, imports, admission, _, _) = request.into_parts();
            assert_eq!(source.source_file(), Some("compat.hako"));
            assert!(imports.is_empty());
            assert_eq!(
                admission,
                NormalCompileAdmissionV1::PreparedCompatibilitySourceWithImports(
                    NormalPreparedSourceCallerV1::MirMode
                )
            );
            assert!(!program.is_callable_source_backed());
            assert!(program.is_typed_compatibility());
        },
    );
}

#[test]
fn llvm_request_transports_one_invocation_target_capability_without_reissuing_it() {
    let profile = crate::mir::compiler::target_capability::PinnedTextCompileTargetProfileV1::NyRtTextResidencePtr64As0V1;
    let capability =
        crate::mir::compiler::target_capability::PinnedTextCompileTargetCapabilityIssuerV1::issue(
            profile,
        )
        .expect("compile invocation capability");
    let invocation = capability.invocation_ordinal();
    let request =
        NormalCompileRequestV1::for_llvm_source(program(), Some("llvm.hako"), HashMap::new())
            .expect("program root")
            .with_compile_target_capability(capability);
    let (_, _, _, _, _, transported) = request.into_parts();
    let transported = transported.expect("capability remains in request");
    assert_eq!(transported.invocation_ordinal(), invocation);
    assert_eq!(transported.profile(), profile);
}

#[test]
fn normal_ingress_materializes_required_callable_main_without_changing_the_component() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_BUILD_STATIC_MAIN_ENTRY", "1", || {
        let app = NyashParser::parse_from_string(
            "static box Main { helper() { return 1 } main(p0) { return p0 } }",
        )
        .expect("App source");
        let component = program();
        let mut compiler = MirCompiler::with_options(false);

        let app_result = compiler
            .compile_normal(
                NormalCompileRequestV1::for_mir_mode(app, None, HashMap::new())
                    .expect("App request"),
            )
            .expect("App compile");
        assert!(app_result.module.functions.contains_key("Main.helper/0"));
        assert!(app_result.module.functions.contains_key("Main.main/1"));
        assert!(app_result.module.functions.contains_key("main"));

        let component_result = compiler
            .compile_normal(
                NormalCompileRequestV1::for_mir_mode(component, None, HashMap::new())
                    .expect("component request"),
            )
            .expect("component compile");
        // Without a `Main` box the file is a component: no entry is made.
        assert!(component_result.module.functions.is_empty());
    });
}

#[test]
fn published_app_main_retains_static_callee_definition() {
    for (case_name, text, owner, path, expected_symbol, definition_count) in [
                ("normal_ingress_preserves_app_main_free_static_definition_after_finish", "static box Main { main() { return me.helper(2) } helper(value: i64): i64 { return value } }", "Main", "app-main-free-static.hako", "Main.helper/1", Some(1)),
("normal_ingress_preserves_qualified_static_sibling_after_finish", "static box Helpers { helper(value: i64): i64 { return value } }\n\
             static box Main { main() { return Helpers.helper(2) } }", "Helpers", "app-main-qualified-sibling.hako", "Helpers.helper/1", None),
            ] {
                println!("case: {case_name}");
                    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = crate::mir::test_support::callable_source(
            text,
            crate::parser::ParserBuildConfig::default(),
        );
        let mut compiler = MirCompiler::with_options(false);
        let key = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method(
            owner, "helper", 1,
        );
        let outcome = compiler
            .compile_normal_with_published(
                NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    Some(path),
                    HashMap::new(),
                ),
                |view, verification| {
                    assert!(verification.is_ok(), "{verification:?}");
                    assert_eq!(view.route(), crate::mir::function::PublishedStaticMethodRouteV1::CanonicalTyped);
                    assert!(matches!(
                        view.retained_root_result().unwrap(),
                        Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { .. })
                    ));
                    if let Some(count) = definition_count {
                        assert_eq!(view.module().canonical_callable_definitions.len(), count);
                    }
                    assert_eq!(view.module().canonical_callable_definition_symbol(&key), Some(expected_symbol));
                    let contract = view.issue_lifecycle_compiled_entry_contract()?;
                    assert_eq!(contract.ordinary_calls().len(), 1);
                    assert!(contract.program().functions().iter().any(|function| matches!(
                        function.role(),
                        crate::mir::compiler::normal_default_pipeline::published_backend_view::PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryI64 { key: actual, .. }
                            if actual == &key
                    )));
                    let generic = crate::mir::function::PublishedMirBackendView::try_new(view.module()).unwrap();
                    assert_eq!(generic.route(), crate::mir::function::PublishedStaticMethodRouteV1::UnsupportedBeforeObject);
                    Ok::<(), String>(())
                },
            )
            .expect("selected App Main FreeStatic publication");
        assert!(matches!(
            outcome,
            NormalPublishedCompileOutcome::Consumed(())
        ));
    });
            }
}


#[test]
fn all_typed_program_constructors_share_one_program_admission() {
    let imports = HashMap::from([("Alias".to_owned(), "Target".to_owned())]);
    assert!(
        NormalCompileRequestV1::for_mir_mode(program(), Some("mir.hako"), imports.clone(),).is_ok()
    );
    assert!(NormalCompileRequestV1::for_minimal_mir_json(program(), Some("minimal.hako")).is_ok());
    assert!(
        NormalCompileRequestV1::for_llvm_source(program(), Some("llvm.hako"), imports.clone(),)
            .is_ok()
    );
    assert!(NormalCompileRequestV1::for_wasm_source(program(), Some("wasm.hako"), imports).is_ok());

    for rejected in [
        NormalCompileRequestV1::for_mir_mode(non_program(), Some("mir.hako"), HashMap::new()),
        NormalCompileRequestV1::for_minimal_mir_json(non_program(), Some("minimal.hako")),
        NormalCompileRequestV1::for_llvm_source(non_program(), Some("llvm.hako"), HashMap::new()),
        NormalCompileRequestV1::for_wasm_source(non_program(), Some("wasm.hako"), HashMap::new()),
    ] {
        let rejected = rejected.expect_err("non-Program root must reject at request admission");
        assert_eq!(
            rejected.error(),
            NormalProgramCompileRequestErrorV1::ExpectedProgramRoot
        );
        rejected.discard();
    }
}

#[test]
fn post_macro_whole_file_seal_accepts_program_and_rejects_non_program() {
    let program =
        VerifiedPostMacroWholeFileProgramV1::seal(program()).expect("Program must seal once");
    let request =
        NormalCompileRequestV1::for_stage1_direct_post_macro(program, Some("stage1.hako"));
    let (_, source, imports, admission, _, _) = request.into_parts();
    assert_eq!(source.source_file(), Some("stage1.hako"));
    assert!(imports.is_empty());
    assert_eq!(
        admission,
        NormalCompileAdmissionV1::Stage1DirectPostMacroProgramNoImports
    );

    let rejected = VerifiedPostMacroWholeFileProgramV1::seal(non_program())
        .expect_err("Literal must fail the whole-file Program contract");
    assert_eq!(
        rejected.error(),
        PostMacroWholeFileProgramErrorV1::ExpectedProgram
    );
    rejected.discard();
}

#[test]
fn direct_i64_field_return_reaches_completed_entry_contract() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = "box Pair { left: i64 right: i64 birth(left, right) { me.left = left me.right = right } } static box Main { main() { local pair = new Pair(10, 20) return pair.left } }";
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(published_request(source), |view, _| -> Result<(), String> {
            let source = view.retained_root_source().ok_or_else(|| "root source missing".to_owned())?;
            assert!(matches!(view.retained_root_result().unwrap(),
                Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::I64Return { owner })
                    if source.owner() == Some(owner)));
            let input = view.issue_lifecycle_physical_abi_input()?;
            assert_eq!(input.entry().root_result(), published_backend_view::CompiledEntryRootResultV1::I64);
            Ok(())
        }).unwrap();
    });
}

#[test]
fn explicit_bare_return_publishes_a_unit_root() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = "box Pair { left: i64 right: i64 birth(left, right) { me.left = left me.right = right } } static box Main { main() { local pair = new Pair(10, 20) return } }";
        let mut compiler = MirCompiler::with_options(false);
        compiler.compile_normal_with_published(published_request(source), |view, _| -> Result<(), String> {
            let source = view.retained_root_source().expect("retained Unit source");
            assert!(matches!(view.retained_root_result().unwrap(),
                Some(crate::mir::normal_callable_semantic_package::FinalizedRootResultAbiV1::UnitReturn { owner })
                    if source.terminal_unit_return().is_some_and(|relation| relation.owner() == owner)));
            let input = view.issue_lifecycle_physical_abi_input()?;
            assert_eq!(input.entry().root_result(), published_backend_view::CompiledEntryRootResultV1::Unit);
            Ok(())
        }).unwrap();
    });
}

#[test]
fn component_is_checked_without_an_entry_and_refused_as_an_executable() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        // The uncalled method is admitted by the same source handoff as under a `main`.
        let source = "box Q { v: i64 birth(x) { me.v = x } } box P { n: i64 = 0 read(q: Q) { return q.v } }";
        // A returned Text beside an exit the Home walk does not cover owes no exit row.
        let narrowed = "static box L { f(x) { if x == null { return \"\" }\n return \"\" + x } }";
        for source in [source, narrowed] {
            let refused = MirCompiler::with_options(false)
                .compile_normal_with_published(published_request(source), |_, _| -> Result<(), String> {
                    panic!("a component reaches no executable output")
                })
                .err()
                .expect("a component is not an executable");
            assert!(refused.starts_with("[entry/main-missing]"), "{refused}");
            let mut presented = false;
            let outcome = MirCompiler::with_options(false)
                .compile_normal_for_mir_json(published_request(source), None, |view, verification| -> Result<(), String> {
                    assert!(verification.is_ok());
                    assert!(view.retained_root_source().is_some_and(|root| root.owner().is_none()));
                    assert!(view.retained_root().is_none());
                    assert!(!view.module().functions.contains_key("main"));
                    presented = true;
                    Ok(())
                })
                .unwrap();
            if let NormalPublishedCompileOutcome::ExplicitCompatibility(result) = outcome {
                result.verification_result.expect("component verifies");
                assert!(!result.module.functions.contains_key("main"));
            } else {
                assert!(presented);
            }
        }
    });
}

#[test]
fn exact_i64_return_selects_verified_publication() {
    let result = MirCompiler::with_options(false)
        .compile_normal(published_request("static box Main { main(): i64 { return 42 } }"))
        .expect("exact i64 return lowers");
    result.verification_result.expect("valid completed MIR");
    let root = &result.module.functions["main"];
    assert_eq!(root.signature.return_type, crate::mir::MirType::Integer);
    assert!(root.blocks.values().flat_map(|block| block.all_instructions()).any(|instruction| {
        matches!(instruction, crate::mir::MirInstruction::Const {
            value: crate::mir::ConstValue::Integer(42), ..
        })
    }));
}

#[test]
fn exact_parameter_profile_selects_verified_publication() {
    let result = MirCompiler::with_options(false)
        .compile_normal(published_request(
            "static box Main { main() { return me.echo(42) } echo(value: i64): i64 { return value } }",
        ))
        .expect("exact parameter lowers");
    result.verification_result.expect("valid completed MIR");
    let function = &result.module.functions["Main.echo/1"];
    assert_eq!(function.signature.params, [crate::mir::MirType::Integer]);
    assert_eq!(function.signature.return_type, crate::mir::MirType::Integer);
    assert!(function.blocks.values().flat_map(|block| block.all_instructions()).any(|instruction| {
        matches!(instruction, crate::mir::MirInstruction::Return { value: Some(_) })
    }));
}

#[test]
fn current_outbox_acceptance_reaches_verified_mir() {
    let result = MirCompiler::with_options(false)
        .compile_normal(published_request("static box Main { main() { outbox result return 7 } }"))
        .expect("outbox acceptance");
    result.verification_result.expect("valid completed MIR");
    let root = &result.module.functions["main"];
    assert!(root.blocks.values().flat_map(|block| block.all_instructions()).any(|instruction| {
        matches!(instruction, crate::mir::MirInstruction::Const {
            value: crate::mir::ConstValue::Integer(7), ..
        })
    }));
}

/// The minimal, stage1 and wat mouths and the dump compile through
/// `finish_diagnostic`, which decides with this one function.
#[test]
fn a_module_with_a_read_no_definition_reaches_does_not_go_out() {
    use crate::mir::{BasicBlock, BasicBlockId, ConstValue, EffectMask, FunctionSignature,
        MirFunction, MirInstruction, MirType, MirVerifier, ValueId, VerificationError};
    // bb0 branches to bb1 and bb2; the constant of bb1 does not dominate bb2.
    let returning = |value: ValueId| {
        let signature = FunctionSignature {
            name: "broken/0".into(), params: Vec::new(),
            return_type: MirType::Integer, effects: EffectMask::PURE,
        };
        let mut function = MirFunction::new(signature, BasicBlockId(0));
        let entry = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
        entry.add_instruction(MirInstruction::Const { dst: ValueId(1), value: ConstValue::Bool(true) });
        entry.add_instruction(MirInstruction::Branch {
            condition: ValueId(1), then_bb: BasicBlockId(1), else_bb: BasicBlockId(2),
            then_edge_args: None, else_edge_args: None,
        });
        let mut side = BasicBlock::new(BasicBlockId(1));
        side.add_instruction(MirInstruction::Const { dst: ValueId(2), value: ConstValue::Integer(9) });
        side.add_instruction(MirInstruction::Jump { target: BasicBlockId(2), edge_args: None });
        function.add_block(side);
        let mut join = BasicBlock::new(BasicBlockId(2));
        join.add_instruction(MirInstruction::Return { value: Some(value) });
        function.add_block(join);
        let mut module = MirModule::new("broken".into());
        module.add_function(function);
        module
    };
    for (value, refusal) in [
        (ValueId(2), "but defined in non-dominating block"),
        (ValueId(7), "Undefined value"),
    ] {
        let module = returning(value);
        let verdict = MirVerifier::new_strict().verify_module(&module);
        let mut shown = Vec::new();
        let mut present = |_: &MirModule, errors: &[VerificationError]| shown = errors.to_vec();
        let mut failed: Option<FailedVerificationPresenterV1<'_>> = Some(&mut present);
        let error = reject_broken_module(&module, &verdict, Ok(()), &mut failed).unwrap_err();
        assert!(error.contains(refusal), "{error}");
        assert_eq!(Err(shown), verdict, "the failed presenter reads the whole verdict");
    }
    // Another check's failure alone stays with the verdict.
    let other = Err(vec![VerificationError::UnreachableBlock { block: BasicBlockId(0) }]);
    reject_broken_module(&returning(ValueId(1)), &other, Ok(()), &mut None).unwrap();
}
