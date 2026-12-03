use crate::ast::{ASTNode, Span};
use crate::mir::function::{FunctionSignature, MirFunction, MirModule};
use crate::mir::{BasicBlockId, Callee, EffectMask, MirInstruction, MirType};

use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use super::member_route_descent_testkit::{
    builder, integer, variable, RouteInput, RoutePort,
};
use super::method_call_descent::{CatalogHelperChildV1, MethodCallArgumentDescentV1};
use super::method_call_terminal::StandardMethodCallCompletionV1;

#[test]
fn static_scalar_fact_returns_const_without_generic_terminal() {
    let body = [ASTNode::Return {
        value: Some(Box::new(integer(41))),
        span: Span::unknown(),
    }];
    let input = RouteInput {
        receiver: variable("ScalarFacts"),
        method: "answer".to_string(),
        arguments: vec![],
    };
    let mut port = RoutePort::default();
    let mut builder = builder("static_scalar_custom_terminal/0");
    let symbol = "ScalarFacts.answer/0";
    let fact = super::super::static_scalar_facts::infer_static_scalar_method_fact(symbol, &[], &body)
        .expect("verified scalar method fact");
    builder.comp_ctx.install_static_scalar_method_fact_update(symbol.to_owned(), Some(fact));

    let result = builder
        .build_method_call_from_input_with_claim_ingress_v1(&mut port, &input)
        .unwrap();

    assert!(port.events.is_empty());
    assert!(builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks
        .values()
        .flat_map(|block| &block.instructions)
        .any(|instruction| matches!(
            instruction,
            MirInstruction::Const {
                dst,
                value: crate::mir::ConstValue::Integer(41),
            } if *dst == result
        )));
}

#[test]
fn bound_me_route_keeps_source_receiver_syntax_only() {
    let input = RouteInput {
        receiver: ASTNode::Me {
            span: Span::unknown(),
        },
        method: "routeMethod".to_string(),
        arguments: vec![integer(1), integer(2)],
    };
    let mut port = RoutePort::default();
    let mut builder = builder("RouteOwner.method/0");
    let me = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("me".to_string(), me);

    builder
        .build_method_call_from_input_with_claim_ingress_v1(&mut port, &input)
        .unwrap();

    assert_eq!(
        port.events,
        ["argument:0", "argument:1", "terminal:standard"]
    );
}

#[test]
fn lowered_me_arguments_precede_terminal_and_keep_receiver_prefix() {
    let input = RouteInput {
        receiver: ASTNode::Me {
            span: Span::unknown(),
        },
        method: "routeMethod".to_string(),
        arguments: vec![integer(1), integer(2)],
    };
    let mut port = RoutePort::default();
    let mut builder = builder("RouteOwner.caller/0");
    let me = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    builder
        .function_state
        .variable_ctx
        .variable_map
        .insert("me".to_string(), me);

    let signature = FunctionSignature {
        name: "RouteOwner.routeMethod/2".to_string(),
        params: vec![
            MirType::Box("RouteOwner".to_string()),
            MirType::Integer,
            MirType::Integer,
        ],
        return_type: MirType::Integer,
        effects: EffectMask::PURE,
    };
    let mut module = MirModule::new("route-terminal-module".to_string());
    module.add_function(MirFunction::new(signature, BasicBlockId::new(0)));
    builder.current_module = Some(module);

    builder
        .build_method_call_from_input_with_claim_ingress_v1(&mut port, &input)
        .unwrap();

    assert_eq!(port.events, ["argument:0", "argument:1", "terminal:me"]);
    let call = builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks
        .values()
        .flat_map(|block| &block.instructions)
        .find_map(|instruction| match instruction {
            MirInstruction::Call(call)
                if matches!(&call.callee, Callee::Global(name) if name.display_name() == "RouteOwner.routeMethod/2") =>
            {
                Some(call.args.as_slice())
            }
            MirInstruction::LegacyCallV0 {
                callee: Some(Callee::Global(name)), args, ..
            } if name.display_name() == "RouteOwner.routeMethod/2" => Some(args.as_slice()),
            _ => None,
        })
        .expect("lowered me terminal must emit the module global");
    assert_eq!(call.len(), 3);
}

#[test]
fn property_completion_uses_selected_catalog_child_but_raw_terminal() {
    use super::super::property_reads::PropertyGetterCompletionV1;

    let mut builder = builder("property_completion/0");
    let receiver = crate::mir::builder::emission::constant::emit_integer(&mut builder, 11).unwrap();
    with_raw_script_port(|port| {
        let mut completion = PropertyGetterCompletionV1::new(port);

        assert!(completion.lower_all(&mut builder).unwrap().is_empty());
        assert_eq!(
            completion.lower_index(&mut builder, 0).unwrap_err(),
            "[property-getter-descent/indexed-argument] index=0 arity=0"
        );
        let catalog_value = completion
            .lower_catalog_helper_child(&mut builder, CatalogHelperChildV1::Expression(integer(12)))
            .unwrap();
        let result = completion
            .finish_standard_value_terminal(
                &mut builder,
                receiver,
                "propertyGetter".to_string(),
                Vec::new(),
            )
            .unwrap();

        let function = builder.function_state.current_function.as_ref().unwrap();
        let instructions = function
            .blocks
            .values()
            .flat_map(|block| &block.instructions)
            .collect::<Vec<_>>();
        assert!(instructions.iter().any(|instruction| matches!(
            instruction,
            MirInstruction::Const { dst, value: crate::mir::ConstValue::Integer(12) }
                if *dst == catalog_value
        )));
        let calls = instructions
            .iter()
            .filter_map(|instruction| match instruction {
                MirInstruction::Call(call)
                    if call.dst == Some(result)
                        && matches!(&call.callee, Callee::Method { method, receiver: Some(_), .. }
                            if method == "propertyGetter") =>
                {
                    Some((result, call.args.len()))
                }
                MirInstruction::LegacyCallV0 {
                    dst: Some(dst),
                    callee:
                        Some(Callee::Method {
                            method,
                            receiver: Some(_),
                            ..
                        }),
                    args,
                    ..
                } if method == "propertyGetter" => Some((*dst, args.len())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(calls, [(result, 0)]);
        assert_eq!(
            builder.function_state.type_ctx.value_types.get(&result),
            None
        );
        assert_eq!(
            builder
                .function_state
                .type_ctx
                .value_origin_newbox
                .get(&result),
            None
        );
    })
}
