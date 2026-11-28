//! Resolve local declarations through the canonical function resolver.

use crate::ast::{ASTNode, DeclarationAttrs, LiteralValue, Span};
use crate::mir::resolved_semantics::{
    BindingKindV1, FunctionSemanticResolverSessionV1, FunctionSyntaxViewV1,
};
use std::collections::BTreeSet;

fn resolved_local_names(body: Vec<ASTNode>) -> BTreeSet<String> {
    let function = ASTNode::FunctionDeclaration {
        name: "locals_fixture".into(),
        params: Vec::new(),
        param_decls: Vec::new(),
        return_type_name: None,
        body,
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static: true,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    };
    let mut resolver = FunctionSemanticResolverSessionV1::new(0).unwrap();
    let resolved = resolver
        .resolve(FunctionSyntaxViewV1::from_ast(&function).unwrap())
        .unwrap();
    resolved
        .bindings()
        .filter(|(_, binding)| matches!(binding.kind(), BindingKindV1::Local { .. }))
        .map(|(_, binding)| binding.diagnostic_name().to_owned())
        .collect()
}

#[test]
fn phase40_joinir_detects_local_declarations() {
    // Create simple if body with Local declarations: local x = 1; local y = 2;
    let then_body = vec![
        ASTNode::Local {
            variables: vec!["x".to_string()],
            initial_values: vec![Some(Box::new(ASTNode::Literal {
                value: LiteralValue::Integer(1),
                span: Span::unknown(),
            }))],
            declared_type_names: Vec::new(),
            span: Span::unknown(),
        },
        ASTNode::Local {
            variables: vec!["y".to_string()],
            initial_values: vec![Some(Box::new(ASTNode::Literal {
                value: LiteralValue::Integer(2),
                span: Span::unknown(),
            }))],
            declared_type_names: Vec::new(),
            span: Span::unknown(),
        },
    ];

    let vars = resolved_local_names(then_body);

    // Verify JoinIR detects Local declarations
    assert!(vars.contains("x"), "resolver should detect x declaration");
    assert!(vars.contains("y"), "resolver should detect y declaration");
    assert_eq!(vars.len(), 2, "Should have exactly 2 variables");
}

#[test]
fn phase40_joinir_nested_if_local() {
    // Create nested if body with Local:
    // if (true) { local inner = 1 }
    // local outer = 2
    let then_body = vec![
        ASTNode::If {
            condition: Box::new(ASTNode::Literal {
                value: LiteralValue::Bool(true),
                span: Span::unknown(),
            }),
            then_body: vec![ASTNode::Local {
                variables: vec!["inner".to_string()],
                initial_values: vec![Some(Box::new(ASTNode::Literal {
                    value: LiteralValue::Integer(1),
                    span: Span::unknown(),
                }))],
                declared_type_names: Vec::new(),
                span: Span::unknown(),
            }],
            else_body: None,
            span: Span::unknown(),
        },
        ASTNode::Local {
            variables: vec!["outer".to_string()],
            initial_values: vec![Some(Box::new(ASTNode::Literal {
                value: LiteralValue::Integer(2),
                span: Span::unknown(),
            }))],
            declared_type_names: Vec::new(),
            span: Span::unknown(),
        },
    ];

    let vars = resolved_local_names(then_body);

    // Verify: inner (nested in if) and outer (top-level) detected
    assert!(
        vars.contains("inner"),
        "resolver should detect inner in nested if"
    );
    assert!(vars.contains("outer"), "resolver should detect outer");
    assert_eq!(vars.len(), 2, "Should detect exactly 2 declarations");
}
