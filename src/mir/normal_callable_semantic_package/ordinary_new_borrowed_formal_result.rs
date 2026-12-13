//! Source-result projection for borrowed callers of the existing lexical owner.
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use super::borrowed_formal_actuals::PendingBorrowedFormalActualsV1;
use super::source::PreparedSourceCallNeedV1;
use super::borrowed_formal_source::PreparedBorrowedFormalIngressV1;
use super::borrowed_formal_uses::BorrowedMulSourceV1;
use super::*;
use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
use crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractDeclarationV1;
use crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1;
use crate::mir::resolved_semantics::{
    BodyExpressionShapeV1, ResolvedLiteralSourceV1, SourceBindingSiteV1, SourceExprSiteV1,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[path = "ordinary_new_borrowed_formal_result_composition.rs"]
mod composition;
#[path = "ordinary_new_borrowed_formal_result_expression.rs"]
mod expression;
pub(crate) use expression::ResultPathFieldSourceLoanV1;
#[path = "ordinary_new_borrowed_formal_result_original.rs"]
pub(super) mod original;
#[path = "ordinary_new_borrowed_formal_result_unit.rs"]
mod unit;
pub(in crate::mir::normal_callable_semantic_package) use unit::source_unit_discard_v1;
pub(super) use composition::grounded_source_results_v1;

#[path = "ordinary_new_borrowed_formal_result_scalar_loan.rs"]
mod scalar_loan;
pub(in crate::mir::normal_callable_semantic_package) use scalar_loan::{
    issue_source_scalar_result_loan_v1, lend_source_scalar_result_arguments_v1, source_scalar_result_arguments_v1, required_scalar_source_walk_v1,
    validate_source_scalar_result_loan_v1, corroborate_source_scalar_result_loan_v1,
};

pub(crate) use scalar_loan::{BorrowedScalarResultSourceLoanV1, CallableScalarResultSourceLoanV1};

#[path = "ordinary_new_callable_result_source.rs"]
mod callable_result_source;
pub(crate) use callable_result_source::CallableResultSourceV1;

#[path = "ordinary_new_borrowed_expression_field_source.rs"]
mod expression_field;

pub(in crate::mir::normal_callable_semantic_package) use expression_field::{ExpressionFieldSourceLoanV1, ClosedNumericFieldSourceLoanV1, ExpressionObjectFieldSourceLoanV1};

pub(in crate::mir::normal_callable_semantic_package) use original::BorrowedResultCohortV1;

/// The sole result class a borrowed callee's uniform return sites prove.
/// `I64` includes original guarded scalar/operation Normal results; `Nullable` is
/// the borrowed-result nullable-handle class — every explicit value-return
/// site is `return null` or `return new ..`, the callee carries a
/// `NullableObject` claim, and the caller's invoke mints `NullableHandle`.
/// Mixed or unproven forms stay rejected — never a silent scalar fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BorrowedResultClassV1 {
    I64,
    Bool,
    /// Pending calls have no scalar class until all original dependencies ground.
    UnresolvedScalar,
    Nullable,
}

impl BorrowedResultClassV1 {
    /// R2: the declaration agrees with this retained scalar class. The one table for I64 and Bool;
    /// every other class has no scalar declaration to agree with.
    pub(super) fn declaration_agrees_v1(
        self,
        result: Option<crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1>,
        completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
    ) -> bool {
        use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1 as Scalar;
        use crate::mir::normal_callable_semantic_package::result_contract::declared_scalar_agrees_v1;
        match self {
            Self::I64 => declared_scalar_agrees_v1(result, completion, Scalar::I64),
            Self::Bool => declared_scalar_agrees_v1(result, completion, Scalar::Bool),
            Self::UnresolvedScalar | Self::Nullable => false,
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedResultSourceFactsV1 {
    pub(super) returns: Box<[OwnedExprSiteV1]>,
    pub(super) class: BorrowedResultClassV1,
    fixed_class: BorrowedResultClassV1,
    original_return: Option<original::OriginalReturnSourceLoanV1>,
    expressions: Box<[Rc<expression::ResultExpressionSourceV1>]>,
    field_candidates: Option<Rc<composition::FieldCandidatesV1>>,
    field_component: Option<Rc<composition::ClosedFieldComponentV1>>,
    parameterless_instance: Option<(FunctionOwnerIdV1, u32, CanonicalSameModuleCallableKeyV1)>,
    dependencies: Box<[LexicalInstanceCallSourceTargetV1]>,
    multiplications: Box<[Rc<BorrowedMulSourceV1>]>,
    field_array_reads: Box<[Rc<pending::field_array_read::CheckedFieldArrayReadSourceV1>]>,
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedI64ResultSourceV1 {
    source_facts: Rc<BorrowedResultSourceFactsV1>,
    pub(super) contract_corroborated: bool,
    phase: pending::BorrowedResultSourcePhaseV1,
}
impl std::ops::Deref for BorrowedI64ResultSourceV1 {
    type Target = BorrowedResultSourceFactsV1;
    fn deref(&self) -> &Self::Target {
        &self.source_facts
    }
}

impl BorrowedI64ResultSourceV1 {
    pub(super) fn has_owned_returns_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        !self.returns.is_empty() && self.returns.iter().all(|site| site.owner() == owner)
    }

    /// Every value return is a raw `i64` computed on the Normal path alone: the
    /// result class is `I64` and no return is a call, a field-array read, an
    /// operation that can Fault or a read of a non-raw representation.
    pub(in crate::mir::normal_callable_semantic_package) fn is_normal_i64_result_v1(&self) -> bool {
        self.class == BorrowedResultClassV1::I64
            && self.dependencies.is_empty()
            && self.field_array_reads.is_empty()
            && !matches!(&self.phase, pending::BorrowedResultSourcePhaseV1::Pending { calls, .. } if !calls.is_empty())
            && self.expressions.iter().all(|expression| expression.is_raw_normal_i64_v1())
    }
    fn verify_original_return_v1(&self) -> Result<(), String> {
        if let Some(original) = &self.original_return {
            if original.is_unit_candidate_v1() { return Err(freeze("borrowed-result/unit-is-not-scalar")); }
            if original.is_literal_scalar_v1() && !original.corroborates_literal_returns_v1(&self.returns, self.class) {
                return Err(freeze("borrowed-result/result-contract-mismatch"));
            }
            if original.field_plans().filter(|plan| plan.nodes().first().is_some_and(|node|
                self.returns.contains(&OwnedExprSiteV1::new(plan.owner(), node.site().clone()))))
                .any(|plan| self.expressions.iter().filter(|expression| Rc::ptr_eq(plan, expression.plan())).count()
                    + self.field_array_reads.iter().filter(|read| read.covers_original_plan_v1(plan)).count() != 1)
                || self.expressions.iter().any(|expression| expression.plan().nodes().first().is_none_or(|node|
                    original.plan(node.site()).is_none_or(|plan| !Rc::ptr_eq(plan, expression.plan()))))
                || self.field_array_reads.iter().any(|read| !read.matches_original_return_v1(original, &self.returns))
            { return Err(freeze("borrowed-result/original-return-plan-identity")); }
        }
        Ok(())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn matches_original_return_v1(&self, original: &original::OriginalReturnSourceLoanV1) -> bool {
        self.original_return.as_ref() == Some(original) && self.verify_original_return_v1().is_ok()
    }
    fn pending_source_facts_mut_v1(&mut self) -> Result<&mut BorrowedResultSourceFactsV1, String> {
        if !matches!(
            self.phase,
            pending::BorrowedResultSourcePhaseV1::Pending { .. } | pending::BorrowedResultSourcePhaseV1::IngressVerified
        ) {
            return Err(freeze("borrowed-result/source-already-sealed"));
        }
        Rc::get_mut(&mut self.source_facts)
            .ok_or_else(|| freeze("borrowed-result/pending-facts-shared"))
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn source_facts_mut_for_test(
        &mut self,
    ) -> &mut BorrowedResultSourceFactsV1 {
        Rc::make_mut(&mut self.source_facts)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn require_source_scalar_v1(
        &self,
    ) -> Result<(), String> {
        self.require_source_sealed_v1()?;
        if !matches!(
            self.class,
            BorrowedResultClassV1::I64 | BorrowedResultClassV1::Bool
        ) {
            return Err(freeze("borrowed-result/source-not-scalar"));
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn require_source_i64_v1(
        &self,
    ) -> Result<(), String> {
        self.require_source_sealed_v1()?;
        if self.class != BorrowedResultClassV1::I64 {
            return Err(freeze("stored-child/result-not-i64"));
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn require_source_sealed_v1(
        &self,
    ) -> Result<(), String> {
        self.verify_original_return_v1()?;
        match self.phase {
            pending::BorrowedResultSourcePhaseV1::SourceSealed
                if self.class != BorrowedResultClassV1::UnresolvedScalar =>
            {
                for expression in &self.expressions {
                    if expression.uses_fields() && self.field_component.as_ref().is_none_or(|component| !component.permits(expression)) {
                        return Err(freeze("borrowed-result/field-component-unsealed"));
                    }
                }
                Ok(())
            }
            pending::BorrowedResultSourcePhaseV1::SourceSealed => {
                Err(freeze("borrowed-result/source-class-unresolved"))
            }
            pending::BorrowedResultSourcePhaseV1::Pending { .. } | pending::BorrowedResultSourcePhaseV1::IngressVerified => {
                Err(freeze("borrowed-result/source-not-sealed"))
            }
        }
    }
}

#[path = "ordinary_new_borrowed_formal_result_pending.rs"]
mod pending;
pub(super) use pending::collect_observed_forward_identities_v1;
pub(in crate::mir::normal_callable_semantic_package) use pending::ForwardIdentityV1;
pub(super) use pending::{prepare_pending_results_v1, seal_pending_results_v1, stored_eligible_v1, promote_grounded_computed_scalar_sources_v1};

/// Complete declaration/Completion agreement for the SAME original result facts.
/// Both issuance and retained-loan demand use this check; cached readiness alone
/// cannot make an erased, foreign or duplicate return set complete.
fn source_result_contract_agrees_v1(
    proof: &BorrowedI64ResultSourceV1,
    source: &LexicalInstanceCallSourceTargetV1,
    results: &crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractCohortV1,
    nullable_claim: bool,
) -> bool {
    results.row(source.target_batch_slot()).is_some_and(|row| {
        let borrowed = row.borrow();
        let completion = borrowed.completion();
        // The declaration must agree with the retained source class. Unannotated
        // is not Void, and class agreement never grants executable permission.
        let result_agrees = match proof.class {
            BorrowedResultClassV1::I64 | BorrowedResultClassV1::Bool => proof.class.declaration_agrees_v1(row.result(), completion),
            BorrowedResultClassV1::UnresolvedScalar => false,
            BorrowedResultClassV1::Nullable => {
                row.result().is_none()
                    && nullable_claim
            }
        };
        row.owner() == source.callee_owner()
            && source_result_completion_agrees_v1(proof, source.callee_owner(), completion)
            && result_agrees
    })
}

fn source_result_completion_agrees_v1(
    proof: &BorrowedI64ResultSourceV1,
    owner: FunctionOwnerIdV1,
    completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
) -> bool {
    let expected: BTreeSet<_> = proof.returns.iter().cloned().collect();
    let observed: BTreeSet<_> = completion_value_sites(completion).collect();
    completion.owner() == owner && completion.returns_value() && !expected.is_empty()
        && expected.len() == proof.returns.len()
        && observed.len() == completion.explicit_sites().len() && observed == expected
}

fn completion_value_sites(
    completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
) -> impl Iterator<Item = OwnedExprSiteV1> + '_ {
    completion.explicit_sites().iter().map(|exit| {
        let value = crate::mir::resolved_semantics::SourcePathV1::from_node(exit.node())
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Value).expr();
        OwnedExprSiteV1::new(completion.owner(), value)
    })
}

impl BorrowedResultCohortV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn proves_i64_completion_v1(
        &self, completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
    ) -> bool {
        let owner = completion.owner();
        self.get(&owner).and_then(|row| row.as_ref().ok()).is_some_and(|proof|
            proof.require_source_i64_v1().is_ok()
                && source_result_completion_agrees_v1(proof, owner, completion))
            || self.original_return_source_v1(&owner).is_ok_and(|row| row.is_some_and(|original| {
                let returns = completion_value_sites(completion).collect::<Vec<_>>();
                original.corroborates_literal_returns_v1(&returns, BorrowedResultClassV1::I64)
            }))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn install_borrowed_formal_preparation_v1(
        &mut self,
        source: Result<PreparedBorrowedFormalIngressV1, String>,
        mut actuals: PendingBorrowedFormalActualsV1,
        results: BorrowedResultCohortV1,
    ) {
        super::borrowed_formal_actuals::finish_borrowed_call_actuals_v1(&source, &mut actuals);
        self.borrowed_i64_results = results;
        self.borrowed_formal_source = Some(source);
        self.borrowed_formal_actuals = actuals;
    }

    pub(super) fn corroborate_borrowed_i64_result_v1(
        &mut self,
        source: &LexicalInstanceCallSourceTargetV1,
        results: &crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractCohortV1,
    ) {
        let Some(pending) = self.borrowed_i64_results.get_mut(&source.callee_owner()) else {
            return;
        };
        let Ok(proof) = pending else {
            return;
        };
        if let Err(issue) = proof.require_source_sealed_v1() {
            *pending = Err(issue);
            return;
        }
        // Revalidate the complete retained set, including an erased set. The
        // canonical target owns this proof; never infer its owner from a return.
        let mul_issue = match self.borrowed_formal_source.as_ref() {
            Some(Ok(ingress)) => {
                pending::mul_result::verify_mul_returns(source.callee_owner(), proof, ingress)
            }
            Some(Err(issue)) => Err(issue.clone()),
            None => Err(freeze("borrowed-result/mul-source-missing")),
        };
        if let Err(issue) = mul_issue {
            *pending = Err(issue);
            return;
        }
        let agrees = source_result_contract_agrees_v1(
            proof,
            source,
            results,
            matches!(self.callable_result_classes.get(source.target()), Some(
                crate::mir::normal_callable_semantic_package::OrdinaryNewResultClassV1::NullableObject(_)
            )),
        );
        if agrees {
            proof.contract_corroborated = true;
        } else {
            *pending = Err(freeze("borrowed-result/result-contract-mismatch"));
        }
    }

    /// Source-phase corroboration precedes old root selection and final result issuance.
    pub(crate) fn borrowed_terminal_arguments_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    ) -> Result<
        Option<Box<[crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1]>>,
        String,
    > {
        use crate::mir::resolved_semantics::home_new_prefix::TerminalCallArgumentV1;
        if let Some(source) = self.verified_direct_object_return_source_v1(owner, exit)? {
            return Ok(Some(source.arguments().into()));
        }

        let Some(crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1::Call(
            terminal,
        )) = self.terminal_relation_for_owner_at(owner, exit)
        else {
            return Ok(None);
        };
        // A retained scalar result loan selects the same exact input protocol
        // even when the original completed argument census is empty.
        if terminal.source_scalar().is_none() && !terminal
            .arguments()
            .iter()
            .any(|arg| matches!(arg, TerminalCallArgumentV1::Lexical(_)))
        {
            return Ok(None);
        }
        let completion = self
            .completion_for_owner(owner)
            .ok_or_else(|| freeze("borrowed-terminal/completion-missing"))?;
        let direct_value = crate::mir::resolved_semantics::SourcePathV1::from_node(exit.node())
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Value)
            .expr();
        if completion.owner() != owner
            || !completion.returns_value()
            || !completion.explicit_sites().contains(exit)
            || terminal.owner() != owner
            || terminal.return_site() != exit
            || terminal.call_site() != &direct_value
        {
            return Err(freeze("borrowed-terminal/return-site"));
        }
        let site = OwnedExprSiteV1::new(owner, terminal.call_site().clone());
        let arguments = terminal
            .arguments()
            .iter()
            .map(|argument| match argument {
                TerminalCallArgumentV1::Lexical(argument) => Ok(argument.clone()),
                _ => Err(freeze("borrowed-terminal/ordered-arguments")),
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_boxed_slice();
        let homes = completion
            .cleanup()
            .root_flow()
            .and_then(|flow| flow.exit_row(exit).and_then(Result::ok))
            .ok_or_else(|| freeze("borrowed-terminal/home-row-missing"))?;
        if let Some(loan) = terminal.source_scalar() {
            let source = self
                .borrowed_formal_source
                .as_ref()
                .ok_or_else(|| freeze("borrowed-terminal/source-missing"))?;
            let contracts = self
                .original_parameter_contracts.as_ref();
            let expected = lend_source_scalar_result_arguments_v1(
                source,
                &self.borrowed_formal_actuals,
                contracts,
                &self.borrowed_i64_results,
                loan,
                Some(self),
            )?;
            if expected.as_ref() != arguments.as_ref() {
                return Err(freeze("borrowed-terminal/source-scalar-arguments"));
            }
        } else if !self.validate_borrowed_terminal_arguments_v1(&site, &arguments, homes.homes())? {
            return Err(freeze("borrowed-terminal/incoming-missing"));
        }
        Ok(Some(arguments))
    }

    /// The private shared source sealer owns strict-node membership. Demand
    /// the original borrowed projection at every selected descendant; None
    /// cannot erase a BorrowedActual. A strict sibling may contain no borrow.
    fn validate_borrowed_terminal_arguments_v1(
        &self,
        site: &OwnedExprSiteV1,
        arguments: &[crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1],
        homes: &[LiveHomeV1],
    ) -> Result<bool, String> {
        use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1;
        let source = self
            .borrowed_formal_source
            .as_ref()
            .ok_or_else(|| freeze("borrowed-terminal/source-missing"))?;
        if let Some(expected) =
            super::borrowed_formal_actuals::project_pending_borrowed_i64_arguments_v1(
                source,
                &self.borrowed_formal_actuals,
                &self.borrowed_i64_results,
                site,
            )?
        {
            if arguments != expected.as_ref() {
                return Err(freeze("borrowed-terminal/ordered-arguments"));
            }
            return Ok(true);
        }
        let mut borrowed = false;
        for (ordinal, argument) in arguments.iter().enumerate() {
            match argument {
                LocalCallArgumentV1::Integer(_) => {}
                LocalCallArgumentV1::Scalar(binding) if binding.owner() == site.owner() => {}
                LocalCallArgumentV1::BorrowedActual { .. } => {
                    return Err(freeze("borrowed-terminal/incoming-missing"));
                }
                LocalCallArgumentV1::CallResult(inner) => {
                    if !inner.site().is_argument_of(site, ordinal as u32)
                        || inner.prior_homes() != homes
                    {
                        return Err(freeze("borrowed-terminal/nested-site-or-homes"));
                    }
                    borrowed |= self.validate_borrowed_terminal_arguments_v1(
                        inner.site(),
                        inner.arguments(),
                        homes,
                    )?;
                }
                _ => return Err(freeze("borrowed-terminal/ordered-arguments")),
            }
        }
        Ok(borrowed)
    }

    /// Read the original sealed terminal trees, without a second site inventory.
    pub(super) fn terminal_lexical_call_selected_v1(&self, site: &OwnedExprSiteV1) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::{
            LocalCallArgumentV1, TerminalCallArgumentV1,
        };
        fn contains(arguments: &[LocalCallArgumentV1], site: &OwnedExprSiteV1) -> bool {
            arguments.iter().any(|argument| match argument {
                LocalCallArgumentV1::CallResult(inner) => {
                    inner.site() == site || contains(inner.arguments(), site)
                }
                _ => false,
            })
        }
        self.call_relations_for_owner(site.owner())
            .iter()
            .any(|terminal| {
                terminal.arguments().iter().any(|argument| match argument {
                    TerminalCallArgumentV1::Lexical(argument) => {
                        terminal.call_site() == site.site()
                            || contains(std::slice::from_ref(argument), site)
                    }
                    _ => false,
                })
            })
    }

    /// Borrow the original terminal's SAME scalar loan, never reconstruct its kind.
    /// The local consumer borrows the original observation's result law;
    /// Bool requires the SAME dedicated source loan, never a row-kind guess.
    pub(crate) fn checked_local_scalar_call_result_v1(
        &self, row: &LexicalInstanceCallDispositionRowV1,
    ) -> Result<InvokeCallResultKind, String> {
        let observation = self.lexical_i64_call_source(row.call_site())
            .ok_or_else(|| freeze("lexical-scalar/observation-missing"))?;
        let expected = observation.result().scalar_invoke_result()
            .ok_or_else(|| freeze("lexical-scalar/observation-kind"))?;
        if observation.owner() != row.call_site().owner() || row.result() != Some(expected) {
            return Err(freeze("lexical-scalar/result-drift"));
        }
        match (observation.borrowed_scalar(), row.scalar_result_source_v1()) {
            (None, None) if expected == InvokeCallResultKind::I64 => {},
            (Some(original), Some(retained)) if original == retained => {
                let kind = original.kind().invoke_result();
                if kind != expected || original.source() != row.source_target()
                    || self.retained_terminal_scalar_result_v1(row.source_target())?.as_ref() != Some(original)
                    || !self.borrowed_i64_results.get(&row.callee_owner()).and_then(|proof| proof.as_ref().ok())
                        .is_some_and(|proof| proof.contract_corroborated) {
                    return Err(freeze("lexical-scalar/source-drift"));
                }
            },
            _ => return Err(freeze("lexical-scalar/source-missing-or-drift")),
        }
        Ok(expected)
    }

    pub(super) fn retained_terminal_scalar_result_v1(
        &self,
        source: &LexicalInstanceCallSourceTargetV1,
    ) -> Result<Option<BorrowedScalarResultSourceLoanV1>, String> {
        let mut loans = self.call_relations_for_owner(source.call_site().owner())
            .into_iter()
            .filter(|terminal| terminal.call_site() == source.call_site().site())
            .filter_map(|terminal| terminal.source_scalar())
            .chain(self.completion_for_owner(source.call_site().owner())
                .and_then(|completion| completion.cleanup().root_flow()).into_iter()
                .flat_map(|flow| flow.local_calls()).filter(|call| call.site() == source.call_site())
                .filter_map(|call| call.borrowed_scalar()));
        let Some(loan) = loans.next() else { return Ok(None); };
        if loans.next().is_some() {
            return Err(freeze("lexical-instance-call/terminal-scalar-source-duplicate"));
        }
        validate_source_scalar_result_loan_v1(
            self.borrowed_formal_source.as_ref()
                .ok_or_else(|| freeze("scalar-loan/source-missing"))?,
            &self.borrowed_i64_results, loan, source,
        )?;
        Ok(Some(loan.clone()))
    }

    pub(super) fn corroborate_terminal_lexical_result_v1(
        &self,
        source: &LexicalInstanceCallSourceTargetV1,
        results: &crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractCohortV1,
    ) -> Result<(), String> {
        if let Some(proof) = self.borrowed_i64_results.get(&source.callee_owner()) {
            proof
                .as_ref()
                .map_err(Clone::clone)?
                .require_source_sealed_v1()?;
            let proof = proof.as_ref().map_err(Clone::clone)?;
            if matches!(proof.class, BorrowedResultClassV1::I64 | BorrowedResultClassV1::Bool)
                && (!proof.contract_corroborated
                    || !source_result_contract_agrees_v1(proof, source, results, false))
            {
                return Err(freeze("lexical-instance-call/terminal-result-mismatch"));
            }
            if proof.class == BorrowedResultClassV1::Bool {
                let loan = self.retained_terminal_scalar_result_v1(source)?
                    .ok_or_else(|| freeze("lexical-instance-call/terminal-scalar-source-missing"))?;
                corroborate_source_scalar_result_loan_v1(
                    self.borrowed_formal_source.as_ref()
                        .ok_or_else(|| freeze("scalar-loan/source-missing"))?,
                    &self.borrowed_i64_results, &loan, source, results,
                )?;
                return Ok(());
            }
        }
        if results.row(source.target_batch_slot()).is_some_and(|row| {
            let borrowed = row.borrow();
            let completion = borrowed.completion();
            // Direct-return corroboration borrows the same complete
            // source-result evidence as the local-call lane: an annotated
            // `i64` row, or the unannotated callee whose I64 proof already
            // passed `corroborate_borrowed_i64_result_v1`.
            let unannotated_proven = row.result().is_none()
                && self
                    .borrowed_i64_results
                    .get(&source.callee_owner())
                    .and_then(|proof| proof.as_ref().ok())
                    .is_some_and(|proof| {
                        proof.require_source_sealed_v1().is_ok()
                            && proof.class == BorrowedResultClassV1::I64
                            && proof.contract_corroborated
                    });
            row.owner() == source.callee_owner()
                && (row.result()
                    == Some(crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1::I64)
                    || unannotated_proven)
                && completion.owner() == source.callee_owner()
                && completion.returns_value()
                && !completion.explicit_sites().is_empty()
        }) {
            Ok(())
        } else {
            Err(freeze("lexical-instance-call/terminal-result-mismatch"))
        }
    }

    /// Issuance must cover every node of the same sealed tree. Missing rows
    /// cannot disappear merely because the prepared-source loop skipped them.
    pub(super) fn validate_terminal_lexical_ready_v1(&self) -> Result<(), String> {
        use crate::mir::resolved_semantics::home_new_prefix::{
            LocalCallArgumentV1, TerminalCallArgumentV1, TerminalRelationV1,
        };
        fn check(
            site: &OwnedExprSiteV1,
            arguments: &[LocalCallArgumentV1],
            scalar: Option<&BorrowedScalarResultSourceLoanV1>,
            expected: InvokeCallResultKind,
            rows: &BTreeMap<OwnedExprSiteV1, LexicalInstanceCallDispositionSlotV1>,
        ) -> Result<(), String> {
            let Some(LexicalInstanceCallDispositionSlotV1::Ready(row)) = rows.get(site) else {
                return Err(freeze("lexical-instance-call/terminal-disposition-missing"));
            };
            if row.call_site() != site
                || row.scalar_result_source_v1() != scalar
                || scalar.is_some_and(|loan| loan.source() != row.source_target())
                || row.result() != Some(expected)
                || row.argument_sites().len() != arguments.len()
                || row.target().arity() as usize != arguments.len()
            {
                return Err(freeze("lexical-instance-call/terminal-source-mismatch"));
            }
            for (argument, source_site) in arguments.iter().zip(row.argument_sites()) {
                if let LocalCallArgumentV1::CallResult(inner) = argument {
                    if inner.site().owner() != site.owner() || inner.site().site() != source_site {
                        return Err(freeze(
                            "lexical-instance-call/terminal-nested-source-mismatch",
                        ));
                    }
                    check(inner.site(), inner.arguments(), None, InvokeCallResultKind::I64, rows)?;
                }
            }
            Ok(())
        }
        let rows = self.lexical_instance_calls.borrow();
        for relation in self
            .terminal_relation
            .values()
            .filter(|relation| !self.terminal_relation_index.contains_key(&relation.owner()))
            .chain(
                self.terminal_relation_index
                    .values()
                    .flat_map(|index| index.values()),
            )
        {
            let TerminalRelationV1::Call(terminal) = relation else {
                continue;
            };
            if terminal.source_scalar().is_none() && !terminal
                .arguments()
                .iter()
                .any(|argument| matches!(argument, TerminalCallArgumentV1::Lexical(_)))
            {
                continue;
            }
            let arguments = terminal
                .arguments()
                .iter()
                .map(|argument| match argument {
                    TerminalCallArgumentV1::Lexical(argument) => Ok(argument.clone()),
                    _ => Err(freeze("borrowed-terminal/ordered-arguments")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            check(
                &OwnedExprSiteV1::new(terminal.owner(), terminal.call_site().clone()),
                &arguments,
                terminal.source_scalar(),
                terminal.scalar_kind().invoke_result(),
                &rows,
            )?;
        }
        Ok(())
    }

    /// Retain the original Taken lexical row; no second root-instance slot exists.
    pub(crate) fn take_borrowed_lexical_call_for_return_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    ) -> Result<Option<LexicalInstanceCallDispositionRowV1>, String> {
        let Some(source) = self.verified_terminal_call_source_v1(owner, exit)? else {
            return Ok(None);
        };
        if source.lexical_arguments().is_none() {
            return Ok(None);
        }
        let row = self
            .take_lexical_instance_call(owner, source.call_site())?
            .ok_or_else(|| freeze("borrowed-terminal/disposition-missing"))?;
        if source.legacy_terminal().is_some() {
            // Preserve the existing input-before-result failure order.
            self.borrowed_call_actuals_v1(&row)?;
            if source.legacy_terminal().is_some_and(|terminal| terminal.source_scalar().is_some()) {
                source.corroborate_row(&row)?;
            } else if row.result() != Some(crate::mir::instruction::InvokeCallResultKind::I64) {
                return Err(freeze("borrowed-terminal/result-not-i64"));
            }
        } else {
            source.corroborate_row(&row)?;
            self.borrowed_call_actuals_v1(&row)?;
        }
        Ok(Some(row))
    }
}

#[cfg(test)]
#[path = "ordinary_new_borrowed_formal_result_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ordinary_new_borrowed_formal_terminal_tests.rs"]
mod terminal_tests;

pub(super) fn instance_result_classes_v1(
    pending: &BorrowedResultCohortV1,
    needs: &[Result<Option<PreparedSourceCallNeedV1>, String>],
    source: Option<&super::borrowed_formal_source::OriginalBorrowedFormalSourceV1>,
) -> Vec<(
    super::source::CallTargetReferenceV1,
    BTreeSet<super::borrowed_formal_source::SourceValueAlternativeV1>,
)> {
    use super::borrowed_formal_source::SourceValueAlternativeV1 as Value;
    // Default-off: why a Call need stays without a result class.
    let unclassified = |reference: &super::source::CallTargetReferenceV1, why: &str| {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[result-class] unclassified call={:?} callee={:?}: {why}", reference.call_site, reference.callee_owner);
        }
    };
    needs
        .iter()
        .filter_map(|row| {
            if crate::config::env::builder_debug_enabled() {
                if let Err(error) = row { eprintln!("[result-class] need refused: {error}"); }
            }
            let need = match row.as_ref().ok()?.as_ref() {
                Some(need) => need,
                None => {
                    if crate::config::env::builder_debug_enabled() { eprintln!("[result-class] no need row"); }
                    return None;
                }
            };
            let reference = need.reference();
            if let Some(class) = need.result_requirement().borrowed_nullable_local_source()
                .and_then(|loan| loan.map_slot_class_for_original_call_v1(&reference))
            {
                // MapSlot yields a nominal class with possible Null. This
                // carries no receiver liveness or entry permission.
                let values = BTreeSet::from([Value::Object(class.into()), Value::Null]);
                return Some((reference, values));
            }
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[result-class] need call={:?} callee={:?}", reference.call_site, reference.callee_owner);
            }
            if let Some(original) = pending.original_return_source_v1(&reference.callee_owner).ok().flatten() {
                if original.matches(&reference)
                    && source.is_some_and(|source| original.is_original_text_return_v1(source))
                {
                    return Some((reference, BTreeSet::from([super::borrowed_formal_source::SourceValueAlternativeV1::Text])));
                }
            }
            // Result classes belong to the original Return cohort, including
            // strict input and stored-receiver calls. This source projection
            // grants neither receiver admission nor execution permission.
            let original = match need.result_requirement() {
                LexicalCallSourceResultRequirementV1::ScalarReturnSource(original) => original,
                LexicalCallSourceResultRequirementV1::ExistingBorrowedResult =>
                    match pending.original_return_source_v1(&reference.callee_owner).ok().flatten() {
                        Some(original) => original,
                        None => {
                            unclassified(&reference, "no original return source for the callee");
                            return None;
                        }
                    },
                _ => {
                    unclassified(&reference, "result requirement is not a scalar return source");
                    return None;
                }
            };
            let class = pending.source_value_alternative_for_v1(&reference, original);
            if class.is_none() {
                unclassified(&reference, "return source has no single value class");
            }
            class.map(|class| (reference, BTreeSet::from([class])))
        })
        .collect()
}
