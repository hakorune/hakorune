//! Borrow one already-issued Completion by its exact callable owner.

use super::lexical_instance_call::freeze;
use super::{
    OrdinaryNewClaimLedgerV1, SelectedNewArgumentKindV1, OrdinaryNewTrivialArgumentV1,
};
use crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, HomeExpressionPlanV1, MapHomeObservation,
    NamedArrayHomeObservationV1, TerminalRelationV1, TerminalReturnedSourceV1,
};
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, SourceExprSiteV1};
use std::rc::Rc;

impl OrdinaryNewClaimLedgerV1 {
    /// Borrow canonical bodies from all retained owners. `false` is a consumer's
    /// incomplete source-use closure, never permission to skip an invalid body.
    pub(in crate::mir) fn visit_expression_evaluations_v1(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        visitor: &mut impl FnMut(&CheckedExpressionEvaluationV1) -> Result<bool, String>,
    ) -> Result<bool, String> {
        let mut seen = std::collections::BTreeSet::new();
        let mut lend = |evaluation: &CheckedExpressionEvaluationV1| {
            if evaluation.source().owner() != owner {
                return Err(freeze("static-input/qualified-use-identity"));
            }
            if seen.insert(evaluation as *const CheckedExpressionEvaluationV1) {
                visitor(evaluation)
            } else {
                Ok(true)
            }
        };
        fn plan(
            original: &HomeExpressionPlanV1,
            lend: &mut impl FnMut(&CheckedExpressionEvaluationV1) -> Result<bool, String>,
        ) -> Result<bool, String> {
            if let Some(evaluation) = original.evaluation() {
                if !lend(evaluation)? {
                    return Ok(false);
                }
            }
            if let Some(product) = original.loop_recipe_v2() {
                if !lend(product.source.condition.evaluation())? {
                    return Ok(false);
                }
                for body in &product.source.body_expressions {
                    if !plan(body, lend)? {
                        return Ok(false);
                    }
                }
            }
            Ok(true)
        }
        if let Some(flow) = self
            .completion_for_owner(owner)
            .and_then(|row| row.cleanup().root_flow())
        {
            for original in flow.expression_plans() {
                if !plan(original, &mut lend)? {
                    return Ok(false);
                }
            }
            for original in flow.maps() {
                let key = match original {
                    MapHomeObservation::FieldInstall(frame) => Some(frame.key()),
                    MapHomeObservation::FieldGet(frame) => Some(frame.key()),
                    _ => None,
                };
                if let Some(key) = key {
                    if !lend(key)? {
                        return Ok(false);
                    }
                }
            }
            for original in flow.named_arrays() {
                let evaluation = match original {
                    NamedArrayHomeObservationV1::FieldTextAppend(frame) => frame.evaluation(),
                    NamedArrayHomeObservationV1::FieldIntegerAppend { evaluation, .. }
                    | NamedArrayHomeObservationV1::Append {
                        value_evaluation: Some(evaluation),
                        ..
                    } => evaluation,
                    _ => continue,
                };
                if !lend(evaluation)? {
                    return Ok(false);
                }
            }
        }
        for original in self.terminal_relations_for_owner(owner) {
            if let Some(evaluation) =
                self.borrow_return_expression_evaluation_v1(owner, original.return_site())?
            {
                if !lend(evaluation)? {
                    return Ok(false);
                }
            }
            if let TerminalRelationV1::Value(value) = original {
                if let TerminalReturnedSourceV1::StoredMapGet { key, .. } = value.returned() {
                    if value.owner() != owner {
                        return Err(freeze("static-input/qualified-use-identity"));
                    }
                    if !lend(key)? {
                        return Ok(false);
                    }
                }
            }
        }
        self.visit_new_input_arguments_v1(owner, &mut |argument| match argument.kind() {
            SelectedNewArgumentKindV1::Expression { evaluation } => lend(evaluation),
            _ => Ok(true),
        })
    }

    /// Canonical New rows remain in their existing construction/return/take
    /// owners. Validate source identity while those rows are immutably borrowed.
    pub(in crate::mir::normal_callable_semantic_package) fn visit_new_input_arguments_v1(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        visitor: &mut impl FnMut(&OrdinaryNewTrivialArgumentV1) -> Result<bool, String>,
    ) -> Result<bool, String> {
        use crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1;
        let mut sites = std::collections::BTreeSet::new();
        // One New row's arguments; `Ok(false)` stops the whole visit.
        let mut row = |site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
                       rows: Result<
            &[OrdinaryNewTrivialArgumentV1],
            &crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
        >|
         -> Result<bool, String> {
            if site.owner() != owner {
                return Ok(true);
            }
            if !sites.insert(site.clone()) {
                return Err(freeze("static-input/qualified-use-identity"));
            }
            let Ok(rows) = rows else {
                return Ok(true);
            };
            for (index, argument) in rows.iter().enumerate() {
                if argument.owner() != owner
                    || argument.new_site() != site
                    || argument.ordinal() as usize != index
                {
                    return Err(freeze("static-input/qualified-use-identity"));
                }
                if let SelectedNewArgumentKindV1::Expression { evaluation } = argument.kind()
                {
                    let ExpressionPlanRootV1::NewArgument {
                        construction,
                        ordinal,
                        ..
                    } = evaluation.source().root()
                    else {
                        return Err(freeze("static-input/qualified-use-identity"));
                    };
                    if evaluation.source().owner() != owner
                        || construction.site() != site.site()
                        || *ordinal != argument.ordinal()
                        || construction.arguments().get(index) != Some(argument.site())
                        || evaluation.source().nodes().first().map(|node| node.site())
                            != Some(argument.site())
                    {
                        return Err(freeze("static-input/qualified-use-identity"));
                    }
                }
                if !visitor(argument)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        // Unacquired local claims, then unacquired return-position claims, then
        // taken commits: each row once, nothing merged. `None` is the visitor
        // stopping; `Some` is a refusal.
        let listed = self.unacquired_new.visit_cores_v1(|core| match row(core.site(), core.argument_rows()) {
            Ok(true) => Ok(()),
            Ok(false) => Err(None),
            Err(error) => Err(Some(error)),
        });
        match listed {
            Ok(()) => {}
            Err(None) => return Ok(false),
            Err(Some(error)) => return Err(error),
        }
        for (site, rows) in self.local_commits.borrow().iter() {
            if let Some(rows) = rows.new_argument_rows() {
                if !row(site, rows.as_deref())? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn field_array_text_append_sources_v1(
        &self,
    ) -> Result<
        Vec<crate::mir::normal_callable_semantic_package::FieldArrayAppendSourceLoanV1>,
        String,
    > {
        use crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1;
        let mut sources = Vec::new();
        // Only successful original Completions contain source frames. The
        // owner's execution gate still rejects error-bearing Completions.
        let originals = self
            .completion_index
            .values()
            .filter_map(|row| row.as_ref().ok())
            .chain(
                self.root_completion
                    .iter()
                    .filter_map(|row| row.as_ref().ok())
                    .filter(|root| !self.completion_index.contains_key(&root.owner())),
            );
        for completion in originals {
            let Some(flow) = completion.cleanup().root_flow() else {
                continue;
            };
            for row in flow.named_arrays() {
                if let NamedArrayHomeObservationV1::FieldTextAppend(frame) = row {
                    sources.push(self.field_array_text_append_source_v1(frame.source().call())?);
                }
            }
        }
        Ok(sources)
    }
    pub(in crate::mir) fn raw_null_condition_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionPlanV1>,
        String,
    > {
        let Some(flow) = self
            .completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow())
        else {
            return Ok(None);
        };
        let mut plans = flow
            .expression_plans()
            .iter()
            .filter(|plan| plan.source().nodes()[0].site() == site)
            .filter_map(|plan| plan.raw_null_condition_v1());
        let plan = plans.next();
        if plans.next().is_some() {
            return Err("[freeze:contract][bool-condition/duplicate-source-frame]".to_owned());
        }
        Ok(plan)
    }

    /// The Local class the walk observed at the comparison operand `site`.
    pub(in crate::mir) fn observed_comparison_operand_class_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<crate::mir::dynamic_operator_contract::DynamicOperatorValueClassV1> {
        self.completion_for_owner(owner)?
            .cleanup()
            .root_flow()?
            .comparison_operand_class_v1(site)
    }

    /// Resolve's null-equality evidence for the condition at `site`.
    pub(in crate::mir) fn null_comparison_evidence_v1(
        &self,
        site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> Option<crate::mir::resolved_semantics::home_new_prefix::NullComparisonEvidenceV1> {
        self.completion_for_owner(site.owner())?
            .cleanup()
            .root_flow()?
            .null_comparison_v1(site.site())
            .cloned()
    }

    /// Record the original NullCompare emitted where Resolve fixed the result.
    pub(in crate::mir) fn record_null_comparison_emission_v1(
        &self,
        site: crate::mir::resolved_semantics::OwnedExprSiteV1,
        original: (crate::mir::BasicBlockId, crate::mir::MirInstruction),
    ) {
        if self.null_comparison_evidence_v1(&site).is_none() {
            return;
        }
        self.scalar_emissions.record_null_comparison_v1(site, original);
    }

    pub(in crate::mir) fn completion_for_owner(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Option<&VerifiedFunctionCompletionV1> {
        self.completion_source_for_owner_v1(owner).map(Rc::as_ref)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn completion_source_for_owner_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Option<&Rc<VerifiedFunctionCompletionV1>> {
        self.completion_index
            .get(&owner)
            .and_then(|row| row.as_ref().ok())
            .or_else(|| {
                self.root_completion_v1()
                    .filter(|completion| completion.owner() == owner)
            })
    }

    /// The root's verified completion: App Main's from issuance, or the
    /// Script root's installed before its body lowers.
    pub(in crate::mir::normal_callable_semantic_package) fn root_completion_v1(
        &self,
    ) -> Option<&Rc<VerifiedFunctionCompletionV1>> {
        self.root_completion
            .as_ref()
            .and_then(|row| row.as_ref().ok())
            .or_else(|| self.script_root_completion.get())
    }

    /// Adopt the Script root once; its lowering is then this ledger's.
    pub(in crate::mir) fn install_script_root_completion_v1(
        &self,
        completion: Rc<VerifiedFunctionCompletionV1>,
    ) -> Result<(), String> {
        if self.root_completion.is_some() || self.script_root_completion.set(completion).is_err() {
            return Err("[freeze:contract][script-root/duplicate-completion]".into());
        }
        Ok(())
    }
}
