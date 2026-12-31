//! A raw invocation lowers a box declared inside a method body.

use crate::ast::{ASTNode, DeclarationAttrs, Span};
use crate::mir::builder::module_lowering_invocation::{
    ModuleLoweringInvocationV1,
};
use crate::mir::builder::raw_invocation_source_transport::{
    RawInvocationSourceTransportV1, RawSourceTransportPortV1,
};
use crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1;
use crate::mir::MirBuilder;
use std::collections::HashMap;

fn seeded<'builder>(builder: &'builder mut MirBuilder) -> ModuleLoweringInvocationV1<'builder> {
    builder.root_is_app_mode = Some(false);
    builder.enter_function_for_test("reentrant_parent/0".to_owned());
    ModuleLoweringInvocationV1::open(builder)
}

use crate::mir::test_support::ast::function as function_with_body;

fn nested_box_with_body(name: &str, is_static: bool, body: Vec<ASTNode>) -> ASTNode {
    let method = function_with_body("run", is_static, body);
    let ASTNode::FunctionDeclaration {
        name: method_name, ..
    } = &method
    else {
        unreachable!()
    };
    ASTNode::BoxDeclaration {
        name: name.to_owned(),
        fields: Vec::new(),
        field_decls: Vec::new(),
        public_fields: Vec::new(),
        private_fields: Vec::new(),
        methods: crate::ast::BoxMethodInventoryV1::from_legacy_ast_map(HashMap::from([(
            method_name.clone(),
            method,
        )])),
        constructors: HashMap::new(),
        init_fields: Vec::new(),
        weak_fields: Vec::new(),
        delegates: Vec::new(),
        invariants: Vec::new(),
        transitions: Vec::new(),
        is_interface: false,
        is_record: false,
        is_static,
        extends: Vec::new(),
        implements: Vec::new(),
        type_parameters: Vec::new(),
        is_sync: false,
        static_init: None,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

fn nested_box(name: &str, is_static: bool) -> ASTNode {
    nested_box_with_body(name, is_static, vec![function_return_value(1)])
}

use crate::mir::test_support::ast::return_integer as function_return_value;

fn outer_source() -> RawInvocationSourceTransportV1<()> {
    RawInvocationSourceTransportV1::program_root(())
}

fn assert_unarmed_body(body: Vec<ASTNode>, label: &str) {
    let mut builder = MirBuilder::new();
    let mut invocation = seeded(&mut builder);
    let result = invocation.with_module_port(|builder, module_port| {
        let pending = {
            let mut raw_port = RawInvocationChildPortV1::new(module_port);
            raw_port.with_source_transport_v1(outer_source(), |port, ()| {
                port.capture_static_box_method_pending_v1(
                    builder,
                    "Outer.run/0".to_owned(),
                    Vec::new(),
                    Vec::new(),
                    None,
                    body,
                    Vec::new(),
                    DeclarationAttrs::default(),
                    None,
                )
                .map_err(|error| error.to_string())
            })?
        };
        module_port
            .commit_legacy_symbol_pending(
                pending,
                (super::module_draft_collector::FunctionDraftKeyV1::LegacySymbol("Outer.run/0".into()), "Outer.run/0".into(), 0),
            )
            .map_err(|error| error.to_string())
    });
    result.expect(label);
    invocation.with_header_port(|_builder, headers| {
        assert!(headers.contains_symbol("NestedStatic.run/0"));
        assert!(headers.contains_symbol("Outer.run/0"));
        assert_eq!(headers.symbol_count(), 2);
    });
}

#[test]
fn generic_raw_invocation_keeps_unarmed_nested_box_success() {
    assert_unarmed_body(
        vec![nested_box("NestedStatic", true)],
        "generic RawInvocation must keep unarmed nested Box success",
    );
}

