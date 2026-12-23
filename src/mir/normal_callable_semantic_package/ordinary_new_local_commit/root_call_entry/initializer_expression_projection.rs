//! Source selection for the same Local initializer physical consumer.
use super::*;
use super::expression_projection::materialize_pair_matches;
use crate::mir::instruction::StringInvokeOperand as Operand;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1;
use crate::mir::resolved_semantics::home_new_prefix::CheckedInitializerExpressionFrameV1;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

impl OrdinaryNewClaimLedgerV1 {
    /// Borrow the already checked source transfer from the same Home flow.
    pub(crate) fn move_initializer_v1(
        &self,
        owner: FunctionOwnerIdV1,
        statement: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<
        Option<(
            Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
            crate::mir::resolved_semantics::BindingRefV1,
            OwnedExprSiteV1,
        )>,
        String,
    > {
        let tag = "move-initializer/source-owner-or-duplicate";
        let row = self.unique_root_flow_row_v1(owner, |plan| {
            plan.move_initializer_v1()
                .filter(|(source, _, _)| source.root().statement().node() == statement)
                .map(|(source, from, acquisition)| (Rc::clone(source), from, acquisition.clone()))
        }, tag)?;
        if row.as_ref().is_some_and(|(source, from, acquisition)|
            source.owner() != owner || from.owner() != owner || acquisition.owner() != owner)
        {
            return Err(freeze(tag));
        }
        Ok(row)
    }

    pub(crate) fn initializer_expression_frame_v1(
        &self, owner: FunctionOwnerIdV1, statement: &crate::mir::resolved_semantics::SourceNodeSiteV1,
    ) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedInitializerExpressionFrameV1>>, String>{
        let frame = self.unique_root_flow_row_v1(owner, |plan| {
            plan.initializer_frame()
                .filter(|frame| frame.source().root().statement().node() == statement)
                .cloned()
        }, "text-initializer/duplicate-source-frame")?;
        if frame.as_ref().is_some_and(|frame| frame.source().owner() != owner) {
            return Err(freeze("text-initializer/source-owner"));
        }
        // A Local without a retained plan is outside before selection and
        // goes on as before. A retained plan is selected: it is issued only
        // when a successful exit executes it, and otherwise closes this
        // function with the first exit row's missing site and reason. It
        // never falls back to an older lowering.
        let Some(frame) = frame else { return Ok(None) };
        let completion = self
            .completion_for_owner(owner)
            .ok_or_else(|| freeze("initializer-expression/exit-unavailable"))?;
        let flow = completion
            .cleanup()
            .root_flow()
            .ok_or_else(|| freeze("initializer-expression/exit-unavailable"))?;
        if flow.issues_initializer_v1(&frame) {
            return Ok(Some(frame));
        }
        use crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1 as Exit;
        let issue = completion
            .explicit_sites()
            .iter()
            .cloned()
            .map(Exit::Explicit)
            .chain(completion.implicit_body_end().map(|_| Exit::ImplicitBodyEnd))
            .find_map(|exit| flow.exit_row_v1(&exit).and_then(|row| row.err().cloned()))
            .unwrap_or(crate::mir::resolved_semantics::home_new_prefix::HomePrefixUnavailableV1::TerminalNotCovered);
        Err(format!("{}: {issue:?}", freeze("initializer-expression/exit-unavailable")))
    }
}

/// The completed Local receipt and the sole original evaluation share one pool.
#[derive(Debug)]
pub(crate) struct InitializerExpressionContractV1 {
    frame: Rc<CheckedInitializerExpressionFrameV1>,
    value: ValueId,
    local: ValueId,
    copy: Option<Binding>,
    install: Option<Binding>,
    loop_residency: Option<(
        Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        Vec<crate::mir::builder::BindingValueObservationV2>,
    )>,
    /// The Materialize pair proves this Local owns a Text snapshot.
    purpose_acquisition: Option<[Binding; 2]>,
}
impl super::ExpressionEmissionSourceV1 for InitializerExpressionContractV1 {
    fn evaluation(
        &self,
    ) -> &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1 {
        self.frame.evaluation()
    }
}
impl ExpressionEmissionV1<InitializerExpressionContractV1> {
    pub(crate) fn frame(&self) -> &Rc<CheckedInitializerExpressionFrameV1> {
        &self.contract.frame
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn checked_text_operand_v1(
        &self,
    ) -> Result<Option<(&Binding, crate::mir::resolved_semantics::BindingRefV1)>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        if !self.frame().checks_text_destination_v1() {
            return Ok(None);
        }
        let Some(Reference::DynamicEntry(read)) = self.frame().evaluation().references().get(&0)
        else {
            return Ok(None);
        };
        let pair = self.contract.purpose_acquisition.as_ref()
            .ok_or_else(|| freeze("initializer-expression/snapshot-pair"))?;
        Ok(Some((&pair[0], read.requirement().formal().1)))
    }
    pub(crate) fn value(&self) -> ValueId {
        self.contract.value
    }
    pub(in crate::mir) fn reference_read_v1(
        &self,
        node: usize,
    ) -> Option<&super::expression_projection::ExpressionReferenceReadV1> {
        self.reference_reads.get(&node)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn local_value(&self) -> ValueId {
        self.contract.local
    }
    pub(in crate::mir::normal_callable_semantic_package) fn install_binding(
        &self,
    ) -> Option<&Binding> {
        self.contract.install.as_ref()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_text_home(&self) -> bool {
        self.frame().is_text_residence() && self.value() == self.contract.local && self.contract.copy.is_none()
            && self.contract.install.as_ref().is_some_and(|(_, row)| matches!(row,
                MirInstruction::StringResidenceInstall { value, replaces: None, returning: false } if *value == self.value()))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_dynamic_carrier(&self) -> bool {
        self.frame().owns_dynamic_result_v1()
            && self.value() == self.contract.local
            && self.contract.copy.is_none()
            && self.contract.install.is_none()
            && self.values.first() == Some(&Some(Operand::DynamicCarrier(self.value()).into()))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn has_dynamic_alias(&self) -> bool {
        self.frame().is_dynamic_alias()
            && self.contract.install.is_none()
            && self.values.first() == Some(&Some(Operand::Dynamic(self.value()).into()))
            && self.contract.copy.as_ref().is_some_and(|(_, row)| {
                matches!(row,
                MirInstruction::Copy { dst, src } if *dst == self.contract.local && *src == self.value())
            })
    }
    pub(in crate::mir::normal_callable_semantic_package) fn dynamic_read_binding_v1(
        &self,
    ) -> Result<&Binding, String> {
        if self.has_dynamic_alias() {
            return self
                .contract
                .copy
                .as_ref()
                .ok_or_else(|| freeze("initializer-expression/local-copy-receipt"));
        }
        self.dynamic_result_binding_v1()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn dynamic_result_binding_v1(
        &self,
    ) -> Result<&Binding, String> {
        if !self.has_dynamic_carrier() {
            return Err(freeze(
                "initializer-expression/dynamic-carrier-local-handoff",
            ));
        }
        if let Some(core) = self.frame().evaluation().cores().get(&0)
            .filter(|core| core.local_array_v1().is_some() && core.is_array_dynamic_get_v1())
        {
            let expression = self.expression();
            let (std::ops::ControlFlow::Break(operation @ InvokeOperation::DynamicArrayGet { .. }), _) =
                expression.core_operation_v1(core)?
            else {
                return Err(freeze("initializer-expression/dynamic-result-pair"));
            };
            return expression.core_normal_binding_v1(&operation, self.value());
        }
        if self.frame().evaluation().operations().iter().any(|operation| operation.node() == 0) {
            // A checked operator owns its result: its own Invoke is the source.
            let expression = self.expression();
            expression.dynamic_operator_original_v1(0, self.value())?;
            return expression.require_unique(|row| {
                matches!(row, MirInstruction::InvokeNormalResult { dst, .. } if *dst == self.value())
            });
        }
        let Some(root) = self.frame().source().nodes().first() else {
            return Err(freeze("initializer-expression/dynamic-source-root"));
        };
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            self.frame().source().owner(),
            root.site().clone(),
        );
        let mut ordinary = self.calls.iter().filter(|call| {
            call.call_site() == &site
                && call.original_source().result()
                    .is_some_and(crate::mir::instruction::InvokeCallResultKind::yields_carrier)
        });
        if let Some(call) = ordinary.next() {
            if ordinary.next().is_some()
                || self
                    .dynamic_calls_v1()
                    .any(|call| call.source().site() == &site)
            {
                return Err(freeze("initializer-expression/dynamic-result-pair"));
            }
            let (_, normal) = call.outer_bindings()?;
            if !matches!(normal.1, MirInstruction::InvokeNormalResult { dst, .. } if dst == self.value())
            {
                return Err(freeze("initializer-expression/dynamic-result-pair"));
            }
            return Ok(normal);
        }
        let mut calls = self
            .dynamic_calls_v1()
            .filter(|call| call.source().site() == &site && call.value() == self.value());
        let call = calls
            .next()
            .ok_or_else(|| freeze("initializer-expression/dynamic-result-pair"))?;
        if calls.next().is_some() {
            return Err(freeze("initializer-expression/dynamic-result-pair"));
        }
        Ok(call.projection_binding())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn root_acquisition_binding_v1(
        &self,
    ) -> Result<&Binding, String> {
        if !self.has_text_home() {
            return Err(freeze("initializer-expression/no-text-home"));
        }
        self.expression().require_unique(|row| {
            matches!(row,
            MirInstruction::InvokeNormalResult { dst, .. } if *dst == self.value())
        })
    }
    pub(in crate::mir::normal_callable_semantic_package) fn receipt_copy_binding_v1(
        &self,
    ) -> Option<&Binding> {
        self.contract.copy.as_ref()
    }
    pub(crate) fn calls(&self) -> impl Iterator<Item = &EmittedLexicalCallProjectionV1> {
        self.calls.iter().map(Rc::as_ref)
    }
    /// Scalar dependencies of this same complete initializer. Call/field/
    /// ownership effects keep their own source consumers and are never lent.
    pub(in crate::mir::normal_callable_semantic_package) fn scalar_source_bindings_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        if !self.frame().is_i64() && !self.frame().is_bool() {
            return Err(freeze("expression/scalar-entry-contract"));
        }
        let expression = self.expression();
        let mut source = expression.ordered_bindings_in_context(context)?;
        source.extend(expression.scalar_copy_dependencies_v1(context)?);
        for read in self.reference_reads.values() {
            source.extend(read.dependencies()?);
        }
        source.extend(self.receipt_copy_binding_v1().cloned());
        let mut bindings = Vec::new();
        for binding in source.into_iter().filter(|(_, instruction)| {
            matches!(
                instruction,
                MirInstruction::Copy { .. }
                    | MirInstruction::Phi { .. }
                    | MirInstruction::BinOp { .. }
                    | MirInstruction::Compare { .. }
            )
        }) {
            if !bindings.contains(&binding) {
                bindings.push(binding);
            }
        }
        Ok(bindings)
    }

    pub(super) fn source_dependencies_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        let mut dependencies = Vec::new();
        for read in &self.path_reads {
            dependencies.extend_from_slice(read.original_copy_dependencies_v1()?);
        }
        for read in self.reference_reads.values() {
            dependencies.extend(read.dependencies()?);
        }
        dependencies.extend(
            self.expression()
                .ordered_bindings_in_context(context)?,
        );
        dependencies.extend(
            self.expression()
                .scalar_copy_dependencies_v1(context)?,
        );
        for call in self.calls() {
            dependencies.extend(call.source_loop_argument_bindings_in_context_v1(context)?);
            dependencies.extend(
                call.copy_dependencies_in_context(context)?
                    .into_iter()
                    .map(|(_, binding)| binding),
            );
        }
        for call in self.dynamic_calls_v1() {
            dependencies.extend(call.scope_bindings_in_context_v1(context)?.1);
        }
        for node in self.frame().source().nodes() {
            dependencies.extend(context.ledger().checked_field_copy_dependencies_v1(
                &OwnedExprSiteV1::new(self.frame().source().owner(), node.site().clone()),
                context,
            )?);
        }
        let mut unique = Vec::new();
        for dependency in dependencies {
            if !unique.contains(&dependency) {
                unique.push(dependency);
            }
        }
        Ok(unique)
    }
    pub(in crate::mir) fn new_initializer_v1(
        frame: Rc<CheckedInitializerExpressionFrameV1>,
        value: ValueId,
        local: ValueId,
        copy: Option<Binding>,
        body: crate::mir::builder::EmittedExpressionBodyV1,
        terminal: Option<Binding>,
        continuation: Option<Binding>,
        loop_residency: Option<(
            Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
            Vec<crate::mir::builder::BindingValueObservationV2>,
        )>,
        purpose_acquisition: Option<[Binding; 2]>,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
    ) -> Result<Self, String> {
        let install = body
            .bindings
            .iter()
            .find(|(_, row)| matches!(row, MirInstruction::StringResidenceInstall { .. }))
            .cloned();
        let contract = InitializerExpressionContractV1 {
            frame,
            value,
            local,
            copy,
            install,
            loop_residency,
            purpose_acquisition,
        };
        let mut packet = Self::from_body(contract, body, terminal, continuation);
        packet.root_fault = None; // Local has no borrowed Return-root boundary.
        let _physical_scope = ledger.physical_validation_scope_v1(function, None, false);
        let context = CallValidationContextV1::Lowering(ledger);
        let covered = packet.validate_paths(context, function, None)?;
        packet.validate_binding_write_scope_v1(
            context,
            function,
            &covered,
            packet.contract.purpose_acquisition.as_ref(),
            packet.contract.install.as_ref(),
        )?;
        Ok(packet)
    }
    fn validate_source(&self, context: CallValidationContextV1<'_>) -> Result<(), String> {
        let selected = context
            .ledger()
            .initializer_expression_frame_v1(
                self.frame().source().owner(),
                self.frame().source().root().statement().node(),
            )?
            .ok_or_else(|| freeze("initializer-expression/source-missing"))?;
        let expected = if self.frame().is_bool() {
            EvaluatedExpressionValueV1::Bool(self.value())
        } else if self.frame().is_i64() {
            Operand::NormalInteger(self.value()).into()
        } else if let Some(literal) = self.frame().plain_literal_v1() {
            use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
            match literal {
                Literal::String(_) => Operand::TextOperand(self.value()).into(),
                Literal::Null => EvaluatedExpressionValueV1::Null(self.value()),
                Literal::Float(_) => EvaluatedExpressionValueV1::Float(self.value()),
                _ => return Err(freeze("initializer-expression/source-or-result")),
            }
        } else if self.has_dynamic_carrier() {
            Operand::DynamicCarrier(self.value()).into()
        } else if self.has_dynamic_alias() {
            Operand::Dynamic(self.value()).into()
        } else if self.has_text_home() {
            // A snapshot Local keeps the original carrier as the evaluation root.
            match &self.contract.purpose_acquisition {
                Some([invoke, _]) => match &invoke.1 {
                    MirInstruction::Invoke {
                        operation:
                            InvokeOperation::String(
                                crate::mir::instruction::StringInvokeOperation::Materialize {
                                    value,
                                },
                            ),
                        ..
                    } => match value {
                        crate::mir::instruction::StringInvokeOperand::DynamicCarrier(carrier) => {
                            Operand::DynamicCarrier(*carrier)
                        }
                        Operand::Dynamic(value) if self.frame().checks_text_destination_v1() => {
                            Operand::Dynamic(*value)
                        }
                        _ => return Err(freeze("initializer-expression/source-or-result")),
                    },
                    _ => return Err(freeze("initializer-expression/source-or-result")),
                },
                None => Operand::OwnedString(self.value()),
            }
            .into()
        } else {
            return Err(freeze("initializer-expression/source-or-result"));
        };
        if self.contract.purpose_acquisition.is_some() != self.frame().materializes_root() {
            return Err(freeze("initializer-expression/snapshot-root"));
        }
        if let Some([invoke, normal]) = &self.contract.purpose_acquisition {
            if !materialize_pair_matches(&self.original, invoke, normal, self.value(), None)
            {
                return Err(freeze("initializer-expression/snapshot-pair"));
            }
        }
        if !Rc::ptr_eq(&selected, self.frame())
            || self.values.first() != Some(&Some(expected))
            || context
                .ledger()
                .expression_requires_fault_frame_v1(self.frame().evaluation())?
                && !matches!(
                    self.terminal.as_ref().map(|row| &row.1),
                    Some(MirInstruction::Jump {
                        edge_args: None,
                        ..
                    })
                )
            || context
                .ledger()
                .expression_requires_fault_frame_v1(self.frame().evaluation())?
                && !matches!(
                    self.continuation.as_ref().map(|row| &row.1),
                    Some(MirInstruction::Jump {
                        edge_args: None,
                        ..
                    })
                )
        {
            return Err(freeze("initializer-expression/source-or-result"));
        }
        let installs = self
            .original
            .iter()
            .filter(|(_, row)| matches!(row, MirInstruction::StringResidenceInstall { .. }))
            .count();
        if installs != usize::from(self.has_text_home()) {
            return Err(freeze("initializer-expression/install-census"));
        }
        if self.frame().owns_dynamic_result_v1() && !self.has_dynamic_carrier() {
            return Err(freeze(
                "initializer-expression/dynamic-carrier-local-handoff",
            ));
        }
        if self.frame().reuses_null_literal_v1()
            && (self.value() != self.contract.local
                || self.contract.copy.is_some()
                || self.contract.install.is_some())
        {
            return Err(freeze("initializer-expression/local-copy-receipt"));
        }
        if (self.frame().is_i64() || self.frame().is_bool())
            && self.contract.copy.as_ref().is_none_or(|(_, row)| {
                !matches!(row, MirInstruction::Copy { dst, src }
            if *dst == self.contract.local && *src == self.value())
            })
        {
            return Err(freeze("initializer-expression/local-copy-receipt"));
        }
        if let Some(sum) = self.frame().signed_root_sum() {
            let Some(crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::Scalar(read))
                = self.frame().evaluation().references().get(&0) else { return Err(freeze("initializer-expression/source-or-result")); };
            let read = read
                .original_read()
                .ok_or_else(|| freeze("initializer-expression/source-or-result"))?;
            let source = context
                .ledger()
                .require_borrowed_formal_ingress_v1(|| freeze("initializer-expression/source-or-result"))?;
            let current = source
                .lend_current_scalar_sum_v1(read)
                .ok_or_else(|| freeze("initializer-expression/source-or-result"))?;
            if !self.frame().is_i64()
                || self.frame().owns_root()
                || !sum.signed_only()
                || !Rc::ptr_eq(sum, &current)
                || read.read() != self.frame().source().nodes()[0].site()
            {
                return Err(freeze("initializer-expression/source-or-result"));
            }
        }
        self.expression().validate_source(context)
    }
    pub(super) fn validate_recorded(
        &self,
        bindings: &[Binding],
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        self.expression()
            .validate_recorded(bindings, finishing)?;
        for expected in [&self.entry, &self.terminal, &self.continuation]
            .into_iter()
            .flatten()
        {
            if !self.original.contains(expected) {
                return Err(freeze("initializer-expression/structural-membership"));
            }
        }
        if finishing.is_none()
            && self
                .contract
                .copy
                .as_ref()
                .is_some_and(|copy| bindings.iter().filter(|row| *row == copy).count() != 1)
        {
            return Err(freeze("initializer-expression/local-copy-membership"));
        }
        Ok(())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_paths(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        self.validate_source(context)?;
        context.ledger().validate_initializer_local_copy_v1(
            context,
            function,
            finishing,
            self.value(),
            self.contract.local,
            self.contract.copy.as_ref(),
        )?;
        let unwind = self
            .contract
            .loop_residency
            .as_ref()
            .map(|(product, reads)| {
                context.ledger().loop_expression_carrier_unwind_v2(
                    self.frame().evaluation(),
                    product,
                    reads,
                    context,
                    function,
                    finishing,
                )
            })
            .transpose()?;
        let expression = self.expression();
        let expression = match &unwind {
            Some(unwind) => expression.with_prior_home_unwind(unwind),
            None => expression,
        };
        if self.has_dynamic_carrier() {
            if self.dynamic_result_binding_v1()?.1.dst_value() != Some(self.value()) {
                return Err(freeze("initializer-expression/dynamic-result-drift"));
            }
            expression.validate_continuation_v1(
                context,
                function,
                finishing,
                &self.terminal,
                &self.continuation,
                ExpressionContinuationPolicyV1 {
                    entry: Some(&self.entry),
                    forwarded_dynamic_carrier: Some((self.value(), CarrierHandoffV1::Pending)),
                    ..Default::default()
                },
            )
        } else {
            expression.validate_continuation_v1(
                context,
                function,
                finishing,
                &self.terminal,
                &self.continuation,
                ExpressionContinuationPolicyV1 {
                    entry: Some(&self.entry),
                    residence: self.contract.install.as_ref(),
                    purpose_acquisition: self.contract.purpose_acquisition.as_ref(),
                    ..Default::default()
                },
            )
        }
    }
}
impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn prepare_initializer_expression_bindings(
        &self,
        packet: Rc<ExpressionEmissionV1<InitializerExpressionContractV1>>,
        bindings: Vec<Binding>,
    ) -> Result<PreparedLifecyclePrefixBindingGroupV1<'_>, String> {
        self.prepare_local_call_binding_group(
            packet.contract.frame.source().owner(),
            RootLifecyclePrefixBindingGroupV1::new_initializer(packet, bindings)?,
        )
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn validate_initializer_expression_source_v1(
        &self,
        frame: &Rc<CheckedInitializerExpressionFrameV1>,
    ) -> Result<(), String> {
        let site = OwnedExprSiteV1::new(
            frame.source().owner(),
            frame.source().nodes()[0].site().clone(),
        );
        let source = self.next_prefix_source_v2(frame.source().owner(), &site)?;
        if !matches!(source.as_ref(), Some(LifecyclePrefixSourceV1::InitializerExpression { frame: original, .. }) if Rc::ptr_eq(original, frame))
        {
            return Err(freeze("initializer-expression/source-prefix-order"));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "initializer_expression_projection_tests.rs"]
mod tests;

#[path = "initializer_local_copy.rs"]
mod local_copy;
