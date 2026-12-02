//! Read-only loans over one verified stage-2 function and its finished package.

use super::map_read_fact::MapReadFactV1;
use super::model::VerifiedNormalCallableSemanticPackageV1;
use super::CheckedIntegerGuardV1;
use crate::mir::callable_semantic_batch::ResolvedCallableSemanticBatchLoanErrorV1;
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::resolved_control_flow::{
    FunctionCompletionVerificationErrorV1, VerifiedFunctionCompletionV1,
};
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, CheckedExpressionReferenceV1, HomePrefixUnavailableV1,
    LexicalBodyEndV1, LiveHomeV1, RootHomeExitKeyV1, RootHomeExitV1, RootHomeFlow,
    SourceLoopPortKindV1,
};
use crate::mir::resolved_semantics::source_value_flow::{SourceValueOriginV1, SourceValueRefV1};
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, ResolvedExitOriginV1, ResolvedExitSiteV1,
    ResolvedLexicalRefV1, ResolvedMethodCallArgumentSourceV1, SourceNodeSiteV1,
    SourcePathSegmentV1, SourceStmtSiteV1, VerifiedResolvedMethodCallSourceV1,
};

#[derive(Debug)]
pub(crate) enum SourceFactUnavailableV1<'a> {
    ForeignOwner,
    SourceIdentity,
    IncompleteSource,
    Completion(&'a FunctionCompletionVerificationErrorV1),
    FormalClosure(&'a str),
    Evaluation(String),
    Loop(&'a str),
    Home(&'a HomePrefixUnavailableV1),
}

#[derive(Debug)]
pub(crate) enum SourceFactMissV1<'a> {
    Absent,
    NotApplicable,
    Unavailable(SourceFactUnavailableV1<'a>),
}

pub(crate) type SourceFactV1<'a, T> = Result<T, SourceFactMissV1<'a>>;

use SourceFactMissV1::{Absent, NotApplicable, Unavailable};
use SourceFactUnavailableV1::{ForeignOwner, IncompleteSource, SourceIdentity};

pub(crate) struct FunctionSourceFactsV1<'a> {
    input: ResolvedFunctionLoweringInputV1<'a>,
    package: &'a VerifiedNormalCallableSemanticPackageV1,
}

impl VerifiedNormalCallableSemanticPackageV1 {
    /// The batch's original checked loan rejects a slot and owner mismatch,
    /// including nested owners. The view cannot outlive the source loan.
    pub(crate) fn with_function_source_facts<R>(
        &self,
        batch_slot: u32,
        owner: FunctionOwnerIdV1,
        read: impl for<'source> FnOnce(FunctionSourceFactsV1<'source>) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        self.batch
            .with_owner_lowering_input(batch_slot, owner, |input| {
                read(FunctionSourceFactsV1 {
                    input,
                    package: self,
                })
            })
    }
}

impl<'a> FunctionSourceFactsV1<'a> {
    fn require_expression(&self, site: &OwnedExprSiteV1) -> SourceFactV1<'a, ()> {
        if site.owner() != self.input.owner() {
            return Err(Unavailable(ForeignOwner));
        }
        self.input
            .function()
            .source_site_inventory()
            .contains_expression(site.site())
            .then_some(())
            .ok_or(Absent)
    }

    pub(crate) fn method_actual(
        &self,
        site: &OwnedExprSiteV1,
    ) -> SourceFactV1<
        'a,
        (
            &'a VerifiedResolvedMethodCallSourceV1,
            &'a ResolvedMethodCallArgumentSourceV1,
        ),
    > {
        self.require_expression(site)?;
        self.input
            .function()
            .method_argument_at(site.site())
            .map_err(|()| Unavailable(SourceIdentity))?
            .ok_or(NotApplicable)
    }

    pub(crate) fn read_origin(
        &self,
        site: &OwnedExprSiteV1,
    ) -> SourceFactV1<'a, (BindingRefV1, SourceValueRefV1, &'a SourceValueOriginV1)> {
        self.require_expression(site)?;
        let function = self.input.function();
        let binding = match function.variable_ref(site.site()) {
            Some(ResolvedLexicalRefV1::Local(binding)) => binding,
            Some(_) => return Err(Unavailable(IncompleteSource)),
            None => return Err(NotApplicable),
        };
        let proof = function.expression_source().value_flow().and_then(|flow| {
            let value = flow.read(site.site(), binding)?;
            let origin = flow.origin(value)?;
            (!matches!(origin, SourceValueOriginV1::Unknown)).then_some((binding, value, origin))
        });
        proof.ok_or(Unavailable(IncompleteSource))
    }

    pub(crate) fn map_borrow_support(
        &self,
        site: &OwnedExprSiteV1,
    ) -> SourceFactV1<'a, &'a MapReadFactV1> {
        self.require_expression(site)?;
        let rows = self.package.map_read_facts.rows();
        rows.binary_search_by(|row| row.site().cmp(site))
            .map(|index| &rows[index])
            .map_err(|_| Absent)
    }

    pub(crate) fn borrow_support(
        &self,
        root: &OwnedExprSiteV1,
        read: &OwnedExprSiteV1,
    ) -> SourceFactV1<'a, &'a CheckedExpressionReferenceV1> {
        self.require_expression(read)?;
        let evaluation = self.evaluation(root)?;
        let node = evaluation
            .source()
            .nodes()
            .iter()
            .position(|node| node.site() == read.site())
            .ok_or(NotApplicable)?;
        evaluation.references().get(&node).ok_or(Absent)
    }

    /// Borrow the checked evaluation, including source child order and transfer
    /// obligations. Statement evaluations are in the owner's sparse Home flow.
    /// A Return has its own exact terminal index.
    pub(crate) fn evaluation(
        &self,
        root: &OwnedExprSiteV1,
    ) -> SourceFactV1<'a, &'a CheckedExpressionEvaluationV1> {
        self.require_expression(root)?;
        let completion = self.completion().map_err(Unavailable)?;
        if let Some((SourcePathSegmentV1::Value, parent)) =
            root.site().node().segments().split_last()
        {
            let statement =
                SourceStmtSiteV1::from_node(SourceNodeSiteV1::from_segments(parent.to_vec()));
            if completion.explicit_sites().contains(&statement) {
                return match self
                    .package
                    .ordinary_new_claim_ledger
                    .borrow_return_expression_evaluation_v1(self.input.owner(), &statement)
                {
                    Ok(Some(row))
                        if row
                            .source()
                            .nodes()
                            .first()
                            .is_some_and(|node| node.site() == root.site()) =>
                    {
                        Ok(row)
                    }
                    Ok(Some(_)) => Err(Unavailable(SourceIdentity)),
                    Ok(None) => Err(Unavailable(IncompleteSource)),
                    Err(issue) => Err(Unavailable(SourceFactUnavailableV1::Evaluation(issue))),
                };
            }
        }
        let Some(flow) = completion.cleanup().root_flow() else {
            return Err(Unavailable(IncompleteSource));
        };
        let mut rows = flow.expression_plans().iter().filter(|plan| {
            plan.source()
                .nodes()
                .first()
                .is_some_and(|node| node.site() == root.site())
        });
        let Some(original) = rows.next() else {
            return Err(Unavailable(IncompleteSource));
        };
        if original.source().owner() != self.input.owner() || rows.next().is_some() {
            return Err(Unavailable(SourceIdentity));
        }
        original.evaluation().ok_or(Unavailable(IncompleteSource))
    }

    pub(crate) fn checked_integer_guard(
        &self,
        actual: &OwnedExprSiteV1,
    ) -> SourceFactV1<'a, &'a CheckedIntegerGuardV1> {
        let (callee, argument) = self.method_actual(actual)?;
        let call = OwnedExprSiteV1::new(self.input.owner(), callee.site().clone());
        self.package
            .ordinary_new_claim_ledger
            .original_integer_guard_for_actual(
                self.input,
                &call,
                argument.ordinal(),
                argument.site(),
            )
    }

    pub(crate) fn root_home_exit(
        &self,
        exit: &RootHomeExitKeyV1,
    ) -> SourceFactV1<'a, &'a RootHomeExitV1> {
        if let RootHomeExitKeyV1::Explicit(site) = exit {
            let function = self.input.function();
            if !function.source_site_inventory().contains_statement(site) {
                return Err(Absent);
            }
            let origin = function
                .resolved_exit(&ResolvedExitSiteV1::Statement(site.clone()))
                .map(|row| row.origin());
            if origin != Some(ResolvedExitOriginV1::ExplicitReturn) {
                return Err(NotApplicable);
            }
        }
        let completion = self.completion().map_err(Unavailable)?;
        match exit {
            RootHomeExitKeyV1::Explicit(site) if !completion.explicit_sites().contains(site) => {
                return Err(Unavailable(IncompleteSource));
            }
            RootHomeExitKeyV1::ImplicitBodyEnd if completion.implicit_body_end().is_none() => {
                return Err(Absent);
            }
            _ => {}
        }
        let Some(flow) = completion.cleanup().root_flow() else {
            return Err(Unavailable(IncompleteSource));
        };
        let result = match exit {
            RootHomeExitKeyV1::Explicit(site) => flow.exit_row(site),
            RootHomeExitKeyV1::ImplicitBodyEnd => flow.implicit_exit(),
        };
        home_result(result)
    }

    pub(crate) fn lexical_home_exit(
        &self,
        site: &SourceNodeSiteV1,
    ) -> SourceFactV1<'a, &'a LexicalBodyEndV1> {
        if site.segments().last() != Some(&SourcePathSegmentV1::ProgramBodyRoot) {
            return Err(NotApplicable);
        }
        let flow = self.root_flow().map_err(Unavailable)?;
        home_result(flow.lexical_body_ends().get(site).map(|row| row.as_deref()))
    }

    /// Exact source-loop exit in the same function. Physical cleanup still
    /// projects the retained Home obligations onto actual acquisition edges.
    pub(crate) fn loop_normal_ends(
        &self,
        loop_site: &SourceStmtSiteV1,
        exit: &SourceLoopPortKindV1,
    ) -> SourceFactV1<'a, &'a [LiveHomeV1]> {
        let function = self.input.function();
        if !function
            .source_site_inventory()
            .contains_statement(loop_site)
        {
            return Err(Absent);
        }
        if function.resolved_loop_source_context(loop_site).is_err() {
            return Err(NotApplicable);
        }
        let product = self
            .package
            .ordinary_new_claim_ledger
            .original_function_loop(self.input.owner(), loop_site)
            .map_err(Unavailable)?;
        let mut matches = product
            .source
            .ports
            .iter()
            .filter(|port| port.kind == *exit);
        let port = matches.next().ok_or(Absent)?;
        if matches.next().is_some() {
            return Err(Unavailable(SourceIdentity));
        }
        match &port.unavailable {
            Some(issue) => Err(Unavailable(SourceFactUnavailableV1::Home(issue))),
            None => Ok(port.normal_ends()),
        }
    }

    fn completion(&self) -> Result<&'a VerifiedFunctionCompletionV1, SourceFactUnavailableV1<'a>> {
        self.package
            .ordinary_new_claim_ledger
            .original_function_completion(self.input.owner())
    }

    fn root_flow(&self) -> Result<&'a RootHomeFlow, SourceFactUnavailableV1<'a>> {
        self.completion()?
            .cleanup()
            .root_flow()
            .ok_or(SourceFactUnavailableV1::IncompleteSource)
    }
}

fn home_result<'a, T>(row: Option<Result<T, &'a HomePrefixUnavailableV1>>) -> SourceFactV1<'a, T> {
    match row {
        Some(Ok(row)) => Ok(row),
        Some(Err(issue)) => Err(Unavailable(SourceFactUnavailableV1::Home(issue))),
        None => Err(Unavailable(IncompleteSource)),
    }
}
