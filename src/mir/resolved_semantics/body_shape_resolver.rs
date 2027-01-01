//! Shadow-resolver adapter for the neutral body-shape inventory.
//!
//! Keeping traversal mutation separate from the sealed inventory keeps the
//! inventory module focused on its passive source rows and seal operations.

use super::assignment_source::{record_shadow_assignment_source, ResolvedAssignmentFormV1};
use super::body_shape::{
    BodyEffectKindV1, BodyShapeRelationV0, ShadowExpressionShapeV0,
    ShadowStatementShapeV0,
};
use super::source_site::{
    SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1, SourcePathV1, SourceStmtSiteV1,
};

impl<'ast, 'schema> super::shadow::resolver::ShadowResolverV0<'ast, 'schema> {
    pub(super) fn record_statement_shape(
        &mut self,
        statement: &crate::ast::ASTNode,
        site: SourceStmtSiteV1,
    ) -> Option<ResolvedAssignmentFormV1> {
        let reachable = self.expression_source.value_flow.reaches_current_point();
        let shape = match statement {
            crate::ast::ASTNode::Return { value, .. } => ShadowStatementShapeV0::Return {
                site: site.clone(),
                reachable,
                value: value.as_deref().map(|_| {
                    SourcePathV1::from_node(site.node())
                        .child(SourcePathSegmentV1::Value)
                        .expr()
                }),
            },
            crate::ast::ASTNode::Print { .. } => ShadowStatementShapeV0::Print {
                site: site.clone(),
                reachable,
                value: SourcePathV1::from_node(site.node())
                    .child(SourcePathSegmentV1::Value)
                    .expr(),
            },
            _ => ShadowStatementShapeV0::SequenceItem { site: site.clone(), reachable },
        };
        self.body_shape.statements.insert(site.clone(), shape);
        record_shadow_assignment_source(&mut self.body_shape, statement, site)
    }

    pub(super) fn record_expression_shape(
        &mut self,
        expression: &crate::ast::ASTNode,
        site: SourceExprSiteV1,
    ) {
        let shape = match expression {
            crate::ast::ASTNode::MapLiteral { entries, .. } => {
                ShadowExpressionShapeV0::MapLiteral {
                    site: site.clone(),
                    keys: entries
                        .iter()
                        .map(|(key, _)| key.clone().into_boxed_str())
                        .collect(),
                }
            }
            crate::ast::ASTNode::ArrayLiteral { elements, .. } => {
                ShadowExpressionShapeV0::ArrayLiteral {
                    site: site.clone(),
                    element_count: elements.len(),
                }
            }
            crate::ast::ASTNode::Variable { name, .. } => ShadowExpressionShapeV0::Variable {
                site: site.clone(),
                source_name: name.clone().into_boxed_str(),
            },
            crate::ast::ASTNode::Me { .. } => ShadowExpressionShapeV0::Me { site: site.clone() },
            crate::ast::ASTNode::FieldAccess { field, .. } => {
                ShadowExpressionShapeV0::FieldAccess {
                    site: site.clone(),
                    object: SourcePathV1::from_node(site.node())
                        .child(SourcePathSegmentV1::Receiver)
                        .expr(),
                    field: field.clone().into_boxed_str(),
                }
            }
            crate::ast::ASTNode::MethodCall {
                method, arguments, ..
            } => ShadowExpressionShapeV0::MethodCall {
                site: site.clone(),
                object: SourcePathV1::from_node(site.node())
                    .child(SourcePathSegmentV1::Receiver)
                    .expr(),
                method: method.clone().into_boxed_str(),
                arity: arguments.len(),
            },
            crate::ast::ASTNode::BlockExpr { .. } => {
                ShadowExpressionShapeV0::BlockExpr { site: site.clone() }
            }
            _ => ShadowExpressionShapeV0::Other {
                site: site.clone(),
                kind: expression.node_type().into(),
            },
        };
        self.body_shape.expressions.insert(site, shape);
    }

    /// Records one assignment-place expression without reclassifying a plain
    /// binding target as a lexical value read.
    pub(super) fn record_assignment_target_shape(
        &mut self,
        target: &crate::ast::ASTNode,
        site: SourceExprSiteV1,
    ) {
        if matches!(target, crate::ast::ASTNode::Variable { .. }) {
            self.body_shape.record_binding_assignment_target(site);
        } else {
            self.record_expression_shape(target, site);
        }
    }

    /// A read `a[i]` is the `get` call of `a.get(i)`: one call record, whose
    /// receiver child is the index target. A write place is not a call, and
    /// inside `FastMemRegion` an index is a table access.
    pub(super) fn record_index_read_call(
        &mut self,
        site: SourceExprSiteV1,
        target: SourceExprSiteV1,
        index: SourceExprSiteV1,
    ) {
        if self.fastmem_depth != 0 {
            return;
        }
        self.record_effect(site.clone(), BodyEffectKindV1::Call);
        self.record_relation(site.node().clone(), SourcePathSegmentV1::Target, target.clone());
        self.record_relation(site.node().clone(), SourcePathSegmentV1::Argument(0), index);
        self.body_shape.expressions.insert(
            site.clone(),
            ShadowExpressionShapeV0::MethodCall {
                site,
                object: target,
                method: "get".into(),
                arity: 1,
            },
        );
    }

    pub(super) fn record_effect(&mut self, site: SourceExprSiteV1, kind: BodyEffectKindV1) {
        self.body_shape.effects.insert((site, kind));
    }

    pub(super) fn record_relation(
        &mut self,
        parent: SourceNodeSiteV1,
        role: SourcePathSegmentV1,
        child: SourceExprSiteV1,
    ) {
        self.body_shape.relations.push(BodyShapeRelationV0 {
            parent,
            role,
            child,
        });
    }
}
