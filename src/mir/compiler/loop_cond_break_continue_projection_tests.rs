use super::loop_cond_break_continue_projection::{
    issue_loop_cond_break_continue_source_forest_projection_v1,
    LoopCondBreakContinueForestProjectionRejectV1,
};
use crate::ast::{ASTNode, BinaryOperator, DeclarationAttrs, LiteralValue, Span};
use crate::mir::compiler::VerifiedResolvedSourceUnitV1;
use crate::mir::resolved_semantics::ResolvedExitOriginV1;

fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.to_owned(),
        span: Span::unknown(),
    }
}

fn integer(value: i64) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span: Span::unknown(),
    }
}

fn boolean(value: bool) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Bool(value),
        span: Span::unknown(),
    }
}

fn binary(operator: BinaryOperator, left: ASTNode, right: ASTNode) -> ASTNode {
    ASTNode::BinaryOp {
        operator,
        left: Box::new(left),
        right: Box::new(right),
        span: Span::unknown(),
    }
}

fn loop_cond_function(loop_condition: ASTNode, branch: ASTNode) -> ASTNode {
    ASTNode::FunctionDeclaration {
        name: "loop_cond_projection".into(),
        params: Vec::new(),
        param_decls: Vec::new(),
        return_type_name: None,
        body: vec![
            ASTNode::Local {
                variables: vec!["flag".into()],
                initial_values: vec![Some(Box::new(integer(1)))],
                declared_type_names: vec![None],
                span: Span::unknown(),
            },
            ASTNode::Loop {
                condition: Box::new(loop_condition),
                body: vec![branch],
                span: Span::unknown(),
            },
        ],
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static: true,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

fn branch() -> ASTNode {
    ASTNode::If {
        condition: Box::new(binary(BinaryOperator::Equal, variable("flag"), integer(1))),
        then_body: vec![ASTNode::Break {
            span: Span::unknown(),
        }],
        else_body: Some(vec![ASTNode::Continue {
            span: Span::unknown(),
        }]),
        span: Span::unknown(),
    }
}

fn nested_exit_function() -> ASTNode {
    let child_with_return = ASTNode::Loop {
        condition: Box::new(binary(
            BinaryOperator::Less,
            integer(0),
            integer(1),
        )),
        body: vec![ASTNode::Return {
            value: Some(Box::new(integer(1))),
            span: Span::unknown(),
        }],
        span: Span::unknown(),
    };
    let child_with_transfers = ASTNode::Loop {
        condition: Box::new(boolean(true)),
        body: vec![
            ASTNode::Continue {
                span: Span::unknown(),
            },
            ASTNode::Break {
                span: Span::unknown(),
            },
        ],
        span: Span::unknown(),
    };
    ASTNode::FunctionDeclaration {
        name: "nested_exit_projection".into(),
        params: Vec::new(),
        param_decls: Vec::new(),
        return_type_name: None,
        body: vec![
            ASTNode::Loop {
                condition: Box::new(binary(
                    BinaryOperator::Less,
                    integer(0),
                    integer(1),
                )),
                body: vec![
                    child_with_return,
                    child_with_transfers,
                    ASTNode::Return {
                        value: Some(Box::new(integer(2))),
                        span: Span::unknown(),
                    },
                ],
                span: Span::unknown(),
            },
            ASTNode::Return {
                value: Some(Box::new(integer(3))),
                span: Span::unknown(),
            },
        ],
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static: true,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

pub(crate) fn positive_function() -> ASTNode {
    loop_cond_function(
        binary(BinaryOperator::Less, variable("flag"), integer(2)),
        branch(),
    )
}

fn root_input_and_loop(
    unit: &VerifiedResolvedSourceUnitV1,
) -> (
    crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
    crate::mir::compiler::located::LocatedStmtV1<'_>,
) {
    let input = unit.root_function_input().expect("root function input");
    let body = input.source().root_body().expect("function body");
    let loop_stmt = input.source().body_stmt(&body, 1).expect("Loop statement");
    (input, loop_stmt)
}

#[test]
fn projection_rejects_foreign_loop_owner() {
    let first = VerifiedResolvedSourceUnitV1::resolve_function(positive_function()).unwrap();
    let second = VerifiedResolvedSourceUnitV1::resolve_function(positive_function()).unwrap();
    let (input, _) = root_input_and_loop(&first);
    let (_, foreign_loop) = root_input_and_loop(&second);
    assert_eq!(
        issue_loop_cond_break_continue_source_forest_projection_v1(input, &foreign_loop),
        Err(LoopCondBreakContinueForestProjectionRejectV1::ForeignOwner)
    );
}

#[test]
fn forest_projection_seals_nested_members_and_all_root_exits() {
    let unit = VerifiedResolvedSourceUnitV1::resolve_function(nested_exit_function()).unwrap();
    let input = unit.root_function_input().expect("root function input");
    let body = input.source().root_body().expect("function body");
    let root = input.source().body_stmt(&body, 0).expect("root loop");
    let projection = issue_loop_cond_break_continue_source_forest_projection_v1(input, &root)
        .expect("nested loop source forest");

    assert_eq!(projection.members().len(), 3);
    assert_eq!(
        projection
            .members()
            .iter()
            .map(|member| member.parent_index())
            .collect::<Vec<_>>(),
        vec![None, Some(0), Some(0)]
    );
    assert_eq!(projection.exits().len(), 4);
    assert!(projection
        .exits()
        .iter()
        .all(|exit| exit.site().node().segments().starts_with(root.site().node().segments())));
    assert!(projection
        .exits()
        .iter()
        .any(|exit| matches!(
            exit.record().origin(),
            ResolvedExitOriginV1::ExplicitContinue
        )));
    assert!(projection
        .exits()
        .iter()
        .any(|exit| matches!(
            exit.record().origin(),
            ResolvedExitOriginV1::ExplicitBreak
        )));
}
