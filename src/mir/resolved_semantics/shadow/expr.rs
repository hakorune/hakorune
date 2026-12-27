//! Closed expression traversal for shadow name resolution.

use crate::ast::ASTNode;
use crate::mir::resolved_semantics::SourceExprSiteV1;
use crate::mir::resolved_semantics::{ExprChildRoleV1, ReceiverPolicyV1};

use super::path::ShadowSourcePathV0;
use super::product::{
    ShadowAncestorCaptureAccessV0, ShadowAssignmentTargetV0, ShadowLexicalRefV0,
    ShadowMethodCallReceiverV0, ShadowQualifiedReceiverDispositionV0, ShadowResolveErrorV0,
};
use super::resolver::ShadowResolverV0;
use crate::mir::resolved_semantics::brand_source_relation::BrandCallSourceRelationKindV1;

impl<'ast, 'schema> ShadowResolverV0<'ast, 'schema> {
    fn expr_child_path(
        parent: &ASTNode,
        path: &ShadowSourcePathV0,
        role: ExprChildRoleV1,
    ) -> ShadowSourcePathV0 {
        path.child(
            role.segment_for(parent)
                .expect("[freeze:contract][source_path/expr_child_role]"),
        )
    }

    pub(super) fn resolve_expr(
        &mut self,
        expr: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        if !self.allows_expression(expr) && !self.is_catalog_brand_expression(expr) {
            return Err(ShadowResolveErrorV0::UnsupportedExpression {
                kind: expr.node_type(),
                site: path.expr(),
            });
        }
        self.record_expression_site(path.expr());
        self.record_expression_shape(expr, path.expr());
        self.record_expression_source(expr, path.expr());
        match expr {
            ASTNode::Literal { .. } => Ok(()),
            ASTNode::Variable { name, .. } => self.resolve_named_use(name, path),
            ASTNode::Me { .. } => self.resolve_receiver_use(path, "Me"),
            lambda @ ASTNode::Lambda { .. } => self.record_lambda(lambda, path),
            ASTNode::BlockExpr {
                prelude_stmts,
                tail_expr,
                ..
            } => self.resolve_block_expr(expr, prelude_stmts, tail_expr, path),
            ASTNode::If {
                condition,
                then_body,
                else_body,
                ..
            } => self.resolve_expression_if(condition, then_body, else_body.as_deref(), path),
            ASTNode::UnaryOp { operand, .. } => self.resolve_expr(
                operand,
                &Self::expr_child_path(expr, path, ExprChildRoleV1::UnaryOperand),
            ),
            ASTNode::BinaryOp { left, right, operator, .. } => {
                self.resolve_expr(
                    left,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::BinaryLeft),
                )?;
                let entry = self.expression_source.value_flow.snapshot();
                self.resolve_expr(
                    right,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::BinaryRight),
                )?;
                if matches!(operator, crate::ast::BinaryOperator::And | crate::ast::BinaryOperator::Or) {
                    let rhs = self.expression_source.value_flow.snapshot();
                    self.expression_source.value_flow.branch(path.expr(), &entry, rhs, entry.clone());
                }
                Ok(())
            }
            ASTNode::AwaitExpression { expression, .. } => {
                self.expression_source.value_flow.unavailable();
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Await,
                );
                self.resolve_expr(
                    expression,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::AwaitOperand),
                )
            }
            ASTNode::ArrayLiteral { elements, .. } => {
                for (index, element) in elements.iter().enumerate() {
                    let ordinal = u32::try_from(index).map_err(|_| {
                        ShadowResolveErrorV0::UnsupportedExpression {
                            kind: "ArrayElementOrdinalOverflow",
                            site: path.expr(),
                        }
                    })?;
                    let child =
                        Self::expr_child_path(expr, path, ExprChildRoleV1::ArrayElement(ordinal));
                    self.record_relation(
                        path.expr().node().clone(),
                        crate::mir::resolved_semantics::SourcePathSegmentV1::Element(ordinal),
                        child.expr(),
                    );
                    self.resolve_expr(element, &child)?;
                }
                Ok(())
            }
            ASTNode::MapLiteral { entries, .. } => {
                for (index, (_, value)) in entries.iter().enumerate() {
                    let ordinal = u32::try_from(index).map_err(|_| {
                        ShadowResolveErrorV0::UnsupportedExpression {
                            kind: "MapEntryOrdinalOverflow",
                            site: path.expr(),
                        }
                    })?;
                    let child =
                        Self::expr_child_path(expr, path, ExprChildRoleV1::MapEntryValue(ordinal));
                    self.record_relation(
                        path.expr().node().clone(),
                        crate::mir::resolved_semantics::SourcePathSegmentV1::EntryValue(ordinal),
                        child.expr(),
                    );
                    self.resolve_expr(value, &child)?;
                }
                Ok(())
            }
            ASTNode::RecordLiteral {
                record_type_name,
                fields,
                ..
            } => {
                if self.is_script_lexical_core() {
                    self.admit_record_literal(path.expr(), record_type_name, fields)?;
                }
                for (index, (_, value)) in fields.iter().enumerate() {
                    self.resolve_expr(
                        value,
                        &Self::expr_child_path(
                            expr,
                            path,
                            ExprChildRoleV1::RecordFieldValue(index as u32),
                        ),
                    )?;
                }
                Ok(())
            }
            ASTNode::RecordUpdate { base, updates, .. } => {
                self.resolve_expr(
                    base,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::RecordUpdateBase),
                )?;
                for (index, (_, value)) in updates.iter().enumerate() {
                    self.resolve_expr(
                        value,
                        &Self::expr_child_path(
                            expr,
                            path,
                            ExprChildRoleV1::RecordUpdateValue(index as u32),
                        ),
                    )?;
                }
                Ok(())
            }
            ASTNode::CheckExpr { items, .. } => {
                for (index, item) in items.iter().enumerate() {
                    self.resolve_expr(
                        &item.expression,
                        &Self::expr_child_path(
                            expr,
                            path,
                            ExprChildRoleV1::CheckItem(index as u32),
                        ),
                    )?;
                }
                Ok(())
            }
            ASTNode::GroupedAssignmentExpr { lhs, rhs, .. } => {
                self.resolve_expr(
                    rhs,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::GroupedAssignmentValue),
                )?;
                self.resolve_named_assignment(
                    lhs,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::GroupedAssignmentTarget),
                )?;
                self.commit_source_assignment(
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::GroupedAssignmentTarget).expr(),
                    Some(Self::expr_child_path(expr, path, ExprChildRoleV1::GroupedAssignmentValue).expr()),
                );
                Ok(())
            }
            ASTNode::MethodCall {
                object,
                method,
                arguments,
                ..
            } => {
                let receiver_path = Self::expr_child_path(expr, path, ExprChildRoleV1::Receiver);
                let brand_name = match object.as_ref() {
                    ASTNode::Variable { name, .. } => Some(name.as_str()),
                    _ => None,
                };
                let brand_draft = brand_name.and_then(|name| {
                    self.brand_call_draft(
                        name,
                        BrandCallSourceRelationKindV1::Unwrap,
                        path.expr(),
                        Some(receiver_path.expr()),
                        Self::expr_child_path(expr, path, ExprChildRoleV1::CallArgument(0)).expr(),
                    )
                });
                if brand_draft.is_some() {
                    if method != "unwrap" {
                        return Err(ShadowResolveErrorV0::UnsupportedBrandStaticMethod {
                            site: path.expr(),
                            method: method.clone().into(),
                        });
                    }
                    if arguments.len() != 1 {
                        return Err(ShadowResolveErrorV0::BrandUnwrapArity {
                            site: path.expr(),
                            actual: arguments.len(),
                        });
                    }
                }
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Call,
                );
                self.record_relation(
                    path.node(),
                    crate::mir::resolved_semantics::SourcePathSegmentV1::Receiver,
                    receiver_path.expr(),
                );
                if brand_draft.is_some() {
                    self.resolve_brand_qualified_receiver(object, &receiver_path)?;
                } else {
                    self.resolve_method_call_receiver(path.expr(), object, &receiver_path)?;
                }
                if let Some(draft) = brand_draft {
                    self.record_brand_call(path.expr(), draft)?;
                }
                self.resolve_arguments(expr, arguments, path)
            }
            ASTNode::FieldAccess { object, .. } => {
                let receiver_path = Self::expr_child_path(expr, path, ExprChildRoleV1::Receiver);
                self.record_relation(
                    path.node(),
                    crate::mir::resolved_semantics::SourcePathSegmentV1::Receiver,
                    receiver_path.expr(),
                );
                self.resolve_expr(object, &receiver_path)
            }
            ASTNode::Index { target, index, .. } => {
                let target_path = Self::expr_child_path(expr, path, ExprChildRoleV1::IndexTarget);
                let index_path =
                    Self::expr_child_path(expr, path, ExprChildRoleV1::IndexSubscript);
                self.record_index_read_call(path.expr(), target_path.expr(), index_path.expr());
                self.resolve_expr(target, &target_path)?;
                self.resolve_expr(index, &index_path)
            }
            ASTNode::FunctionCall {
                name, arguments, ..
            } => {
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Call,
                );
                self.check_file_call_target(path.expr(), name, arguments.len())?;
                let brand_draft = self.brand_call_draft(
                    name,
                    BrandCallSourceRelationKindV1::Constructor,
                    path.expr(),
                    None,
                    Self::expr_child_path(expr, path, ExprChildRoleV1::CallArgument(0)).expr(),
                );
                if let Some(draft) = brand_draft {
                    if arguments.len() != 1 {
                        return Err(ShadowResolveErrorV0::BrandConstructorArity {
                            site: path.expr(),
                            actual: arguments.len(),
                        });
                    }
                    self.record_brand_call(path.expr(), draft)?;
                    self.resolve_arguments(expr, arguments, path)
                } else {
                    let argument_sites =
                        self.resolve_arguments_with_sites(expr, arguments, path)?;
                    self.record_direct_call(path.expr(), name, argument_sites)?;
                    Ok(())
                }
            }
            ASTNode::ExplicitExternCall {
                target, arguments, ..
            } => {
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Call,
                );
                self.record_explicit_extern_call(path.expr(), target)?;
                self.resolve_arguments(expr, arguments, path)
            }
            ASTNode::FromCall {
                parent,
                method,
                arguments,
                ..
            } => {
                if self.is_script_lexical_core() {
                    self.admit_enum_variant(path.expr(), parent, method, arguments)?;
                }
                self.resolve_arguments(expr, arguments, path)
            }
            ASTNode::EnumMatchExpr {
                enum_name,
                scrutinee,
                arms,
                else_expr,
                ..
            } if self.is_script_lexical_core() => self.resolve_direct_enum_match(
                expr,
                enum_name,
                scrutinee,
                arms,
                else_expr.as_deref(),
                path,
            ),
            ASTNode::Call {
                callee, arguments, ..
            } => {
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Call,
                );
                self.resolve_expr(
                    callee,
                    &Self::expr_child_path(expr, path, ExprChildRoleV1::CallCallee),
                )?;
                self.resolve_arguments(expr, arguments, path)
            }
            ASTNode::New {
                arguments,
                field_initializers,
                ..
            } => {
                self.record_effect(
                    path.expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Allocation,
                );
                self.resolve_arguments(expr, arguments, path)?;
                for (index, (_, value)) in field_initializers.iter().enumerate() {
                    self.resolve_expr(
                        value,
                        &Self::expr_child_path(
                            expr,
                            path,
                            ExprChildRoleV1::NewFieldInitializer(index as u32),
                        ),
                    )?;
                }
                Ok(())
            }
            other => Err(ShadowResolveErrorV0::UnsupportedExpression {
                kind: other.node_type(),
                site: path.expr(),
            }),
        }
    }

    pub(super) fn resolve_assignment_target(
        &mut self,
        target: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let target_site = path.expr();
        self.record_expression_site(target_site.clone());
        self.record_assignment_target_shape(target, target_site.clone());
        let resolved = match target {
            ASTNode::Variable { name, .. } => {
                let Some(binding) = self.lookup(name) else {
                    if self.ancestor_is_visible(name) {
                        self.record_ancestor_capture(
                            target_site.clone(),
                            name,
                            ShadowAncestorCaptureAccessV0::Rebind,
                        );
                        self.record_assignment(
                            target_site,
                            ShadowAssignmentTargetV0::AncestorRebind(name.clone().into()),
                        );
                        return Ok(());
                    }
                    return Err(ShadowResolveErrorV0::UnresolvedName {
                        name: name.clone().into(),
                        site: target_site,
                    });
                };
                self.invalidate_array_initialized_local(binding);
                ShadowAssignmentTargetV0::BindingRebind(binding)
            }
            ASTNode::FieldAccess { object, .. } => {
                let receiver_path = Self::expr_child_path(target, path, ExprChildRoleV1::Receiver);
                self.resolve_expr(object, &receiver_path)?;
                ShadowAssignmentTargetV0::FieldWrite {
                    receiver: receiver_path.expr(),
                }
            }
            ASTNode::Index {
                target: receiver,
                index,
                ..
            } => {
                let receiver_path =
                    Self::expr_child_path(target, path, ExprChildRoleV1::IndexTarget);
                self.resolve_expr(receiver, &receiver_path)?;
                self.resolve_expr(
                    index,
                    &Self::expr_child_path(target, path, ExprChildRoleV1::IndexSubscript),
                )?;
                ShadowAssignmentTargetV0::IndexWrite {
                    receiver: receiver_path.expr(),
                }
            }
            _ => {
                return Err(ShadowResolveErrorV0::UnsupportedAssignmentTarget {
                    site: target_site,
                });
            }
        };
        self.record_assignment(target_site, resolved);
        Ok(())
    }

    pub(super) fn resolve_compound_assignment_target(
        &mut self,
        target: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        if matches!(target, ASTNode::Variable { .. }) {
            self.resolve_expr(target, path)?;
        }
        self.resolve_assignment_target(target, path)
    }

    fn resolve_method_call_receiver(
        &mut self,
        call_site: crate::mir::resolved_semantics::SourceExprSiteV1,
        object: &'ast ASTNode,
        receiver_path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        if matches!(object, ASTNode::Me { .. })
            && self.receiver_policy() == ReceiverPolicyV1::StaticCurrentOwner
        {
            self.record_expression_site(receiver_path.expr());
            self.record_expression_shape(object, receiver_path.expr());
            if self.observes_all_method_calls() {
                self.record_method_call_observation(
                    call_site,
                    receiver_path.expr(),
                    ShadowMethodCallReceiverV0::CurrentOwner,
                )?;
            }
            return Ok(());
        }

        if !self.observes_all_method_calls() {
            // A bare variable in receiver position is deliberately ambiguous
            // until source-call routing: it may be a lexical value or a
            // qualified static owner. Record the exact lexical disposition
            // here instead of rejecting an unbound qualified owner as an
            // ordinary unresolved variable.
            if self.accepts_implicit_qualified_receivers()
                && matches!(object, ASTNode::Variable { .. })
            {
                self.request_qualified_receiver(receiver_path.expr());
            }
            return self.resolve_expr(object, receiver_path);
        }

        let receiver_site = receiver_path.expr();
        let receiver = match object {
            ASTNode::Variable { .. } => {
                self.request_qualified_receiver(receiver_site.clone());
                self.resolve_expr(object, receiver_path)?;
                ShadowMethodCallReceiverV0::Qualified(
                    self.qualified_receiver_disposition(&receiver_site)
                        .expect("[freeze:contract][shadow/method_call_qualified_observation]"),
                )
            }
            ASTNode::Me { .. } => {
                self.resolve_expr(object, receiver_path)?;
                ShadowMethodCallReceiverV0::CurrentOwner
            }
            _ => {
                self.resolve_expr(object, receiver_path)?;
                ShadowMethodCallReceiverV0::Dynamic
            }
        };
        self.record_method_call_observation(call_site, receiver_site, receiver)
    }

    fn resolve_brand_qualified_receiver(
        &mut self,
        object: &'ast ASTNode,
        receiver_path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let ASTNode::Variable { .. } = object else {
            return Err(ShadowResolveErrorV0::UnsupportedExpression {
                kind: "BrandQualifiedReceiver",
                site: receiver_path.expr(),
            });
        };
        let site = receiver_path.expr();
        self.record_expression_site(site.clone());
        self.record_expression_shape(object, site.clone());
        self.record_expression_source(object, site.clone());
        self.request_qualified_receiver(site.clone());
        self.record_qualified_receiver_disposition(
            site,
            ShadowQualifiedReceiverDispositionV0::ProvenUnbound,
        )
    }

    fn resolve_named_assignment(
        &mut self,
        name: &str,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let site = path.expr();
        self.record_expression_site(site.clone());
        self.body_shape
            .record_binding_assignment_target(site.clone());
        let Some(binding) = self.lookup(name) else {
            if self.ancestor_is_visible(name) {
                self.record_ancestor_capture(
                    site.clone(),
                    name,
                    ShadowAncestorCaptureAccessV0::Rebind,
                );
                self.record_assignment(site, ShadowAssignmentTargetV0::AncestorRebind(name.into()));
                return Ok(());
            }
            return Err(ShadowResolveErrorV0::UnresolvedName {
                name: name.into(),
                site,
            });
        };
        self.record_assignment(site, ShadowAssignmentTargetV0::BindingRebind(binding));
        Ok(())
    }

    fn resolve_named_use(
        &mut self,
        name: &str,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let site = path.expr();
        let lexical_ref = if let Some(binding) = self.lookup(name) {
            ShadowLexicalRefV0::Local(binding)
        } else if self.ancestor_is_visible(name) {
            self.record_ancestor_capture(site.clone(), name, ShadowAncestorCaptureAccessV0::Read);
            ShadowLexicalRefV0::Ancestor(name.into())
        } else if self.qualified_receiver_is_requested(&site) {
            self.record_qualified_receiver_disposition(
                site,
                ShadowQualifiedReceiverDispositionV0::ProvenUnbound,
            )?;
            return Ok(());
        } else {
            return Err(ShadowResolveErrorV0::UnresolvedName {
                name: name.into(),
                site,
            });
        };
        if self.qualified_receiver_is_requested(&site) {
            self.record_qualified_receiver_disposition(
                site.clone(),
                ShadowQualifiedReceiverDispositionV0::Bound,
            )?;
        }
        self.record_use(site, lexical_ref);
        Ok(())
    }

    fn resolve_receiver_use(
        &mut self,
        path: &ShadowSourcePathV0,
        kind: &'static str,
    ) -> Result<(), ShadowResolveErrorV0> {
        let site = path.expr();
        let lexical_ref = if let Some(binding) = self.receiver() {
            ShadowLexicalRefV0::Local(binding)
        } else if self.ancestor_is_visible("me") {
            self.record_ancestor_capture(site.clone(), "me", ShadowAncestorCaptureAccessV0::Read);
            ShadowLexicalRefV0::Ancestor("me".into())
        } else {
            return Err(ShadowResolveErrorV0::UnsupportedExpression { kind, site });
        };
        self.record_use(site, lexical_ref);
        Ok(())
    }

    fn resolve_expression_if(
        &mut self,
        condition: &'ast ASTNode,
        then_body: &'ast [ASTNode],
        else_body: Option<&'ast [ASTNode]>,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let Some(else_body) = else_body else {
            return Err(ShadowResolveErrorV0::UnsupportedExpression {
                kind: "ExpressionIfRequiresElse",
                site: path.expr(),
            });
        };
        let then_block =
            expression_if_block(then_body).ok_or(ShadowResolveErrorV0::UnsupportedExpression {
                kind: "ExpressionIfThenShape",
                site: path.expr(),
            })?;
        let else_block =
            expression_if_block(else_body).ok_or(ShadowResolveErrorV0::UnsupportedExpression {
                kind: "ExpressionIfElseShape",
                site: path.expr(),
            })?;

        let condition_path =
            path.child(crate::mir::resolved_semantics::SourcePathSegmentV1::IfCondition);
        let then_block_path = path
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::IfThenBody)
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::IfThen(
                0,
            ));
        let else_block_path = path
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::IfElseBody)
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::IfElse(
                0,
            ));
        let then_tail_path = then_block_path
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::BlockExprTail);
        let else_tail_path = else_block_path
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::BlockExprTail);

        self.record_conditional_expression_source(
            path.expr(),
            condition_path.expr(),
            then_block_path.expr(),
            then_tail_path.expr(),
            else_block_path.expr(),
            else_tail_path.expr(),
        )
        .map_err(|kind| ShadowResolveErrorV0::UnsupportedExpression {
            kind,
            site: path.expr(),
        })?;
        self.record_relation(
            path.node(),
            crate::mir::resolved_semantics::SourcePathSegmentV1::IfCondition,
            condition_path.expr(),
        );
        self.record_relation(
            path.node(),
            crate::mir::resolved_semantics::SourcePathSegmentV1::IfThen(0),
            then_block_path.expr(),
        );
        self.record_relation(
            path.node(),
            crate::mir::resolved_semantics::SourcePathSegmentV1::IfElse(0),
            else_block_path.expr(),
        );
        self.resolve_expr(condition, &condition_path)?;
        let entry = self.expression_source.value_flow.snapshot();
        self.resolve_expr(then_block, &then_block_path)?;
        let then_flow = self.expression_source.value_flow.snapshot();
        self.expression_source.value_flow.restore(entry.clone());
        self.resolve_expr(else_block, &else_block_path)?;
        let else_flow = self.expression_source.value_flow.snapshot();
        self.expression_source.value_flow.branch(path.expr(), &entry, then_flow, else_flow);
        Ok(())
    }

    fn resolve_arguments(
        &mut self,
        parent: &'ast ASTNode,
        arguments: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        self.resolve_arguments_with_sites(parent, arguments, path)
            .map(|_| ())
    }

    fn resolve_arguments_with_sites(
        &mut self,
        parent: &'ast ASTNode,
        arguments: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<Box<[SourceExprSiteV1]>, ShadowResolveErrorV0> {
        let mut argument_sites = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments.iter().enumerate() {
            let ordinal =
                u32::try_from(index).map_err(|_| ShadowResolveErrorV0::UnsupportedExpression {
                    kind: "CallArityOverflow",
                    site: path.expr(),
                })?;
            let argument_path =
                Self::expr_child_path(parent, path, ExprChildRoleV1::CallArgument(ordinal));
            self.record_relation(
                path.node(),
                crate::mir::resolved_semantics::SourcePathSegmentV1::Argument(ordinal),
                argument_path.expr(),
            );
            argument_sites.push(argument_path.expr());
            self.resolve_expr(argument, &argument_path)?;
        }
        Ok(argument_sites.into_boxed_slice())
    }
}

fn expression_if_block(branch: &[ASTNode]) -> Option<&ASTNode> {
    let [ASTNode::BlockExpr { prelude_stmts, .. }] = branch else {
        return None;
    };
    prelude_stmts.is_empty().then_some(&branch[0])
}
