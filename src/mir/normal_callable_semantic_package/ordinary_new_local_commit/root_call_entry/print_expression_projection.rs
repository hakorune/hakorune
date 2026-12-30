//! Original expression-to-physical correspondence in the existing prefix pool.
//! This packet never issues fields, calls, input permissions or runtime owners.
use super::*;
use crate::mir::instruction::StringInvokeOperation as Operation;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

#[cfg(test)]
#[path = "print_expression_projection_tests.rs"]
mod tests;

impl ExpressionEmissionV1<Rc<CheckedPrintExpressionFrameV1>> {
    pub(crate) fn frame(&self) -> &Rc<CheckedPrintExpressionFrameV1> {
        &self.contract
    }
    pub(crate) fn calls(&self) -> impl Iterator<Item = &EmittedLexicalCallProjectionV1> {
        self.calls.iter().map(Rc::as_ref)
    }

    /// Observations must come from the sole writer. Even a literal Print owes
    /// its exact checked Print and a real continuing edge, never a fake Call.
    pub(in crate::mir) fn new(
        frame: Rc<CheckedPrintExpressionFrameV1>,
        body: crate::mir::builder::EmittedExpressionBodyV1,
        print: Option<Binding>,
        continuation: Option<Binding>,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
    ) -> Result<Self, String> {
        let mut packet = Self::from_body(frame, body, print, continuation);
        packet.root_fault = None; // Print has no borrowed Return-root boundary.
        let context = CallValidationContextV1::Lowering(ledger);
        let _scope = ledger.physical_validation_scope.open(function, None, false);
        packet.validate_source(context)?;
        let covered = packet.validate_paths_after_source(context, function, None)?;
        packet.validate_original_scope(ledger, function, &covered)?;
        Ok(packet)
    }

    fn validate_source(&self, context: CallValidationContextV1<'_>) -> Result<(), String> {
        self.expression().validate_source(context)?;
        if !context
            .ledger()
            .expression_requires_fault_frame_v1(self.contract.evaluation())?
        {
            if !self.contract.is_discard()
                || self.entry.is_some()
                || self.terminal.is_some()
                || self.continuation.is_some()
            {
                return Err(freeze("print-expression/print-or-continuation"));
            }
            return Ok(());
        }
        let sink = if self.contract.is_discard() {
            matches!(
                self.terminal.as_ref(),
                Some((
                    _,
                    MirInstruction::Jump {
                        edge_args: None,
                        ..
                    }
                ))
            )
        } else {
            matches!((self.terminal.as_ref(), self.values.first()),
                (Some((_, MirInstruction::Invoke { operation: InvokeOperation::String(Operation::Print { value }), .. })), Some(Some(root))) if root.print_operand_v1(self.contract.evaluation()).is_ok_and(|root| *value == root))
        };
        if !sink
            || !matches!(
                self.continuation.as_ref(),
                Some((_, MirInstruction::Jump { .. }))
            )
        {
            return Err(freeze("print-expression/print-or-continuation"));
        }
        Ok(())
    }

    fn ordered_bindings_in_context(
        &self,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        let mut ordered = self.expression().ordered_bindings_in_context(context)?;
        if !self.contract.is_discard() {
            ordered.extend(self.terminal.iter().cloned());
        }
        Ok(ordered)
    }

    fn validate_original_scope(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
        covered: &std::collections::BTreeSet<BasicBlockId>,
    ) -> Result<(), String> {
        self.expression()
            .validate_original_scope(
                CallValidationContextV1::Lowering(ledger),
                function,
                covered,
                &self.entry,
                &self.terminal,
                &self.continuation,
                &self.ordered_bindings_in_context(CallValidationContextV1::Lowering(ledger))?,
                None,
            )
            .map(|_| ())
    }

    /// Print writes no value, so a loop frame corroborates only that the
    /// emitted scope is this packet's own.
    pub(super) fn corroborate_loop_frame_v2(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        entry: BasicBlockId,
        end: BasicBlockId,
    ) -> Result<(), String> {
        self.expression().corroborate_outer_scope_v1(
            ledger, &self.entry, &self.continuation, entry, end,
        )
    }

    pub(super) fn validate_paths_in_context(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        let _scope = context.ledger().physical_validation_scope.open(function, finishing, context.is_finalized());
        self.validate_source(context)?;
        let covered = self.validate_paths_after_source(context, function, finishing)?;
        if finishing.is_none() {
            self.validate_original_scope(context.ledger(), function, &covered)?;
        }
        Ok(covered)
    }

    fn validate_paths_after_source(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        self.expression().validate_continuation_v1(
            context,
            function,
            finishing,
            &self.terminal,
            &self.continuation,
            ExpressionContinuationPolicyV1::default(),
        )
    }

    pub(super) fn validate_recorded(
        &self,
        bindings: &[Binding],
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        self.expression().validate_recorded(bindings, finishing)?;
        if self
            .entry
            .as_ref()
            .is_some_and(|row| !self.original.contains(row))
            || self
                .terminal
                .as_ref()
                .is_some_and(|row| !self.original.contains(row))
            || self
                .continuation
                .as_ref()
                .is_some_and(|row| !self.original.contains(row))
        {
            return Err(freeze("print-expression/terminal-membership"));
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn print_expression_frame_v1(
        &self,
        owner: FunctionOwnerIdV1,
        statement: &SourceStmtSiteV1,
    ) -> Result<
        Option<
            std::rc::Rc<
                crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1,
            >,
        >,
        String,
    > {
        let frame = self.unique_root_flow_row_v1(owner, |plan| {
            plan.print_frame()
                .filter(|frame| frame.source().root().statement() == statement)
                .cloned()
        }, "print-expression/duplicate-source-frame")?;
        if let Some(issue) = self.completion_for_owner(owner).filter(|_| frame.is_none())
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.statement_prefix_issue(statement))
        {
            return Err(crate::mir::resolved_semantics::home_new_prefix::refusal_with_cause_v1(
                freeze("print-expression/source-unavailable"), issue.prefix_reason_v1()));
        }
        Ok(frame)
    }

    /// The retained frame of a bare statement call that drops an owned result.
    /// Absent for every other statement, which never reports unavailability here.
    pub(crate) fn discard_expression_frame_v1(
        &self,
        owner: FunctionOwnerIdV1,
        statement: &SourceStmtSiteV1,
    ) -> Option<
        std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1>,
    > {
        let flow = self
            .completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())?;
        flow.expression_plans()
            .iter()
            .filter_map(|plan| plan.print_frame())
            .find(|frame| frame.is_discard() && frame.source().root().statement() == statement)
            .cloned()
    }

    pub(crate) fn validate_print_expression_source_v1(
        &self,
        frame: &std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedPrintExpressionFrameV1,
        >,
    ) -> Result<(), String> {
        let site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            frame.source().owner(),
            frame.source().nodes()[0].site().clone(),
        );
        let source = self.next_prefix_source_v2(frame.source().owner(), &site)?;
        if !matches!(source.as_ref(), Some(LifecyclePrefixSourceV1::PrintExpression { frame: expected, .. })
            if std::rc::Rc::ptr_eq(frame, expected))
        {
            return Err(freeze("print-expression/source-prefix-order"));
        }
        Ok(())
    }

    /// The same pool owns a complete expression prefix. Source/frame identity
    /// and ordering are checked before this pending group can be published.
    pub(crate) fn prepare_print_expression_bindings(
        &self,
        owner: FunctionOwnerIdV1,
        packet: std::rc::Rc<ExpressionEmissionV1<Rc<CheckedPrintExpressionFrameV1>>>,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<PreparedLifecyclePrefixBindingGroupV1<'_>, String> {
        self.prepare_local_call_binding_group(
            owner,
            RootLifecyclePrefixBindingGroupV1::new_print(packet, bindings)?,
        )
    }
}
