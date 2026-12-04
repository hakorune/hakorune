//! Tie an observed argument value to the original lexical argument meaning.
use super::super::expression_projection::{
    ExpressionCallArgumentSourceV1, ExpressionCallTransientPrefixV1, ExpressionOwnedTemporaryV1,
};
use super::*;
use crate::mir::normal_callable_semantic_package::HomeCleanupActionV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::OwnedExprSiteV1;

#[path = "lexical_argument_expression.rs"]
mod expression;
#[path = "lexical_argument_expression_validation.rs"]
mod expression_validation;

impl LexicalCallArgumentProjectionV1 {
    pub(super) fn source_loop_bindings_in_context_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        let bindings = match self {
            Self::Expression(packet) => packet.source_loop_bindings_in_context_v1(context)?,
            Self::CallResult(call) => call.source_loop_argument_bindings_in_context_v1(context)?,
            _ => Vec::new(),
        };
        Ok(bindings)
    }

    pub(crate) fn dynamic_carrier_append_entry_binding_v1(&self) -> Result<&Binding, String> {
        let Self::Expression(packet) = self else {
            return Err(freeze("array-append/dynamic-expression-projection"));
        };
        let root = packet
            .frame
            .source()
            .nodes()
            .first()
            .ok_or_else(|| freeze("array-append/dynamic-expression-root"))?
            .site();
        let mut calls = packet
            .body
            .dynamic_calls
            .iter()
            .filter(|call| call.source().site().site() == root);
        let entry = calls
            .next()
            .ok_or_else(|| freeze("array-append/dynamic-expression-call"))?;
        if calls.next().is_some() {
            return Err(freeze("array-append/dynamic-expression-call-duplicate"));
        }
        Ok(entry.invoke_binding())
    }

    pub(super) fn borrowed_expression_value_v1(
        &self,
        actual: &crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1,
        call: &OwnedExprSiteV1,
        ordinal: u32,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<ValueId, String> {
        let crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::Expression(
            original,
        ) = actual
        else {
            return Err(freeze("argument-expression/borrowed-source-required"));
        };
        let Self::Expression(packet) = self else {
            return Err(freeze("argument-expression/borrowed-packet-required"));
        };
        let source = packet.frame.source();
        let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { call: outer, ordinal: position, .. } = source.root()
            else { return Err(freeze("argument-expression/source-purpose")) };
        if !std::rc::Rc::ptr_eq(original.frame(), &packet.frame)
            || packet.completion
                != if packet.frame.is_i64() {
                    ArgumentCompletionV1::ScalarCompleted
                } else if packet.frame.is_dynamic_carrier_append_v1() {
                    ArgumentCompletionV1::DynamicCarrierDeferred
                } else {
                    ArgumentCompletionV1::OwnedTextDeferred
                }
            || source.owner() != call.owner()
            || outer.site() != call.site()
            || *position != ordinal
            || source.nodes().first().map(|node| node.site()) != Some(site)
        {
            return Err(freeze("argument-expression/borrowed-original-identity"));
        }
        packet.validate_source(context)
    }

    pub(in crate::mir) fn value_for_source_v1(
        &self,
        source: &LocalCallArgumentV1,
        owner: FunctionOwnerIdV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
        row: Option<CallPacketSourceLoanV1<'_>>,
        context: Option<CallValidationContextV1<'_>>,
    ) -> Result<ValueId, String> {
        Ok(match (self, source) {
            (
                LexicalCallArgumentProjectionV1::Integer((
                    _,
                    MirInstruction::Const {
                        dst,
                        value: crate::mir::ConstValue::Integer(actual),
                    },
                )),
                LocalCallArgumentV1::Integer(expected),
            ) if actual == expected => *dst,
            (
                LexicalCallArgumentProjectionV1::Scalar(read),
                LocalCallArgumentV1::Scalar(binding),
            ) => read
                .value_for(owner, site.node(), *binding)
                .map_err(|error| format!("[freeze:contract][lexical-i64/argument/{error:?}]"))?,
            (
                LexicalCallArgumentProjectionV1::CallResult(emitted),
                LocalCallArgumentV1::CallResult(inner),
            ) if inner.site().owner() == owner
                && inner.site().site() == site
                && emitted.call_site() == inner.site() =>
            {
                emitted.value_using(owner, inner.arguments(), context)?
            }
            (
                projection,
                LocalCallArgumentV1::BorrowedActual {
                    ordinal,
                    site: original,
                },
            ) if original == site => borrowed_projection::value(
                projection,
                owner,
                row.ok_or_else(|| freeze("lexical-i64/borrowed-source-row-missing"))?,
                *ordinal,
                original,
                context.ok_or_else(|| freeze("lexical-i64/borrowed-lender-missing"))?,
            )?,
            (
                Self::Expression(packet),
                LocalCallArgumentV1::Expression {
                    ordinal,
                    site: original,
                },
            ) if original == site => {
                if packet.completion != ArgumentCompletionV1::ScalarCompleted
                    || packet.ordinal()? != *ordinal
                    || packet.frame.source().owner() != owner
                    || packet
                        .frame
                        .source()
                        .nodes()
                        .first()
                        .is_none_or(|root| root.site() != site)
                {
                    return Err(freeze("argument-expression/ordinal-owner"));
                }
                packet.validate_source(
                    context.ok_or_else(|| freeze("argument-expression/context-missing"))?,
                )?
            }
            _ => return Err(freeze("lexical-i64/argument-projection-drift")),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgumentCompletionV1 {
    ScalarCompleted,
    OwnedTextDeferred,
    DynamicCarrierDeferred,
}

/// Observations remain within the enclosing Call packet, never a second pool.
#[derive(Debug)]
pub(crate) struct EmittedArgumentExpressionProjectionV1 {
    frame: std::rc::Rc<
        crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1,
    >,
    body: crate::mir::builder::EmittedExpressionBodyV1,
    terminal: Option<Binding>,
    continuation: Option<Binding>,
    purpose_acquisition: Option<[Binding; 2]>,
    completion: ArgumentCompletionV1,
    retained_argument_frames: Option<
        Box<
            [std::rc::Rc<
                crate::mir::resolved_semantics::home_new_prefix::CheckedArgumentExpressionFrameV1,
            >],
        >,
    >,
}
impl EmittedLexicalCallProjectionV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn deferred_argument_ends_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<InvokeOperation>, String> {
        self.prepared.deferred_argument_ends_v1(context)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn argument_completion_binding_v1(
        &self,
    ) -> Result<&Binding, String> {
        match &self.argument_cleanup {
            Some(cleanup) => Ok(&cleanup.continuation),
            None => self.outer_bindings().map(|(_, normal)| normal),
        }
    }

    /// The enclosing Call is the common consumer of its source-bound argument
    /// evaluations. Completed scalar children stay outside its live-temp stack.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_expression_arguments_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &crate::mir::MirFunction,
        finishing: Option<&FinishedBindings>,
        bindings: &[Binding],
        coordinates: Option<&FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        self.validate_expression_arguments_with_prefix_v1(
            context,
            function,
            finishing,
            bindings,
            coordinates,
            None,
        )
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_expression_arguments_with_prefix_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &crate::mir::MirFunction,
        finishing: Option<&FinishedBindings>,
        bindings: &[Binding],
        coordinates: Option<&FinishedBindings>,
        inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        self.validate_expression_arguments_with_cancellation_v1(
            context,
            function,
            finishing,
            bindings,
            coordinates,
            inherited,
            &[],
        )
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_expression_arguments_with_cancellation_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &crate::mir::MirFunction,
        finishing: Option<&FinishedBindings>,
        bindings: &[Binding],
        coordinates: Option<&FinishedBindings>,
        inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
        normal_fault_cancellation: &[HomeCleanupActionV1],
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        let original = match self.row.loan() {
            crate::mir::normal_callable_semantic_package::CallPacketSourceLoanV1::Static { observation, .. } => {
                self.row.loan().validate_static(context.ledger())?;
                Some(ExpressionCallArgumentSourceV1::from_local(observation))
            }
            crate::mir::normal_callable_semantic_package::CallPacketSourceLoanV1::Instance(_) => {
                context.ledger().local_call_for_owner(self.call_site().owner(), self.call_site().site())
                    .map(ExpressionCallArgumentSourceV1::from_local)
            }
        };
        self.validate_expression_arguments_at_source_v1(
            context,
            function,
            finishing,
            bindings,
            coordinates,
            inherited,
            original,
            normal_fault_cancellation,
        )
    }
    /// Raw loans stay inside the enclosing purpose's complete final validation.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn array_argument_operation_bindings_v1(
        &self,
        operation: &std::rc::Rc<
            crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
        >,
        context: CallValidationContextV1<'_>,
    ) -> Result<Option<(Binding, Binding)>, String> {
        let mut pairs = Vec::new();
        for argument in &self.prepared.arguments {
            match argument {
                LexicalCallArgumentProjectionV1::Expression(packet) => {
                    pairs.extend(
                        packet
                            .expression()
                            .array_operation_bindings_v1(operation, context)?,
                    );
                    for call in &packet.body.calls {
                        pairs
                            .extend(call.array_argument_operation_bindings_v1(operation, context)?);
                    }
                }
                LexicalCallArgumentProjectionV1::CallResult(call) => {
                    pairs.extend(call.array_argument_operation_bindings_v1(operation, context)?);
                }
                _ => {}
            }
        }
        if pairs.len() > 1 {
            return Err(freeze("finished-array-field/source-membership"));
        }
        Ok(pairs.pop())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn validate_expression_arguments_at_source_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &crate::mir::MirFunction,
        finishing: Option<&FinishedBindings>,
        bindings: &[Binding],
        coordinates: Option<&FinishedBindings>,
        inherited: Option<&ExpressionCallTransientPrefixV1<'_>>,
        original: Option<ExpressionCallArgumentSourceV1<'_>>,
        normal_fault_cancellation: &[HomeCleanupActionV1],
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        if let Some(prefix) = inherited {
            prefix.require_call(self)?;
        }
        if original.is_some_and(|source| {
            source.site() != self.call_site()
                || source.arguments().len() != self.prepared.arguments.len()
        }) {
            return Err(freeze("argument-expression/prefix-original-call"));
        }
        if finishing.is_none() {
            self.validate_original_argument_order_v1(function, context)?;
        }
        let mut covered = std::collections::BTreeSet::new();
        for (ordinal, argument) in self.prepared.arguments.iter().enumerate() {
            if let LexicalCallArgumentProjectionV1::TakenObjectArgument {
                site,
                value,
                origin: TakenObjectArgumentOriginV1::Completed(_),
                ..
            } = argument
            {
                let acquisition = OwnedExprSiteV1::new(self.call_site().owner(), site.clone());
                let prefix = ExpressionCallTransientPrefixV1::for_prepared_call_argument(
                    original.ok_or_else(|| freeze("taken-argument/call-source"))?,
                    ordinal,
                    &self.prepared.arguments[..ordinal],
                    context,
                    inherited,
                )?;
                let expected = prefix.unwind_for_taken_new_v1(&acquisition)?;
                context
                    .ledger()
                    .require_taken_new_prefix_v1(&acquisition, *value, &expected)?;
                continue;
            }
            if let LexicalCallArgumentProjectionV1::Expression(packet) = argument {
                let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { call, ordinal: position, .. } = packet.frame.source().root()
                    else { return Err(freeze("argument-expression/source-purpose")) };
                if packet.frame.source().owner() != self.call_site().owner()
                    || call.site() != self.call_site().site()
                    || *position as usize != ordinal
                    || self.row.loan().argument_sites().get(ordinal)
                        != packet
                            .frame
                            .source()
                            .nodes()
                            .first()
                            .map(|node| node.site())
                {
                    return Err(freeze("argument-expression/enclosing-call"));
                }
                let prefix = ExpressionCallTransientPrefixV1::for_prepared_call_argument(
                    original.ok_or_else(|| freeze("argument-expression/prefix-original-call"))?,
                    ordinal,
                    &self.prepared.arguments[..ordinal],
                    context,
                    inherited,
                )?;
                prefix.for_argument(packet.frame.evaluation())?;
                covered.extend(argument.validate_expression_physical_with_prefix_v1(
                    context,
                    function,
                    finishing,
                    bindings,
                    coordinates,
                    Some(&prefix),
                )?);
                continue;
            }
            covered.extend(argument.validate_expression_physical_with_prefix_v1(
                context,
                function,
                finishing,
                bindings,
                coordinates,
                inherited,
            )?);
            if let LexicalCallArgumentProjectionV1::CallResult(inner) = argument {
                let source = original.and_then(|source| match source.arguments().get(ordinal) {
                    Some(LocalCallArgumentV1::CallResult(inner)) => {
                        Some(ExpressionCallArgumentSourceV1::from_nested(inner))
                    }
                    _ => None,
                });
                let has_deferred = self.prepared.arguments[..ordinal]
                    .iter()
                    .map(|argument| argument.pre_entry_end_operations_v1(self.call_site(), context))
                    .collect::<Result<Vec<_>, _>>()?
                    .iter()
                    .any(|values| !values.is_empty());
                if has_deferred {
                    let prefix = ExpressionCallTransientPrefixV1::for_prepared_call_argument(
                        original
                            .ok_or_else(|| freeze("argument-expression/prefix-original-call"))?,
                        ordinal,
                        &self.prepared.arguments[..ordinal],
                        context,
                        inherited,
                    )?;
                    covered.extend(inner.validate_expression_arguments_at_source_v1(
                        context,
                        function,
                        finishing,
                        bindings,
                        coordinates,
                        Some(&prefix),
                        source,
                        &[],
                    )?);
                } else {
                    covered.extend(inner.validate_expression_arguments_at_source_v1(
                        context,
                        function,
                        finishing,
                        bindings,
                        coordinates,
                        inherited,
                        source,
                        &[],
                    )?);
                }
            }
        }
        covered.extend(self.validate_argument_lifetime_v1(
            context,
            function,
            finishing,
            inherited,
            original,
            normal_fault_cancellation,
        )?);
        Ok(covered)
    }

    /// Opaque children keep their own ownership checks. This only connects
    /// their original evaluation boundaries in source order before capture.
    pub(in crate::mir) fn validate_original_argument_order_v1(
        &self,
        function: &crate::mir::MirFunction,
        context: CallValidationContextV1<'_>,
    ) -> Result<(), String> {
        let mut previous = None;
        for argument in &self.prepared.arguments {
            if let Some((entry, completion)) =
                argument.original_argument_boundaries_v1(self.row.loan(), context)?
            {
                if let Some(previous) = previous {
                    super::super::expression_projection::normal_order(
                        function,
                        &[previous, entry],
                    )?;
                }
                previous = Some(completion);
            }
        }
        if let Some(previous) = previous {
            super::super::expression_projection::normal_order(
                function,
                &[previous, self.invoke.clone()],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
use crate::mir::normal_callable_semantic_package::HomeCleanupActionV1;
    #[test]
    fn same_owner_and_ordinal_cannot_substitute_another_original_argument_frame() {
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            "static box Values { find(p: i64): i64 { return p } run(n: i64): i64 { local a = Values.find(n + 1) local b = Values.find(n + 2) return 0 } } static box Main { main(args) { local out = Values.run(1) return 0 } }",
            crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable,
        ).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let mut frames = Vec::new();
        for declaration in package.batch().declarations() {
            if let Some(flow) = ledger
                .completion_for_owner(declaration.owner())
                .and_then(|completion| completion.cleanup().root_flow())
            {
                frames.extend(
                    flow.expression_plans()
                        .iter()
                        .filter_map(|plan| plan.argument_frame())
                        .cloned(),
                );
            }
        }
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].source().owner(), frames[1].source().owner());
        let context = CallValidationContextV1::Lowering(ledger);
        let source = frames[0].source();
        let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument {
            call, ordinal, ..
        } = source.root()
        else {
            panic!("expected the original call argument");
        };
        let original = ledger.local_call_for_owner(source.owner(), call.site()).unwrap();
        let prefix = ExpressionCallTransientPrefixV1::for_prepared_call_argument(
            ExpressionCallArgumentSourceV1::from_local(original),
            *ordinal as usize,
            &[],
            context,
            None,
        )
        .unwrap();
        assert!(prefix
            .for_argument(frames[0].evaluation())
            .unwrap()
            .is_empty());
        assert!(
            prefix.for_argument(frames[1].evaluation()).is_err(),
            "same owner and ordinal must not widen a synchronous prefix to another original Call"
        );
        let source = LocalCallArgumentV1::Expression {
            ordinal: 0,
            site: frames[1].source().nodes()[0].site().clone(),
        };
        let projection = LexicalCallArgumentProjectionV1::Expression(Box::new(
            EmittedArgumentExpressionProjectionV1 {
                frame: std::rc::Rc::clone(&frames[0]),
                body: crate::mir::builder::EmittedExpressionBodyV1 {
                    values: Vec::new(),
                    calls: Vec::new(),
                    dynamic_calls: Vec::new(),
                    path_reads: Vec::new(),
                    reference_reads: Default::default(),
                    temporaries: Vec::new(),
                    homes: Vec::new(),
                    fault_frame: Some(crate::mir::ValueId(0)),
                    inline_range: None,
                    entry: Some((
                        BasicBlockId(1),
                        MirInstruction::Jump {
                            target: BasicBlockId(2),
                            edge_args: None,
                        },
                    )),
                    bindings: Vec::new(),
                    root_cleanup: None,
                },
                retained_argument_frames: None,
                terminal: Some((
                    BasicBlockId(2),
                    MirInstruction::Jump {
                        target: BasicBlockId(3),
                        edge_args: None,
                    },
                )),
                continuation: Some((
                    BasicBlockId(3),
                    MirInstruction::Jump {
                        target: BasicBlockId(4),
                        edge_args: None,
                    },
                )),
                completion: ArgumentCompletionV1::ScalarCompleted,
                purpose_acquisition: None,
            },
        ));
        assert!(
            projection
                .value_for_source_v1(
                    &source,
                    frames[1].source().owner(),
                    frames[1].source().nodes()[0].site(),
                    None,
                    Some(CallValidationContextV1::Lowering(ledger))
                )
                .unwrap_err()
                .contains("argument-expression/ordinal-owner"),
            "foreign occurrence must refuse before examining any physical payload"
        );
    }
}

impl PreparedLexicalCallProjectionV1 {
    /// Derive retained ownership from the existing ordered original packets.
    pub(in crate::mir) fn deferred_argument_ends_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<InvokeOperation>, String> {
        LexicalCallArgumentProjectionV1::deferred_ends_for_arguments_v1(&self.arguments, context)
    }
}


impl LexicalCallArgumentProjectionV1 {
    fn original_argument_boundaries_v1(
        &self,
        row: CallPacketSourceLoanV1<'_>,
        context: CallValidationContextV1<'_>,
    ) -> Result<Option<(Binding, Binding)>, String> {
        Ok(match self {
            Self::Expression(packet) => match (&packet.body.entry, &packet.continuation) {
                (Some(entry), Some(continuation)) => Some((entry.clone(), continuation.clone())),
                (None, None) => packet
                    .body
                    .bindings
                    .first()
                    .cloned()
                    .zip(packet.body.bindings.last().cloned()),
                _ => return Err(freeze("expression/inline-delimiter-drift")),
            },
            Self::TakenObjectArgument {
                ordinal,
                site,
                value,
                origin: TakenObjectArgumentOriginV1::Completed(bounds),
                ..
            } => {
                let owner = row.call_site().owner();
                borrowed_projection::value(self, owner, row, *ordinal, site, context)?;
                let ordered = context.ledger().taken_new_argument_ordered_bindings_v1(
                    &OwnedExprSiteV1::new(owner, site.clone()),
                    row.call_site(),
                    *ordinal,
                    *value,
                    bounds,
                    context,
                )?;
                ordered.first().cloned().zip(ordered.last().cloned())
            }
            Self::TakenObjectArgument {
                origin: TakenObjectArgumentOriginV1::Read(_),
                ..
            } => None,
            Self::CallResult(packet) => {
                let mut entry = packet.invoke.clone();
                for argument in &packet.prepared.arguments {
                    if let Some((first, _)) =
                        argument.original_argument_boundaries_v1(packet.row.loan(), context)?
                    {
                        entry = first;
                        break;
                    }
                }
                let completion = match &packet.argument_cleanup {
                    Some(cleanup) => cleanup.continuation.clone(),
                    None => packet.projection.value()?.clone(),
                };
                Some((entry, completion))
            }
            _ => None,
        })
    }
}

impl EmittedLexicalCallProjectionV1 {
    /// Lend the computed descriptor from the SAME original actual/frame
    /// and verified Call packet. Physical SSA classification cannot issue it.
    pub(in crate::mir) fn borrowed_computed_argument_operand_v1(
        &self,
        ordinal: u32,
        context: CallValidationContextV1<'_>,
    ) -> Result<Option<crate::mir::instruction::StringInvokeOperand>, String> {
        let actuals = match context.finalized_source() {
            Some(source) => source.borrowed_packet_actuals_v1(self)?,
            None => self.row.loan().borrowed_actuals_in_context(context)?,
        };
        let Some(actuals) = actuals else {
            return Ok(None);
        };
        let Some(actual) = actuals.iter().find(|actual| actual.ordinal == ordinal) else {
            return Ok(None);
        };
        let crate::mir::normal_callable_semantic_package::BorrowedFormalActualSourceV1::Expression(
            source,
        ) = &actual.source
        else {
            return Ok(None);
        };
        let argument = self
            .prepared
            .arguments
            .get(ordinal as usize)
            .ok_or_else(|| freeze("call-argument/text-ordinal"))?;
        let value = argument.borrowed_expression_value_v1(
            &actual.source,
            self.call_site(),
            ordinal,
            &actual.site,
            context,
        )?;
        Ok(Some(if source.frame().is_i64() {
            crate::mir::instruction::StringInvokeOperand::NormalInteger(value)
        } else {
            crate::mir::instruction::StringInvokeOperand::OwnedString(value)
        }))
    }
}

impl EmittedLexicalCallProjectionV1 {
    pub(in crate::mir) fn validate_taken_argument_scopes_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &crate::mir::MirFunction,
        finishing: Option<&super::super::super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        let mut covered = std::collections::BTreeSet::new();
        for argument in &self.prepared.arguments {
            match argument {
                LexicalCallArgumentProjectionV1::TakenObjectArgument {
                    ordinal,
                    site,
                    origin: TakenObjectArgumentOriginV1::Completed(_),
                    ..
                } => {
                    borrowed_projection::value(
                        argument,
                        self.call_site().owner(),
                        self.row.loan(),
                        *ordinal,
                        site,
                        context,
                    )?;
                    covered.extend(context.ledger().validate_taken_new_argument_scope_v1(
                        &OwnedExprSiteV1::new(self.call_site().owner(), site.clone()),
                        function,
                        finishing,
                        context,
                    )?);
                }
                LexicalCallArgumentProjectionV1::CallResult(child) => {
                    covered.extend(
                        child.validate_taken_argument_scopes_v1(context, function, finishing)?,
                    );
                }
                _ => {}
            }
        }
        Ok(covered)
    }

    /// The source-checked completed New remains owned by this argument packet.
    pub(in crate::mir) fn taken_argument_scope_bindings_v1(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        let mut bindings = Vec::new();
        for argument in &self.prepared.arguments {
            if let LexicalCallArgumentProjectionV1::TakenObjectArgument {
                ordinal,
                site,
                value,
                origin: TakenObjectArgumentOriginV1::Completed(bounds),
                ..
            } = argument
            {
                borrowed_projection::value(
                    argument,
                    self.call_site().owner(),
                    self.row.loan(),
                    *ordinal,
                    site,
                    context,
                )?;
                let acquisition = OwnedExprSiteV1::new(self.call_site().owner(), site.clone());
                bindings.extend(context.ledger().taken_new_argument_bindings_v1(
                    &acquisition,
                    self.call_site(),
                    *ordinal,
                    *value,
                    bounds,
                )?);
            }
        }
        Ok(bindings)
    }
}
