//! Raw AST expression dispatcher.
//!
//! RAWPORT0 keeps exactly one AST match tree here. Every remaining caller
//! supplies its child port directly; do not add a second matcher or facade.
mod block_expr;
mod explicit_extern_source_port;
mod nonmain_static_box_lifecycle;
mod statement_surface;
mod static_box_state;
use super::stmts::variable_assignment_completion::RawNoDisplacedHomeV1;
#[cfg(test)]
mod tests;

pub(in crate::mir::builder) fn unsupported_raw_ast_node_error_v1(ast: &ASTNode) -> String {
    format!("Unsupported AST node type: {:?}", ast)
}

pub(in crate::mir::builder) fn legacy_lambda_surface_retired_v1() -> String {
    "[freeze:contract][LegacyLambdaSurfaceRetired]: legacy fn(...) {...} expressions are retired; explicit-capture fn[captures](...): T remains reserved".to_owned()
}

use self::block_expr::{lower_prepared_raw_block_expr_with_port_v1, PreparedRawBlockExprV1};
use self::explicit_extern_source_port::ExplicitExternSourcePortV1;
pub(in crate::mir::builder) use self::nonmain_static_box_lifecycle::PreparedRawNonMainStaticBoxLifecycleV1;
use super::builder_build::PreparedRawNewExpressionV1;
use super::calls::{
    lower_prepared_raw_explicit_extern_call_with_port_v1,
    lower_prepared_raw_function_preflight_with_port_v1, BrandConstructorSourcePortV1,
    MethodCallDescentPortV1, PreparedRawExplicitExternCallV1, PreparedRawFromCallV1,
    PreparedRawFunctionPreflightV1, RawLegacyMethodCallInputV1,
};
use super::enum_variant_source_demand::EnumVariantSourceDemandPortV1;
use super::fields::PreparedRawFieldReadV1;
use super::indexing::PreparedRawIndexReadV1;
use super::instance_box_declaration_lifecycle::PreparedInstanceBoxDeclarationLifecycleV1;
use super::me_call_header_observation::MethodCallLoweringPortV1;
use super::ops::{
    drive_ordinary_binary_expression_v1, drive_short_circuit_expression_v1,
    lower_prepared_raw_unary_with_port_v1, BinaryExpressionDescentPortV1, PreparedRawUnaryV1,
    RawLegacyBinaryInputV1, RawLegacyShortCircuitInputV1, ShortCircuitExpressionDescentPortV1,
};
use super::raw_structured_child_scope::RawStructuredChildScopePortV1;
use super::recursive_child_lowering::drive_legacy_expression_v1;
use super::record_literal_source_demand::RecordLiteralSourceDemandPortV1;
use super::recursive_child_lowering::{
    DirectCallDispositionPortV1, RawAstChildLoweringPortV1, RawBoxMethodChildPortV1,
    RawFunctionHeaderLookupPortV1, RawLoopChildEntryPortV1,
    RawOrdinaryNewClaimPortV1, RecursiveChildLoweringPortV1,
};
use super::static_result_publication_ingress::StaticResultPublicationIngressPortV1;
use super::stmts::{
    drive_variable_assignment_v1, LocalStatementDescentPortV1, RawLegacyLocalInputV1,
    RawLegacyValueReturnInputV1, RawLegacyVariableAssignmentInputV1, ReturnStatementDescentPortV1,
    VariableAssignmentDescentPortV1,
};
use super::ValueId;
use crate::ast::{ASTNode, BinaryExpr, MethodCallExpr};
use crate::mir::resolved_semantics::ExprChildRoleV1;

pub(in crate::mir::builder) fn reject_sync_box_lowering_v1(name: &str) -> String {
    format!(
        "[freeze:contract][mir_builder/sync_box_lowering_missing] box={name} \
         sync box serialized runtime behavior is owned by CONC-SYNCBOX-003"
    )
}

/// Capability set consumed by the one raw AST expression match tree.
///
/// M0 progressively moves every recursive raw surface into this port. The
/// selected direct-call loan capability is now wired through the live
/// invocation port; remaining legacy surfaces stay explicit until their own
/// bounded cutovers. Do not add a second matcher or make this port a target
/// resolver.
pub(in crate::mir::builder) trait RawExpressionDispatchPortV1:
    RecursiveChildLoweringPortV1<
        BodyInput = Vec<ASTNode>,
        StatementInput = ASTNode,
        ExpressionInput = ASTNode,
    > + BinaryExpressionDescentPortV1<BinaryInput = RawLegacyBinaryInputV1>
    + ShortCircuitExpressionDescentPortV1<ShortCircuitInput = RawLegacyShortCircuitInputV1>
    + MethodCallDescentPortV1<MethodCallInput = RawLegacyMethodCallInputV1>
    + RawFunctionHeaderLookupPortV1
    + RawOrdinaryNewClaimPortV1
    + MethodCallLoweringPortV1
    + LocalStatementDescentPortV1<LocalInput = RawLegacyLocalInputV1>
    + VariableAssignmentDescentPortV1<VariableAssignmentInput = RawLegacyVariableAssignmentInputV1>
    + ReturnStatementDescentPortV1<ReturnInput = RawLegacyValueReturnInputV1>
    + RawBoxMethodChildPortV1
    + RawLoopChildEntryPortV1
    + RecordLiteralSourceDemandPortV1
    + EnumVariantSourceDemandPortV1

    + ExplicitExternSourcePortV1
    + BrandConstructorSourcePortV1
    + DirectCallDispositionPortV1
    + StaticResultPublicationIngressPortV1
{
}

trait RawPreparedFieldReadLoweringPortV1: RawAstChildLoweringPortV1 {
    fn lower_prepared_field_read_v1(
        &mut self,
        builder: &mut super::MirBuilder,
        prepared: PreparedRawFieldReadV1,
    ) -> Result<ValueId, String>;
}

impl<Port> RawPreparedFieldReadLoweringPortV1 for Port
where
    Port: RawAstChildLoweringPortV1,
{
    fn lower_prepared_field_read_v1(
        &mut self,
        builder: &mut super::MirBuilder,
        prepared: PreparedRawFieldReadV1,
    ) -> Result<ValueId, String> {
        builder.lower_prepared_raw_field_read_with_port_v1(self, prepared)
    }
}

impl<Port> RawExpressionDispatchPortV1 for Port where
    Port: RecursiveChildLoweringPortV1<
            BodyInput = Vec<ASTNode>,
            StatementInput = ASTNode,
            ExpressionInput = ASTNode,
        > + BinaryExpressionDescentPortV1<BinaryInput = RawLegacyBinaryInputV1>
        + ShortCircuitExpressionDescentPortV1<ShortCircuitInput = RawLegacyShortCircuitInputV1>
        + MethodCallDescentPortV1<MethodCallInput = RawLegacyMethodCallInputV1>
        + RawFunctionHeaderLookupPortV1
        + RawOrdinaryNewClaimPortV1
        + MethodCallLoweringPortV1
        + LocalStatementDescentPortV1<LocalInput = RawLegacyLocalInputV1>
        + VariableAssignmentDescentPortV1<
            VariableAssignmentInput = RawLegacyVariableAssignmentInputV1,
        > + ReturnStatementDescentPortV1<ReturnInput = RawLegacyValueReturnInputV1>
        + RawBoxMethodChildPortV1
        + RawLoopChildEntryPortV1
        + RecordLiteralSourceDemandPortV1
        + EnumVariantSourceDemandPortV1

        + ExplicitExternSourcePortV1
        + BrandConstructorSourcePortV1
        + DirectCallDispositionPortV1
        + StaticResultPublicationIngressPortV1
        + super::recursive_child_lowering_port::QualifiedStaticMethodHandoffPortV1
{
}

impl super::MirBuilder {
    /// The sole raw AST match tree, parameterized by its child descent.
    pub(in crate::mir::builder) fn build_expression_impl_with_port_v1<Port>(
        &mut self,
        port: &mut Port,
        ast: ASTNode,
    ) -> Result<ValueId, String>
    where
        Port: RawExpressionDispatchPortV1
            + super::recursive_child_lowering_port::QualifiedStaticMethodHandoffPortV1,
    {
        self.build_expression_with_assignment_destination(port, ast, None)
    }

    pub(in crate::mir::builder) fn build_expression_with_assignment_destination<Port>(
        &mut self,
        port: &mut Port,
        ast: ASTNode,
        destination: Option<RawNoDisplacedHomeV1>,
    ) -> Result<ValueId, String>
    where
        Port: RawExpressionDispatchPortV1
            + super::recursive_child_lowering_port::QualifiedStaticMethodHandoffPortV1,
    {
        // Track current source span for downstream instruction emission
        self.metadata_ctx.set_current_span(ast.span());
        if crate::config::env::builder_loopform_debug() {
            if matches!(ast, ASTNode::Loop { .. }) {
                let ring0 = hakorune_runtime::runtime::get_global_ring0();
                ring0.log.debug(&format!(
                    "[build_expression_impl] === ENTRY === processing Loop node"
                ));
            }
        }
        let ast = match statement_surface::try_build_with_port_v1(self, port, ast, destination)? {
            statement_surface::StatementSurfaceDispatch::Lowered(value) => return Ok(value),
            statement_surface::StatementSurfaceDispatch::RegularExpression(ast) => ast,
        };
        match ast {
            // Regular expressions
            ASTNode::Literal { value, .. } => self.build_literal_with_port_v1(port, value),

            node @ ASTNode::BinaryOp { .. } => {
                if port.try_emit_discarded_frame_v1(self)? {
                    return crate::mir::builder::emission::constant::emit_void(self);
                }
                let left_source =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::BinaryLeft)?;
                let right_source =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::BinaryRight)?;
                // Use BinaryExpr for clear destructuring (no behavior change)
                let e = BinaryExpr::try_from(node).expect("ASTNode::BinaryOp must convert");
                let left = *e.left;
                let right = *e.right;
                let mut scoped = RawStructuredChildScopePortV1::new(
                    port,
                    vec![left_source, right_source],
                    Vec::new(),
                );
                let result = match e.operator {
                    operator @ (crate::ast::BinaryOperator::And
                    | crate::ast::BinaryOperator::Or) => {
                        let input = RawLegacyShortCircuitInputV1::new(left, operator, right);
                        drive_short_circuit_expression_v1(self, &mut scoped, &input)
                    }
                    operator => {
                        let input = RawLegacyBinaryInputV1::new(left, operator, right);
                        drive_ordinary_binary_expression_v1(self, &mut scoped, &input)
                    }
                };
                scoped.complete_after_result_v1(result)
            }

            node @ ASTNode::CheckExpr { .. } => {
                let sources = match &node {
                    ASTNode::CheckExpr { items, .. } => items
                        .iter()
                        .enumerate()
                        .map(|(index, _)| {
                            port.prepare_expression_child_source_v1(
                                &node,
                                ExprChildRoleV1::CheckItem(index as u32),
                            )
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                    _ => unreachable!("check match arm retains its AST shape"),
                };
                let items = match node {
                    ASTNode::CheckExpr { items, .. } => items,
                    _ => unreachable!("check match arm retains its AST shape"),
                };
                self.build_check_expression_with_port_v1(port, items, sources)
            }

            node @ ASTNode::UnaryOp { .. } => {
                let source =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::UnaryOperand)?;
                let ASTNode::UnaryOp {
                    operator, operand, ..
                } = node
                else {
                    unreachable!("unary match arm retains its AST shape");
                };
                let prepared = PreparedRawUnaryV1::prepare(operator, *operand);
                port.with_prepared_child_source_v1(source, |port| {
                    lower_prepared_raw_unary_with_port_v1(self, port, prepared)
                })
            }

            ASTNode::Variable { name, .. } => self.build_variable_access(name.clone()),

            ASTNode::Me { .. } => port.lower_me_expression_v1(self),

            node @ ASTNode::MethodCall { .. } => {
                let ASTNode::MethodCall { method, arguments, .. } = &node else { unreachable!() };
                if port.try_emit_unit_discard(self, method, arguments.len())? {
                    return crate::mir::builder::emission::constant::emit_void(self);
                }
                if port.try_emit_owned_array_append(self, method, arguments.len())? {
                    return crate::mir::builder::emission::constant::emit_void(self);
                }
                let receiver_source =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::Receiver)?;
                let m = MethodCallExpr::try_from(node.clone())
                    .expect("ASTNode::MethodCall must convert");
                if let Some(value) = port.try_lower_map_read_method_call_v1(
                    self,
                    m.object.as_ref(),
                    &m.method,
                    m.arguments.as_slice(),
                    receiver_source.clone(),
                )? {
                    return Ok(value);
                }
                let input = RawLegacyMethodCallInputV1::with_receiver_source(
                    *m.object,
                    m.method,
                    m.arguments,
                    receiver_source,
                );
                self.build_method_call_from_input_with_claim_ingress_v1(port, &input)
            }

            node @ ASTNode::FromCall { .. } => {
                let receipt = port.enum_variant_admission_v1(&node)?;
                let ASTNode::FromCall { parent, method, .. } = &node else {
                    unreachable!("FromCall match arm keeps its AST shape")
                };
                if receipt.is_some() {
                    return Err(unsupported_raw_ast_node_error_v1(&node));
                }
                if self.comp_ctx.resolve_enum_variant(parent, method).is_some() {
                    return Err(unsupported_raw_ast_node_error_v1(&node));
                }
                let ASTNode::FromCall {
                    parent,
                    method,
                    arguments,
                    ..
                } = node
                else {
                    unreachable!("FromCall match arm keeps its AST shape")
                };
                let prepared = PreparedRawFromCallV1::prepare(self, parent, method, arguments)?;
                self.lower_prepared_raw_from_call_with_port_v1(port, prepared)
            }

            // Phase 152-A: Grouped assignment expression (x = expr)
            // Stage-3 only. Value/type same as rhs, side effect assigns to lhs.
            // Shares the variable-name Assignment descent owner and returns the SSA ValueId.
            node @ ASTNode::GroupedAssignmentExpr { .. } => {
                let value_source = port.prepare_expression_child_source_v1(
                    &node,
                    ExprChildRoleV1::GroupedAssignmentValue,
                )?;
                let ASTNode::GroupedAssignmentExpr { lhs, rhs, .. } = node else {
                    unreachable!("matched GroupedAssignmentExpr")
                };
                let input = RawLegacyVariableAssignmentInputV1::new(lhs, *rhs);
                let mut scoped =
                    RawStructuredChildScopePortV1::new(port, vec![value_source], Vec::new());
                let value = drive_variable_assignment_v1(self, &mut scoped, &input)?;
                scoped.complete_exact_demands_v1()?;
                Ok(value)
            }

            ASTNode::Index { target, index, .. } => {
                let prepared = PreparedRawIndexReadV1::prepare(self, *target, *index)?;
                self.lower_prepared_raw_index_read_with_port_v1(port, prepared)
            }

            ref node @ ASTNode::FunctionCall {
                ref name,
                ref arguments,
                ..
            } => {
                let authority = port.brand_call_authority_v1(node)?;
                let prepared = PreparedRawFunctionPreflightV1::prepare_with_brand_authority(
                    self,
                    name.clone(),
                    arguments.clone(),
                    authority,
                );
                lower_prepared_raw_function_preflight_with_port_v1(self, port, prepared)
            }

            ASTNode::ExplicitExternCall {
                target, arguments, ..
            } => {
                let resolved = port.resolved_explicit_extern_symbol_v1()?.ok_or_else(|| {
                    "[freeze:contract][explicit-extern/missing-resolved-relation]".to_owned()
                })?;
                let prepared =
                    PreparedRawExplicitExternCallV1::prepare(target, resolved, arguments)?;
                lower_prepared_raw_explicit_extern_call_with_port_v1(self, port, prepared)
            }


            ASTNode::Lambda { .. } => Err(legacy_lambda_surface_retired_v1()),

            ASTNode::BoxDeclaration {
                name,
                methods,
                is_static,
                fields,
                field_decls,
                constructors,
                init_fields,
                weak_fields,
                is_sync,
                ..
            } => {
                if is_sync {
                    return Err(reject_sync_box_lowering_v1(&name));
                }
                if is_static && name == "Main" {
                    port.lower_static_main_box(self, name.clone(), methods.clone())
                } else if is_static {
                    PreparedRawNonMainStaticBoxLifecycleV1::prepare(name, methods)
                        .lower_with_port_v1(self, port)
                } else {
                    // Instance box: register type and lower instance methods/ctors as functions
                    // Phase 285LLVM-1.1: Register with field information for LLVM harness
                    PreparedInstanceBoxDeclarationLifecycleV1::prepare(
                        &name,
                        &methods,
                        &fields,
                        &field_decls,
                        &constructors,
                        &init_fields,
                        &weak_fields,
                    )
                    .lower_raw_with_port_v1(self, port)?;
                    Ok(crate::mir::builder::emission::constant::emit_void(self)?)
                }
            }

            ref node @ ASTNode::FieldAccess {
                ref object,
                ref field,
                ..
            } => {
                let prepared = match port.prepare_terminal_field_read(object.as_ref().clone(), field)? {
                    Some(prepared) => prepared,
                    None => PreparedRawFieldReadV1::prepare(
                        self,
                        object.as_ref().clone(),
                        field.clone(),
                    ),
                };
                if !prepared.requires_receiver_source_v1() {
                    return port.lower_prepared_field_read_v1(self, prepared);
                }
                let receiver_source =
                    port.prepare_expression_child_source_v1(node, ExprChildRoleV1::Receiver)?;
                let mut scoped =
                    RawStructuredChildScopePortV1::new(port, vec![receiver_source], Vec::new());
                let result = scoped.lower_prepared_field_read_v1(self, prepared);
                scoped.complete_after_result_v1(result)
            }

            node @ ASTNode::New { .. } => {
                let ASTNode::New {
                    class,
                    arguments,
                    field_initializers,
                    ..
                } = &node
                else {
                    unreachable!("New arm retains the intact source node")
                };
                let mut prepared = PreparedRawNewExpressionV1::prepare(
                    self,
                    class.clone(),
                    arguments.clone(),
                    field_initializers.clone(),
                )?;
                prepared.prepare_ordinary_claim_v1(self, port)?;
                let argument_sources = (0..prepared.evaluated_argument_count())
                    .map(|index| {
                        let index = u32::try_from(index).map_err(|_| {
                            "[freeze:contract][ordinary-new/argument-index-overflow]"
                        })?;
                        port.prepare_expression_child_source_v1(
                            &node,
                            ExprChildRoleV1::CallArgument(index),
                        )
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let field_sources = (0..field_initializers.len())
                    .map(|index| {
                        let index = u32::try_from(index).map_err(|_| {
                            "[freeze:contract][ordinary-new/initializer-index-overflow]"
                        })?;
                        port.prepare_expression_child_source_v1(
                            &node,
                            ExprChildRoleV1::NewFieldInitializer(index),
                        )
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                // Prepared child source contexts issue no semantic claims.
                // A folded literal never enters the evaluation-demand queue.
                let mut sources = argument_sources;
                sources.extend(field_sources);
                let mut scoped = RawStructuredChildScopePortV1::new(port, sources, Vec::new());
                let result =
                    self.lower_prepared_raw_new_expression_with_port_v1(&mut scoped, prepared);
                scoped.complete_after_result_v1(result)
            }

            node @ ASTNode::ArrayLiteral { .. } => {
                let element_count = match &node {
                    ASTNode::ArrayLiteral { elements, .. } => elements.len(),
                    _ => unreachable!("array match arm retains its AST shape"),
                };
                let sources = (0..element_count)
                    .map(|index| {
                        port.prepare_expression_child_source_v1(
                            &node,
                            ExprChildRoleV1::ArrayElement(index as u32),
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // A selected Array literal is an acquisition: the same owned
                // construction, then each element once as a LiteralAppend.
                let acquisition = port.prepare_owned_array_construction("ArrayBox", 0, 0)?;
                if acquisition.as_ref().is_some_and(|prepared| prepared.literal_element_count_v1() != Some(element_count)) {
                    return Err("[freeze:contract][owned-array/construction-syntax-drift]".into());
                }
                let ASTNode::ArrayLiteral { elements, .. } = node else {
                    unreachable!("array match arm retains its AST shape")
                };
                let Some(prepared) = acquisition else {
                    let mut scoped =
                        super::raw_structured_child_scope::RawStructuredChildScopePortV1::new(
                            port,
                            sources,
                            Vec::new(),
                        );
                    let value = self.build_array_literal_with_port_v1(&mut scoped, elements)?;
                    scoped.complete_exact_demands_v1()?;
                    return Ok(value);
                };
                // Child literals are built from their proved trees, not re-read here.
                if let Some(children) = prepared.literal_child_elements_v1() {
                    let site = prepared.site();
                    let array = port.emit_owned_array_construction(self, prepared)?;
                    port.emit_owned_array_literal_children(self, &site, array, &children)?;
                    return Ok(array);
                }
                // A Text element is the holder row's static text; only the I64
                // elements are lowered as children.
                let texts: Vec<Option<String>> = (0..element_count)
                    .map(|index| prepared.literal_static_text_v1(index).map(str::to_owned))
                    .collect();
                let scalars: Vec<_> = (0..element_count).map(|index| prepared.literal_scalar_v1(index)).collect();
                // A Text element naming a Local is still read once; only a
                // String literal has nothing to read.
                let reads: Vec<bool> = elements.iter().zip(&texts)
                    .map(|(element, text)| text.is_none() || !matches!(element, ASTNode::Literal { .. }))
                    .collect();
                let sources = sources.into_iter().zip(&reads)
                    .filter_map(|(source, read)| read.then_some(source))
                    .collect();
                let site = prepared.site();
                let array = port.emit_owned_array_construction(self, prepared)?;
                let mut scoped =
                    super::raw_structured_child_scope::RawStructuredChildScopePortV1::new(
                        port,
                        sources,
                        Vec::new(),
                    );
                for (((element, text), scalar), read) in elements.into_iter().zip(texts).zip(scalars).zip(reads) {
                    use crate::mir::instruction::{ArrayElementWriteValueV1 as Value, StringInvokeOperand};
                    use crate::mir::resolved_semantics::CallableScalarKindV1 as Scalar;
                    let value = match text {
                        Some(utf8) => {
                            if read {
                                drive_legacy_expression_v1(self, &mut scoped, element)?;
                            }
                            Value::Text(StringInvokeOperand::StaticText { utf8 })
                        }
                        None => {
                            let lowered = drive_legacy_expression_v1(self, &mut scoped, element)?;
                            match scalar {
                                Some(Scalar::Bool) => Value::Bool(lowered),
                                Some(Scalar::Null) => Value::Null(lowered),
                                Some(Scalar::Float) => Value::F64(lowered),
                                _ => Value::Scalar(lowered),
                            }
                        }
                    };
                    scoped.child_mut().emit_owned_array_literal_append(self, &site, array, value)?;
                }
                scoped.complete_exact_demands_v1()?;
                Ok(array)
            }
            node @ ASTNode::MapLiteral { .. } => {
                let entry_count = match &node {
                    ASTNode::MapLiteral { entries, .. } => entries.len(),
                    _ => unreachable!("map match arm retains its AST shape"),
                };
                let sources = (0..entry_count)
                    .map(|index| {
                        port.prepare_expression_child_source_v1(
                            &node,
                            ExprChildRoleV1::MapEntryValue(index as u32),
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let ASTNode::MapLiteral { entries, .. } = node else {
                    unreachable!("map match arm retains its AST shape")
                };
                let mut scoped =
                    super::raw_structured_child_scope::RawStructuredChildScopePortV1::new(
                        port,
                        sources,
                        Vec::new(),
                    );
                let value = self.build_map_literal_with_port_v1(&mut scoped, entries)?;
                scoped.complete_exact_demands_v1()?;
                Ok(value)
            }

            node @ ASTNode::AwaitExpression { .. } => {
                let source =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::AwaitOperand)?;
                let ASTNode::AwaitExpression { expression, .. } = node else {
                    unreachable!("await match arm retains its AST shape");
                };
                port.with_prepared_child_source_v1(source, |port| {
                    super::stmts::async_stmt::build_await_expression_with_port_v1(
                        self,
                        port,
                        *expression,
                    )
                })
            }

            node @ ASTNode::RecordLiteral { .. } => {
                let receipt = port.record_literal_explicit_field_count_v1(&node)?;
                let sources = match receipt {
                    Some(field_count) => {
                        let ASTNode::RecordLiteral { fields, .. } = &node else {
                            unreachable!("record receipt query keeps its AST shape");
                        };
                        if fields.len() != field_count as usize {
                            return Err(
                                "[freeze:contract][script-record/receipt-cardinality]".to_owned()
                            );
                        }
                        Some(
                            (0..field_count)
                                .map(|index| {
                                    port.prepare_expression_child_source_v1(
                                        &node,
                                        ExprChildRoleV1::RecordFieldValue(index),
                                    )
                                })
                                .collect::<Result<Vec<_>, _>>()?,
                        )
                    }
                    None => None,
                };
                let ASTNode::RecordLiteral {
                    record_type_name,
                    fields,
                    ..
                } = node
                else {
                    unreachable!("record receipt query keeps its AST shape");
                };
                match sources {
                    Some(sources) => {
                        let mut scoped =
                            RawStructuredChildScopePortV1::new(port, sources, Vec::new());
                        let value = self.build_record_literal_value_with_port_v1(
                            &mut scoped,
                            record_type_name,
                            fields,
                        )?;
                        scoped.complete_exact_demands_v1()?;
                        Ok(value)
                    }
                    None => {
                        self.build_record_literal_value_with_port_v1(port, record_type_name, fields)
                    }
                }
            }
            ASTNode::RecordUpdate { base, updates, .. } => {
                self.build_record_update_value_with_port_v1(port, *base, updates)
            }

            node @ ASTNode::BlockExpr { .. } => {
                use crate::mir::resolved_semantics::{BodyChildRoleV1, ExprChildRoleV1};
                let prelude =
                    port.prepare_body_child_source_v1(&node, BodyChildRoleV1::BlockExprPrelude)?;
                let tail =
                    port.prepare_expression_child_source_v1(&node, ExprChildRoleV1::BlockExprTail)?;
                let ASTNode::BlockExpr {
                    prelude_stmts,
                    tail_expr,
                    ..
                } = node
                else {
                    unreachable!()
                };
                let prepared = PreparedRawBlockExprV1::prepare(prelude_stmts, *tail_expr)?;
                let mut scoped = super::raw_structured_child_scope::
                    RawStructuredChildScopePortV1::for_block_expression(port, prelude, tail);
                lower_prepared_raw_block_expr_with_port_v1(self, &mut scoped, prepared)
            }

            _ => Err(unsupported_raw_ast_node_error_v1(&ast)),
        }
    }
}
