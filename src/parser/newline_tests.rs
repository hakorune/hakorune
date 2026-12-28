use crate::ast::{ASTNode, BinaryOperator, LiteralValue, UnaryOperator};
use crate::parser::{NyashParser, ParseError};
use crate::tokenizer::{TokenType, TokenizeError};
use hakorune_runtime::test_support::with_env_var;

fn check_in_both_modes(source: &str, check: impl Fn(bool, Result<ASTNode, ParseError>)) {
    for (mode, enabled) in [("0", false), ("1", true)] {
        with_env_var("NYASH_PARSER_ALLOW_SEMICOLON", mode, || {
            check(enabled, NyashParser::parse_from_string(source));
        });
    }
}

fn statements(result: Result<ASTNode, ParseError>) -> Vec<ASTNode> {
    let ASTNode::Program { statements, .. } = result.expect("input should parse") else {
        panic!("expected a program");
    };
    statements
}

fn semicolon_lexical_error(result: Result<ASTNode, ParseError>) {
    assert!(
        matches!(
            result,
            Err(ParseError::TokenizeError(
                TokenizeError::UnexpectedCharacter { char: ';', .. }
            ))
        ),
        "{result:?}"
    );
}

#[test]
fn line_heads_start_separate_statements() {
    check_in_both_modes("local n = 8\n-1\n(x)\n[i]", |_, result| {
        let ast = statements(result);
        assert!(matches!(ast.as_slice(), [
            ASTNode::Local { .. },
            ASTNode::UnaryOp { operator: UnaryOperator::Minus, .. },
            ASTNode::Variable { name, .. },
            ASTNode::ArrayLiteral { elements, .. },
        ] if name == "x" && matches!(elements.as_slice(), [ASTNode::Variable { name, .. }] if name == "i")));
    });
    check_in_both_modes("local n = 8\n+1", |_, result| {
        assert!(matches!(result, Err(ParseError::InvalidExpressionWithHint { line: 2, hint })
            if hint.contains("end of the previous line") && hint.contains("wrap the entire expression")));
    });
}

#[test]
fn semicolon_separates_return_and_unary_minus() {
    check_in_both_modes("return 1; -2", |enabled, result| {
        if enabled {
            let ast = statements(result);
            assert!(matches!(ast.as_slice(), [
                ASTNode::Return { value: Some(value), .. },
                ASTNode::UnaryOp { operator: UnaryOperator::Minus, .. },
            ] if matches!(value.as_ref(), ASTNode::Literal { value: LiteralValue::Integer(1), .. })));
        } else {
            semicolon_lexical_error(result);
        }
    });
}

#[test]
fn return_does_not_take_a_value_from_the_next_line() {
    check_in_both_modes("return\n42", |_, result| {
        assert!(
            matches!(result, Err(ParseError::InvalidExpressionWithHint { line: 1, hint })
                if hint.contains("same line as `return`") && hint.contains("open `(`")),
            "{result:?}"
        );
    });
}

#[test]
fn a_brace_inside_arguments_has_statement_boundaries() {
    check_in_both_modes("f(8\n- 2,\n{ local x = 3\n-1 }, 1 +\n2)", |_, result| {
        let ast = statements(result);
        let [ASTNode::FunctionCall {
            name, arguments, ..
        }] = ast.as_slice()
        else {
            panic!("expected one ordinary call: {ast:?}");
        };
        assert_eq!(name, "f");
        assert!(matches!(arguments.as_slice(), [
            ASTNode::BinaryOp { operator: BinaryOperator::Subtract, .. },
            ASTNode::BlockExpr { prelude_stmts, tail_expr, .. },
            ASTNode::BinaryOp { operator: BinaryOperator::Add, .. },
        ] if matches!(prelude_stmts.as_slice(), [ASTNode::Local { .. }])
            && matches!(tail_expr.as_ref(), ASTNode::UnaryOp { operator: UnaryOperator::Minus, .. })));
    });
}

#[test]
fn semicolon_in_group_cannot_continue_an_expression() {
    check_in_both_modes("(1 +; 2)", |enabled, result| {
        if enabled {
            assert!(
                matches!(result, Err(ParseError::InvalidExpression { .. })),
                "{result:?}"
            );
        } else {
            semicolon_lexical_error(result);
        }
    });
}

#[test]
fn required_brace_and_else_continue_on_the_next_line() {
    check_in_both_modes("if c\n{}\nelse {}", |_, result| {
        let ast = statements(result);
        assert!(matches!(ast.as_slice(), [
            ASTNode::If { condition, then_body, else_body: Some(else_body), .. }
        ] if matches!(condition.as_ref(), ASTNode::Variable { name, .. } if name == "c")
            && then_body.is_empty() && else_body.is_empty()));
    });
}

#[test]
fn required_brace_cannot_follow_a_semicolon() {
    check_in_both_modes("if c; {}", |enabled, result| {
        if enabled {
            assert!(
                matches!(
                    result,
                    Err(ParseError::UnexpectedToken {
                        found: TokenType::SEMICOLON,
                        ..
                    })
                ),
                "{result:?}"
            );
        } else {
            semicolon_lexical_error(result);
        }
    });
}

#[test]
fn else_cannot_follow_a_semicolon() {
    check_in_both_modes(
        include_str!("../../apps/tests/parser/semicolon_else_edge.hako"),
        |enabled, result| {
            if enabled {
                assert!(
                    matches!(result, Err(ParseError::InvalidExpression { line: 5 })),
                    "{result:?}"
                );
            } else {
                semicolon_lexical_error(result);
            }
        },
    );
}

#[test]
fn brace_after_completed_constructor_starts_a_block() {
    check_in_both_modes("local m = new MapBox()\n{ print(1) }", |_, result| {
        let ast = statements(result);
        assert!(matches!(ast.as_slice(), [
            ASTNode::Local { .. },
            ASTNode::Program { statements, .. },
        ] if matches!(statements.as_slice(), [ASTNode::Print { .. }])));
    });
}

#[test]
fn complete_generic_type_stops_before_next_method() {
    check_in_both_modes(
        "interface box I { f(): Array<i64>\ng(): i64 }",
        |_, result| {
            let ast = statements(result);
            let [ASTNode::BoxDeclaration {
                methods,
                is_interface: true,
                ..
            }] = ast.as_slice()
            else {
                panic!("expected an interface: {ast:?}");
            };
            assert_eq!(methods.len(), 2);
            for (name, ty) in [("f", "Array<i64>"), ("g", "i64")] {
                assert!(matches!(methods.get_declaration(name),
                    Some(ASTNode::FunctionDeclaration { return_type_name: Some(result), .. }) if result == ty
                ));
            }
        },
    );
}
