#[test]
fn selected_new_arguments_reach_birth_in_issued_order() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        let parsed = NyashParser::parse_normal_callable_program_with_build_config(
            "box Page { birth(integer, boolean, local_value) { } }
             static box Main { main() {
                 local local_value = 7
                 local page = new Page(11, true, local_value)
                 return 0
             } }",
            ParserBuildConfig::default(),
        )
        .unwrap();
        let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
            crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
        else {
            panic!("source authority lost");
        };
        let result = crate::mir::MirCompiler::with_options(false)
            .compile_normal(
                crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    None,
                    Default::default(),
                ),
            )
            .expect("selected New arguments must reach Birth");
        assert!(result.verification_result.is_ok());
        let main = result.module.get_function("main").unwrap();
        let calls: Vec<_> = main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::Invoke {
                    operation:
                        crate::mir::instruction::InvokeOperation::Birth(call), .. } => {
                    Some(call)
                }
                _ => None,
            })
            .collect();
        let [call] = calls.as_slice() else {
            panic!("expected exactly one Birth Call");
        };
        let [crate::mir::instruction::BirthArgumentV1::Value(integer), crate::mir::instruction::BirthArgumentV1::Value(boolean), crate::mir::instruction::BirthArgumentV1::Value(local_value)] = call.arguments.as_ref() else {
            panic!("Birth Call argument arity drifted");
        };
        let constants: Vec<_> = main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::Const { dst, value } => Some((*dst, value)),
                _ => None,
            })
            .collect();
        assert!(constants.iter().any(|(dst, value)| {
            *dst == *integer && matches!(value, crate::mir::ConstValue::Integer(11))
        }));
        assert!(constants.iter().any(|(dst, value)| {
            *dst == *boolean && matches!(value, crate::mir::ConstValue::Bool(true))
        }));
        assert!(main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .any(|instruction| {
                matches!(instruction, crate::mir::MirInstruction::Copy { dst, src }
                if *dst == *local_value
                    && constants.iter().any(|(constant, value)| {
                        *constant == *src
                            && matches!(value, crate::mir::ConstValue::Integer(7))
                    }))
            }));
        assert_eq!(
            main.root_ordinary_new_observation(),
            crate::mir::function::RootOrdinaryNewObservation::SourceCompleteAtFinalization
        );
    });
}

#[test]
fn selected_new_arguments_admit_inventoried_call_result_local() {
    use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1;
    let package = issue_with_brand_catalog(
        "static box Sizes { size(v) { return v } } \
         box Page { birth(v) { } } \
         static box Main { build() { local h = Sizes.size(7)\nlocal p = new Page(h)\nreturn 0 } main() { return 0 } }",
    )
    .expect("inventoried call-result local is an admissible New argument");
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    assert_eq!(claims.len(), 1);
    let rows = claims[0]
        .core().argument_rows()
        .expect("admitted trivial argument keeps the row complete");
    let [row] = rows else {
        panic!("one argument row, got {rows:?}")
    };
    // `Sizes.size(7)` carries an `ExactI64` result disposition, so the
    // qualified static-call claim installs `h` as a trivial scalar local —
    // the honest `Local` row, not the unclassified `BoundValue` shape.
    let SelectedNewArgumentKindV1::Local { binding } = row.kind() else {
        panic!(
            "i64-disposed call-result local must be a Local row, got {:?}",
            row.kind()
        )
    };
    // The carried binding is exactly `h`'s declaration binding — the one
    // other local initializer in `build`, not the `new` site itself.
    let declaration = package
        .batch()
        .declarations()
        .find(|row| row.owner() == claims[0].core().site().owner())
        .expect("exact owner");
    let h_binding = package
        .batch()
        .with_lowering_input(declaration.batch_slot(), |input| {
            input
                .function()
                .expression_source()
                .initializers()
                .find(|row| row.initializer_site() != Some(claims[0].core().site().site()))
                .expect("the call-result local initializer")
                .binding()
        })
        .expect("lowering input");
    assert_eq!(*binding, h_binding);
}

#[test]
fn selected_new_rejects_unbound_and_call_expression_arguments() {
    use crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1;
    for body in [
        "local x = 1 + 2\nlocal p = new Page(x)\nreturn 0",
        "local p = new Page(Sizes.size(7))\nreturn 0",
    ] {
        let source = format!(
            "static box Sizes {{ size(v) {{ return v }} }} \
             box Page {{ birth(v) {{ }} }} \
             static box Main {{ build() {{ {body} }} main() {{ return 0 }} }}"
        );
        let package =
            issue_with_brand_catalog(&source).expect("non-inventoried argument stays unproven");
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        assert_eq!(claims.len(), 1);
        if body.starts_with("local x = 1 + 2") {
            let rows = claims[0]
                .core().argument_rows()
                .expect("proved scalar initializer supplies its exact local binding");
            assert_eq!(rows.len(), 1);
            assert!(matches!(
                rows[0].kind(),
                crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1::Local { .. }
            ));
            assert!(claims[0].home_prefix().is_ok());
            continue;
        }
        let error = claims[0]
            .core().argument_rows()
            .expect_err("direct call expressions stay unavailable outside BoundValue scope");
        assert!(
            matches!(
                error,
                SelectedNewArgumentUnavailableV1::ArgumentNotTrivial { .. }
            ),
            "unexpected unavailable reason: {error:?}"
        );
    }
}

#[test]
fn selected_new_rejects_nontrivial_argument_before_raw_descent() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        let parsed = NyashParser::parse_normal_callable_program_with_build_config(
            "box Page { birth(value) { } }
             static box Main { main() {
                 local page = new Page(1 + 2)
                 return 0
             } }",
            ParserBuildConfig::default(),
        )
        .unwrap();
        let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
            crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
        else {
            panic!("source authority lost");
        };
        let error = crate::mir::MirCompiler::with_options(false)
            .compile_normal(
                crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    None,
                    Default::default(),
                ),
            )
            .expect_err("nontrivial selected New argument must stop before raw descent");
        assert!(
            error.contains("ordinary-new/argument-source-unavailable"),
            "unexpected error: {error}"
        );
    });
}

#[test]
fn selected_new_arguments_admit_null_literal() {
    use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1;
    let package = super::brand_catalog_tests::issue_with_brand_catalog(
        "box Page { birth(v) { } } \
         static box Main { main() { local p = new Page(null) return 0 } }",
    )
    .expect("null literal is an admissible New argument");
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claims: Vec<_> = claim_rows.values().collect();
    assert_eq!(claims.len(), 1);
    let rows = claims[0]
        .core().argument_rows()
        .expect("null argument row must be complete");
    let [row] = rows else {
        panic!("one argument row, got {rows:?}")
    };
    assert!(
        matches!(row.kind(), SelectedNewArgumentKindV1::Null),
        "null argument must be a Null row, got {:?}",
        row.kind()
    );
}

#[test]
fn selected_new_null_argument_reaches_birth_call() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        let parsed = NyashParser::parse_normal_callable_program_with_build_config(
            "box Page { birth(value) { } }
             static box Main { main() {
                 local page = new Page(null)
                 return 0
             } }",
            ParserBuildConfig::default(),
        )
        .unwrap();
        let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
            crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
        else {
            panic!("source authority lost");
        };
        let result = crate::mir::MirCompiler::with_options(false)
            .compile_normal(
                crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    None,
                    Default::default(),
                ),
            )
            .expect("null argument must reach Birth");
        assert!(result.verification_result.is_ok());
        let main = result.module.get_function("main").unwrap();
        let constants: Vec<_> = main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::Const { dst, value } => Some((*dst, value)),
                _ => None,
            })
            .collect();
        let calls: Vec<_> = main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::Invoke {
                    operation:
                        crate::mir::instruction::InvokeOperation::Birth(call), .. } => {
                    Some(call)
                }
                _ => None,
            })
            .collect();
        let [call] = calls.as_slice() else {
            panic!("expected exactly one Birth Call");
        };
        let [crate::mir::instruction::BirthArgumentV1::Value(argument)] = call.arguments.as_ref() else {
            panic!("Birth Call argument arity drifted");
        };
        assert!(constants.iter().any(|(dst, value)| {
            *dst == *argument && matches!(value, crate::mir::ConstValue::Null)
        }));
    });
}

/// Instance receiver field: `new Leaf(me.value)` inside `Node.make` must carry
/// an `I64Field` row proven by the verified entry receiver, never an inferred
/// or MIR-layout read.
#[test]
fn selected_new_arguments_admit_entry_receiver_i64_field() {
    use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1;
    let package = super::brand_catalog_tests::issue_with_brand_catalog(
        "box Node {
             value: i64
             make() { local child = new Leaf(me.value) return 0 }
         }
         box Leaf { birth(v) { } }
         static box Main { main() { return 0 } }",
    )
    .expect("entry receiver i64 field is an admissible New argument");
    let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let mut i64_field_rows = 0;
    for claim in claim_rows.values() {
        let Ok(rows) = claim.core().argument_rows() else {
            continue;
        };
        for row in rows {
            if matches!(
                row.kind(),
                SelectedNewArgumentKindV1::I64Field { .. }
            ) {
                i64_field_rows += 1;
            }
        }
    }
    assert_eq!(
        i64_field_rows, 1,
        "me.value must produce exactly one I64Field row"
    );
}

/// The staged argument field read is physically materialized as a real
/// `ObjectFieldGet` feeding the `Birth` call — the sole physical owner consumes
/// the ledger row.
#[test]
fn selected_new_i64_field_argument_materializes_object_field_get() {
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        let parsed = NyashParser::parse_normal_callable_program_with_build_config(
            "box Node {
                 value: i64
                 make() { local child = new Leaf(me.value) return 0 }
             }
             box Leaf { birth(v) { } }
             static box Main { main() { return 0 } }",
            ParserBuildConfig::default(),
        )
        .unwrap();
        let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) =
            crate::r#macro::transform_normal_callable_program_v1(parsed).unwrap()
        else {
            panic!("source authority lost");
        };
        let result = crate::mir::MirCompiler::with_options(false)
            .compile_normal(
                crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    None,
                    Default::default(),
                ),
            )
            .expect("receiver field argument must lower to a physical field read");
        assert!(result.verification_result.is_ok());
        let field_gets: Vec<_> = result
            .module
            .functions
            .values()
            .flat_map(|function| {
                function
                    .blocks
                    .values()
                    .flat_map(|block| block.all_instructions())
            })
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::ObjectFieldGet { dst, base, field } => {
                    Some((*dst, *base, *field))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            field_gets.len(),
            1,
            "me.value argument must emit exactly one ObjectFieldGet"
        );
        let (read_dst, _, field) = field_gets[0];
        assert_eq!(field.declaration_ordinal(), 0);
        let birth_args: Vec<_> = result
            .module
            .functions
            .values()
            .flat_map(|function| {
                function
                    .blocks
                    .values()
                    .flat_map(|block| block.all_instructions())
            })
            .filter_map(|instruction| match instruction {
                crate::mir::MirInstruction::Invoke {
                    operation:
                        crate::mir::instruction::InvokeOperation::Birth(call), .. } => {
                    Some(call.arguments.clone())
                }
                _ => None,
            })
            .collect();
        assert!(
            birth_args.iter().any(|args| args.as_ref() == [crate::mir::instruction::BirthArgumentV1::Value(read_dst)]),
            "field read result must feed the Birth Call argument"
        );
    });
}

/// Unproven field arguments stay truthfully unavailable: a missing field, a
/// non-i64 declared field, and a field read on a non-handle receiver must all
/// surface `ArgumentNotTrivial` rather than fabricating a read.
#[test]
fn selected_new_rejects_unproven_field_arguments() {
    use crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1;
    for body in [
        "local child = new Leaf(me.missing) return 0",
        "local child = new Leaf(me.name) return 0",
        "local x = 7 local child = new Leaf(x.value) return 0",
    ] {
        let source = format!(
            "box Node {{
                 value: i64
                 name
                 make() {{ {body} }}
             }}
             box Leaf {{ birth(v) {{ }} }}
             static box Main {{ main() {{ return 0 }} }}"
        );
        let package = super::brand_catalog_tests::issue_with_brand_catalog(&source)
            .expect("unproven field argument stays unproven");
        let claim_rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = claim_rows.values().collect();
        assert_eq!(claims.len(), 1);
        let error = claims[0]
            .core().argument_rows()
            .expect_err("unproven field argument rows stay unavailable");
        assert!(
            matches!(
                error,
                SelectedNewArgumentUnavailableV1::ArgumentNotTrivial { .. }
            ),
            "unexpected unavailable reason: {error:?}"
        );
    }
}

#[test]
fn selected_new_arguments_admit_an_explicit_move_of_a_handle_local() {
    use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1;
    let header = "box Leaf { value: i64 birth(value) { me.value = value } }
        box Node { next: Leaf v: i64 birth(next, v) { me.next = next me.v = v } }";
    // `move leaf` is the operand's own handle transfer, like the plain local.
    let package = super::brand_catalog_tests::issue_with_brand_catalog(&format!(
        "{header} static box Main {{ main() {{
            local leaf = new Leaf(1)
            local n = new Node(move leaf, 5)
            return 0 }} }}"
    ))
    .expect("an explicit move of a handle local is a selected New argument");
    let kinds: Vec<_> = package
        .ordinary_new_claim_ledger
        .pending_claims_for_test()
        .values()
        .filter_map(|claim| claim.core().argument_rows().ok())
        .flat_map(|rows| rows.iter().map(|row| matches!(row.kind(), SelectedNewArgumentKindV1::Handle { .. })).collect::<Vec<_>>())
        .collect();
    assert!(kinds.iter().any(|is_handle| *is_handle), "the moved local is a Handle argument");
    // A moved local cannot be passed again or moved again.
    for tail in [
        "local m = new Node(leaf, 6) return 0",
        "local m = new Node(move leaf, 6) return 0",
    ] {
        let source = format!(
            "{header} static box Main {{ main() {{
                local leaf = new Leaf(1)
                local n = new Node(move leaf, 5)
                {tail} }} }}"
        );
        let rejected = match super::brand_catalog_tests::issue_with_brand_catalog(&source) {
            Err(_) => true,
            Ok(package) => package.ordinary_new_claim_ledger.pending_claims_for_test().values()
                .any(|claim| claim.home_prefix().is_err()),
        };
        assert!(rejected, "{tail}: a use after the move must not be admitted");
    }
}
