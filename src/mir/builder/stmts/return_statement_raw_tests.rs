use crate::ast::{ASTNode, BinaryOperator, LiteralValue, Span};
use crate::mir::builder::recursive_child_lowering::RecursiveChildLoweringPortV1;
use crate::mir::builder::recursive_child_lowering_rawport_tests::with_raw_script_port;
use crate::mir::{MirBuilder, MirInstruction, MirType, ValueId};

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::new(10, 1, 10, 2),
    }
}

fn boolean(value: bool) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Bool(value),
        span: Span::new(11, 1, 11, 2),
    }
}

fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.to_string(),
        span: Span::new(12, 1, 12, 2),
    }
}

fn binary(operator: BinaryOperator, left: ASTNode, right: ASTNode) -> ASTNode {
    ASTNode::BinaryOp {
        operator,
        left: Box::new(left),
        right: Box::new(right),
        span: Span::new(16, 1, 16, 2),
    }
}

fn type_check(receiver: ASTNode) -> ASTNode {
    ASTNode::MethodCall {
        object: Box::new(receiver),
        method: "is".to_string(),
        arguments: vec![ASTNode::Literal {
            value: LiteralValue::String("Integer".to_string()),
            span: Span::new(13, 1, 13, 2),
        }],
        span: Span::new(14, 1, 14, 2),
    }
}

fn value_return(value: ASTNode) -> ASTNode {
    ASTNode::Return {
        value: Some(Box::new(value)),
        span: Span::new(20, 1, 20, 2),
    }
}

fn void_return() -> ASTNode {
    ASTNode::Return {
        value: None,
        span: Span::new(21, 1, 21, 2),
    }
}

fn accepted_match() -> ASTNode {
    ASTNode::MatchExpr {
        scrutinee: Box::new(integer(2)),
        arms: vec![
            (LiteralValue::Integer(1), integer(10)),
            (LiteralValue::Integer(2), integer(20)),
        ],
        else_expr: Box::new(integer(30)),
        span: Span::new(15, 1, 15, 2),
    }
}

fn builder(name: &str) -> MirBuilder {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn lower_return(builder: &mut MirBuilder, input: ASTNode) -> Result<ValueId, String> {
    with_raw_script_port(|port| port.lower_statement(builder, input))?
        .ok_or("return test lost its value".into())
}

fn return_value(builder: &MirBuilder) -> Option<ValueId> {
    let function = builder.function_state.current_function.as_ref().unwrap();
    let block = &function.blocks[&builder.current_block_id().unwrap()];
    match block.terminator {
        Some(MirInstruction::Return { value }) => value,
        _ => None,
    }
}

#[test]
fn return_consumes_the_result_of_its_value_expression() {
    for expression in [
        integer(9),
        binary(BinaryOperator::Add, integer(2), integer(3)),
        binary(BinaryOperator::And, boolean(true), boolean(false)),
        type_check(integer(8)),
    ] {
        let mut builder = builder("return_expression/0");
        let value = lower_return(&mut builder, value_return(expression)).unwrap();
        assert_eq!(return_value(&builder), Some(value));

        let function = builder.function_state.current_function.as_ref().unwrap();
        assert_eq!(
            function
                .blocks
                .values()
                .flat_map(|block| &block.instructions)
                .filter(|instruction| instruction.dst_value() == Some(value))
                .count(),
            1,
        );
    }
}

#[test]
fn void_return_emits_a_void_result() {
    let mut builder = builder("return_void/0");
    let value = lower_return(&mut builder, void_return()).unwrap();
    assert_eq!(return_value(&builder), Some(value));
    assert_eq!(
        builder.function_state.type_ctx.get_type(value),
        Some(&MirType::Void)
    );
}

#[test]
fn return_match_refusal_keeps_the_exit_open() {
    let mut builder = builder("return_match/0");
    let error = lower_return(&mut builder, value_return(accepted_match())).unwrap_err();
    assert!(
        error.starts_with("Unsupported AST node type: MatchExpr"),
        "{error}"
    );
    assert_eq!(return_value(&builder), None);
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert!(function
        .blocks
        .values()
        .all(|block| block.instructions.is_empty()));
}

#[test]
fn return_operand_failure_keeps_the_exit_open_for_reuse() {
    let mut builder = builder("return_operand_failure/0");
    let error = lower_return(&mut builder, value_return(variable("missing"))).unwrap_err();
    assert!(error.contains("Undefined variable: missing"), "{error}");
    assert_eq!(return_value(&builder), None);
    let value = lower_return(&mut builder, value_return(integer(2))).unwrap();
    assert_eq!(return_value(&builder), Some(value));
}
