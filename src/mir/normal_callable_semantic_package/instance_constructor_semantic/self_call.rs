//! Source proof for lending the current unpublished receiver to one Unit call.

use super::super::selected_mapping::VerifiedSelectedCallableBatchMapV1;
use super::*;
use crate::mir::callable_semantic_batch::{
    ResolvedCallableDeclarationModeV1, VerifiedResolvedCallableSemanticBatchV1,
};
use crate::mir::resolved_semantics::{
    BindingKindV1, BindingRefV1, BodyEffectKindV1, BodyExpressionShapeV1, BodyMeReceiverV1,
    OwnedExprSiteV1, ResolvedAssignmentFormV1, ResolvedAssignmentTargetV1, ResolvedLexicalRefV1,
    ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1,
};
use crate::parser::callable_parameter_source::ParserTransferKindV1;
use std::collections::BTreeSet;

use super::super::instance_constructor_non_escape::{
    capture_receiver_uses_v1, BirthReceiverNonEscapeIssueV1 as Issue, BirthReceiverUsesV1,
};

#[derive(Debug)]
pub(super) struct PendingBirthSelfCallV1 {
    site: SourceExprSiteV1,
    receiver_site: SourceExprSiteV1,
    receiver: BindingRefV1,
    prefix_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct VerifiedBirthSelfCallV1 {
    pub(in crate::mir::normal_callable_semantic_package) site: OwnedExprSiteV1,
    pub(in crate::mir::normal_callable_semantic_package) receiver_site: SourceExprSiteV1,
    pub(in crate::mir::normal_callable_semantic_package) receiver: BindingRefV1,
    pub(in crate::mir::normal_callable_semantic_package) key:
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    pub(in crate::mir::normal_callable_semantic_package) slot: u32,
    pub(in crate::mir::normal_callable_semantic_package) callee: FunctionOwnerIdV1,
    pub(in crate::mir::normal_callable_semantic_package) fields:
        BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>,
}

impl PendingBirthSelfCallV1 {
    pub(super) fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.receiver_site
    }

    pub(super) fn capture(
        input: ResolvedFunctionLoweringInputV1<'_>,
        shape: &VerifiedResolvedBodyShapeInventoryV1,
        receiver: &BirthReceiverUsesV1,
    ) -> Option<Self> {
        // Keep the already supported constructor forms and their refusal order.
        let unexplained = receiver.unproven_uses().next()?;
        let body = input.source().root_body().ok()?;
        let mut statements = body.statements();
        if matches!(statements.last(), Some(ASTNode::Return { value: None, .. })) {
            statements = &statements[..statements.len() - 1];
        }
        let (tail, prefix) = statements.split_last()?;
        if !matches!(tail, ASTNode::MethodCall { .. })
            || prefix
                .iter()
                .any(|stmt| !matches!(stmt, ASTNode::Assignment { .. }))
        {
            return None;
        }
        let statement = input.source().body_stmt(&body, prefix.len()).ok()?;
        let site = SourceExprSiteV1::from_node(statement.site().node().clone());
        let call = input.function().method_call(&site)?;
        if call.arity() != 0
            || !call.arguments().is_empty()
            || call.receiver_site() != unexplained
            || call.receiver()
                != ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(
                    receiver.receiver(),
                ))
            || !matches!(shape.expression_shape(unexplained),
                Some(BodyExpressionShapeV1::Me { receiver: BodyMeReceiverV1::Lexical(binding), .. })
                if *binding == receiver.receiver())
        {
            return None;
        }
        Some(Self {
            site,
            receiver_site: unexplained.clone(),
            receiver: receiver.receiver(),
            prefix_len: prefix.len(),
        })
    }

    pub(super) fn seal(
        self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        declaration: &ASTNode,
        definition: &CanonicalObjectDefinitionV1,
        object: CanonicalObjectIdV1,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
    ) -> Result<VerifiedBirthSelfCallV1, Issue> {
        let reject = || Issue::UnprovenUse {
            _site: self.receiver_site.clone(),
        };
        let call = input
            .function()
            .method_call(&self.site)
            .ok_or_else(reject)?;
        let ASTNode::BoxDeclaration { name, methods, .. } = declaration else {
            return Err(reject());
        };
        let method = methods
            .get_declaration(call.selector())
            .ok_or_else(reject)?;
        let (key, slot) =
            super::super::ordinary_new_coseal::lexical_instance_call::unique_instance_target(
                selected,
                name,
                call.selector(),
                call.arity(),
            )
            .ok_or_else(reject)?;
        let declaration = batch
            .declarations()
            .find(|row| row.batch_slot() == slot)
            .filter(|row| {
                row.mode() == ResolvedCallableDeclarationModeV1::InstanceBoxMethod
                    && row.parameter_count() == 0
                    && row.borrowed_result().is_none()
            })
            .ok_or_else(reject)?;
        if declaration.receiver_transfer() != ParserTransferKindV1::Ordinary {
            return Err(reject());
        }

        let shape = input.body_shape().ok_or_else(reject)?;
        let body = input.source().root_body().map_err(|_| reject())?;
        let field_id = |name: &str| {
            let ordinal = definition
                .fields()
                .iter()
                .position(|field| field.name == name && !field.is_weak)?;
            hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)
        };
        let mut writes = BTreeMap::new();
        for ordinal in 0..self.prefix_len {
            let stmt = input
                .source()
                .body_stmt(&body, ordinal)
                .map_err(|_| reject())?;
            let Some(row) = shape
                .assignment_sources()
                .iter()
                .find(|row| row.statement_site() == stmt.site())
            else {
                return Err(reject());
            };
            let Some(ResolvedAssignmentTargetV1::FieldWrite { receiver }) =
                input.function().assignment_target(row.target_site())
            else {
                return Err(reject());
            };
            if row.form() != ResolvedAssignmentFormV1::Plain
                || !matches!(shape.expression_shape(receiver), Some(BodyExpressionShapeV1::Me {
                    receiver: BodyMeReceiverV1::Lexical(binding), ..
                }) if *binding == self.receiver)
            {
                return Err(reject());
            }
            let Some(BodyExpressionShapeV1::FieldAccess { field, object, .. }) =
                shape.expression_shape(row.target_site())
            else {
                return Err(reject());
            };
            if object != receiver {
                return Err(reject());
            }
            writes.insert(field_id(field).ok_or_else(reject)?, row.value_site());
        }

        let fields = batch
            .with_lowering_input_and_source_identity(slot, |callee, identity| {
                if !std::ptr::eq(callee.source().root(), method)
                    || identity.owner() != callee.owner()
                    || callee.owner() != declaration.owner()
                    || !declaration.same_declaration_identity(identity.identity())
                    || identity.method_source_observation().is_none()
                {
                    return Err(reject());
                }
                let shape = callee.body_shape().ok_or_else(reject)?;
                let receiver = capture_receiver_uses_v1(callee.function(), shape, callee.forest())?;
                receiver.verify_non_escape()?;
                if verify_function_completion_v1(callee)
                    .map_err(|_| reject())?
                    .returns_value()
                {
                    return Err(reject());
                }

                let class_at = |field: hakorune_mir_defs::CanonicalFieldRefV1| {
                    definition.fields()[field.declaration_ordinal() as usize]
                        .declared_type_name
                        .as_deref()
                };
                let mut reads = BTreeMap::new();
                for expression in shape.expressions() {
                    let BodyExpressionShapeV1::FieldAccess {
                        site,
                        object,
                        field,
                    } = expression
                    else {
                        continue;
                    };
                    if !receiver.is_receiver(object) {
                        return Err(reject());
                    }
                    let field = field_id(field)
                        .filter(|field| writes.contains_key(field))
                        .ok_or_else(|| Issue::UnprovenUse {
                            _site: site.clone(),
                        })?;
                    reads.insert(site.clone(), field);
                }
                for row in shape.statements() {
                    let statement = callee
                        .source()
                        .exact_stmt(row.site())
                        .map_err(|_| reject())?;
                    if !matches!(
                        statement.node(),
                        ASTNode::Local { .. }
                            | ASTNode::Assignment { .. }
                            | ASTNode::If { .. }
                            | ASTNode::Loop { .. }
                            | ASTNode::MethodCall { .. }
                            | ASTNode::Break { .. }
                            | ASTNode::Continue { .. }
                            | ASTNode::Return { value: None, .. }
                    ) {
                        return Err(Issue::UnprovenUse {
                            _site: SourceExprSiteV1::from_node(row.site().node().clone()),
                        });
                    }
                }
                // The monotone set rejects escape even after rebinding. For
                // a field lease, an alias itself must always denote this me.
                for row in callee.function().expression_source().initializers() {
                    if receiver.is_receiver_binding(row.binding())
                        && row
                            .initializer_site()
                            .is_none_or(|site| !receiver.is_receiver(site))
                    {
                        return Err(reject());
                    }
                }
                let scalar_fields = |site: &SourceExprSiteV1| {
                    matches!(
                        reads.get(site).and_then(|field| class_at(*field)),
                        Some("i64" | "usize")
                    )
                };
                // Establish scalar locals from their initializers before checking all
                // rebinds. Loop-carried scalar updates cannot introduce a new class.
                let mut scalars = BTreeSet::new();
                loop {
                    let count = scalars.len();
                    for row in callee.function().expression_source().initializers() {
                        if row.initializer_site().is_some_and(|site| {
                            scalar_expression(callee, site, &scalars, &scalar_fields)
                        }) {
                            scalars.insert(row.binding());
                        }
                    }
                    if count == scalars.len() {
                        break;
                    }
                }
                let scalar = |site: &SourceExprSiteV1| {
                    scalar_expression(callee, site, &scalars, &scalar_fields)
                };
                for row in shape.assignment_sources() {
                    match callee.function().assignment_target(row.target_site()) {
                        Some(ResolvedAssignmentTargetV1::BindingRebind(binding))
                            if matches!(
                                callee
                                    .function()
                                    .binding(*binding)
                                    .map(|binding| binding.kind()),
                                Some(BindingKindV1::Local { .. })
                            ) && (!scalars.contains(binding) || scalar(row.value_site()))
                                && (!receiver.is_receiver_binding(*binding)
                                    || (row.form() == ResolvedAssignmentFormV1::Plain
                                        && receiver.is_receiver(row.value_site()))) => {}
                        Some(ResolvedAssignmentTargetV1::FieldWrite { .. })
                            if row.form() == ResolvedAssignmentFormV1::Plain
                                && reads
                                    .get(row.target_site())
                                    .and_then(|field| class_at(*field))
                                    == Some("i64")
                                && scalar(row.value_site()) => {}
                        _ => {
                            return Err(Issue::UnprovenUse {
                                _site: row.target_site().clone(),
                            })
                        }
                    }
                }
                for effect in shape.effects() {
                    match effect.kind {
                        BodyEffectKindV1::Write => {}
                        BodyEffectKindV1::Call => {
                            let Some(call) = callee.function().method_call(&effect.site) else {
                                return Err(Issue::UnprovenUse {
                                    _site: effect.site.clone(),
                                });
                            };
                            let allowed = array_set_is_local_v1(callee, call, &scalar, |site| {
                                let field = *reads.get(site)?;
                                let class = class_at(field)?;
                                if !matches!(class, "ArrayBox" | "DirectArrayI64")
                                    || !matches!(
                                        batch.ordinary_box_coverage().row_for(class),
                                        Ok(None)
                                    )
                                {
                                    return None;
                                }
                                let new = input
                                    .function()
                                    .expression_source()
                                    .construction(writes[&field])?;
                                (new.class() == class
                                    && new.arguments().is_empty()
                                    && new.field_initializers().is_empty())
                                .then_some(())
                            });
                            if !allowed {
                                return Err(Issue::UnprovenUse {
                                    _site: effect.site.clone(),
                                });
                            }
                        }
                        _ => {
                            return Err(Issue::UnprovenUse {
                                _site: effect.site.clone(),
                            })
                        }
                    }
                }
                Ok(reads.into_values().collect())
            })
            .map_err(|_| reject())??;

        Ok(VerifiedBirthSelfCallV1 {
            site: OwnedExprSiteV1::new(input.owner(), self.site),
            receiver_site: self.receiver_site,
            receiver: self.receiver,
            key,
            slot,
            callee: declaration.owner(),
            fields,
        })
    }
}

fn array_set_is_local_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
    scalar: &impl Fn(&SourceExprSiteV1) -> bool,
    array_field: impl Fn(&SourceExprSiteV1) -> Option<()>,
) -> bool {
    use crate::mir::core_method_op::CoreMethodOp;
    if !crate::mir::core_method_result_kind::lookup_core_method_result_row_v2(
        "ArrayBox",
        call.selector(),
        call.arity(),
    )
    .is_some_and(|row| row.op == CoreMethodOp::ArraySet)
    {
        return false;
    }
    let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
        call.receiver()
    else {
        return false;
    };
    if !super::super::ordinary_new_coseal::result_class_claim::binding_is_unrebound(
        input.function(),
        binding,
    ) {
        return false;
    }
    let Some(site) = input
        .function()
        .expression_source()
        .sole_initializer(binding)
        .and_then(|row| row.initializer_site())
    else {
        return false;
    };
    if array_field(site).is_none() {
        return false;
    }
    call.arguments()
        .iter()
        .all(|argument| scalar(argument.site()))
}

fn scalar_expression(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
    scalar_bindings: &BTreeSet<BindingRefV1>,
    scalar_field: &impl Fn(&SourceExprSiteV1) -> bool,
) -> bool {
    use crate::ast::{LiteralValue, UnaryOperator};
    use crate::mir::resolved_semantics::ExprChildRoleV1 as Child;
    let source = input.source();
    let Ok(expr) = source.expr_at(&OwnedExprSiteV1::new(input.owner(), site.clone())) else {
        return false;
    };
    let child = |role| {
        source.child_expr_from_expr(&expr, role).is_ok_and(|child| {
            scalar_expression(input, child.site(), scalar_bindings, scalar_field)
        })
    };
    match expr.node() {
        ASTNode::Literal {
            value: LiteralValue::Integer(_) | LiteralValue::Bool(_),
            ..
        } => true,
        ASTNode::Variable { .. } => {
            matches!(input.body_shape().and_then(|shape| shape.expression_shape(site)),
            Some(BodyExpressionShapeV1::Variable { resolved: ResolvedLexicalRefV1::Local(binding), .. })
                if scalar_bindings.contains(binding))
        }
        ASTNode::FieldAccess { .. } => scalar_field(site),
        ASTNode::BinaryOp { .. } => child(Child::BinaryLeft) && child(Child::BinaryRight),
        ASTNode::UnaryOp {
            operator: UnaryOperator::Minus | UnaryOperator::Not | UnaryOperator::BitNot,
            ..
        } => child(Child::UnaryOperand),
        _ => false,
    }
}
