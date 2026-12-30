//! Statement-surface branch of the one Raw expression dispatcher.
//!
//! This module owns the existing statement-versus-expression partition only.
//! It does not create another expression matcher, source navigation path, or
//! call terminal.

use crate::ast::ASTNode;
use crate::mir::builder::compound_assignment::{
    lower_prepared_raw_compound_assignment_with_port_v1, PreparedRawCompoundAssignmentV1,
};
use crate::mir::builder::enum_match_scopebox::PreparedRawScopeBoxV1;
use crate::mir::builder::fields::{
    lower_prepared_raw_field_assignment_with_port_v1, PreparedRawFieldAssignmentV1,
};
use crate::mir::builder::indexing::{
    lower_prepared_raw_index_assignment_with_port_v1, PreparedRawIndexAssignmentV1,
};
use crate::mir::builder::raw_structured_child_scope::RawStructuredChildScopePortV1;
use crate::mir::builder::recursive_child_lowering::drive_legacy_body_v1;
use crate::mir::builder::stmts::variable_assignment_completion::RawNoDisplacedHomeV1;
use crate::mir::builder::stmts::task_scope_stmt::{
    lower_prepared_raw_task_scope_with_port_v1, PreparedRawTaskScopeV1,
};
use crate::mir::builder::stmts::{
    drive_local_statement_v1, drive_value_return_statement_v1, drive_variable_assignment_v1,
    lower_raw_value_return_after_probe_v1, RawLegacyLocalInputV1, RawLegacyValueReturnInputV1,
    RawLegacyVariableAssignmentInputV1,
};
use crate::mir::resolved_semantics::ExprChildRoleV1;
use crate::mir::{MirBuilder, ValueId};
use std::ops::ControlFlow;

use super::RawExpressionDispatchPortV1;

pub(super) enum StatementSurfaceDispatch {
    Lowered(ValueId),
    RegularExpression(ASTNode),
}

struct PreparedRawOrdinaryAssignmentV1 {
    route: PreparedRawOrdinaryAssignmentRouteV1,
}

enum PreparedRawOrdinaryAssignmentRouteV1 {
    Variable {
        input: RawLegacyVariableAssignmentInputV1,
        value_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    },
    Field {
        prepared: PreparedRawFieldAssignmentV1,
        receiver_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        value_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    },
    Index {
        prepared: PreparedRawIndexAssignmentV1,
        target_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        index_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        value_source: crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    },
    Unsupported,
}

impl PreparedRawOrdinaryAssignmentV1 {
    fn prepare<Port: RawExpressionDispatchPortV1>(
        builder: &MirBuilder,
        port: &mut Port,
        statement: ASTNode,
        destination: Option<RawNoDisplacedHomeV1>,
    ) -> Result<Self, String> {
        let ASTNode::Assignment { target, .. } = &statement else {
            unreachable!("ordinary assignment dispatch")
        };
        if destination.is_some() && !matches!(target.as_ref(), ASTNode::Variable { .. }) {
            return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
        }
        let route = match target.as_ref() {
            ASTNode::Variable { .. } => {
                let value_source = port.prepare_expression_child_source_v1(
                    &statement,
                    ExprChildRoleV1::AssignmentValue,
                )?;
                let ASTNode::Assignment { target, value, .. } = statement else {
                    unreachable!()
                };
                let ASTNode::Variable { name, .. } = *target else {
                    unreachable!()
                };
                PreparedRawOrdinaryAssignmentRouteV1::Variable {
                    input: RawLegacyVariableAssignmentInputV1::new(name, *value).with_no_displaced_home(destination),
                    value_source,
                }
            }
            ASTNode::FieldAccess { .. } => {
                let (receiver_source, value_source) = prepare_field_write_child_sources_v1(
                    port,
                    &statement,
                    target,
                    ExprChildRoleV1::AssignmentTarget,
                    ExprChildRoleV1::AssignmentValue,
                )?;
                let ASTNode::Assignment { target, value, .. } = statement else {
                    unreachable!()
                };
                let ASTNode::FieldAccess { object, field, .. } = *target else {
                    unreachable!()
                };
                PreparedRawOrdinaryAssignmentRouteV1::Field {
                    prepared: PreparedRawFieldAssignmentV1::prepare(builder, *object, field, *value)?,
                    receiver_source,
                    value_source,
                }
            }
            ASTNode::Index { .. } => {
                let (target_source, index_source, value_source) =
                    prepare_index_write_child_sources_v1(
                        port,
                        &statement,
                        target,
                        ExprChildRoleV1::AssignmentTarget,
                        ExprChildRoleV1::AssignmentValue,
                    )?;
                let ASTNode::Assignment { target, value, .. } = statement else {
                    unreachable!()
                };
                let ASTNode::Index { target, index, .. } = *target else {
                    unreachable!()
                };
                PreparedRawOrdinaryAssignmentRouteV1::Index {
                    prepared: PreparedRawIndexAssignmentV1::prepare(*target, *index, *value),
                    target_source,
                    index_source,
                    value_source,
                }
            }
            _ => PreparedRawOrdinaryAssignmentRouteV1::Unsupported,
        };
        Ok(Self { route })
    }
}

fn with_write_target_source_v1<Port, Output>(
    port: &mut Port,
    statement: &ASTNode,
    target_role: ExprChildRoleV1,
    project: impl FnOnce(&mut Port) -> Result<Output, String>,
) -> Result<Output, String>
where
    Port: RawExpressionDispatchPortV1,
{
    let target_source = port.prepare_expression_child_source_v1(statement, target_role)?;
    port.with_prepared_child_source_v1(target_source, project)
}

fn prepare_field_write_child_sources_v1<Port>(
    port: &mut Port,
    statement: &ASTNode,
    target: &ASTNode,
    target_role: ExprChildRoleV1,
    value_role: ExprChildRoleV1,
) -> Result<
    (
        crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    ),
    String,
>
where
    Port: RawExpressionDispatchPortV1,
{
    let receiver = with_write_target_source_v1(port, statement, target_role, |port| {
        port.prepare_expression_child_source_v1(target, ExprChildRoleV1::Receiver)
    })?;
    let value = port.prepare_expression_child_source_v1(statement, value_role)?;
    Ok((receiver, value))
}

fn prepare_index_write_child_sources_v1<Port>(
    port: &mut Port,
    statement: &ASTNode,
    target: &ASTNode,
    target_role: ExprChildRoleV1,
    value_role: ExprChildRoleV1,
) -> Result<
    (
        crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
        crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1,
    ),
    String,
>
where
    Port: RawExpressionDispatchPortV1,
{
    let (index_target, index_subscript) =
        with_write_target_source_v1(port, statement, target_role, |port| {
            Ok::<_, String>((
                port.prepare_expression_child_source_v1(target, ExprChildRoleV1::IndexTarget)?,
                port.prepare_expression_child_source_v1(target, ExprChildRoleV1::IndexSubscript)?,
            ))
        })?;
    let value = port.prepare_expression_child_source_v1(statement, value_role)?;
    Ok((index_target, index_subscript, value))
}

fn lower_prepared_raw_ordinary_assignment_with_port_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    prepared: PreparedRawOrdinaryAssignmentV1,
) -> Result<ValueId, String>
where
    Port: RawExpressionDispatchPortV1,
{
    match prepared.route {
        PreparedRawOrdinaryAssignmentRouteV1::Variable {
            input,
            value_source,
        } => {
            let mut scoped =
                RawStructuredChildScopePortV1::new(port, vec![value_source], Vec::new());
            let value = drive_variable_assignment_v1(builder, &mut scoped, &input)?;
            scoped.complete_exact_demands_v1()?;
            Ok(value)
        }
        PreparedRawOrdinaryAssignmentRouteV1::Field {
            prepared,
            receiver_source,
            value_source,
        } => {
            let mut scoped = RawStructuredChildScopePortV1::new(
                port,
                vec![receiver_source, value_source],
                Vec::new(),
            );
            let value =
                lower_prepared_raw_field_assignment_with_port_v1(builder, &mut scoped, prepared)?;
            scoped.complete_exact_demands_v1()?;
            Ok(value)
        }
        PreparedRawOrdinaryAssignmentRouteV1::Index {
            prepared,
            target_source,
            index_source,
            value_source,
        } => {
            let mut scoped = RawStructuredChildScopePortV1::new(
                port,
                vec![target_source, index_source, value_source],
                Vec::new(),
            );
            let value =
                lower_prepared_raw_index_assignment_with_port_v1(builder, &mut scoped, prepared)?;
            scoped.complete_exact_demands_v1()?;
            Ok(value)
        }
        PreparedRawOrdinaryAssignmentRouteV1::Unsupported => {
            Err("Complex assignment targets not yet supported".to_string())
        }
    }
}

/// Both raw statement and value contexts cross the same loop entry.
pub(in crate::mir::builder) fn lower_loop_surface_v1(
    builder: &mut MirBuilder,
    port: &mut impl crate::mir::builder::raw_loop_child_port::RawLoopChildEntryPortV1,
    node: ASTNode,
) -> Result<ControlFlow<Option<ValueId>, ASTNode>, String> {
    match node {
        node @ ASTNode::Loop { .. } => port.lower_loop(builder, node).map(ControlFlow::Break),
        node => Ok(ControlFlow::Continue(node)),
    }
}

pub(super) fn try_build_with_port_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    ast: ASTNode,
    destination: Option<RawNoDisplacedHomeV1>,
) -> Result<StatementSurfaceDispatch, String>
where
    Port: RawExpressionDispatchPortV1,
{
    if destination.is_some() && !matches!(&ast, ASTNode::Assignment { .. }) {
        return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
    }
    let ast = match lower_loop_surface_v1(builder, port, ast)? {
        ControlFlow::Continue(ast) => ast,
        ControlFlow::Break(result) => return Ok(StatementSurfaceDispatch::Lowered(
            result.ok_or("[freeze:contract][program/expression-value-missing]")?,
        )),
    };
    match ast {
        node @ ASTNode::Program { .. } => {
            let tail = lower_program_body_with_port_v1(builder, port, node)?;
            let (ControlFlow::Continue(value) | ControlFlow::Break(value)) = tail;
            let value = value.ok_or("[freeze:contract][program/expression-value-missing]")?;
            Ok(StatementSurfaceDispatch::Lowered(value))
        }
        node @ ASTNode::ScopeBox { .. } => {
            let source = port.prepare_body_child_source_v1(
                &node,
                crate::mir::resolved_semantics::BodyChildRoleV1::ScopeBody,
            )?;
            let ASTNode::ScopeBox { body, .. } = node else {
                unreachable!()
            };
            let mut scoped = crate::mir::builder::raw_structured_child_scope::
                RawStructuredChildScopePortV1::for_body(port, source);
            Ok(StatementSurfaceDispatch::Lowered(
                builder.lower_prepared_raw_scopebox_with_port_v1(
                    &mut scoped,
                    PreparedRawScopeBoxV1::prepare(body),
                )?,
            ))
        }
        node @ ASTNode::TaskScope { .. } => {
            let source = port.prepare_body_child_source_v1(
                &node,
                crate::mir::resolved_semantics::BodyChildRoleV1::TaskScopeBody,
            )?;
            let ASTNode::TaskScope {
                body,
                source_keyword,
                ..
            } = node
            else {
                unreachable!()
            };
            let prepared = PreparedRawTaskScopeV1::prepare(body, source_keyword)?;
            let mut scoped = crate::mir::builder::raw_structured_child_scope::
                RawStructuredChildScopePortV1::for_body(port, source);
            Ok(StatementSurfaceDispatch::Lowered(
                lower_prepared_raw_task_scope_with_port_v1(builder, &mut scoped, prepared)?,
            ))
        }
        ASTNode::ContextScope {
            source_keyword,
            name,
            ..
        } => Err(format!(
            "[freeze:contract][mir_builder/context_scope_lowering_missing] spelling={} name={} context propagation is owned by CONC-CONTEXT-002",
            source_keyword, name
        )),
        node @ ASTNode::Print { .. } => {
            Ok(StatementSurfaceDispatch::Lowered(
                crate::mir::builder::stmts::print_stmt::lower_raw_print_statement_with_port_v1(
                builder,
                port,
                    node,
                )?,
            ))
        }
        node @ ASTNode::If { .. } => {
            use crate::mir::resolved_semantics::{BodyChildRoleV1, ExprChildRoleV1};
            let condition =
                port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::IfCondition)?;
            let then_source =
                port.prepare_body_child_source_v1(&node, BodyChildRoleV1::IfThen)?;
            let else_source = match &node {
                ASTNode::If {
                    else_body: Some(_), ..
                } => Some(
                    port.prepare_body_child_source_v1(&node, BodyChildRoleV1::IfElse)?,
                ),
                _ => None,
            };
            let ASTNode::If {
                condition: condition_node,
                then_body,
                else_body,
                ..
            } = node
            else {
                unreachable!()
            };
            let mut scoped =
                crate::mir::builder::raw_structured_child_scope::RawStructuredChildScopePortV1::new(
                    port,
                    vec![condition],
                    [Some(then_source), else_source]
                        .into_iter()
                        .flatten()
                        .collect(),
                );
            let value = builder.cf_if_with_port_v1(&mut scoped, *condition_node, then_body, else_body)?;
            scoped.complete_exact_demands_v1()?;
            Ok(StatementSurfaceDispatch::Lowered(
                value.ok_or("[freeze:contract][if-form/expression-value-missing]")?,
            ))
        }
        node @ ASTNode::Assignment { .. } => {
            if let Some(store) = port.take_construction_store_v1()? {
                if destination.is_some() {
                    return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
                }
                let rhs = if matches!(
                    store.rhs(),
                    crate::mir::normal_callable_semantic_package::ConstructionStoreRhsV1::ProviderConstruction { .. }
                ) {
                    // The proven provider `new` emits its own checked
                    // intrinsic inside emit_construction_store — it must run
                    // inside the assignment-value child source so the exact
                    // provider site stays bound, the same discipline the
                    // generic field-store path uses for its RHS.
                    let builder_reborrow = &mut *builder;
                    with_write_target_source_v1(
                        port,
                        &node,
                        ExprChildRoleV1::AssignmentValue,
                        move |port| {
                            port.emit_construction_store_v1(builder_reborrow, store, None)
                        },
                    )?
                } else {
                    port.emit_construction_store_v1(builder, store, None)?
                };
                return Ok(StatementSurfaceDispatch::Lowered(rhs));
            }
            // A counted local holder's index assignment is its checked Set.
            if destination.is_none()
                && matches!(&node, ASTNode::Assignment { target, .. } if matches!(target.as_ref(), ASTNode::Index { .. }))
                && port.try_emit_owned_array_index_write(builder)?
            {
                return Ok(StatementSurfaceDispatch::Lowered(crate::mir::builder::emission::constant::emit_void(builder)?));
            }
            let prepared = PreparedRawOrdinaryAssignmentV1::prepare(builder, port, node, destination)?;
            Ok(StatementSurfaceDispatch::Lowered(
                lower_prepared_raw_ordinary_assignment_with_port_v1(builder, port, prepared)?,
            ))
        }
        node @ ASTNode::CompoundAssignment { .. } => {
            let child_sources = match &node {
                ASTNode::CompoundAssignment { target, .. }
                    if matches!(target.as_ref(), ASTNode::Variable { .. }) =>
                {
                    Some(vec![port.prepare_expression_child_source_v1(
                        &node,
                        ExprChildRoleV1::CompoundAssignmentValue,
                    )?])
                }
                ASTNode::CompoundAssignment { target, .. }
                    if matches!(target.as_ref(), ASTNode::FieldAccess { .. }) =>
                {
                    let (receiver, value) = prepare_field_write_child_sources_v1(
                        port,
                        &node,
                        target,
                        ExprChildRoleV1::CompoundAssignmentTarget,
                        ExprChildRoleV1::CompoundAssignmentValue,
                    )?;
                    Some(vec![receiver, value])
                }
                ASTNode::CompoundAssignment { target, .. }
                    if matches!(target.as_ref(), ASTNode::Index { .. }) =>
                {
                    let (index_target, index_subscript, value) =
                        prepare_index_write_child_sources_v1(
                            port,
                            &node,
                            target,
                            ExprChildRoleV1::CompoundAssignmentTarget,
                            ExprChildRoleV1::CompoundAssignmentValue,
                        )?;
                    Some(vec![index_target, index_subscript, value])
                }
                _ => None,
            };
            let ASTNode::CompoundAssignment {
                target,
                operator,
                value,
                ..
            } = node
            else {
                unreachable!("matched CompoundAssignment")
            };
            let prepared =
                PreparedRawCompoundAssignmentV1::prepare(*target, operator, *value);
            let value = match child_sources {
                Some(sources) => {
                    let mut scoped =
                        RawStructuredChildScopePortV1::new(port, sources, Vec::new());
                    let value = lower_prepared_raw_compound_assignment_with_port_v1(
                        builder,
                        &mut scoped,
                        prepared,
                    )?;
                    scoped.complete_exact_demands_v1()?;
                    value
                }
                None => lower_prepared_raw_compound_assignment_with_port_v1(
                    builder, port, prepared,
                )?,
            };
            Ok(StatementSurfaceDispatch::Lowered(value))
        }
        node @ ASTNode::Return { .. } => {
            Ok(StatementSurfaceDispatch::Lowered(
                build_return_with_port_v1(builder, port, node)?,
            ))
        }
        node @ ASTNode::Local { .. } => {
            let input = RawLegacyLocalInputV1::new(node);
            let value = drive_local_statement_v1(builder, port, input)?;
            Ok(StatementSurfaceDispatch::Lowered(value))
        }
        ASTNode::Outbox { variables, .. } => Ok(StatementSurfaceDispatch::Lowered(
            crate::mir::builder::stmts::variable_stmt::build_outbox_statement_with_receipt_v1(
                builder,
                variables.clone(),
            )?
            .result(),
        )),
        ASTNode::Nowait {
            variable,
            expression,
            ..
        } => Ok(StatementSurfaceDispatch::Lowered(
            crate::mir::builder::stmts::async_stmt::build_nowait_statement_with_port_v1(
                builder,
                port,
                variable,
                *expression,
            )?,
        )),
        ASTNode::UsingStatement { .. } => Ok(StatementSurfaceDispatch::Lowered(
            crate::mir::builder::emission::constant::emit_void(builder)?,
        )),
        ast => Ok(StatementSurfaceDispatch::RegularExpression(ast)),
    }
}

fn build_return_with_port_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    statement: ASTNode,
) -> Result<ValueId, String>
where
    Port: RawExpressionDispatchPortV1,
{
    if port.prepare_root_home_exit()? {
        if let Some(value) = port.emit_terminal_i64_call_exit(builder)? {
            return Ok(value);
        }
        if let Some(value) = port.emit_terminal_map_get_return(builder)? {
            return Ok(value);
        }

        if let Some(value) = port.emit_terminal_scalar_literal_return(builder)? {
            return port.emit_root_home_exit(builder, value);
        }

        let value = match &statement {
            ASTNode::Return { value: Some(_), .. } => {
                let source = port
                    .prepare_expression_child_source_v1(&statement, ExprChildRoleV1::ReturnValue)?;
                let mut scoped = RawStructuredChildScopePortV1::new(port, vec![source], Vec::new());
                let value = lower_raw_value_return_after_probe_v1(
                    builder,
                    &mut scoped,
                    RawLegacyValueReturnInputV1::new(statement),
                )?;
                scoped.complete_exact_demands_v1()?;
                value
            }
            ASTNode::Return { value: None, .. } => {
                return port.emit_root_home_unit_exit(builder);
            }
            _ => return Err("[freeze:contract][root-home-exit/not-return]".into()),
        };
        return port.emit_root_home_exit(builder, value);
    }
    match &statement {
        ASTNode::Return { value: Some(_), .. } => {
            if let Some(value) = port.emit_terminal_scalar_literal_return(builder)? {
                // The sealed helper emitted `Const literal` and consumed the
                // relation — the generic path still owes the physical Return:
                // `prepare_root_home_exit` answers all-or-nothing per
                // function, so an unready sibling exit leaves this site on
                // the generic lane where a yielded `Lowered` value inside a
                // branch would silently merge instead of returning.
                let emitted = crate::mir::builder::stmts::return_stmt::emit_return_from_value(
                    builder, value,
                )?;
                port.complete_terminal_scalar_literal_return(builder)?;
                return Ok(emitted);
            }

            let input = RawLegacyValueReturnInputV1::new(statement);
            drive_value_return_statement_v1(builder, port, input, |builder, port, input| {
                let source = port.prepare_expression_child_source_v1(
                    input.statement(),
                    ExprChildRoleV1::ReturnValue,
                )?;
                let mut scoped = RawStructuredChildScopePortV1::new(port, vec![source], Vec::new());
                let value = lower_raw_value_return_after_probe_v1(builder, &mut scoped, input)?;
                scoped.complete_exact_demands_v1()?;
                Ok(value)
            })
        }
        ASTNode::Return { value: None, .. } => {
            crate::mir::builder::stmts::return_stmt::build_void_return_statement(builder)
        }
        _ => Err("[freeze:contract][return-descent/requires-return]".to_owned()),
    }
}

pub(in crate::mir::builder) fn lower_program_body_with_port_v1<Port>(
    builder: &mut MirBuilder, port: &mut Port, node: ASTNode,
) -> Result<ControlFlow<Option<ValueId>, Option<ValueId>>, String>
where
    Port: RawExpressionDispatchPortV1,
{
    let source = port.prepare_body_child_source_v1(
        &node,
        crate::mir::resolved_semantics::BodyChildRoleV1::ProgramBody,
    )?;
    let ASTNode::Program { statements, .. } = node else {
        unreachable!()
    };
    let mut scoped = RawStructuredChildScopePortV1::for_body(port, source);
    let result = drive_legacy_body_v1(builder, &mut scoped, statements)?;
    scoped.complete_exact_demands_v1()?;
    if builder.checked_current_block_terminated()? {
        Ok(ControlFlow::Break(result))
    } else {
        Ok(ControlFlow::Continue(result))
    }
}
