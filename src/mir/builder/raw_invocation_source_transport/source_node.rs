//! Select source-owned lowering for a RawInvocation node.

use std::ops::ControlFlow;

use super::{
    ASTNode, ExprChildRoleV1, MirBuilder, RawInvocationChildPortV1, SourceLedgerV1, ValueId,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceNodePosition {
    Statement,
    Expression,
}

impl RawInvocationChildPortV1<'_, '_> {
    // Early statement selection preserves the block span and expression observers
    // used by the remaining arms on their way through ordinary expression descent.
    pub(super) fn lower_source_node_v1(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
        position: SourceNodePosition,
    ) -> Result<ControlFlow<ValueId, ASTNode>, String> {
        use SourceLedgerV1::{Callable, None as NoLedger};

        let expression = position == SourceNodePosition::Expression;
        let checked_statement = if matches!(&input, ASTNode::CompoundAssignment { .. }) && !expression {
            if let (Some(claims), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) {
                let site = self.current_callable_site_v1("rebind-expression/statement-site")?;
                claims.rebind_expression_frame_v1(owner, &site)?.is_some()
            } else { false }
        } else { false };
        let rebind = if expression || checked_statement {
            binding_rebind_target_role_v1(&input)
        } else {
            None
        };
        if matches!(&input, ASTNode::New { .. } | ASTNode::MethodCall { .. }) {
            if let Some(value) = self.lower_selected_plugin_call_v1(builder, &input)? {
                return Ok(ControlFlow::Break(value));
            }
        }
        let value = match (&self.source_ledger, input, rebind) {
            (NoLedger, input, _) => return Ok(ControlFlow::Continue(input)),
            (_, local @ ASTNode::Local { .. }, _) => self
                .lower_source_local_v1(builder, local)
                .map(|completed| completed.result()),
            (Callable(_), node, Some(role)) => {
                self.lower_callable_binding_rebind_v1(builder, node, Some(role))
            }
            (Callable(_), ASTNode::MapLiteral { .. }, _) if expression => {
                self.lower_callable_map_v1(builder)
            }
            (Callable(_), ASTNode::New { .. }, _)
                if expression && self.issued_builtin_empty_map_construction_v1()? =>
            {
                self.lower_callable_map_v1(builder)
            }
            (Callable(_), ASTNode::Variable { .. }, _) if expression => {
                self.read_callable_variable_v1()
            }
            (_, input, _) => return Ok(ControlFlow::Continue(input)),
        }?;
        Ok(ControlFlow::Break(value))
    }
}

pub(in crate::mir::builder) fn binding_rebind_target_role_v1(
    node: &ASTNode,
) -> Option<ExprChildRoleV1> {
    match node {
        ASTNode::Assignment { target, .. }
            if matches!(target.as_ref(), ASTNode::Variable { .. }) =>
        {
            Some(ExprChildRoleV1::AssignmentTarget)
        }
        ASTNode::CompoundAssignment { target, .. }
            if matches!(target.as_ref(), ASTNode::Variable { .. }) =>
        {
            Some(ExprChildRoleV1::CompoundAssignmentTarget)
        }
        ASTNode::GroupedAssignmentExpr { .. } => Some(ExprChildRoleV1::GroupedAssignmentTarget),
        _ => None,
    }
}
