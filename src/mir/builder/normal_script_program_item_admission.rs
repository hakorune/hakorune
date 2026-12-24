//! Source-only admission for one selected-Script Program item.
//!
//! This policy does not lower AST, inspect Builder state, resolve names, or
//! issue semantic owners. It is the single source of the existing root/runtime
//! disposition; later semantic admission may consume it without reclassifying.

use crate::ast::ASTNode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NormalScriptProgramItemAdmissionV1 {
    DirectPrint,
    DirectIfStatement,
    DirectFastMemRegion,
    DirectPortAwareExpression,
    DirectStaticConstRuntimeCompletion,
    DirectEnumDeclarationRuntimeCompletion,
    DirectSelectedUnsupportedStatement,
    RawCompatibility,
    CatalogedNonMainStaticBox,
    StaticMainCompatibility,
    SyncBoxRejection,
    InstancePrefixCompatibility,
    NonPlainInstanceFullLifecycle,
}

pub(super) fn classify_normal_script_program_item_v1(
    statement: &ASTNode,
) -> NormalScriptProgramItemAdmissionV1 {
    use NormalScriptProgramItemAdmissionV1::*;

    match statement {
        ASTNode::BoxDeclaration { is_sync: true, .. } => SyncBoxRejection,
        ASTNode::BoxDeclaration {
            name,
            is_static: true,
            ..
        } if name == "Main" => StaticMainCompatibility,
        ASTNode::BoxDeclaration {
            name,
            is_static: true,
            ..
        } if name != "Main" => CatalogedNonMainStaticBox,
        ASTNode::BoxDeclaration {
            is_static: false, ..
        } if is_plain_box(statement) => InstancePrefixCompatibility,
        ASTNode::BoxDeclaration {
            is_static: false, ..
        } => NonPlainInstanceFullLifecycle,

        ASTNode::Print { .. } => DirectPrint,

        ASTNode::Literal { .. }
        | ASTNode::Variable { .. }
        | ASTNode::Me { .. }
        | ASTNode::UnaryOp { .. }
        | ASTNode::BinaryOp { .. }
        | ASTNode::AwaitExpression { .. }
        | ASTNode::CheckExpr { .. }
        | ASTNode::QMarkPropagate { .. }
        | ASTNode::MatchExpr { .. }
        | ASTNode::EnumMatchExpr { .. }
        | ASTNode::ArrayLiteral { .. }
        | ASTNode::MapLiteral { .. }
        | ASTNode::RecordLiteral { .. }
        | ASTNode::RecordUpdate { .. }
        | ASTNode::Lambda { .. }
        | ASTNode::BlockExpr { .. }
        | ASTNode::Arrow { .. }
        | ASTNode::GroupedAssignmentExpr { .. }
        | ASTNode::MethodCall { .. }
        | ASTNode::FieldAccess { .. }
        | ASTNode::Index { .. }
        | ASTNode::New { .. }
        | ASTNode::This { .. }
        | ASTNode::FromCall { .. }
        | ASTNode::ThisField { .. }
        | ASTNode::MeField { .. }
        | ASTNode::FunctionCall { .. }
        | ASTNode::ExplicitExternCall { .. }
        | ASTNode::Call { .. } => DirectPortAwareExpression,

        ASTNode::Assignment { .. }
        | ASTNode::CompoundAssignment { .. }
        | ASTNode::Loop { .. }
        | ASTNode::Nowait { .. }
        | ASTNode::TaskScope { .. }
        | ASTNode::ContextScope { .. }
        | ASTNode::TryCatch { .. }
        | ASTNode::Throw { .. }
        | ASTNode::Local { .. }
        | ASTNode::ScopeBox { .. }
        | ASTNode::Outbox { .. }
        | ASTNode::Program { .. }
        | ASTNode::UsingStatement { .. }
        | ASTNode::Return { .. } => DirectPortAwareExpression,

        ASTNode::If { .. } => DirectIfStatement,

        ASTNode::FastMemRegion { .. } => DirectFastMemRegion,

        ASTNode::EnumDeclaration { .. } => DirectEnumDeclarationRuntimeCompletion,

        ASTNode::LoopRange { .. }
        | ASTNode::Break { .. }
        | ASTNode::Continue { .. }
        | ASTNode::Release { .. }
        | ASTNode::ImportStatement { .. }
        | ASTNode::BuildGate { .. }
        | ASTNode::BrandDeclaration { .. }
        | ASTNode::TypeAliasDeclaration { .. }
        | ASTNode::GlobalVar { .. } => DirectSelectedUnsupportedStatement,

        ASTNode::StaticConstTable { .. } => DirectStaticConstRuntimeCompletion,

        ASTNode::BoxDeclaration { .. } => {
            unreachable!("all Box declarations are admitted before this arm")
        }
        ASTNode::FunctionDeclaration { .. } => RawCompatibility,
    }
}

pub(super) fn is_direct_selected_unsupported_statement_v1(statement: &ASTNode) -> bool {
    matches!(
        statement,
        ASTNode::LoopRange { .. }
            | ASTNode::Break { .. }
            | ASTNode::Continue { .. }
            | ASTNode::ImportStatement { .. }
            | ASTNode::BuildGate { .. }
            | ASTNode::BrandDeclaration { .. }
            | ASTNode::TypeAliasDeclaration { .. }
            | ASTNode::GlobalVar { .. }
    )
}

fn is_plain_box(statement: &ASTNode) -> bool {
    let ASTNode::BoxDeclaration {
        delegates,
        invariants,
        transitions,
        is_interface,
        is_record,
        extends,
        implements,
        type_parameters,
        is_sync,
        ..
    } = statement
    else {
        return false;
    };

    delegates.is_empty()
        && invariants.is_empty()
        && transitions.is_empty()
        && !is_interface
        && !is_record
        && extends.is_empty()
        && implements.is_empty()
        && type_parameters.is_empty()
        && !is_sync
}

#[cfg(test)]
mod tests {
    use super::{
        classify_normal_script_program_item_v1,
        NormalScriptProgramItemAdmissionV1::{
            DirectFastMemRegion, DirectIfStatement, DirectPortAwareExpression, DirectPrint,
            DirectSelectedUnsupportedStatement, DirectStaticConstRuntimeCompletion,
        },
    };
    use crate::ast::{ASTNode, Span};

    use crate::mir::test_support::ast::integer;

    #[test]
    fn partitions_print_from_each_residual_family() {
        let print = ASTNode::Print {
            expression: Box::new(integer(1)),
            span: Span::unknown(),
        };
        let expression = integer(2);
        let control = ASTNode::If {
            condition: Box::new(integer(1)),
            then_body: Vec::new(),
            else_body: None,
            span: Span::unknown(),
        };
        let return_statement = ASTNode::Return {
            value: Some(Box::new(integer(4))),
            span: Span::unknown(),
        };
        let static_table = ASTNode::StaticConstTable {
            name: "T".to_owned(),
            element_type: "u16".to_owned(),
            values: vec![1, 2],
            span: Span::unknown(),
        };
        let ingress = ASTNode::GlobalVar {
            name: "g".to_owned(),
            value: Box::new(integer(5)),
            span: Span::unknown(),
        };
        let call = ASTNode::FunctionCall {
            name: "f".to_owned(),
            arguments: Vec::new(),
            span: Span::unknown(),
        };
        let fastmem = ASTNode::FastMemRegion {
            contract: "PageMapV0".to_owned(),
            body: vec![integer(6)],
            span: Span::unknown(),
        };

        assert_eq!(classify_normal_script_program_item_v1(&print), DirectPrint);
        assert_eq!(
            classify_normal_script_program_item_v1(&expression),
            DirectPortAwareExpression
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&control),
            DirectIfStatement
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&ingress),
            DirectSelectedUnsupportedStatement
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&call),
            DirectPortAwareExpression
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&return_statement),
            DirectPortAwareExpression
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&static_table),
            DirectStaticConstRuntimeCompletion
        );
        assert_eq!(
            classify_normal_script_program_item_v1(&fastmem),
            DirectFastMemRegion
        );
    }

}
