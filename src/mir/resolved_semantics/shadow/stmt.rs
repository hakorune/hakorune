//! Closed statement traversal with lexical scopes and exact control targets.

use crate::ast::{ASTNode, LiteralValue};
use crate::mir::resolved_semantics::{BodyChildRoleV1, ExprChildRoleV1, SourceBindingSiteV1};

use super::path::ShadowSourcePathV0;
use super::product::{
    ShadowBindingKindV0, ShadowControlExitV0, ShadowExitOriginV0, ShadowRegionKindV0,
    ShadowResolveErrorV0, ShadowScopeKindV0,
};
use super::resolver::ShadowResolverV0;
use super::vocabulary::{classify_shadow_ast_disposition_v0, ShadowAstDispositionV0};

impl<'ast, 'schema> ShadowResolverV0<'ast, 'schema> {
    pub(super) fn stmt_expr_path(
        statement: &ASTNode,
        path: &ShadowSourcePathV0,
        role: ExprChildRoleV1,
    ) -> ShadowSourcePathV0 {
        path.child(
            role.segment_for(statement)
                .expect("[freeze:contract][source_path/stmt_expr_role]"),
        )
    }

    fn stmt_body_root_path(
        statement: &ASTNode,
        path: &ShadowSourcePathV0,
        role: BodyChildRoleV1,
    ) -> ShadowSourcePathV0 {
        let kind = role
            .kind_for(statement)
            .expect("[freeze:contract][source_path/stmt_body_role]");
        path.child(
            kind.root_segment()
                .expect("[freeze:contract][source_path/stmt_body_root]"),
        )
    }

    fn stmt_body_item_path(
        statement: &ASTNode,
        path: &ShadowSourcePathV0,
        role: BodyChildRoleV1,
        index: usize,
    ) -> ShadowSourcePathV0 {
        let kind = role
            .kind_for(statement)
            .expect("[freeze:contract][source_path/stmt_body_role]");
        path.child(kind.item_segment(index as u32))
    }

    pub(super) fn resolve_body<F>(
        &mut self,
        body: &'ast [ASTNode],
        path_for: F,
    ) -> Result<(), ShadowResolveErrorV0>
    where
        F: Fn(usize) -> ShadowSourcePathV0,
    {
        for (index, statement) in body.iter().enumerate() {
            self.resolve_stmt(statement, &path_for(index))?;
        }
        Ok(())
    }

    pub(super) fn resolve_stmt(
        &mut self,
        statement: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        if !self.allows_statement(statement) && !self.is_catalog_brand_expression(statement) {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: statement.node_type(),
                site: path.stmt(),
            });
        }
        let statement_site = path.stmt();
        self.record_statement_site(statement_site.clone());
        self.record_statement_shape(statement, statement_site);
        match statement {
            ASTNode::Local {
                variables,
                initial_values,
                declared_type_names,
                ..
            } => self.resolve_declaration(
                statement,
                variables,
                initial_values,
                Some(declared_type_names),
                path,
                false,
                true,
            ),
            ASTNode::Outbox {
                variables,
                initial_values,
                ..
            } => self.resolve_declaration(
                statement,
                variables,
                initial_values,
                None,
                path,
                true,
                false,
            ),
            ASTNode::Assignment { target, value, .. } => {
                self.record_effect(
                    Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentTarget).expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Write,
                );
                self.resolve_assignment_target(
                    target,
                    &Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentTarget),
                )?;
                self.resolve_expr(
                    value,
                    &Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentValue),
                )?;
                self.commit_source_assignment(
                    &Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentTarget).expr(),
                    Some(Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentValue).expr()),
                );
                Ok(())
            }
            ASTNode::CompoundAssignment { target, value, .. } => {
                self.record_effect(
                    Self::stmt_expr_path(
                        statement,
                        path,
                        ExprChildRoleV1::CompoundAssignmentTarget,
                    )
                    .expr(),
                    crate::mir::resolved_semantics::body_shape::BodyEffectKindV1::Write,
                );
                self.resolve_compound_assignment_target(
                    target,
                    &Self::stmt_expr_path(
                        statement,
                        path,
                        ExprChildRoleV1::CompoundAssignmentTarget,
                    ),
                )?;
                self.resolve_expr(
                    value,
                    &Self::stmt_expr_path(
                        statement,
                        path,
                        ExprChildRoleV1::CompoundAssignmentValue,
                    ),
                )?;
                self.commit_source_assignment(
                    &Self::stmt_expr_path(statement, path, ExprChildRoleV1::CompoundAssignmentTarget).expr(), None,
                );
                Ok(())
            }
            ASTNode::Print { expression, .. } => {
                let value_path = Self::stmt_expr_path(statement, path, ExprChildRoleV1::PrintValue);
                self.resolve_expr(expression, &value_path)?;
                self.record_relation(
                    path.node(),
                    crate::mir::resolved_semantics::SourcePathSegmentV1::Value,
                    value_path.expr(),
                );
                Ok(())
            }
            ASTNode::Nowait {
                variable,
                expression,
                ..
            } => {
                self.expression_source.value_flow.unavailable();
                self.resolve_expr(
                    expression,
                    &Self::stmt_expr_path(statement, path, ExprChildRoleV1::NowaitValue),
                )?;
                self.declare_binding(
                    variable,
                    ShadowBindingKindV0::Nowait,
                    SourceBindingSiteV1::Nowait {
                        statement: path.stmt(),
                    },
                )?;
                Ok(())
            }
            ASTNode::Program { statements, .. } => {
                self.resolve_program_block(statement, statements, path)
            }
            ASTNode::ScopeBox { body, .. } => self.resolve_scope_box(statement, body, path),
            ASTNode::TaskScope { body, .. } => self.resolve_task_scope(statement, body, path),
            ASTNode::FastMemRegion { body, .. } => {
                self.resolve_fastmem_scope(statement, body, path)
            }
            ASTNode::If {
                condition,
                then_body,
                else_body,
                ..
            } => self.resolve_if(statement, condition, then_body, else_body.as_deref(), path),
            ASTNode::Loop {
                condition, body, ..
            } => self.resolve_loop(statement, condition, body, path),
            ASTNode::Break { .. } => self.resolve_loop_exit(path, false),
            ASTNode::Continue { .. } => self.resolve_loop_exit(path, true),
            ASTNode::Return { .. } => self.resolve_return(statement, path),
            expression
                if is_closed_expression(expression)
                    || matches!(expression, ASTNode::EnumMatchExpr { .. }) =>
            {
                self.resolve_expr(expression, path)
            }
            other => Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: other.node_type(),
                site: path.stmt(),
            }),
        }
    }

    pub(super) fn resolve_return(
        &mut self,
        statement: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let ASTNode::Return { value, .. } = statement else {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Return source drift",
                site: path.stmt(),
            });
        };
        // The only refusal of a Script-root `return`, final or not and in any
        // nested block of the Script body (function-exit-and-entry-result.md,
        // Statement Completion Table). Lambda bodies are their own root.
        if self.is_script_root() {
            return Err(ShadowResolveErrorV0::ReturnAtScriptRoot { site: path.stmt() });
        }
        if let Some(value) = value {
            let value_path = Self::stmt_expr_path(statement, path, ExprChildRoleV1::ReturnValue);
            self.resolve_expr(value, &value_path)?;
            self.record_relation(
                path.node(),
                crate::mir::resolved_semantics::SourcePathSegmentV1::Value,
                value_path.expr(),
            );
        }
        self.record_exit(
            path.stmt(),
            ShadowExitOriginV0::ExplicitReturn,
            ShadowControlExitV0::Return {
                target_function: self.function_region(),
            },
        )
    }

    pub(super) fn resolve_binding_rebind(
        &mut self,
        statement: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let has_variable_target = matches!(
            statement,
            ASTNode::Assignment { target, .. } | ASTNode::CompoundAssignment { target, .. }
                if matches!(target.as_ref(), ASTNode::Variable { .. })
        ) || matches!(statement, ASTNode::GroupedAssignmentExpr { .. });
        if !has_variable_target {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root BindingRebind admission source drift",
                site: path.stmt(),
            });
        }
        self.resolve_stmt(statement, path)
    }

    pub(super) fn resolve_index_write(
        &mut self,
        statement: &'ast ASTNode,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let ASTNode::Assignment { target, value, .. } = statement else {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root IndexWrite admission source drift",
                site: path.stmt(),
            });
        };
        let ASTNode::Index {
            target: receiver, ..
        } = target.as_ref()
        else {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root IndexWrite target source drift",
                site: path.stmt(),
            });
        };
        let ASTNode::Variable { name, .. } = receiver.as_ref() else {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root IndexWrite receiver source drift",
                site: path.stmt(),
            });
        };
        let Some(binding) = self.lookup(name) else {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root IndexWrite requires prior Local Array",
                site: path.stmt(),
            });
        };
        if !self.is_array_initialized_local(binding) {
            return Err(ShadowResolveErrorV0::UnsupportedStatement {
                kind: "Script root IndexWrite requires prior Local Array",
                site: path.stmt(),
            });
        }
        self.resolve_assignment_target(
            target,
            &Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentTarget),
        )?;
        self.resolve_expr(
            value,
            &Self::stmt_expr_path(statement, path, ExprChildRoleV1::AssignmentValue),
        )
    }

    fn resolve_declaration(
        &mut self,
        statement: &'ast ASTNode,
        variables: &[String],
        initial_values: &'ast [Option<Box<ASTNode>>],
        declared_type_names: Option<&[Option<String>]>,
        path: &ShadowSourcePathV0,
        outbox: bool,
        resolve_initializers: bool,
    ) -> Result<(), ShadowResolveErrorV0> {
        // Match current Lower semantics: every initializer observes the
        // environment before any binding in this declaration is inserted.
        // Outbox initializers are currently non-semantic compatibility data
        // and are deliberately not observed by Lower or this resolver.
        if resolve_initializers {
            for index in 0..variables.len() {
                let Some(Some(initial)) = initial_values.get(index) else {
                    return Err(ShadowResolveErrorV0::LocalInitializerRequired {
                        name: variables[index].as_str().into(),
                        site: path.stmt(),
                    });
                };
                self.resolve_expr(
                    initial,
                    &Self::stmt_expr_path(
                        statement,
                        path,
                        ExprChildRoleV1::LocalInitializer(index as u32),
                    ),
                )?;
            }
        }
        for (index, name) in variables.iter().enumerate() {
            let ordinal = index as u32;
            let origin = if outbox {
                SourceBindingSiteV1::Outbox {
                    statement: path.stmt(),
                    ordinal,
                }
            } else {
                SourceBindingSiteV1::Local {
                    statement: path.stmt(),
                    ordinal,
                }
            };
            let kind = if outbox {
                ShadowBindingKindV0::Outbox { ordinal }
            } else {
                ShadowBindingKindV0::Local { ordinal }
            };
            let binding = self.declare_binding(name, kind, origin.clone())?;
            if !outbox {
                let initializer_site =
                    initial_values.get(index).and_then(Option::as_ref).map(|_| {
                        Self::stmt_expr_path(
                            statement,
                            path,
                            ExprChildRoleV1::LocalInitializer(ordinal),
                        )
                        .expr()
                    });
                self.expression_source.value_flow.initialize(binding, initializer_site.clone());
                self.record_local_initializer_source(
                    origin,
                    binding,
                    declared_type_names
                        .and_then(|types| types.get(index))
                        .and_then(Option::as_deref),
                    initializer_site,
                );
            }
            if !outbox
                && matches!(initial_values.get(index), Some(Some(initial)) if matches!(initial.as_ref(), ASTNode::ArrayLiteral { .. }))
            {
                self.record_array_initialized_local(binding);
            }
        }
        Ok(())
    }

    fn resolve_scope_box(
        &mut self,
        statement: &'ast ASTNode,
        body: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let body_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::ScopeBody);
        let (region, _) = self.enter_region_scope(
            ShadowRegionKindV0::LexicalScope,
            ShadowScopeKindV0::LexicalBlock,
            &body_path,
        );
        let result = self.resolve_body(body, |index| {
            Self::stmt_body_item_path(statement, path, BodyChildRoleV1::ScopeBody, index)
        });
        self.leave_region_scope(region);
        result
    }

    fn resolve_program_block(
        &mut self,
        statement: &'ast ASTNode,
        body: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let body_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::ProgramBody);
        let (region, _) = self.enter_region_scope(
            ShadowRegionKindV0::LexicalScope,
            ShadowScopeKindV0::LexicalBlock,
            &body_path,
        );
        let result = self.resolve_body(body, |index| {
            Self::stmt_body_item_path(statement, path, BodyChildRoleV1::ProgramBody, index)
        });
        self.leave_region_scope(region);
        result
    }

    fn resolve_task_scope(
        &mut self,
        statement: &'ast ASTNode,
        body: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let body_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::TaskScopeBody);
        let (region, _) = self.enter_region_scope(
            ShadowRegionKindV0::LexicalScope,
            ShadowScopeKindV0::LexicalBlock,
            &body_path,
        );
        let result = self.resolve_body(body, |index| {
            Self::stmt_body_item_path(statement, path, BodyChildRoleV1::TaskScopeBody, index)
        });
        self.leave_region_scope(region);
        result
    }

    fn resolve_fastmem_scope(
        &mut self,
        statement: &'ast ASTNode,
        body: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let body_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::FastMemBody);
        let (region, _) = self.enter_region_scope(
            ShadowRegionKindV0::LexicalScope,
            ShadowScopeKindV0::LexicalBlock,
            &body_path,
        );
        self.fastmem_depth += 1;
        let result = self.resolve_body(body, |index| {
            Self::stmt_body_item_path(statement, path, BodyChildRoleV1::FastMemBody, index)
        });
        self.fastmem_depth -= 1;
        self.leave_region_scope(region);
        result
    }

    pub(super) fn resolve_if(
        &mut self,
        statement: &'ast ASTNode,
        condition: &'ast ASTNode,
        then_body: &'ast [ASTNode],
        else_body: Option<&'ast [ASTNode]>,
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let condition_path = Self::stmt_expr_path(statement, path, ExprChildRoleV1::IfCondition);
        self.resolve_expr(condition, &condition_path)?;
        self.record_relation(
            path.node(),
            crate::mir::resolved_semantics::SourcePathSegmentV1::IfCondition,
            condition_path.expr(),
        );
        let flow_entry = self.expression_source.value_flow.snapshot();
        let if_region = self.enter_control_region(ShadowRegionKindV0::If, path);
        let result = (|| {
            let then_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::IfThen);
            let (then_region, _) = self.enter_region_scope(
                ShadowRegionKindV0::IfThen,
                ShadowScopeKindV0::IfThen,
                &then_path,
            );
            let then_result = self.resolve_body(then_body, |index| {
                Self::stmt_body_item_path(statement, path, BodyChildRoleV1::IfThen, index)
            });
            self.leave_region_scope(then_region);
            then_result?;
            let then_flow = self.expression_source.value_flow.snapshot();
            self.expression_source.value_flow.restore(flow_entry.clone());

            if let Some(else_body) = else_body {
                let else_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::IfElse);
                let (else_region, _) = self.enter_region_scope(
                    ShadowRegionKindV0::IfElse,
                    ShadowScopeKindV0::IfElse,
                    &else_path,
                );
                let else_result = self.resolve_body(else_body, |index| {
                    Self::stmt_body_item_path(statement, path, BodyChildRoleV1::IfElse, index)
                });
                self.leave_region_scope(else_region);
                else_result?;
            }
            let else_flow = self.expression_source.value_flow.snapshot();
            self.expression_source.value_flow.branch(path.expr(), &flow_entry, then_flow, else_flow);
            Ok(())
        })();
        self.leave_control_region(if_region);
        result
    }

    fn resolve_loop(
        &mut self,
        statement: &'ast ASTNode,
        condition: &'ast ASTNode,
        body: &'ast [ASTNode],
        path: &ShadowSourcePathV0,
    ) -> Result<(), ShadowResolveErrorV0> {
        let has_false_edge = !matches!(condition, ASTNode::Literal {
            value: LiteralValue::Bool(true), ..
        });
        self.expression_source.value_flow.begin_loop(path.expr(), has_false_edge);
        let condition_path = Self::stmt_expr_path(statement, path, ExprChildRoleV1::LoopCondition);
        self.resolve_expr(condition, &condition_path)?;
        self.record_relation(
            path.node(),
            crate::mir::resolved_semantics::SourcePathSegmentV1::LoopCondition,
            condition_path.expr(),
        );
        let body_path = Self::stmt_body_root_path(statement, path, BodyChildRoleV1::LoopBody);
        let (loop_region, _) = self.enter_region_scope_with_origins(
            ShadowRegionKindV0::Loop,
            ShadowScopeKindV0::LoopBody,
            path,
            &body_path,
        );
        self.expression_source.value_flow.enter_loop_body(loop_region);
        self.push_loop(loop_region);
        let result = self.resolve_body(body, |index| {
            Self::stmt_body_item_path(statement, path, BodyChildRoleV1::LoopBody, index)
        });
        self.pop_loop(loop_region);
        self.leave_region_scope(loop_region);
        self.expression_source.value_flow.finish_loop(loop_region);
        result
    }

    fn resolve_loop_exit(
        &mut self,
        path: &ShadowSourcePathV0,
        is_continue: bool,
    ) -> Result<(), ShadowResolveErrorV0> {
        let target = self
            .nearest_loop()
            .ok_or_else(|| ShadowResolveErrorV0::ExitOutsideLoop {
                kind: if is_continue { "Continue" } else { "Break" },
                site: path.stmt(),
            })?;
        let (origin, transfer) = if is_continue {
            (
                ShadowExitOriginV0::ExplicitContinue,
                ShadowControlExitV0::Continue {
                    target_loop: target,
                },
            )
        } else {
            (
                ShadowExitOriginV0::ExplicitBreak,
                ShadowControlExitV0::Break {
                    target_loop: target,
                },
            )
        };
        self.record_exit(path.stmt(), origin, transfer)
    }
}

fn is_closed_expression(node: &ASTNode) -> bool {
    classify_shadow_ast_disposition_v0(node) == ShadowAstDispositionV0::CurrentResolvedExpression
}
