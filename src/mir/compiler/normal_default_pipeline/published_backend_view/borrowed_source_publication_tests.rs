//! Original source through production lowering, final handoff and ABI writer.
//! Immutable source loans remain authority across the selected continuations.
use super::*;
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Carrier;
use crate::mir::compiler::normal_default_pipeline::{MirCompiler, NormalCompileRequestV1};

fn request(text: &str) -> NormalCompileRequestV1 {
    let parsed = crate::parser::NyashParser::parse_normal_callable_program_with_build_config(
        text,
        crate::parser::ParserBuildConfig::default(),
    )
    .unwrap();
    let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
        crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
    else {
        panic!("source-backed")
    };
    NormalCompileRequestV1::for_mir_mode_callable_source(
        source,
        None,
        std::collections::HashMap::new(),
    )
}

#[test]
fn borrowed_original_source_publishes_all_continuations_and_closed_domains() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (domain, argument, prefix, kind) in [
            ("zero", "0", "", 1),
            ("negative", "-7", "", 1),
            ("true", "true", "", 2),
            ("false", "false", "", 2),
            ("object", "recv", "", 3),
            ("scalar", "n", "local n = 8", 1),
            ("bool-scalar", "n", "local n = true", 2),
        ] {
            for shape in ["local", "discard", "return", "nested"] {
                let continuation = match shape {
                    "local" => format!("local result = recv.probe({argument}) return 7"),
                    "discard" => format!("recv.probe({argument}) return 7"),
                    "return" => format!("return recv.probe({argument})"),
                    _ => format!("return recv.wrap(recv.probe({argument}))"),
                };
                let text = format!("box Transport {{ flag: i64 birth() {{ me.flag = 0 }} probe(p): i64 {{ local scratch = new Transport() return 7 }} wrap(q: i64): i64 {{ return q }} }} static box Main {{ main() {{ local recv = new Transport() {prefix} {continuation} }} }}");
                MirCompiler::with_options(false).compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let wire = super::super::physical_program_json::emit_lifecycle_physical_abi_json(&input)?;
                    let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                    let functions = json["functions"].as_array().unwrap();
                    let callee = functions.iter().find(|f| f["name"] == "Transport.probe/1").unwrap();
                    assert_eq!(callee["params"][0]["representation"], "borrowed_kind_payload_v1");
                    let calls: Vec<_> = functions.iter().flat_map(|f| f["blocks"].as_array().unwrap()).filter_map(|b| {
                        let op = &b["terminator"]["instruction"]["operation"];
                        (op["kind"] == "ordinary_call").then_some(op)
                    }).collect();
                    assert_eq!(calls.len(), if shape == "nested" { 2 } else { 1 });
                    assert!(calls.iter().any(|op| op["call"]["args"][0]["kind"] == kind));
                    for row in input.entry().ordinary_calls() {
                        let borrowed = input.program().functions()[row.function_index() as usize].name() == "Transport.probe/1";
                        assert_eq!(row.borrowed_actuals().is_some(), borrowed);
                    }
                    reject_erased_carriers(&input);
                    reject_changed_producers(&input);
                    std::fs::write(std::env::temp_dir().join(format!("hako-issued-borrowed-ingress-{shape}-{domain}.json")), wire).unwrap();
                    Ok(())
                }).unwrap_or_else(|error| panic!("{shape}/{domain}: {error}"));
            }
        }
    });
}

#[test]
fn borrowed_original_forwarded_copy_and_entry_receiver_publish_without_producer_drift() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (suffix, prefix, argument, kind, formal, actual) in [
            (
                "forwarded",
                "local alias = q",
                "alias",
                serde_json::json!("tagged"), "q", "true",
            ),
            ("entry-receiver", "", "me", serde_json::json!(3), "q", "true"),
            // The original formal forwards its tagged carrier even with a class constraint.
            ("typed-forward", "local alias = q", "alias", serde_json::json!("tagged"), "q: Transport", "recv"),
        ] {
            let text = format!("box Transport {{ flag: i64 birth() {{ me.flag = 0 }} probe(p): i64 {{ local scratch = new Transport() return 7 }} forward({formal}): i64 {{ {prefix} local recv = new Transport() local out = recv.probe({argument}) return 7 }} }} static box Main {{ main() {{ local recv = new Transport() local out = recv.forward({actual}) return 7 }} }}");
            MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        if suffix == "typed-forward" {
                            let historical = crate::mir::MirVerifier::new_strict().verify_module(view.module())
                                .expect_err("source-less verification lacks the original typed actual loan");
                            assert!(historical.iter().any(|error| error.to_string().contains("call-argument-type-drift")));
                        }
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let wire =
                            super::super::physical_program_json::emit_lifecycle_physical_abi_json(
                                &input,
                            )?;
                        let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                        let forward = json["functions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|f| f["name"] == "Transport.forward/1")
                            .unwrap();
                        assert!(forward["blocks"].as_array().unwrap().iter().any(|b| b
                            ["terminator"]["instruction"]["operation"]["call"]["args"][0]["kind"]
                            == kind), "{suffix}: original argument kind {kind}");
                        reject_erased_carriers(&input);
                        assert!(
                            reject_changed_producers(&input) > 0,
                            "original Copy producer"
                        );
                        std::fs::write(
                            std::env::temp_dir()
                                .join(format!("hako-issued-borrowed-ingress-{suffix}.json")),
                            wire,
                        )
                        .unwrap();
                        Ok(())
                    },
                )
                .unwrap_or_else(|error| panic!("{suffix}: {error}"));
        }
    });
}

fn reject_erased_carriers(input: &super::super::PublishedLifecyclePhysicalAbiInputV1<'_>) {
    for replacement in [
        None,
        Some(&[Carrier::ExistingCallableI64, Carrier::ExistingCallableI64][..]),
    ] {
        let mut program = input.program().clone();
        let mut count = 0;
        for function in &mut program.functions {
            if function
                .param_carriers
                .is_some_and(|rows| rows.contains(&Carrier::BorrowedTaggedValue))
            {
                function.param_carriers = replacement;
                count += 1;
            }
        }
        assert!(count > 0);
        let error = super::super::physical_program_json::emit_lifecycle_physical_program_value(
            &program,
            Some(input),
        )
        .unwrap_err();
        assert!(error.contains("borrowed-carrier-function-drift"), "{error}");
    }
}

fn reject_changed_producers(
    input: &super::super::PublishedLifecyclePhysicalAbiInputV1<'_>,
) -> usize {
    let mut copies = 0;
    for (fi, function) in input.program().functions().iter().enumerate() {
        for (bi, block) in function.blocks().iter().enumerate() {
            for (ri, row) in block.instructions().iter().enumerate() {
                let changed = match row.instruction() {
                    MirInstruction::Const {
                        dst,
                        value: ConstValue::Integer(_),
                    } => MirInstruction::Const {
                        dst: *dst,
                        value: ConstValue::Integer(999),
                    },
                    MirInstruction::Const {
                        dst,
                        value: ConstValue::Bool(flag),
                    } => MirInstruction::Const {
                        dst: *dst,
                        value: ConstValue::Bool(!flag),
                    },
                    MirInstruction::Copy { dst, .. } => {
                        copies += 1;
                        MirInstruction::Copy {
                            dst: *dst,
                            src: ValueId(998),
                        }
                    }
                    _ => continue,
                };
                let mut program = input.program().clone();
                program.functions[fi].blocks[bi].instructions[ri].instruction = &changed;
                let error =
                    super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program,
                        Some(input),
                    )
                    .unwrap_err();
                assert!(
                    error.contains("borrowed-carrier-projection-drift"),
                    "{error}"
                );
            }
        }
    }
    copies
}

/// Publication receives the actual mandatory final source-bound verdict.
fn require_artifact_verification(
    report: &Result<(), Vec<crate::mir::verification_types::VerificationError>>,
) {
    assert!(report.is_ok(), "final artifact verification: {report:?}");
}

include!("borrowed_source_publication_dominated_views_tests.rs");

#[path = "borrowed_source_publication_new_argument_tests.rs"]
mod new_argument_tests;

#[path = "borrowed_source_publication_i64_result_tests.rs"]
mod i64_result_tests;

#[path = "borrowed_source_publication_root_source_tests.rs"]
mod root_source_tests;

#[path = "borrowed_source_publication_null_compare_tests.rs"]
mod null_compare_tests;

#[path = "borrowed_source_publication_nullable_actual_tests.rs"]
mod nullable_actual_tests;

#[path = "borrowed_source_publication_param_field_tests.rs"]
mod param_field_tests;

#[path = "borrowed_source_publication_param_field_acceptance_tests.rs"]
mod param_field_acceptance_tests;

#[path = "borrowed_source_publication_declared_tests.rs"]
mod declared_tests;

#[path = "borrowed_source_publication_field_return_projection_tests.rs"]
mod field_return_projection_tests;

#[path = "borrowed_source_publication_call_result_tests.rs"]
mod call_result_tests;

#[path = "array_i64_field_call_tests.rs"]
mod array_i64_field_call_tests;

#[path = "borrowed_source_publication_compare_literal_tests.rs"]
mod compare_literal_tests;

#[path = "borrowed_source_publication_compare_le_tests.rs"]
mod compare_le_tests;

#[path = "borrowed_source_publication_guarded_declaration_tests.rs"]
mod guarded_declaration_tests;

#[path = "borrowed_source_publication_declared_read_tests.rs"]
mod declared_read_tests;

fn reject_changed_module(module: &crate::mir::MirModule,
    handoff: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
) {
    assert!(handoff.is_some(), "original finalized source is required");
    assert!(crate::mir::verification::MirVerifier::new().verify_module_with_finalized_root(module, handoff).is_err(),
        "independent verification must reject the modified read provenance");
}

#[test]
fn pure_scalar_read_root_publishes_without_calls_and_rejects_return_drift() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let called = std::cell::Cell::new(false);
        MirCompiler::with_options(false).compile_normal_with_published(
            request("static box Main {\n main() {\n local n = 1 + 2\n return n\n }\n }"),
            |view, verification| -> Result<(), String> {
                called.set(true);
                require_artifact_verification(verification);
                assert_eq!(view.route(), PublishedStaticMethodRouteV1::CanonicalTyped);
                assert!(!view.has_lifecycle_instructions());
                let source = view.retained_root_source().expect("same finalized source");
                assert!(source.validate_plain_scalar_read_root_v1(view.module())?);
                let symbol = view.retained_root().unwrap().signature.name.clone();
                let mut changed = view.module().clone();
                let root = changed.functions.get_mut(&symbol).unwrap();
                let other = root.blocks.values().flat_map(|b| b.all_instructions())
                    .find_map(|i| match i { MirInstruction::Const { dst, .. } => Some(*dst), _ => None }).unwrap();
                let mut edits = 0;
                for block in root.blocks.values_mut() {
                    if let Some(MirInstruction::Return { value }) = block.terminator.as_mut() {
                        assert_ne!(*value, Some(other));
                        *value = Some(other);
                        edits += 1;
                    }
                }
                assert_eq!(edits, 1);
                assert!(source.validate_plain_scalar_read_root_v1(&changed).is_err());
                let mut changed_constant = view.module().clone();
                let root = changed_constant.functions.get_mut(&symbol).unwrap();
                let constant = root.blocks.values_mut().flat_map(|b| b.instructions.iter_mut())
                    .find_map(|i| match i { MirInstruction::Const { value, .. } => Some(value), _ => None }).unwrap();
                *constant = crate::mir::ConstValue::Integer(99);
                assert!(source.validate_plain_scalar_read_root_v1(&changed_constant).is_err());
                Ok(())
            }).unwrap();
        assert!(called.get(), "source-certified root must reach the canonical consumer");
    });
}

#[path = "borrowed_source_publication_i64_origin_tests.rs"]
mod i64_origin_tests;

#[path = "borrowed_source_publication_integer_comparison_tests.rs"]
mod integer_comparison;

#[path = "borrowed_source_publication_static_input_tests.rs"]
mod static_input;

#[test]
fn diagnostic_verification_uses_original_loans_for_the_emitted_protocol() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let compatibility = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/apps/tests/corpus/bool-result/in/j3d.hako"
    ));
    let mixed = format!(
        "{}\nstatic box Main {{ main() {{ return SizeClassBox.size_to_bin(9) }} }}",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/lang/src/hako_alloc/memory/size_class_box.hako"
        ))
    );
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for source in [compatibility, mixed.as_str()] {
            MirCompiler::with_options(false)
                .compile_normal(request(source))
                .expect("the normal diagnostic module compiles")
                .verification_result
                .expect("the diagnostic module satisfies its call protocols");
        }
    });
}

#[test]
fn original_signed_ordering_keeps_its_checked_entry_view() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/apps/tests/corpus/compare-normalize-fix/probes/matrix-mixed-ge-if.hako"
    ));
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(source), |view, verification| {
                require_artifact_verification(verification);
                let function = &view.module().functions["Probe.run/1"];
                let checks = crate::mir::verification::borrowed_integer_comparison::verified_sites(function)
                    .expect("the independent verifier matches the signed source comparison");
                assert_eq!(checks.len(), 1);
                assert_eq!(checks[0].2.source.operator(), crate::mir::CompareOp::Ge);
                Ok(())
            })
            .expect("the signed entry remains executable");
    });
}

#[test]
fn original_untyped_ordering_checks_the_tag_after_both_operands() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = r#"box Counter {
  limit: i64
  birth() { me.limit = 10 }
  check(r) {
    if r > me.limit { return 7 }
    return 3
  }
}
static box Main {
  main() {
    local c = new Counter()
    return c.check(true)
  }
}"#;
        MirCompiler::with_options(false).compile_normal_with_published(request(source), |view, verification| -> Result<(), String> {
            require_artifact_verification(verification);
            let function = &view.module().functions["Counter.check/1"];
            let checks = crate::mir::verification::borrowed_integer_comparison::verified_sites(function)
                .expect("the independent verifier matches the source comparison");
            let [((block, _), _, proof)] = checks.as_slice() else {
                panic!("expected exactly one borrowed integer check");
            };
            assert_eq!(proof.source.span().line, 5);
            assert_eq!(proof.source.operator(), crate::mir::CompareOp::Gt);
            let (lhs, rhs) = proof.original_operands();
            let other = if proof.source.tagged_on_left() { rhs } else { lhs };
            assert!(function.blocks[block].instructions.iter().any(|instruction| {
                instruction.dst_value() == Some(other)
            }), "the receiver field is read before the potentially faulting check");
            let payload = view.issue_lifecycle_physical_abi_input()?;
            let wire = super::super::physical_program_json::emit_lifecycle_physical_abi_json(&payload)?;
            let wire: serde_json::Value = serde_json::from_str(&wire).unwrap();
            let counter = wire["functions"].as_array().unwrap().iter()
                .find(|function| function["name"] == "Counter.check/1").unwrap();
            let check = counter["blocks"].as_array().unwrap().iter()
                .map(|block| &block["terminator"]["instruction"]["operation"])
                .find(|operation| operation["kind"] == "dynamic_borrowed_integer").unwrap();
            assert!(check["site"].as_u64().is_some_and(|site| site > 0));
            Ok(())
        }).expect("the normal source and executable verification paths agree");
    });
}

#[test]
fn original_nominal_arguments_preserve_declared_nullability() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (declaration, actual) in [("Item", "item"), ("Item", "null"), ("Item?", "null")] {
            let home = if actual == "item" { "local item = new Item()" } else { "" };
            let source = format!("box Item {{ value: i64 birth() {{ me.value = 5 }} }}
box Reader {{ read(p: {declaration}) {{ if p == null {{ return 7 }} return p.value }} }}
static box Main {{ main() {{
    local receiver = new Reader()
    {home}
    return receiver.read({actual})
}} }}");
            let result = MirCompiler::with_options(false)
                .compile_normal_with_published(request(&source), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let payload = view.issue_lifecycle_physical_abi_input()?;
                    super::super::physical_program_json::emit_lifecycle_physical_abi_json(&payload)?;
                    Ok(())
                });
            if declaration == "Item" && actual == "null" {
                let Err(error) = result else {
                    panic!("the declared non-null formal rejects a literal null");
                };
                assert!(error.to_string().contains("[type/argument-mismatch]"), "{error}");
            } else {
                result.unwrap_or_else(|error| panic!("{declaration}/{actual}: {error}"));
            }
        }
    });
}
