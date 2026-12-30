//! One physical read observation; source proof stays at its original frame node.
use super::*;
use crate::mir::builder::{BindingValueObservationV2, ExactLexicalReadV1};
use crate::mir::instruction::StringInvokeOperand as Operand;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, CheckedExpressionReferenceV1 as Reference,
};
use crate::mir::resolved_semantics::home_new_prefix::{
    CurrentScalarProducerV1 as Producer, CurrentScalarReadV1,
};
use crate::mir::{ConstValue, ValueId};

type Finished = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::FinishedBindings;
fn validate_finished_i64_definition_v1(
    analysis: &crate::mir::verification::scalar_origin::FinishedI64OriginsV1<'_, '_>,
    projection: &Finished,
    value: ValueId,
    expected: &Binding,
) -> Result<(), String> {
    let geometry = analysis.geometry();
    let original = projection.captured_definition(value)?;
    let Some(current) = projection.relation_binding_with_geometry(geometry, original)? else {
        return Ok(()); // existing checked no-definition/no-use omission
    };
    let current = current
        .1
        .dst_value()
        .ok_or_else(|| freeze("expression/reference-dependency-dst"))?;
    let expected = projection
        .relation_binding_with_geometry(geometry, expected)?
        .and_then(|row| row.1.dst_value())
        .ok_or_else(|| freeze("expression/reference-dependency-missing"))?;
    use crate::mir::verification::scalar_origin::SameI64Definition;
    match analysis.same_definition(current, expected) {
        Ok(SameI64Definition::Same) => Ok(()),
        _ => Err("[freeze:contract][local-read/initializer-missing]".into()),
    }
}

#[path = "expression_i64_origin.rs"]
mod i64_origin;
#[path = "expression_reference_nullable.rs"]
mod nullable;
#[path = "expression_reference_source.rs"]
mod source;
use source::*;
#[path = "expression_reference_dynamic.rs"]
mod dynamic;
#[path = "expression_reference_branch.rs"]
mod branch;
use branch::validate_scalar_binding_observation_v1;
pub(in crate::mir) use branch::{
    BranchDynamicAcquisitionV1, BranchDynamicPhiObservationV1, BranchReadPhiObservationV1, BranchScalarPhiObservationV1, BranchTextPhiObservationV1,
    BranchEmissionTableV1, BranchPointRoleV1,
};

#[derive(Debug, Clone)]
pub(in crate::mir) enum ReferenceProducerV1 {
    Definition(Binding),
    Entry(ValueId),
    Phi(std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>),
    Branch(std::rc::Rc<BranchScalarPhiObservationV1>),
}
impl ReferenceProducerV1 {
    /// The same acquisition or the same join, never merely an equal value.
    pub(super) fn same_source_v1(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Phi(a), Self::Phi(b)) => std::rc::Rc::ptr_eq(a, b),
            (Self::Definition(a), Self::Definition(b)) => a == b,
            _ => false,
        }
    }
    pub(super) fn join_relation(
        &self,
    ) -> Option<&std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>> {
        match self {
            Self::Phi(point) => Some(point),
            Self::Branch(point) => Some(point.relation()),
            _ => None,
        }
    }
}
impl PartialEq for ReferenceProducerV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Definition(a), Self::Definition(b)) => a == b,
            (Self::Entry(a), Self::Entry(b)) => a == b,
            (Self::Phi(a), Self::Phi(b)) => std::rc::Rc::ptr_eq(a, b),
            (Self::Branch(a), Self::Branch(b)) => std::rc::Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
#[derive(Debug)]
pub(in crate::mir) struct ExpressionReferenceReadV1 {
    read: std::rc::Rc<ExactLexicalReadV1>,
    producer: ReferenceProducerV1,
    deferred_i64: bool,
}
pub(in crate::mir) struct PreparedExpressionReferenceReadV1 {
    producer: ReferenceProducerV1,
    deferred_i64: bool,
}
impl PreparedExpressionReferenceReadV1 {
    pub(in crate::mir) fn finish(self, read: ExactLexicalReadV1) -> ExpressionReferenceReadV1 {
        self.finish_shared(std::rc::Rc::new(read))
    }
    pub(in crate::mir) fn finish_shared(
        self,
        read: std::rc::Rc<ExactLexicalReadV1>,
    ) -> ExpressionReferenceReadV1 {
        ExpressionReferenceReadV1 {
            read,
            producer: self.producer,
            deferred_i64: self.deferred_i64,
        }
    }
}
impl ExpressionReferenceReadV1 {
    pub(in crate::mir) fn exact_read_v1(&self) -> &ExactLexicalReadV1 {
        &self.read
    }
    /// External initializer/Copy producers are dependencies, not newly emitted
    /// expression instructions. Only the sealed finisher approves omissions.
    pub(in crate::mir) fn validate_dependencies_v1(
        &self,
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        self.validate_layout(frame, node, context, function, finishing)?;
        if let source @ (Reference::NullableResult(_)
        | Reference::Alias(_)
        | Reference::Direct(_) | Reference::FloatLocal(_)
        | Reference::DynamicInvocationResult(_)) = original_reference(frame, node)?
        {
            self.validate_source_reference_v1(
                frame.source(),
                node,
                source,
                context,
                function,
                finishing,
            )?;
        }
        if let Reference::Scalar(read) = original_reference(frame, node)? {
            if let Some(source) = read.original_read() {
                if matches!(source.producer(), Producer::BranchNormal(_)) {
                    self.read
                        .loan_scalar_join_v1(source.producer())?
                        .branch()
                        .ok_or_else(|| freeze("expression/scalar-producer-kind"))?
                        .validate(context, function, finishing)?;
                }
            }
        }
        if let Reference::LoopText(source) = original_reference(frame, node)? {
            if matches!(source.producer(), crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1::BranchNormal(_)) {
                self.read.binding_observation_v2().loan_text_branch_v1(source.producer())?
                    .validate(context, function, finishing)?;
            }
        }
        if finishing.is_none() {
            if let Some(point) = self.producer.join_relation() {
                point.verify(function)?;
            }
        }
        if let (Some(projection), true) = (finishing, context.is_finalized()) {
            return self.validate_finished_dependencies_v1(function, projection);
        }
        for original in self.dependencies()? {
            match (finishing, context.is_finalized()) {
                (Some(projection), true) => {
                    projection.relation_binding(function, &original)?;
                }
                (Some(projection), false) => {
                    let dst = original
                        .1
                        .dst_value()
                        .ok_or_else(|| freeze("expression/reference-dependency-dst"))?;
                    if projection.captured_definition(dst)? != &original {
                        return Err(freeze("expression/reference-captured-dependency"));
                    }
                }
                (None, _) => {
                    if !super::super::super::physical_boundary::check_binding(
                        function,
                        None,
                        original.0,
                        &original.1,
                    )? {
                        return Err(freeze("expression/reference-dependency-missing"));
                    }
                }
            }
        }
        Ok(())
    }
    pub(in crate::mir) fn validate_finished_dependencies_v1(
        &self,
        function: &MirFunction,
        projection: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::FinishedBindings,
    ) -> Result<(), String> {
        let geometry = crate::mir::verification::geometry::FunctionVerificationGeometry::new(function);
        if let Some(point) = self.producer.join_relation() {
            point.require_completed_v1()?;
            point.verify_projected_with_geometry(&geometry, &mut |row| {
                projection.relation_binding_with_geometry(&geometry, row)
            })?;
        }
        for original in self.dependencies()? {
            projection.relation_binding_with_geometry(&geometry, &original)?;
        }
        Ok(())
    }
    /// Prepare before the existing exact-read batch commits. Source proof stays
    /// in the shared evaluation, not in another reference/operand registry.
    pub(in crate::mir) fn prepare(
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
        read: &ExactLexicalReadV1,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<PreparedExpressionReferenceReadV1, String> {
        let source = original_reference(frame, node)?;
        let producer = match source {
            Reference::Scalar(_)
            | Reference::FiniteEntry { .. }
            | Reference::DynamicEntry(_)
            | Reference::Alias(_)
            | Reference::Direct(_) | Reference::FloatLocal(_)
            | Reference::NullableResult(_)
            | Reference::DynamicInvocationResult(_) => {
                return Self::prepare_source_reference_v1(
                    frame.source(),
                    node,
                    source,
                    read,
                    context,
                    function,
                )
            }
            Reference::StaticText(original) => {
                let value = read
                    .binding_observation_v2()
                    .loan_root_initializer_v1(original.definition_binding())?;
                context
                    .ledger()
                    .with_function_geometry_v1(function, |geometry| {
                        let (block, _, row) = geometry
                            .definition(value)
                            .ok_or_else(|| freeze("expression/static-initializer-missing"))?;
                        if geometry.instruction_definition_count(value) != 1 {
                            return Err(freeze("expression/static-initializer-producer"));
                        }
                        Ok(ReferenceProducerV1::Definition((block, row.clone())))
                    })?
            }
            Reference::Residence(original) => {
                let binding = context.with_text_residence_v1(
                    original.acquisition(),
                    read,
                    |_, binding| Ok(binding.clone()),
                )?;
                ReferenceProducerV1::Definition(binding)
            }
            Reference::LoopText(original) => ReferenceProducerV1::Phi(
                loop_text_reference_relation_v1(frame, node, original, read, context)?,
            ),
            Reference::LoopDynamic(original) => {
                loop_dynamic_producer_v1(frame.source(), node, original, read, context, function, None)?
            }
            Reference::ArgumentEntry(requirement) => ReferenceProducerV1::Entry(prepare_entry(
                requirement,
                None,
                read,
                context,
                function, None,
            )?),
        };
        reference_operand(frame, node, read, &producer, false, context)?;
        if !matches!(
            source,
            Reference::ArgumentEntry(_) | Reference::FiniteEntry { .. }
        ) {
            validate_dependencies(read.binding_observation_v2(), &producer, context, function)?;
        }
        Ok(PreparedExpressionReferenceReadV1 {
            producer,
            deferred_i64: false,
        })
    }
    pub(in crate::mir) fn operand(
        &self,
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
        context: CallValidationContextV1<'_>,
    ) -> Result<Operand, String> {
        reference_operand(
            frame,
            node,
            &self.read,
            &self.producer,
            self.deferred_i64,
            context,
        )
    }
    pub(super) fn validate_layout(
        &self,
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        let reference = original_reference(frame, node)?;
        // A checked Add operand lends the Entry value; its layout is the
        // dynamic Entry read's, validated where the value is lent.
        if let Reference::Scalar(
            source @ (crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::Original(_)
            | crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::Obligation { .. }),
        ) = reference {
            if matches!(self.producer, ReferenceProducerV1::Phi(_)) {
                validate_source(
                    frame.source(),
                    source
                        .original_read()
                        .ok_or_else(|| freeze("expression/reference-scalar-obligation"))?,
                    &self.read,
                    &self.producer,
                    context,
                )?;
            }
            let original = source
                .original_read()
                .ok_or_else(|| freeze("expression/reference-scalar-obligation"))?;
            validate_entry_layout(
                original.binding(),
                original.producer(),
                &self.producer,
                context,
                function,
            )?;
        }
        if let Reference::LoopText(original) = reference {
            let relation =
                loop_text_reference_relation_v1(frame, node, original, &self.read, context)?;
            if !matches!(&self.producer, ReferenceProducerV1::Phi(point) if std::rc::Rc::ptr_eq(point, &relation))
            {
                return Err(freeze("source-loop/text-point-binding"));
            }
        }
        if let Reference::LoopDynamic(original) = reference {
            let producer = loop_dynamic_producer_v1(
                frame.source(), node, original, &self.read, context, function, finishing,
            )?;
            if !self.producer.same_source_v1(&producer) {
                return Err(freeze("source-loop/dynamic-point-binding"));
            }
        }
        let entry = match reference {
            Reference::ArgumentEntry(required) => Some(prepare_entry(
                required, None, &self.read, context, function, finishing,
            )?),
            Reference::FiniteEntry { read, .. } => Some(prepare_entry(
                read.requirement(),
                Some(read),
                &self.read,
                context,
                function, finishing,
            )?),
            Reference::DynamicEntry(read) => {
                Some(prepare_dynamic_entry(read, &self.read, context, function, finishing)?)
            }
            _ => None,
        };
        if entry.is_some_and(|entry| !matches!(self.producer, ReferenceProducerV1::Entry(original) if original == entry)) {
            return Err(freeze("expression/reference-text-entry-producer"));
        }
        Ok(())
    }
    pub(in crate::mir) fn definition(&self) -> Option<&Binding> {
        match &self.producer {
            ReferenceProducerV1::Definition(binding) => Some(binding),
            _ => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn original_copy_dependencies_v1(
        &self,
    ) -> Result<&[Binding], String> {
        if self.deferred_i64 {
            Ok(self
                .read
                .binding_observation_v2()
                .recorded_copy_inventory_v1())
        } else {
            self.read.original_copy_dependencies_v1()
        }
    }
    pub(in crate::mir) fn dependencies(&self) -> Result<std::vec::IntoIter<Binding>, String> {
        let mut rows: Vec<_> = self.definition().cloned().into_iter().collect();
        if let Some(point) = self.producer.join_relation() {
            point.append_observed_bindings_v1(&mut rows);
        }
        rows.extend_from_slice(self.original_copy_dependencies_v1()?);
        Ok(rows.into_iter())
    }
    /// A parent Loop owns its indexed Phi once. Reads keep the full dependency,
    /// but the child cannot claim that Phi as its own emitted instruction.
    pub(in crate::mir) fn without_borrowed_phis_v2<'a>(
        bindings: Vec<Binding>,
        reads: impl Iterator<Item = &'a Self>,
    ) -> Result<Vec<Binding>, String> {
        let reads: Vec<_> = reads.collect();
        let mut own = Vec::new();
        for binding in bindings {
            let mut borrowed = false;
            if matches!(binding.1, MirInstruction::Phi { .. }) {
                for read in &reads {
                    if let Some(point) = read.producer.join_relation() {
                        if point
                            .resolve_observed_binding_v1(&binding, false)?
                            .is_some()
                        {
                            borrowed = true;
                        }
                    }
                }
            }
            if !borrowed {
                own.push(binding);
            }
        }
        Ok(own)
    }
    /// A source Loop owns its indexed Header Phi once. This second pass accepts
    /// only relations already lent by exact LoopHeader reads in the same
    /// checked source evaluation; ordinary branch and unrelated Phi rows stay
    /// in the child inventory.
    pub(in crate::mir) fn without_borrowed_source_loop_phis_v2(
        bindings: Vec<Binding>,
        relations: &[std::rc::Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>],
    ) -> Result<Vec<Binding>, String> {
        bindings
            .into_iter()
            .try_fold(Vec::new(), |mut own, binding| {
                let borrowed = if matches!(binding.1, MirInstruction::Phi { .. }) {
                    let mut borrowed = false;
                    for relation in relations {
                        if relation
                            .resolve_observed_binding_v1(&binding, false)?
                            .is_some()
                        {
                            borrowed = true;
                            break;
                        }
                    }
                    borrowed
                } else {
                    false
                };
                if !borrowed {
                    own.push(binding);
                }
                Ok(own)
            })
    }
    pub(super) fn forwarded_join_v1(&self, value: ValueId) -> Option<&ReferenceProducerV1> {
        (!self.deferred_i64 && self.read.source_value().2 == value
            && self.producer.join_relation().is_some_and(|point| point.values().0 == value))
            .then_some(&self.producer)
    }

    /// Reuse the RHS's already checked producer. An alias Copy is itself the
    /// result definition; self-assignment of an entry has no new instruction.
    pub(in crate::mir) fn result_producer_v1(
        &self,
        value: ValueId,
        function: &MirFunction,
        context: CallValidationContextV1<'_>,
    ) -> Result<ReferenceProducerV1, String> {
        if self.read.source_value().2 != value {
            return Err(freeze("rebind-expression/rhs-read-value"));
        }
        if self.deferred_i64 {
            // The expression result's actual definition and its required origin
            // are different facts. The module gate still owes their equality.
            return definition_for_initializer(value, function, context);
        }
        if let Some(copy) = self.read.original_copy_dependencies_v1()?.last() {
            if copy.1.dst_value() == Some(value) {
                return Ok(ReferenceProducerV1::Definition(copy.clone()));
            }
        }
        match &self.producer {
            ReferenceProducerV1::Definition(binding) if binding.1.dst_value() == Some(value) => {
                Ok(self.producer.clone())
            }
            ReferenceProducerV1::Entry(entry) if *entry == value => Ok(self.producer.clone()),
            _ if self.forwarded_join_v1(value).is_some() => Ok(self.producer.clone()),
            _ => Err(freeze("rebind-expression/rhs-producer")),
        }
    }
    /// A terminal source read uses the same producer/Copy/Phi verifier without
    /// manufacturing an expression frame or consuming another lexical read.
    pub(in crate::mir) fn scalar_read_value_v2(
        &self,
        plan: &std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        source: &CurrentScalarReadV1,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<ValueId, String> {
        self.validate_scalar_read_v2(plan, source, context, function, None)
    }
    /// The same value reference serves eager RHS and Bool control purposes.
    /// Bool remains a scalar value, never a StringInvokeOperand or I64 cast.
    pub(in crate::mir) fn prepare_source_reference_v1(
        plan: &std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        node: usize,
        source: &Reference,
        read: &ExactLexicalReadV1,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<PreparedExpressionReferenceReadV1, String> {
        if !source.matches_node(plan, node) {
            return Err(freeze("expression/reference-source-node"));
        }
        let producer = match source {
            // A direct Home or stored-null read is matched like an alias read:
            // the binding's own initializer is its producer.
            Reference::Alias(_) | Reference::Direct(_) | Reference::FloatLocal(_) => {
                alias_reference_v1(plan, node, source, read, context, function, None)?.1
            }
            Reference::NullableResult(frame) => {
                let (_, normal) = context.nullable_result_read_v1(frame, read, function, None)?;
                ReferenceProducerV1::Definition(normal)
            }
            Reference::DynamicInvocationResult(initializer) => {
                let (_, binding) = Self::dynamic_initializer_result_producer_v1(
                    initializer,
                    plan.owner(),
                    plan.nodes()[node].site().node(),
                    read,
                    context,
                )?;
                ReferenceProducerV1::Definition(binding)
            }
            Reference::Scalar(crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::CheckedAddOperand {
                read: original, ..
            }) => ReferenceProducerV1::Entry(prepare_dynamic_entry(original, read, context, function, None)?),
            Reference::Scalar(source) => return Self::prepare_scalar_read_v2(
                plan,
                source
                    .original_read()
                    .ok_or_else(|| freeze("expression/reference-scalar-obligation"))?,
                read,
                context,
                function,
            ),
            Reference::FiniteEntry { read: original, .. } => {
                ReferenceProducerV1::Entry(prepare_entry(
                    original.requirement(), Some(original), read, context, function, None,
                )?)
            }
            Reference::DynamicEntry(original) => ReferenceProducerV1::Entry(prepare_dynamic_entry(
                original, read, context, function, None,
            )?),
            _ => return Err(freeze("expression/reference-source-node")),
        };
        if let ReferenceProducerV1::Definition(_) = &producer {
            validate_dependencies(read.binding_observation_v2(), &producer, context, function)?;
        }
        Ok(PreparedExpressionReferenceReadV1 { producer, deferred_i64: false })
    }
    pub(in crate::mir) fn source_reference_value_v1(
        &self,
        plan: &std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        node: usize,
        source: &Reference,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<ValueId, String> {
        self.validate_source_reference_v1(plan, node, source, context, function, None)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn validate_source_reference_v1(
        &self,
        plan: &std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        node: usize,
        source: &Reference,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<ValueId, String> {
        if !source.matches_node(plan, node) {
            return Err(freeze("expression/reference-source-node"));
        }
        match source {
            Reference::Alias(_) | Reference::Direct(_) | Reference::FloatLocal(_) => {
                let (value, expected) =
                    alias_reference_v1(plan, node, source, &self.read, context, function, finishing)?;
                if self.producer != expected {
                    return Err(freeze("expression/reference-source-node"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                Ok(value)
            }
            Reference::NullableResult(frame) => {
                let (value, normal) =
                    context.nullable_result_read_v1(frame, &self.read, function, finishing)?;
                if !matches!(&self.producer, ReferenceProducerV1::Definition(original) if original == &normal)
                {
                    return Err(freeze("expression/reference-source-node"));
                }
                self.read
                    .value_for(
                        plan.owner(),
                        plan.nodes()[node].site().node(),
                        frame.binding(),
                    )
                    .map_err(|error| error.to_string())?;
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                Ok(value)
            }
            Reference::DynamicInvocationResult(initializer) => {
                let (value, binding) = ExpressionReferenceReadV1::dynamic_initializer_result_producer_v1(
                    initializer,
                    plan.owner(),
                    plan.nodes()[node].site().node(),
                    &self.read,
                    context,
                )?;
                if !matches!(&self.producer, ReferenceProducerV1::Definition(original) if original == &binding)
                {
                    return Err(freeze("expression/dynamic-initializer-producer"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                Ok(value)
            }
            Reference::Scalar(crate::mir::resolved_semantics::home_new_prefix::CheckedScalarReferenceV1::CheckedAddOperand {
                read, ..
            }) => {
                let entry = prepare_dynamic_entry(read, &self.read, context, function, finishing)?;
                if !matches!(self.producer, ReferenceProducerV1::Entry(original) if original == entry)
                {
                    return Err(freeze("expression/reference-dynamic-entry-producer"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                dynamic_entry_value(read.requirement(), &self.read, &self.producer)
            }
            Reference::Scalar(source) => self.validate_scalar_read_v2(
                plan,
                source
                    .original_read()
                    .ok_or_else(|| freeze("expression/reference-scalar-obligation"))?,
                context,
                function,
                finishing,
            ),
            Reference::FiniteEntry { read, .. } => {
                let entry = prepare_entry(
                    read.requirement(),
                    Some(read),
                    &self.read,
                    context,
                    function, finishing,
                )?;
                if !matches!(self.producer, ReferenceProducerV1::Entry(original) if original == entry)
                {
                    return Err(freeze("expression/reference-text-entry-producer"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                entry_value(read.requirement(), &self.read, &self.producer, context)
            }
            Reference::DynamicEntry(read) => {
                let entry = prepare_dynamic_entry(read, &self.read, context, function, finishing)?;
                if !matches!(self.producer, ReferenceProducerV1::Entry(original) if original == entry)
                {
                    return Err(freeze("expression/reference-dynamic-entry-producer"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                dynamic_entry_value(read.requirement(), &self.read, &self.producer)
            }
            Reference::LoopDynamic(original) => {
                let producer = loop_dynamic_producer_v1(
                    plan, node, original, &self.read, context, function, finishing,
                )?;
                if !self.producer.same_source_v1(&producer) {
                    return Err(freeze("source-loop/dynamic-point-binding"));
                }
                let value = self
                    .read
                    .value_for(
                        plan.owner(),
                        plan.nodes()[node].site().node(),
                        original.binding(),
                    )
                    .map_err(|error| error.to_string())?;
                if matches!(&producer, ReferenceProducerV1::Phi(point) if point.values().0 != value) {
                    return Err(freeze("source-loop/dynamic-point-value"));
                }
                if let Some(finishing) = finishing {
                    self.validate_finished_dependencies_v1(function, finishing)?;
                }
                Ok(value)
            }
            _ => Err(freeze("expression/reference-source-node")),
        }
    }
}

/// The one read port for a local: the value defined by its current generation
/// and the source of that definition. An initializer and a completed rebind are
/// producers of the same answer; a formal's entry value fits `Entry`.
pub(super) fn current_local_source_v1(
    binding: crate::mir::resolved_semantics::BindingRefV1,
    read: &BindingValueObservationV2,
    context: CallValidationContextV1<'_>,
    function: &MirFunction,
    finishing: Option<&Finished>,
) -> Result<(ValueId, ReferenceProducerV1), String> {
    let defined = read.loan_current_value_v1(binding)?;
    let producer = match read.current_rebind_v1()? {
        Some(frame) => context.with_original_rebind_v1(&frame, |packet| {
            if packet.value() != defined {
                return Err(freeze("expression/rebind-assigned-value"));
            }
            Ok(packet.root_producer().clone())
        })?,
        None => match finishing {
            Some(finishing) => ReferenceProducerV1::Definition(
                finishing.captured_definition(defined)?.clone(),
            ),
            None => definition_for_initializer(defined, function, context)?,
        },
    };
    Ok((defined, producer))
}

fn alias_reference_v1(
    plan: &std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
    node: usize,
    source: &Reference,
    read: &ExactLexicalReadV1,
    context: CallValidationContextV1<'_>,
    function: &MirFunction,
    finishing: Option<&Finished>,
) -> Result<(ValueId, ReferenceProducerV1), String> {
    let value = read
        .value_for(plan.owner(), plan.nodes()[node].site().node(), source.binding())
        .map_err(|error| error.to_string())?;
    let (_, producer) = current_local_source_v1(
        source.binding(), read.binding_observation_v2(), context, function, finishing,
    )?;
    Ok((value, producer))
}

#[path = "expression_binding_provenance.rs"]
mod binding_provenance;
pub(in crate::mir) use binding_provenance::ScalarBindingReadProofV1;
