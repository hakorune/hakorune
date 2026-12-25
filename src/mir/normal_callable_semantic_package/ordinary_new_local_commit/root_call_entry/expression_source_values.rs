//! Original source/value correspondence and checked core-operation projection.
use super::*;
use crate::mir::core_method_result_kind::CoreMethodSemanticLawV2 as Law;
use std::ops::ControlFlow;

fn original_const_at(dst: ValueId, instruction: &MirInstruction) -> Option<&crate::mir::ConstValue> {
    match instruction {
        MirInstruction::Const { dst: actual_dst, value } if *actual_dst == dst => Some(value),
        _ => None,
    }
}

pub(in crate::mir) fn original_const_matches_v1(
    literal: &Literal,
    dst: ValueId,
    instruction: &MirInstruction,
) -> bool {
    let Some(value) = original_const_at(dst, instruction) else {
        return false;
    };
    match (literal, value) {
        (Literal::Integer(expected), crate::mir::ConstValue::Integer(actual)) => expected == actual,
        (Literal::Bool(expected), crate::mir::ConstValue::Bool(actual)) => expected == actual,
        (Literal::Float(expected), crate::mir::ConstValue::Float(actual)) => *expected == actual.to_bits(),
        (Literal::String(expected), crate::mir::ConstValue::String(actual)) => expected.as_ref() == actual.as_str(),
        (Literal::Null, crate::mir::ConstValue::Null) => true,
        _ => false,
    }
}

pub(in crate::mir) fn original_scalar_copy_matches_v1(
    instruction: &MirInstruction,
    result: Option<ValueId>,
    input: Option<ValueId>,
) -> bool {
    matches!(instruction, MirInstruction::Copy { dst, src } if Some(*dst) == result && Some(*src) == input)
}

impl<'a> ExpressionPhysicalProjectionRefV1<'a> {
    pub(in crate::mir) fn validate_source(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<(), String> {
        let ledger = context.ledger();
        let source = self.frame.source();
        if !self.frame.reference_coverage_is_exact()
            || self.values.len() != source.nodes().len()
            || self.calls.len() != self.source_calls().count()
            || self.dynamic_calls.len() != self.source_dynamic_calls().count()
        {
            return Err(freeze("print-expression/source-coverage"));
        }
        self.validate_reference_census_v1()?;
        let roots = self.original_field_roots_v1(context)?;
        if roots.len() != self.path_reads.len() {
            return Err(freeze("print-expression/path-root-census"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for read in self.path_reads {
            let (site, _, _) = read.source_value();
            let (binding, first) = roots
                .get(&site)
                .ok_or_else(|| freeze("print-expression/path-root-source"))?;
            if !seen.insert(site.clone()) {
                return Err(freeze("print-expression/path-root-duplicate"));
            }
            let value = read
                .value_for(source.owner(), site.site().node(), *binding)
                .map_err(|error| error.to_string())?;
            if let Some(core) = self.frame.cores().values().find(|core| {
                core.local_receiver_v1().is_some() && core.source().source().receiver_site() == site.site()
            }) {
                let actual = ledger.local_core_receiver_read_v1(core, read)?;
                let node = source
                    .nodes()
                    .iter()
                    .position(|node| node.site() == site.site())
                    .ok_or_else(|| freeze("print-expression/path-root-source"))?;
                if actual != value
                    || self.values[node] != Some(Operand::NormalInteger(value).into())
                {
                    return Err(freeze("print-expression/path-root-value"));
                }
                continue;
            }
            if let Some(access) = self
                .frame
                .cores()
                .values()
                .filter_map(|core| core.field_array_access_v1())
                .find(|access| access.receiver_alias_v1().is_some() && access.receiver() == &site)
            {
                let (actual, _) = ledger.array_alias_operation_read_v1(access, read, context)?;
                let node = source
                    .nodes()
                    .iter()
                    .position(|node| node.site() == site.site())
                    .ok_or_else(|| freeze("print-expression/path-root-source"))?;
                if actual != value
                    || self.values[node] != Some(Operand::NormalInteger(value).into())
                {
                    return Err(freeze("print-expression/path-root-value"));
                }
                continue;
            }
            ledger.validate_statement_field_root_read_v1(first, read, context)?;
            let emitted = ledger.expression_field_read_bindings_v1(first, source, context)?;
            let mut operations = emitted.iter().filter_map(|(_, row)| match row {
                MirInstruction::ObjectFieldGet { base, .. }
                | MirInstruction::Invoke {
                    operation:
                        InvokeOperation::FieldGet { base, .. }
                        | InvokeOperation::String(
                            crate::mir::instruction::StringInvokeOperation::FieldMaterialize {
                                base,
                                ..
                            },
                        ),
                    ..
                } => Some(*base),
                _ => None,
            });
            if operations.next() != Some(value) || operations.next().is_some() {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[path-root-value] root value {value:?}; emitted field read rows: {emitted:?}");
                }
                return Err(freeze("print-expression/path-root-value"));
            }
        }
        for (observed, packet) in self.source_calls().zip(self.calls()) {
            if packet.call_site() != observed.site()
                || (ledger
                    .local_call_for_owner(packet.call_site().owner(), packet.call_site().site())
                    != Some(observed)
                    && !packet
                        .original_source()
                        .retains_expression_observation(observed))
                || observed.prior_homes() != self.frame.prior_homes()
            {
                return Err(freeze("print-expression/call-source"));
            }
            let index = source
                .nodes()
                .iter()
                .position(|node| node.site() == observed.site().site())
                .ok_or_else(|| freeze("print-expression/call-node"))?;
            let value =
                packet.value_in_context_v1(source.owner(), observed.arguments(), context)?;
            let expected = match observed.result() {
                crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Text
                    if packet.original_source().result()
                        == Some(crate::mir::instruction::InvokeCallResultKind::OwnedString)
                        && self.frame.owned_result_nodes().contains(&index) =>
                {
                    Operand::OwnedString(value)
                }
                crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::I64 => {
                    Operand::NormalInteger(value)
                }
                crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::Dynamic
                | crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::OwnedDynamic
                    if observed.dynamic_invocation_source_v1().is_none()
                        && observed.dynamic_invocation_result_lifecycle_v1().is_some()
                        && packet.original_source().result() == observed.result().invoke_result()
                        && self.frame.owned_result_nodes().contains(&index) => Operand::DynamicCarrier(value),
                _ => return Err(freeze("print-expression/call-value")),
            };
            if self.values[index] != Some(expected.into()) {
                return Err(freeze("print-expression/call-value"));
            }
        }
        for (observed, packet) in self.source_dynamic_calls().zip(self.dynamic_calls()) {
            if observed.prior_homes() != self.frame.prior_homes() {
                return Err(freeze("dynamic-expression/prior-homes"));
            }
            packet.validate_source_v1(self.frame, self.values, observed, context, self.original)?;
        }
        for &index in self
            .frame
            .ordered_nodes()
            .iter()
            .filter(|node| self.node_selected(**node))
        {
            let node = &source.nodes()[index];
            let value = self.values[index].as_ref();
            let alias_receiver = self
                .frame
                .cores()
                .values()
                .filter(|core| self.node_selected(core.node()))
                .filter_map(|core| core.field_array_access_v1())
                .any(|access| {
                    access.receiver_alias_v1().is_some() && access.receiver().site() == node.site()
                });
            let direct_receiver = self
                .frame
                .direct_array_receiver_v1(index)
                .is_some_and(|core| self.node_selected(core.node()));
            let local_receiver = self
                .frame
                .cores()
                .values()
                .filter(|core| self.node_selected(core.node()))
                .any(|core| {
                    core.local_receiver_v1().is_some()
                        && core.source().source().receiver_site() == node.site()
                });
            if self.frame.transfers_node(index)
                && !alias_receiver
                && !direct_receiver
                && !local_receiver
            {
                if value.is_some() {
                    return Err(freeze("print-expression/transferred-value"));
                }
                continue;
            }
            if let Some(operation) = self
                .frame
                .operations()
                .iter()
                .find(|loan| loan.node() == index && loan.scalar_copy_v1().is_some())
            {
                let (operand, kind) = operation
                    .scalar_copy_v1()
                    .ok_or_else(|| freeze("expression/copy-contract"))?;
                let Some(input) = self.values[operand].as_ref() else {
                    return Err(freeze("expression/copy-contract"));
                };
                if !matches!(
                    (kind, input, value),
                    (
                        crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer,
                        EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(_)),
                        Some(EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(
                            _
                        )))
                    ) | (
                        crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Bool,
                        EvaluatedExpressionValueV1::Bool(_)
                            | EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(_)),
                        Some(EvaluatedExpressionValueV1::Bool(_))
                    )
                ) {
                    return Err(freeze("expression/copy-contract"));
                }
                self.require_unique(|row| original_scalar_copy_matches_v1(
                    row, value.as_ref().and_then(|value| value.value()), input.value(),
                ))?;
                continue;
            }
            if let Some(tail) = source.transparent_tail_node_v1(index) {
                if value.is_none() || self.values[index] != self.values[tail] {
                    return Err(freeze("print-expression/node-value"));
                }
                continue;
            }
            if let (Node::Reference(_), Some(EvaluatedExpressionValueV1::BoxReference(value))) =
                (node.source(), value)
            {
                if !matches!(self.frame.references().get(&index), Some(crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::Alias(_)
                    | crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::Direct(_)
                    | crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::NullableResult(
                    crate::mir::resolved_semantics::home_new_prefix::NullableResultReferenceV1::DeclaredFrom(_)))) { return Err(freeze("expression/reference-source-node")); }
                let read = self
                    .reference_reads
                    .get(&index)
                    .ok_or_else(|| freeze("expression/reference-source-node"))?;
                if EvaluatedExpressionValueV1::borrowed_reference_v1(
                    read.declared_read_value_v1(self.frame, index, context)?,
                    &self.frame.references()[&index],
                )? != EvaluatedExpressionValueV1::BoxReference(value.clone())
                {
                    return Err(freeze("expression/reference-source-node"));
                }
                continue;
            }
            // A stored-null read is the same Local's own initializer value.
            if let (Node::Reference(_), Some(EvaluatedExpressionValueV1::Null(value))) = (node.source(), value) {
                let read = matches!(self.frame.references().get(&index),
                    Some(crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::Direct(read)) if read.acquisition.is_none())
                    .then(|| self.reference_reads.get(&index))
                    .flatten()
                    .ok_or_else(|| freeze("expression/reference-source-node"))?;
                if read.declared_read_value_v1(self.frame, index, context)? != *value {
                    return Err(freeze("expression/reference-source-node"));
                }
                continue;
            }
            if let (Node::Reference(_), Some(EvaluatedExpressionValueV1::Float(value))) = (node.source(), value) {
                let read = matches!(self.frame.references().get(&index),
                    Some(crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::FloatLocal(_)))
                    .then(|| self.reference_reads.get(&index))
                    .flatten()
                    .ok_or_else(|| freeze("expression/reference-source-node"))?;
                if read.declared_read_value_v1(self.frame, index, context)? != *value {
                    return Err(freeze("expression/reference-source-node"));
                }
                continue;
            }
            if index == 0
                && matches!(node.source(), Node::Literal(Literal::Null))
                && matches!(source.root(), crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                    role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::PrintValue, .. })
                && matches!(value, Some(EvaluatedExpressionValueV1::Operand(Operand::StaticText { utf8 })) if utf8 == "null")
            {
                continue;
            }
            if let (Node::Literal(Literal::Null), Some(EvaluatedExpressionValueV1::Null(value))) =
                (node.source(), value)
            {
                if index != 0 && !self.frame.is_compared_null_v1(index) && !self.frame.operations().iter().any(|loan| {
                    loan.nullable_alias_null_v1().or_else(|| loan.direct_null_v1())
                        .is_some_and(|(_, null)| null == index)
                }) {
                    return Err(freeze("expression/reference-source-node"));
                }
                self.require_unique(|row| original_const_at(*value, row) == Some(&crate::mir::ConstValue::Null))?;
                continue;
            }
            if let (Node::Literal(literal @ Literal::Bool(_)), Some(EvaluatedExpressionValueV1::Bool(dst)))
                | (Node::Literal(literal @ Literal::Float(_)), Some(EvaluatedExpressionValueV1::Float(dst)))
                = (node.source(), value)
            {
                self.require_unique(|row| original_const_matches_v1(literal, *dst, row))?;
                continue;
            }
            if let (Node::Binary(_), Some(EvaluatedExpressionValueV1::Bool(result))) =
                (node.source(), value)
            {
                scalar_condition_bindings_v1(
                    self.frame,
                    index,
                    self.values,
                    None,
                    *result,
                    self.original,
                )?;
                continue;
            }
            if let (
                Node::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                    ..
                }),
                Some(value),
            ) = (node.source(), value)
            {
                if matches!(
                    value,
                    EvaluatedExpressionValueV1::BoxReference(_)
                        | EvaluatedExpressionValueV1::Operand(
                            Operand::NormalInteger(_) | Operand::OwnedString(_)
                        )
                ) {
                    let site = OwnedExprSiteV1::new(source.owner(), node.site().clone());
                    let emitted =
                        ledger.expression_field_read_bindings_v1(&site, source, context)?;
                    let boxed = self.frame.class(index) == Some(crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
                        crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::BoxReference));
                    if boxed != matches!(value, EvaluatedExpressionValueV1::BoxReference(_))
                        || matches!(
                            value,
                            EvaluatedExpressionValueV1::Operand(Operand::OwnedString(_))
                        ) != self.frame.owned_result_nodes().contains(&index)
                    {
                        return Err(freeze("print-expression/field-source-value"));
                    }
                    if let EvaluatedExpressionValueV1::BoxReference(reference) = value {
                        let descriptor = ledger
                            .local_field_source_v1(&site)
                            .ok_or_else(|| freeze("print-expression/field-source-value"))?;
                        if reference
                            .field_source()
                            .is_none_or(|original| !Rc::ptr_eq(original, &descriptor))
                        {
                            return Err(freeze("print-expression/field-source-value"));
                        }
                    }
                    if !matches!(emitted.last().map(|row| &row.1), Some(MirInstruction::ObjectFieldGet { dst, .. }
                        | MirInstruction::InvokeNormalResult { dst, .. }) if Some(*dst) == value.value())
                        || emitted.iter().any(|row| !self.original.contains(row))
                    {
                        return Err(freeze("print-expression/field-source-value"));
                    }
                    continue;
                }
            }
            if let (Node::MethodCall, Some(value @ EvaluatedExpressionValueV1::Bool(dst))) =
                (node.source(), value)
            {
                let core = self.frame.cores().get(&index)
                    .filter(|core| core.matches_plan(source, index))
                    .ok_or_else(|| freeze("expression-core/source-identity"))?;
                let ControlFlow::Continue(read) = self.core_operation_v1(core)?.0 else {
                    return Err(freeze("expression-core/result-domain"));
                };
                if read.evaluated_result_v1(*dst) != *value {
                    return Err(freeze("expression-core/result-domain"));
                }
                self.require_unique(|row| read.matches_instruction_v1(*dst, row))?;
                continue;
            }
            let value = value.map(|value| value.as_operand()).transpose()?;
            match (node.source(), value) {
                (Node::Literal(literal @ Literal::String(_)), Some(Operand::TextOperand(value)))
                    if index == 0 && source.root().initializer().is_some() || self.frame.records_root_literal_v1() =>
                {
                    self.require_unique(|row| original_const_matches_v1(literal, *value, row))?;
                }
                (Node::Literal(Literal::String(text)), Some(Operand::StaticText { utf8 }))
                    if utf8.as_str() == text.as_ref() => {}
                (Node::Reference(_), Some(Operand::NormalInteger(_)))
                    if self.frame.node_is_identity(index)
                        && (self
                            .frame
                            .cores()
                            .values()
                            .filter_map(|core| core.field_array_access_v1())
                            .any(|access| {
                                access.receiver_alias_v1().is_some()
                                    && access.receiver().site() == node.site()
                            })
                            || self.frame.cores().values().any(|core| {
                                core.local_receiver_v1().is_some()
                                    && core.source().source().receiver_site() == node.site()
                            })) => {}
                (Node::Reference(_), Some(value)) => {
                    let observed = self
                        .reference_reads
                        .get(&index)
                        .ok_or_else(|| freeze("expression/reference-read-missing"))?;
                    if &observed.operand(self.frame, index, context)? != value {
                        return Err(freeze("expression/reference-source-value"));
                    }
                }
                (Node::Literal(literal @ Literal::Integer(_)), Some(Operand::NormalInteger(dst))) => {
                    self.require_unique(|row| original_const_matches_v1(literal, *dst, row))?;
                }
                (Node::MethodCall, Some(value)) if self.frame.cores().contains_key(&index) => {
                    let core = &self.frame.cores()[&index];
                    if !core.matches_plan(source, index) {
                        return Err(freeze("expression-core/source-identity"));
                    }
                    let expected = match self.core_operation_v1(core)?.0 {
                        ControlFlow::Continue(read) => {
                            let Operand::NormalInteger(dst) = value else {
                                return Err(freeze("expression-core/result-domain"));
                            };
                            self.require_unique(|row| read.matches_instruction_v1(*dst, row))?;
                            continue;
                        }
                        ControlFlow::Break(operation) => operation,
                    };
                    let dst = match (value, expected.normal_result_kind()) {
                        (
                            Operand::OwnedString(dst),
                            Some(crate::mir::instruction::InvokeNormalResultKind::OwnedString),
                        ) if self.frame.owned_result_nodes().contains(&index) => *dst,
                        (
                            Operand::NormalInteger(dst),
                            Some(crate::mir::instruction::InvokeNormalResultKind::I64),
                        ) if !self.frame.owned_result_nodes().contains(&index) => *dst,
                        (
                            Operand::DynamicCarrier(dst),
                            Some(crate::mir::instruction::InvokeNormalResultKind::DynamicCarrier),
                        ) if self.frame.owned_result_nodes().contains(&index) => *dst,
                        _ => return Err(freeze("expression-core/result-domain")),
                    };
                    self.core_normal_binding_v1(&expected, dst)?;
                }
                (
                    Node::MethodCall,
                    Some(
                        Operand::NormalInteger(_)
                        | Operand::OwnedString(_)
                        | Operand::DynamicCarrier(_),
                    ),
                ) if self
                    .calls()
                    .any(|packet| packet.call_site().site() == node.site()) => {}
                (Node::MethodCall, Some(Operand::DynamicCarrier(value)))
                    if self.dynamic_calls().any(|packet| {
                        packet.source().site().site() == node.site() && packet.value() == *value
                    }) => {}
                (Node::Binary(binary), Some(value)) => {
                    let operand = |site| source.nodes().iter().position(|node| node.site() == site)
                        .and_then(|node| self.values[node].as_ref())
                        .ok_or_else(|| freeze("print-expression/operand-missing"))?
                        .binary_operand_v1();
                    let left = operand(binary.lhs())?;
                    let right = operand(binary.rhs())?;
                    let right = self.frame.display_operand_v1(binary.rhs(), right);
                    match (value, left, right) {
                        (
                            Operand::NormalInteger(dst),
                            Operand::NormalInteger(lhs),
                            Operand::NormalInteger(rhs),
                        ) => {
                            let loan = self
                                .frame
                                .operations()
                                .iter()
                                .find(|loan| {
                                    loan.node() == index && Rc::ptr_eq(loan.source(), source)
                                })
                                .ok_or_else(|| {
                                    freeze("print-expression/operator-source-missing")
                                })?;
                            let operation = loan.integer_operator_v1().ok_or_else(|| {
                                freeze("print-expression/operator-source-missing")
                            })?;
                            if let Some(scalar) = loan.scalar_source_v1() {
                                let original =
                                    context.ledger().scalar_emissions.original_v1(scalar)?;
                                original.validate_expression_operands_v1(
                                    (lhs, rhs),
                                    *dst,
                                    self.original,
                                )?;
                                self.require_unique(|row| row == &original.original().1)?;
                            } else {
                                self.require_unique(|row| matches!(row, MirInstruction::BinOp { dst: actual, op, lhs: a, rhs: b }
                                    if actual == dst && *op == operation && *a == lhs && *b == rhs))?;
                            }
                        }
                        (Operand::OwnedString(dst), left, right)
                            if self.frame.owned_result_nodes().contains(&index) =>
                        {
                            let projection = self.require_unique(|row| matches!(row, MirInstruction::InvokeNormalResult { dst: actual, .. } if actual == dst))?;
                            let MirInstruction::InvokeNormalResult { invoke_block, .. } =
                                projection.1
                            else {
                                unreachable!()
                            };
                            let invoke = self.original.iter().find(|(block, row)| block == &invoke_block
                                && matches!(row, MirInstruction::Invoke { operation: InvokeOperation::String(Operation::Add { left: a, right: b }), normal_landing, .. }
                                    if a == &left && b == &right && *normal_landing == projection.0))
                                .ok_or_else(|| freeze("print-expression/add-producer"))?;
                            if !self.frame.operations().iter().any(|operation| {
                                operation.node() == index && Rc::ptr_eq(operation.source(), source)
                            }) || invoke.0 == projection.0
                            {
                                return Err(freeze("print-expression/add-source"));
                            }
                        }
                        (Operand::DynamicCarrier(dst), _, _) => {
                            self.dynamic_operator_original_v1(index, *dst)?;
                        }
                        _ => return Err(freeze("print-expression/add-values")),
                    }
                }
                // Receiver identity is owned by its field/call source relation.
                (
                    Node::Shape(
                        crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                            ..
                        },
                    ),
                    None,
                ) if self.frame.node_is_identity(index) => {
                    let site = OwnedExprSiteV1::new(source.owner(), node.site().clone());
                    if !ledger
                        .statement_field_path_v1(&site, context)?
                        .is_some_and(|path| path.is_intermediate())
                    {
                        return Err(freeze("print-expression/identity-field-source"));
                    }
                    let emitted =
                        ledger.expression_field_read_bindings_v1(&site, source, context)?;
                    if !matches!(
                        emitted.last().map(|binding| &binding.1),
                        Some(MirInstruction::ObjectFieldGet { .. })
                    ) || emitted
                        .iter()
                        .any(|binding| !self.original.contains(binding))
                    {
                        return Err(freeze("print-expression/identity-field-binding"));
                    }
                }
                (_, None) if self.frame.node_is_identity(index) => {}
                _ => return Err(freeze("print-expression/node-value")),
            }
        }
        self.comparison_pair()?;
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
enum FrameFreeExpressionReadKindV1 {
    Core(Law),
    Search(crate::mir::instruction::StringSearch),
    Compare(crate::mir::CompareOp),
}

/// Source-qualified read projection shared by Core and exact comparison loans.
/// This retains evaluated operands; it never re-evaluates syntax or issues a loan.
#[derive(Debug, PartialEq)]
pub(crate) struct FrameFreeExpressionReadV1 {
    kind: FrameFreeExpressionReadKindV1,
    value: Operand,
    needle: Option<Operand>,
}
impl FrameFreeExpressionReadV1 {
    pub(crate) fn array_receiver_v1(&self) -> Option<crate::mir::ValueId> {
        match (&self.kind, &self.value, &self.needle) {
            (
                FrameFreeExpressionReadKindV1::Core(Law::ArrayCount),
                Operand::NormalInteger(array),
                None,
            ) => Some(*array),
            _ => None,
        }
    }
    pub(crate) fn text_instruction_v1(&self, dst: crate::mir::ValueId) -> Option<MirInstruction> {
        match (&self.kind, &self.needle) {
            (FrameFreeExpressionReadKindV1::Core(Law::CodePointCount), None) => {
                Some(MirInstruction::StringLength {
                    dst,
                    value: self.value.clone(),
                })
            }
            (FrameFreeExpressionReadKindV1::Core(Law::CodePointSearchFromZero), Some(needle)) => {
                Some(MirInstruction::StringIndexOf {
                    dst,
                    value: self.value.clone(),
                    needle: needle.clone(),
                })
            }
            (FrameFreeExpressionReadKindV1::Search(search), Some(needle)) => {
                Some(MirInstruction::StringSearch {
                    dst, value: self.value.clone(), needle: needle.clone(), search: *search,
                })
            }
            (FrameFreeExpressionReadKindV1::Compare(op), Some(right)) => {
                Some(MirInstruction::StringCompare {
                    dst,
                    op: *op,
                    left: self.value.clone(),
                    right: right.clone(),
                })
            }
            _ => None,
        }
    }
    pub(crate) fn text_comparison_v1(
        op: crate::mir::CompareOp,
        left: Operand,
        right: Operand,
    ) -> Result<Self, String> {
        if !left.is_text() || !right.is_text() {
            return Err(freeze("bool-condition/text-operand-order"));
        }
        Ok(Self {
            kind: FrameFreeExpressionReadKindV1::Compare(op),
            value: left,
            needle: Some(right),
        })
    }
    pub(crate) fn result_type_v1(&self) -> crate::mir::MirType {
        match self.kind {
            FrameFreeExpressionReadKindV1::Compare(_)
            | FrameFreeExpressionReadKindV1::Search(crate::mir::instruction::StringSearch::Contains) =>
                crate::mir::MirType::Bool,
            FrameFreeExpressionReadKindV1::Core(_) | FrameFreeExpressionReadKindV1::Search(_) =>
                crate::mir::MirType::Integer,
        }
    }
    pub(crate) fn evaluated_result_v1(&self, dst: crate::mir::ValueId) -> EvaluatedExpressionValueV1 {
        match self.result_type_v1() {
            crate::mir::MirType::Bool => EvaluatedExpressionValueV1::Bool(dst),
            _ => Operand::NormalInteger(dst).into(),
        }
    }
    pub(crate) fn matches_instruction_v1(
        &self,
        dst: crate::mir::ValueId,
        row: &MirInstruction,
    ) -> bool {
        if let Some(expected) = self.text_instruction_v1(dst) {
            return expected == *row;
        }
        matches!(row, MirInstruction::ArrayRead { dst: Some(actual), receiver,
            operation: crate::mir::instruction::ArrayReadOperationV1::Count, .. }
            if *actual == dst && self.array_receiver_v1() == Some(*receiver))
    }
}

/// The sole source-qualified Core-operation projection, shared by the writer
/// and both independent source consumers. It does not issue source permission.
pub(crate) fn checked_expression_core_operation_v1(
    core: &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    values: &[Option<EvaluatedExpressionValueV1>],
) -> Result<ControlFlow<crate::mir::instruction::InvokeOperation, FrameFreeExpressionReadV1>, String>
{
    checked_expression_core_with_index_v1(core, values, |_| {
        Err(freeze("expression-core/array-index-projection"))
    })
}

pub(crate) fn checked_expression_core_with_index_v1(
    core: &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    values: &[Option<EvaluatedExpressionValueV1>],
    check_index: impl FnOnce(crate::mir::ValueId) -> Result<crate::mir::ValueId, String>,
) -> Result<ControlFlow<crate::mir::instruction::InvokeOperation, FrameFreeExpressionReadV1>, String>
{
    use crate::mir::core_method_op::CoreMethodOp as Core;
    let source = core.plan();
    if !core.matches_plan(source, core.node()) || values.len() != source.nodes().len() {
        return Err(freeze("expression-core/source-identity"));
    }
    let original = core.source().source();
    let operand = |site| {
        source
            .nodes()
            .iter()
            .position(|node| node.site() == site)
            .and_then(|node| values[node].as_ref())
            .map(|value| value.as_operand().cloned())
            .transpose()?
            .ok_or_else(|| {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!(
                        "[core-operand] owner={:?} call={:?} missing={site:?}",
                        source.owner(),
                        original.site()
                    );
                }
                freeze("expression-core/operand-missing")
            })
    };
    let receiver = operand(original.receiver_site())?;
    let arguments = original
        .arguments()
        .iter()
        .map(|arg| operand(arg.site()))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(law) = core.source().target().frame_free_read_law_v1() {
        if core.owns_result() {
            return Err(freeze("expression-core/source-identity"));
        }
        use crate::mir::instruction::StringSearch;
        let core_kind = FrameFreeExpressionReadKindV1::Core(law);
        let search = match (law, arguments.as_slice()) {
            (Law::CodePointSearchFrom, [_, Operand::NormalInteger(from)]) => Some(StringSearch::ForwardFrom(*from)),
            (Law::CodePointSearchBackward, [_, Operand::NormalInteger(from)]) => Some(StringSearch::BackwardFrom(*from)),
            (Law::CodePointSearchBackward, [_]) => Some(StringSearch::Backward),
            (Law::CodePointContains, [_]) => Some(StringSearch::Contains),
            _ => None,
        };
        let (kind, needle) = match (law, arguments.as_slice()) {
            (Law::ArrayCount, []) if matches!(receiver, Operand::NormalInteger(_)) => (core_kind, None),
            (Law::CodePointCount, []) if receiver.is_text() => (core_kind, None),
            (Law::CodePointSearchFromZero, [needle]) if receiver.is_text() && needle.is_text() => {
                (core_kind, Some(needle.clone()))
            }
            (_, [needle, ..]) if receiver.is_text() && needle.is_text() && search.is_some() => {
                (FrameFreeExpressionReadKindV1::Search(search.unwrap()), Some(needle.clone()))
            }
            (Law::ArrayCount | Law::CodePointCount, args) if !args.is_empty() => {
                return Err(freeze("expression-core/source-identity"))
            }
            _ => return Err(freeze("expression-core/operand-domain")),
        };
        return Ok(ControlFlow::Continue(FrameFreeExpressionReadV1 {
            kind,
            value: receiver,
            needle,
        }));
    }
    use crate::mir::instruction::InvokeOperation as Invoke;
    let operation = match (core.source().target().row().row().op, arguments.as_slice()) {
        (
            Core::StringSubstring,
            [start @ (Operand::NormalInteger(_) | Operand::Dynamic(_)), rest @ ..],
        ) if rest.len() <= 1 => Invoke::String(Operation::Substring {
            value: receiver,
            start: start.clone(),
            end: rest.first().cloned(),
        }),

        (Core::ArrayGet, [index]) if core.is_array_dynamic_get_v1() => {
            let Operand::NormalInteger(array) = receiver else {
                return Err(freeze("expression-core/array-receiver-domain"));
            };
            let [original_index] = original.arguments() else {
                return Err(freeze("expression-core/array-index-domain"));
            };
            let checked = core.dynamic_i64_operand_contains(original_index.site());
            let index = match (checked, index) {
                (false, Operand::NormalInteger(index)) => *index,
                (true, Operand::Dynamic(carrier) | Operand::DynamicCarrier(carrier)) => {
                    check_index(*carrier)?
                }
                _ => return Err(freeze("expression-core/array-index-domain")),
            };
            Invoke::DynamicArrayGet { array, index }
        }
        (Core::MapGet, [Operand::StaticText { utf8 }]) if core.local_map().is_some() => {
            let Operand::NormalInteger(map) = receiver else {
                return Err(freeze("expression-core/map-receiver-domain"));
            };
            Invoke::Map(crate::mir::instruction::MapInvokeOperation::CheckedGetI64 {
                map,
                utf8: utf8.clone(),
            })
        }
        _ => return Err(freeze("expression-core/operand-domain")),
    };
    let result_kind = operation.normal_result_kind();
    let owned_result = matches!(
        result_kind,
        Some(
            crate::mir::instruction::InvokeNormalResultKind::OwnedString
                | crate::mir::instruction::InvokeNormalResultKind::DynamicCarrier
        )
    );
    let operation_valid = match &operation {
        Invoke::String(operation) => operation.valid_operand_domains(),
        Invoke::DynamicArrayGet { .. } => core.is_array_dynamic_get_v1(),
        Invoke::Map(crate::mir::instruction::MapInvokeOperation::CheckedGetI64 { .. }) => {
            core.checked_fault_read_v1()
        }
        _ => false,
    };
    if !operation_valid || result_kind.is_none() || owned_result != core.owns_result() {
        return Err(freeze("expression-core/operand-domain"));
    }
    Ok(ControlFlow::Break(operation))
}

impl ExpressionPhysicalProjectionRefV1<'_> {
    pub(super) fn validate_reference_census_v1(&self) -> Result<(), String> {
        if self.reference_reads.len()
            != self
                .frame
                .references()
                .keys()
                .filter(|node| self.node_selected(**node))
                .count()
            || self.reference_reads.keys().any(|node| {
                !self.node_selected(*node) || !self.frame.references().contains_key(node)
            })
            || self
                .values
                .iter()
                .enumerate()
                .any(|(node, value)| !self.node_selected(node) && value.is_some())
        {
            return Err(freeze("expression/reference-read-census"));
        }
        Ok(())
    }
}
