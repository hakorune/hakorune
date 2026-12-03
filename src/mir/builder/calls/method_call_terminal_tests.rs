use crate::mir::builder::callable_declaration_catalog::VerifiedSameModuleCallableDeclarationCatalogV1;
use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::{Callee, ConstValue, EffectMask, MirBuilder, MirInstruction, MirType};
use crate::parser::NyashParser;
use hakorune_mir_defs::CanonicalGlobalTargetV1;

use super::extern_calls::EnvMethodSpec;
use super::method_call_terminal::{
    emit_static_global_value_terminal_with_receipt_v1, MethodCallValueTerminalPortV1,
};
use super::unified_emitter::UnifiedValueCallReceiptErrorV1;

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    let root = NyashParser::parse_from_string(
        "static box TerminalCatalogOwner { call(left, right) { return left + right } }",
    )
    .unwrap();
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&root).unwrap();
    builder
        .comp_ctx
        .install_callable_declaration_catalog(catalog)
        .unwrap();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn static_target(owner: &str, method: &str, arity: u32) -> CanonicalGlobalTargetV1 {
    CanonicalGlobalTargetV1::new_static_box_method(owner.into(), method.into(), arity)
        .expect("valid static target")
}

fn instructions(builder: &MirBuilder) -> Vec<MirInstruction> {
    builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks
        .values()
        .flat_map(|block| block.instructions.iter().cloned())
        .collect()
}

fn next_value_cursor(builder: &MirBuilder) -> u32 {
    builder
        .function_state
        .current_function
        .as_ref()
        .expect("current function")
        .next_value_id
}

fn value_fact(
    builder: &MirBuilder,
    value: crate::mir::ValueId,
) -> (Option<MirType>, Option<String>) {
    (
        builder
            .function_state
            .type_ctx
            .value_types
            .get(&value)
            .cloned(),
        builder
            .function_state
            .type_ctx
            .value_origin_newbox
            .get(&value)
            .cloned(),
    )
}

fn ordinary_copy_root(
    instructions: &[MirInstruction],
    mut value: crate::mir::ValueId,
) -> crate::mir::ValueId {
    let mut remaining = instructions.len();
    while remaining > 0 {
        let Some(src) = instructions
            .iter()
            .find_map(|instruction| match instruction {
                MirInstruction::Copy { dst, src } if *dst == value => Some(*src),
                _ => None,
            })
        else {
            break;
        };
        value = src;
        remaining -= 1;
    }
    value
}

fn normalized_const_value(
    instructions: &[MirInstruction],
    value: crate::mir::ValueId,
) -> Option<ConstValue> {
    let root = ordinary_copy_root(instructions, value);
    instructions
        .iter()
        .find_map(|instruction| match instruction {
            MirInstruction::Const { dst, value } if *dst == root => Some(value.clone()),
            _ => None,
        })
}

#[test]
fn disconnected_typeop_terminals_preserve_check_cast_value_type_and_destination() {
    let mut builder = builder("terminal_typeop/0");
    let value = crate::mir::builder::emission::constant::emit_integer(&mut builder, 7).unwrap();
    with_raw_script_port(|port| {
        let cursor_before = next_value_cursor(&builder);

        let check = port
            .emit_typeop_value_terminal(
                &mut builder,
                value,
                crate::mir::TypeOpKind::Check,
                MirType::Integer,
            )
            .unwrap();
        let cast = port
            .emit_typeop_value_terminal(
                &mut builder,
                value,
                crate::mir::TypeOpKind::Cast,
                MirType::Integer,
            )
            .unwrap();

        assert!(instructions(&builder).iter().any(|instruction| matches!(
            instruction,
            MirInstruction::TypeOp {
                dst,
                op: crate::mir::TypeOpKind::Check,
                value: actual,
                ty: MirType::Integer,
            } if *dst == check && *actual == value
        )));
        assert!(instructions(&builder).iter().any(|instruction| matches!(
            instruction,
            MirInstruction::TypeOp {
                dst,
                op: crate::mir::TypeOpKind::Cast,
                value: actual,
                ty: MirType::Integer,
            } if *dst == cast && *actual == value
        )));
        assert_eq!(check.0, cursor_before);
        assert_eq!(cast.0, cursor_before + 1);
        assert_eq!(next_value_cursor(&builder), cursor_before + 2);
        assert_eq!(value_fact(&builder, check), (None, None));
        assert_eq!(value_fact(&builder, cast), (None, None));
    })
}

#[test]
fn disconnected_static_and_me_global_terminals_preserve_semantic_target_and_arguments() {
    let mut builder = builder("terminal_global/0");
    let left = crate::mir::builder::emission::constant::emit_integer(&mut builder, 3).unwrap();
    let right = crate::mir::builder::emission::constant::emit_integer(&mut builder, 4).unwrap();
    with_raw_script_port(|port| {
        let cursor_before = next_value_cursor(&builder);

        let static_result = port
            .emit_static_global_value_terminal(
                &mut builder,
                "TerminalCatalogOwner",
                "call",
                2,
                vec![left, right],
            )
            .unwrap();
        let me_result = port
            .emit_me_lowered_global_value_terminal(
                &mut builder,
                "TerminalCatalogOwner",
                "call",
                2,
                vec![left, right],
            )
            .unwrap();

        let emitted = instructions(&builder);
        let calls = emitted
            .iter()
            .filter_map(|instruction| match instruction {
                MirInstruction::Call(call) => match &call.callee {
                    Callee::Global(name) if name.display_name() == "TerminalCatalogOwner.call/2" => {
                        Some((call.dst, call.args.clone()))
                    }
                    _ => None,
                },
                MirInstruction::LegacyCallV0 {
                    dst,
                    callee: Some(Callee::Global(name)),
                    args,
                    ..
                } if name.display_name() == "TerminalCatalogOwner.call/2" => Some((*dst, args.clone())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, Some(static_result));
        assert_eq!(calls[1].0, Some(me_result));
        assert_eq!(static_result.0, cursor_before);
        assert!(me_result.0 > static_result.0);
        assert_eq!(calls[0].1.len(), 2);
        assert_eq!(calls[1].1.len(), 2);
        assert_eq!(
            normalized_const_value(&emitted, calls[0].1[0]),
            normalized_const_value(&emitted, left),
        );
        assert_eq!(
            normalized_const_value(&emitted, calls[0].1[1]),
            normalized_const_value(&emitted, right),
        );
        assert_eq!(
            normalized_const_value(&emitted, calls[1].1[0]),
            normalized_const_value(&emitted, left),
        );
        assert_eq!(
            normalized_const_value(&emitted, calls[1].1[1]),
            normalized_const_value(&emitted, right),
        );
        assert_eq!(value_fact(&builder, static_result), (None, None));
        assert_eq!(value_fact(&builder, me_result), (None, None));
    })
}

#[test]
fn static_global_receipt_matches_the_successful_physical_call_destination() {
    crate::test_support::with_env_var("NYASH_MIR_UNIFIED_CALL", "1", || {
        let mut builder = builder("terminal_global_receipt/0");
        let left = crate::mir::builder::emission::constant::emit_integer(&mut builder, 3).unwrap();
        let right = crate::mir::builder::emission::constant::emit_integer(&mut builder, 4).unwrap();
        let receipt = emit_static_global_value_terminal_with_receipt_v1(
            &mut builder,
            static_target("TerminalCatalogOwner", "call", 2),
            vec![left, right],
        )
        .expect("source-neutral static/global receipt");

        let emitted = instructions(&builder);
        let destination = emitted
            .iter()
            .find_map(|instruction| match instruction {
                MirInstruction::Call(call) => match &call.callee {
                    Callee::Global(name)
                        if name.display_name() == "TerminalCatalogOwner.call/2" =>
                    {
                        call.dst
                    }
                    _ => None,
                },
                MirInstruction::LegacyCallV0 {
                    dst,
                    callee: Some(Callee::Global(name)),
                    ..
                } if name.display_name() == "TerminalCatalogOwner.call/2" => *dst,
                _ => None,
            })
            .expect("exact physical global Call");
        assert_eq!(receipt.final_destination(), destination);
        assert_eq!(value_fact(&builder, destination), (None, None));
    });
}

#[test]
fn static_global_receipt_publishes_the_owned_typed_target() {
    crate::test_support::with_env_var("NYASH_MIR_UNIFIED_CALL", "1", || {
        let mut builder = builder("terminal_global_receipt_typed_target/0");
        let target = static_target("TerminalCatalogOwner", "call", 0);
        let expected = target.clone();
        let receipt =
            emit_static_global_value_terminal_with_receipt_v1(&mut builder, target, vec![])
                .expect("typed target receipt");

        let emitted = instructions(&builder);
        let actual = emitted.iter().find_map(|instruction| match instruction {
            MirInstruction::Call(call) => match &call.callee {
                Callee::Global(actual)
                    if call.dst == Some(receipt.final_destination()) && call.args.is_empty() =>
                {
                    Some(actual.clone())
                }
                _ => None,
            },
            MirInstruction::LegacyCallV0 {
                dst,
                callee: Some(Callee::Global(actual)),
                args,
                ..
            } if *dst == Some(receipt.final_destination()) && args.is_empty() => {
                Some(actual.clone())
            }
            _ => None,
        });
        assert_eq!(actual, Some(expected));
    });
}

#[test]
fn static_global_receipt_rejects_disabled_unified_without_legacy_retry() {
    crate::test_support::with_env_var("NYASH_MIR_UNIFIED_CALL", "off", || {
        let mut receipt_builder = builder("terminal_global_receipt_disabled/0");
        let error = emit_static_global_value_terminal_with_receipt_v1(
            &mut receipt_builder,
            static_target("TerminalCatalogOwner", "call", 0),
            vec![],
        )
        .expect_err("receipt-required terminal must not use legacy compatibility");
        assert_eq!(error, UnifiedValueCallReceiptErrorV1::UnifiedDisabled);
        assert!(instructions(&receipt_builder)
            .iter()
            .all(|instruction| !matches!(instruction, MirInstruction::LegacyCallV0 { .. })));

    });
}

#[test]
fn failed_static_global_call_emission_issues_no_receipt() {
    crate::test_support::with_env_var("NYASH_MIR_UNIFIED_CALL", "1", || {
        let mut builder = builder("terminal_global_receipt_failure/0");
        builder.function_state.current_block = None;
        let error = emit_static_global_value_terminal_with_receipt_v1(
            &mut builder,
            static_target("TerminalCatalogOwner", "call", 0),
            vec![],
        )
        .expect_err("failed physical Call must issue no receipt");
        assert_eq!(
            error,
            UnifiedValueCallReceiptErrorV1::Emission {
                detail: "No current basic block".into(),
            }
        );
        assert!(instructions(&builder)
            .iter()
            .all(|instruction| !matches!(instruction, MirInstruction::LegacyCallV0 { .. })));
    });
}

#[test]
fn disconnected_env_terminals_preserve_returning_and_no_result_laws() {
    let mut builder = builder("terminal_env/0");
    let argument = crate::mir::builder::emission::constant::emit_integer(&mut builder, 5).unwrap();
    with_raw_script_port(|port| {
        let returning = EnvMethodSpec {
            iface_name: "env.fs".to_string(),
            method_name: "exists".to_string(),
            effects: EffectMask::READ,
            returns: true,
        };
        let no_result = EnvMethodSpec {
            iface_name: "env.console".to_string(),
            method_name: "log".to_string(),
            effects: EffectMask::IO,
            returns: false,
        };
        let returning_cursor = next_value_cursor(&builder);

        let returning_value = port
            .emit_env_value_terminal(&mut builder, &returning, vec![argument])
            .unwrap();
        let no_result_cursor = next_value_cursor(&builder);
        let void_value = port
            .emit_env_value_terminal(&mut builder, &no_result, vec![argument])
            .unwrap();

        let emitted = instructions(&builder);
        assert!(emitted.iter().any(|instruction| matches!(
            instruction,
            MirInstruction::Call(crate::mir::definitions::MirCall {
                dst: Some(dst),
                callee: Callee::Extern(name),
                effects: EffectMask::READ,
                ..
            }) if *dst == returning_value && name == "env.fs.exists"
        ) || matches!(
            instruction,
            MirInstruction::LegacyCallV0 {
                dst: Some(dst),
                callee: Some(Callee::Extern(name)),
                effects: EffectMask::READ,
                ..
            } if *dst == returning_value && name == "env.fs.exists"
        )));
        assert!(emitted.iter().any(|instruction| matches!(
            instruction,
            MirInstruction::Call(crate::mir::definitions::MirCall {
                dst: None,
                callee: Callee::Extern(name),
                effects,
                ..
            }) if name == "env.console.log" && *effects == no_result.effects
        ) || matches!(
            instruction,
            MirInstruction::LegacyCallV0 {
                dst: None,
                callee: Some(Callee::Extern(name)),
                effects,
                ..
            } if name == "env.console.log" && *effects == no_result.effects
        )));
        assert!(emitted.iter().any(|instruction| matches!(
            instruction,
            MirInstruction::Const {
                dst,
                value: ConstValue::Void,
            } if *dst == void_value
        )));
        assert_eq!(returning_value.0, returning_cursor);
        assert_eq!(no_result_cursor, returning_cursor + 1);
        assert_eq!(void_value.0, no_result_cursor + 1);
        assert_eq!(next_value_cursor(&builder), no_result_cursor + 2);
        assert_eq!(value_fact(&builder, returning_value), (None, None));
        assert_eq!(
            value_fact(&builder, void_value),
            (Some(MirType::Void), None)
        );
        let env_calls = emitted
            .iter()
            .filter_map(|instruction| match instruction {
                MirInstruction::Call(call) if matches!(&call.callee, Callee::Extern(_)) => {
                    Some(&call.args)
                }
                MirInstruction::LegacyCallV0 {
                    callee: Some(Callee::Extern(_)),
                    args,
                    ..
                } => Some(args),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(env_calls.len(), 2);
        for args in env_calls {
            assert_eq!(args.len(), 1);
            assert_eq!(
                normalized_const_value(&emitted, args[0]),
                normalized_const_value(&emitted, argument),
            );
        }
    })
}

#[test]
fn disconnected_standard_terminal_preserves_method_identity_and_completed_destination() {
    let mut builder = builder("terminal_standard/0");
    let receiver = crate::mir::builder::emission::constant::emit_integer(&mut builder, 8).unwrap();
    let argument = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    with_raw_script_port(|port| {
        let cursor_before = next_value_cursor(&builder);

        let result = port
            .emit_standard_value_terminal(
                &mut builder,
                receiver,
                "terminalMethod".to_string(),
                vec![argument],
            )
            .unwrap();

        let emitted = instructions(&builder);
        let (actual_receiver, actual_arguments) = emitted
            .iter()
            .find_map(|instruction| match instruction {
                MirInstruction::Call(call) => match &call.callee {
                    Callee::Method {
                        method,
                        receiver: Some(actual_receiver),
                        ..
                    } if call.dst == Some(result) && method == "terminalMethod" => {
                        Some((*actual_receiver, call.args.as_slice()))
                    }
                    _ => None,
                },
                MirInstruction::LegacyCallV0 {
                    dst: Some(dst),
                    callee:
                        Some(Callee::Method {
                            method,
                            receiver: Some(actual_receiver),
                            ..
                        }),
                    args,
                    ..
                } if *dst == result && method == "terminalMethod" => {
                    Some((*actual_receiver, args.as_slice()))
                }
                _ => None,
            })
            .expect("standard terminal must emit one method call");
        assert_eq!(
            normalized_const_value(&emitted, actual_receiver),
            normalized_const_value(&emitted, receiver),
        );
        assert_eq!(actual_arguments.len(), 1);
        assert_eq!(
            normalized_const_value(&emitted, actual_arguments[0]),
            normalized_const_value(&emitted, argument),
        );
        assert_eq!(result.0, cursor_before);
        assert!(next_value_cursor(&builder) > cursor_before);
        assert_eq!(value_fact(&builder, result), (None, None));
    })
}
