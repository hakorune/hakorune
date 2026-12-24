use crate::ast::{ASTNode, BinaryOperator, DeclarationAttrs, LiteralValue, Span, UnaryOperator};

pub(crate) fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

pub(crate) fn string(value: &str) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::String(value.to_string()),
        span: Span::unknown(),
    }
}

pub(crate) fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.to_string(),
        span: Span::unknown(),
    }
}

pub(crate) fn field(object: ASTNode, name: &str) -> ASTNode {
    ASTNode::FieldAccess {
        object: Box::new(object),
        field: name.to_string(),
        span: Span::unknown(),
    }
}

pub(crate) fn boolean(value: bool) -> ASTNode {
    ASTNode::Literal { value: LiteralValue::Bool(value), span: Span::unknown() }
}

pub(crate) fn unary(operator: UnaryOperator, operand: ASTNode) -> ASTNode {
    ASTNode::UnaryOp { operator, operand: Box::new(operand), span: Span::unknown() }
}

pub(crate) fn binary(operator: BinaryOperator, left: ASTNode, right: ASTNode) -> ASTNode {
    ASTNode::BinaryOp {
        operator,
        left: Box::new(left),
        right: Box::new(right),
        span: Span::unknown(),
    }
}

pub(crate) fn add(left: ASTNode, right: ASTNode) -> ASTNode {
    binary(BinaryOperator::Add, left, right)
}

pub(crate) fn local(name: &str, initial: ASTNode) -> ASTNode {
    ASTNode::Local {
        variables: vec![name.to_string()],
        initial_values: vec![Some(Box::new(initial))],
        declared_type_names: vec![None],
        span: Span::unknown(),
    }
}

pub(crate) fn unannotated_local(name: &str, initial: ASTNode) -> ASTNode {
    ASTNode::Local {
        variables: vec![name.to_string()],
        initial_values: vec![Some(Box::new(initial))],
        declared_type_names: Vec::new(),
        span: Span::unknown(),
    }
}

pub(crate) fn assignment(name: &str, value: ASTNode) -> ASTNode {
    ASTNode::Assignment {
        target: Box::new(variable(name)),
        value: Box::new(value),
        span: Span::unknown(),
    }
}

pub(crate) fn grouped_assignment(name: &str, value: ASTNode) -> ASTNode {
    ASTNode::GroupedAssignmentExpr {
        lhs: name.to_string(),
        rhs: Box::new(value),
        span: Span::unknown(),
    }
}

pub(crate) fn return_statement(value: Option<ASTNode>) -> ASTNode {
    ASTNode::Return { value: value.map(Box::new), span: Span::unknown() }
}

pub(crate) fn return_value(value: ASTNode) -> ASTNode {
    return_statement(Some(value))
}

pub(crate) fn return_integer(value: i64) -> ASTNode {
    return_value(integer(value))
}

pub(crate) fn break_statement() -> ASTNode {
    ASTNode::Break { span: Span::unknown() }
}

pub(crate) fn continue_statement() -> ASTNode {
    ASTNode::Continue { span: Span::unknown() }
}

pub(crate) fn array(elements: Vec<ASTNode>) -> ASTNode {
    ASTNode::ArrayLiteral { elements, span: Span::unknown() }
}

pub(crate) fn block_expression(prelude_stmts: Vec<ASTNode>, tail: ASTNode) -> ASTNode {
    ASTNode::BlockExpr { prelude_stmts, tail_expr: Box::new(tail), span: Span::unknown() }
}

pub(crate) fn method_call(object: ASTNode, method: &str, arguments: Vec<ASTNode>) -> ASTNode {
    ASTNode::MethodCall {
        object: Box::new(object),
        method: method.to_string(),
        arguments,
        span: Span::unknown(),
    }
}

pub(crate) fn function(name: &str, is_static: bool, body: Vec<ASTNode>) -> ASTNode {
    ASTNode::FunctionDeclaration {
        name: name.to_string(),
        params: Vec::new(),
        param_decls: Vec::new(),
        return_type_name: None,
        body,
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

pub(crate) fn fixture_function(body: Vec<ASTNode>) -> ASTNode {
    function("fixture", true, body)
}

pub(crate) fn literal(value: LiteralValue) -> ASTNode {
    ASTNode::Literal { value, span: Span::unknown() }
}

pub(crate) fn new_box(class: &str, arguments: Vec<ASTNode>) -> ASTNode {
    ASTNode::New {
        class: class.to_string(),
        type_arguments: Vec::new(),
        arguments,
        field_initializers: Vec::new(),
        span: Span::unknown(),
    }
}

/// A file holds declarations only, so a statement sample runs in `main`.
pub(crate) fn main_program(body: &str) -> ASTNode {
    crate::parser::NyashParser::parse_from_string(format!(
        "static box Main {{ main() {{ {body} }} }}"
    ))
    .expect("main source")
}
