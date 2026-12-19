//! Borrow exact original New and nullable acquisition source across affine take.
//! This lends retained source fields, never physical completion permission.
use super::*;
type Binding = (BasicBlockId, MirInstruction);

pub(in crate::mir::normal_callable_semantic_package) struct ResultNewSourceRefV1<'a> {
    pub(in crate::mir::normal_callable_semantic_package) site: &'a OwnedExprSiteV1,
    pub(in crate::mir::normal_callable_semantic_package) class: &'a str,
    pub(in crate::mir::normal_callable_semantic_package) arity: usize,
    pub(in crate::mir::normal_callable_semantic_package) object: CanonicalObjectIdV1,
    pub(in crate::mir::normal_callable_semantic_package) destruction:
        super::super::ObjectDestructionDispositionV1,
    pub(in crate::mir::normal_callable_semantic_package) construction:
        &'a super::super::ConstructionEligibilityV1,
    pub(in crate::mir::normal_callable_semantic_package) prefix:
        &'a Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>,
    pub(in crate::mir::normal_callable_semantic_package) arguments: &'a Result<
        Box<[super::super::OrdinaryNewTrivialArgumentV1]>,
        crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
    >,
    pub(in crate::mir::normal_callable_semantic_package) children:
        Option<&'a [super::super::OwnedFieldChildV1]>,
}

impl OrdinaryNewClaimLedgerV1 {
    /// Borrow an already-composed source point. The outermost lexical owner
    /// wins over child frames whose entry snapshots precede earlier siblings.
    pub(in crate::mir) fn expression_state_before_site_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Result<Option<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionOwnershipStateV1>>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::ExpressionOwnershipStateV1;
        use crate::mir::resolved_value_profile::expression_plan::{ExpressionSourcePlanV1, ExpressionPlanRootV1};
        use std::rc::Rc;
        let mut selected: Option<(usize, Rc<ExpressionSourcePlanV1>, Rc<ExpressionOwnershipStateV1>, bool)> = None;
        self.visit_expression_evaluations_v1(site.owner(), &mut |evaluation| {
            if !evaluation.ownership_v1().contains_site(site) { return Ok(true); }
            let root = evaluation.source().nodes()[0].site().node().segments();
            if !site.site().node().segments().starts_with(root) { return Err(freeze("expression/argument-source-drift")); }
            let current = evaluation.ownership_v1().state_before_site(site)
                .ok_or_else(|| freeze("expression/argument-owner-unavailable"))?;
            match &selected {
                Some((depth, source, _, _)) if *depth == root.len() && !Rc::ptr_eq(source, evaluation.source()) =>
                    return Err(freeze("expression/argument-source-drift")),
                Some((depth, _, _, _)) if *depth <= root.len() => {}
                _ => selected = Some((root.len(), Rc::clone(evaluation.source()), current, evaluation.ownership_v1().has_transfers())),
            }
            Ok(true)
        })?;
        let Some((_, source, current, takes)) = selected else { return Ok(None); };
        if let ExpressionPlanRootV1::NewArgument { construction, .. } = source.root() {
            let enclosing = OwnedExprSiteV1::new(source.owner(), construction.site().clone());
            if takes || enclosing.site().node().segments().len() >= site.site().node().segments().len()
                || !site.site().node().segments().starts_with(enclosing.site().node().segments()) {
                return Err(freeze("expression/argument-entry-transition-unavailable"));
            }
            if let Some(outer) = self.expression_state_before_site_v1(&enclosing)? {
                return current.in_new_argument_context_v1(&outer).map(|state| Some(Rc::new(state))).map_err(freeze);
            }
        }
        Ok(Some(current))
    }

    pub(in crate::mir) fn expression_result_new_prefix_v1(
        &self, acquisition: &OwnedExprSiteV1, original: &ResultNewHomePrefixV1,
    ) -> Result<ResultNewHomePrefixV1, String> {
        if !matches!(original.purpose(), crate::mir::resolved_semantics::home_new_prefix::ResultNewPurposeV1::TakenArgument { .. }) {
            return Ok(original.clone());
        }
        match self.expression_state_before_site_v1(acquisition)? {
            Some(current) => original.at_taken_argument_state_v1(acquisition, current.homes()).map_err(freeze),
            None => Ok(original.clone()),
        }
    }

    pub(in crate::mir) fn require_taken_new_prefix_v1(
        &self,
        site: &OwnedExprSiteV1,
        value: ValueId,
        inherited: &[HomeCleanupActionV1],
    ) -> Result<(), String> {
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::Result(row)) = rows.get(site) else {
            return Err(freeze("taken-argument/result-source"));
        };
        let NewEmissionProgress::Emitted { result, argument_cleanup, .. } = &row.emission else {
            return Err(freeze("taken-argument/result-source"));
        };
        if *result != value
            || argument_cleanup.as_ref().map_or(&[][..], |cleanup| cleanup.inherited()) != inherited
        {
            return Err(freeze("taken-argument/prefix-drift"));
        }
        Ok(())
    }

    pub(in crate::mir) fn with_fresh_taken_new_arity_v1(
        &self,
        site: &OwnedExprSiteV1,
        call: &OwnedExprSiteV1,
        ordinal: u32,
        class: &str,
    ) -> Result<usize, String> {
        use crate::mir::resolved_semantics::home_new_prefix::ResultNewPurposeV1;
        self.with_result_new_source_v1(site, |source| {
            if source.site.owner() != call.owner() || source.class != class
                || source.prefix.as_ref().ok().map(|prefix| prefix.purpose())
                    != Some(&ResultNewPurposeV1::TakenArgument { call: call.clone(), ordinal })
            {
                return Err(freeze("taken-argument/result-source"));
            }
            Ok(source.arity)
        })?.ok_or_else(|| freeze("taken-argument/result-source"))
    }

    /// Reborrow the original fresh argument's completed New and its exact
    /// Normal boundary. Neither the comparison nor the Call can synthesize it.
    pub(in crate::mir) fn taken_new_argument_bounds_v1(
        &self,
        site: &OwnedExprSiteV1,
        call: &OwnedExprSiteV1,
        ordinal: u32,
        class: &str,
        value: ValueId,
    ) -> Result<[(BasicBlockId, MirInstruction); 2], String> {
        use crate::mir::resolved_semantics::home_new_prefix::ResultNewPurposeV1;
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::Result(row)) = rows.get(site) else {
            return Err(freeze("taken-argument/result-source"));
        };
        if &row.site != site
            || row.box_source.name() != class
            || site.owner() != call.owner()
            || !site.site().is_argument_of(call.site(), ordinal)
            || row.home_prefix.as_ref().ok().map(|prefix| prefix.purpose())
                != Some(&ResultNewPurposeV1::TakenArgument { call: call.clone(), ordinal })
        {
            return Err(freeze("taken-argument/result-source"));
        }
        let NewEmissionProgress::Emitted { result, progress, bindings, .. } = &row.emission else {
            return Err(freeze("taken-argument/result-emission"));
        };
        if *result != value || !match progress {
            EmittedLocalProgress::ExpressionCompleted => true,
            EmittedLocalProgress::Checked { local } => *local == value,
            _ => false,
        } {
            return Err(freeze("taken-argument/result-emission"));
        }
        let one = |pred: &dyn Fn(&MirInstruction) -> bool| {
            let mut rows = bindings.iter().filter(|(_, row)| pred(row));
            let row = rows.next().ok_or_else(|| freeze("taken-argument/result-emission"))?;
            if rows.next().is_some() {
                return Err(freeze("taken-argument/result-emission"));
            }
            Ok(row.clone())
        };
        let projection = one(&|row| matches!(row,
            MirInstruction::InvokeNormalResult { dst, .. } if *dst == value))?;
        let MirInstruction::InvokeNormalResult { invoke_block, .. } = &projection.1 else {
            unreachable!("checked projection");
        };
        let allocation = one(&|instruction| matches!(instruction, MirInstruction::Invoke {
            operation: InvokeOperation::NewBox { object }, normal_landing, ..
        } if *object == row.object && *normal_landing == projection.0))?;
        if allocation.0 != *invoke_block {
            return Err(freeze("taken-argument/result-emission"));
        }
        let completion = if row.birth_target.is_some() {
            one(&|row| matches!(row, MirInstruction::Invoke {
                operation: InvokeOperation::Birth(call), ..
            } if call.receiver == value))?
        } else {
            projection
        };
        Ok([allocation, completion])
    }

    /// Exact completed acquisition rows lent to the enclosing argument packet.
    pub(in crate::mir) fn taken_new_argument_bindings_v1(
        &self, site: &OwnedExprSiteV1, call: &OwnedExprSiteV1, ordinal: u32,
        value: ValueId, bounds: &[(BasicBlockId, MirInstruction); 2],
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::Result(row)) = rows.get(site) else {
            return Err(freeze("taken-argument/result-source"));
        };
        if &self.taken_new_argument_bounds_v1(site, call, ordinal, row.box_source.name(), value)? != bounds {
            return Err(freeze("taken-argument/result-emission"));
        }
        let NewEmissionProgress::Emitted { bindings, .. } = &row.emission else {
            return Err(freeze("taken-argument/result-emission"));
        };
        Ok(bindings.to_vec())
    }

    /// Validate the construction owner's complete scope before its effects
    /// participate in an enclosing expression's ordered coverage.
    pub(in crate::mir) fn validate_taken_new_argument_scope_v1(
        &self,
        site: &OwnedExprSiteV1,
        function: &MirFunction,
        finishing: Option<&physical_boundary::FinishedBindings>,
        context: CallValidationContextV1<'_>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        let rows = self.local_commits.borrow();
        let Some(row @ LocalCommitV1::Result(_)) = rows.get(site) else {
            return Err(freeze("taken-argument/result-source"));
        };
        self.validate_ordinary_new_row_emission_projected(site.owner(), site, row, function, finishing, context)?;
        let LocalCommitV1::Result(row) = row else { unreachable!() };
        let NewEmissionProgress::Emitted { bindings, .. } = &row.emission else {
            return Err(freeze("taken-argument/result-emission"));
        };
        let mut covered = std::collections::BTreeSet::new();
        for binding in bindings.iter().filter(|(_, instruction)| matches!(instruction, MirInstruction::Invoke { .. })) {
            let actual = super::physical_boundary::FinishedBindings::required_or_original(finishing, &binding, || freeze("taken-argument/result-emission"))?;
            covered.insert(actual.0);
        }
        Ok(covered)
    }

    /// Original New scope, in executable Normal order. Bounds alone omit
    /// constructor argument expressions and their post-Birth cleanup.
    pub(in crate::mir) fn taken_new_argument_ordered_bindings_v1(
        &self,
        site: &OwnedExprSiteV1,
        call: &OwnedExprSiteV1,
        ordinal: u32,
        value: ValueId,
        bounds: &[Binding; 2],
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<Binding>, String> {
        self.taken_new_argument_bindings_v1(site, call, ordinal, value, bounds)?;
        let rows = self.local_commits.borrow();
        let Some(LocalCommitV1::Result(row)) = rows.get(site) else {
            return Err(freeze("taken-argument/result-source"));
        };
        let NewEmissionProgress::Emitted { arguments, argument_cleanup, bindings, .. } = &row.emission else {
            return Err(freeze("taken-argument/result-emission"));
        };
        let Some(cleanup) = argument_cleanup else { return Ok(bounds.to_vec()); };
        let (mut ordered, stop) = cleanup.ordered_prefix_v1(arguments, context)?;
        let mut block = match &bounds[1].1 {
            MirInstruction::Invoke { normal_landing, .. } => *normal_landing,
            MirInstruction::InvokeNormalResult { .. } => bounds[1].0,
            _ => return Err(freeze("taken-argument/result-emission")),
        };
        let mut seen = std::collections::BTreeSet::new();
        while block != stop {
            if !seen.insert(block) { return Err(freeze("taken-argument/result-emission")); }
            let mut terminals = bindings.iter().filter(|(id, instruction)| *id == block
                && matches!(instruction, MirInstruction::Jump { .. } | MirInstruction::Invoke { .. }));
            let terminal = terminals.next().ok_or_else(|| freeze("taken-argument/result-emission"))?;
            if terminals.next().is_some() { return Err(freeze("taken-argument/result-emission")); }
            block = match &terminal.1 {
                MirInstruction::Jump { target, .. } => *target,
                MirInstruction::Invoke { normal_landing, .. } => *normal_landing,
                _ => unreachable!("selected Normal terminator"),
            };
            ordered.push(terminal.clone());
        }
        Ok(ordered)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn with_result_new_source_v1<T>(
        &self,
        site: &OwnedExprSiteV1,
        read: impl FnOnce(ResultNewSourceRefV1<'_>) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        self.unacquired_new.with_result_v1(site, |claim| {
            let commits = self.local_commits.borrow();
            let source = match (claim, commits.get(site)) {
                (Some(_), Some(_)) => return Err(freeze("result-source/duplicate-store")),
                (Some(claim), None) => {
                    if claim.core().site() != site || claim.core().class() != claim.core().box_source().name() {
                        return Err(freeze("result-source/claim-identity"));
                    }
                    ResultNewSourceRefV1 {
                        site: claim.core().site(),
                        class: claim.core().class(),
                        arity: claim.core().arity(),
                        object: claim.core().object(),
                        destruction: claim.core.destruction(),
                        construction: claim.core().construction(),
                        prefix: &claim.home_prefix,
                        arguments: &claim.core.original().argument_rows,
                        children: claim.core.children(),
                    }
                }
                (None, Some(LocalCommitV1::Result(row))) => {
                    if &row.site != site {
                        return Err(freeze("result-source/commit-identity"));
                    }
                    ResultNewSourceRefV1 {
                        site: &row.site,
                        class: row.box_source.name(),
                        arity: row.arity,
                        object: row.object,
                        destruction: row.destruction,
                        construction: &row.original.construction,
                        prefix: &row.home_prefix,
                        arguments: &row.original.argument_rows,
                        children: row.children.as_deref(),
                    }
                }
                (None, Some(_)) => return Err(freeze("result-source/commit-kind")),
                (None, None) => return Ok(None),
            };
            read(source).map(Some)
        })
    }
}

/// Borrowed source view: allocation semantics and execution eligibility are distinct.
pub(in crate::mir::normal_callable_semantic_package) struct LocalNewSourceRefV1<'a> {
    pub(in crate::mir::normal_callable_semantic_package) destruction: super::super::ObjectDestructionDispositionV1,
    pub(in crate::mir::normal_callable_semantic_package) prefix: &'a Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>,
    pub(in crate::mir::normal_callable_semantic_package) arguments: &'a Result<Box<[super::super::OrdinaryNewTrivialArgumentV1]>, crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1>,
    pub(in crate::mir::normal_callable_semantic_package) children: Option<&'a [super::super::OwnedFieldChildV1]>,
    pub(in crate::mir::normal_callable_semantic_package) box_source: &'a crate::parser::ParserOrdinaryBoxSourceRowV1,
    pub(in crate::mir::normal_callable_semantic_package) object: CanonicalObjectIdV1,
    pub(in crate::mir::normal_callable_semantic_package) construction: &'a super::super::ConstructionEligibilityV1,
    pub(in crate::mir::normal_callable_semantic_package) construction_source: &'a super::super::ConstructionSourceEligibilityV1,
    pub(in crate::mir::normal_callable_semantic_package) allocation_execution: Option<&'a super::super::AllocationOnlyNewExecutionV1>,
    pub(in crate::mir::normal_callable_semantic_package) declaration: &'a SourceBindingSiteV1,
}

impl OrdinaryNewClaimLedgerV1 {
    /// Borrow the SAME original local New row across its affine move.
    /// Construction eligibility and physical/Home availability remain separate.
    pub(in crate::mir::normal_callable_semantic_package) fn with_local_new_source_v1<T>(
        &self,
        acquisition: &OwnedExprSiteV1,
        root: BindingRefV1,
        read: impl FnOnce(LocalNewSourceRefV1<'_>) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        if root.owner() != acquisition.owner() {
            return Err(freeze("home-source/owner"));
        }
        self.unacquired_new.with_local_v1(acquisition, |claim| {
            let commits = self.local_commits.borrow();
            let (binding, box_source, object, construction, construction_source, allocation_execution, declaration,
                destruction, prefix, arguments, children) =
                match (claim, commits.get(acquisition)) {
                    (Some(_), Some(_)) => return Err(freeze("home-source/duplicate-store")),
                    (Some(claim), None) => {
                        if &claim.core.site != acquisition
                            || claim.core.class.as_ref() != claim.core.box_source.name()
                        {
                            return Err(freeze("home-source/claim-identity"));
                        }
                        (
                            claim.destination,
                            &claim.core.box_source,
                            claim.core.object,
                            claim.core.construction(),
                            &claim.core.construction_source,
                            claim.core.allocation_execution.as_ref(),
                            &claim.declaration,
                            claim.core.destruction(), &claim.home_prefix, &claim.core.original().argument_rows, claim.core.children(),
                        )
                    }
                    (None, Some(LocalCommitV1::Ordinary(row))) => (
                        row.binding,
                        &row.box_source,
                        row.object,
                        &row.original.construction,
                        &row.construction_source,
                        row.allocation_execution.as_ref(),
                        &row.declaration,
                        row.destruction, &row.home_prefix, &row.original.argument_rows, row.children.as_deref(),
                    ),
                    (None, Some(_)) => return Err(freeze("home-source/commit-kind")),
                    (None, None) => return Ok(None),
                };
            if binding != root {
                return Err(freeze("home-source/domain"));
            }
            read(LocalNewSourceRefV1 { box_source, object, construction, construction_source, allocation_execution, declaration,
                destruction, prefix, arguments, children }).map(Some)
        })
    }

    /// Executable actual classification preserves its stronger construction gate.
    pub(in crate::mir::normal_callable_semantic_package) fn borrowed_local_new_actual_class_v1(
        &self, acquisition: &OwnedExprSiteV1, root: BindingRefV1,
    ) -> Result<Option<Box<str>>, String> {
        self.with_local_new_source_v1(acquisition, root, |source| {
            if !matches!(source.construction, Ok(plan) if plan.object() == source.object) { return Err(freeze("home-source/domain")); }
            Ok(source.box_source.name().into())
        })
    }

    /// Nullable class comes from this exact original local acquisition, not
    /// another same-class construction or an emitted object's reverse lookup.
    pub(in crate::mir::normal_callable_semantic_package) fn borrowed_nullable_actual_class_v1(
        &self,
        binding: BindingRefV1,
    ) -> Result<Option<Box<str>>, String> {
        let Some(call) = self.received_actual_observation_v1(binding, LocalCallResultClassV1::Nullable)?
        else { return Ok(None); };
        let Some(ingress) = self.borrowed_formal_source.as_ref() else {
            return Ok(None);
        };
        let ingress = ingress.as_ref().map_err(Clone::clone)?;
        let Some(target) = ingress.object_source_target_at_v1(call.site())? else {
            return Ok(None);
        };
        if target.call_site() != call.site() || target.call_site().owner() != binding.owner() {
            return Err(freeze("nullable-source/target-identity"));
        }
        if target.is_self_receiver() {
            let Some(receiver) = self.receiver_call_observation(call.site()) else {
                return Ok(None);
            };
            if receiver.destination() != binding
                || receiver.callee() != target.target()
                || self.callable_result_classes.get(target.target()) != Some(receiver.class())
            {
                return Err(freeze("nullable-source/receiver-identity"));
            }
        }
        let Some(class) = self.nullable_result_class(target.target()) else {
            return Err(freeze("nullable-source/result-class"));
        };
        Ok(Some(class.into()))
    }

    fn received_actual_observation_v1(
        &self, binding: BindingRefV1, expected: LocalCallResultClassV1,
    ) -> Result<Option<&crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1>, String> {
        // The original AppMain Completion can live only in root_completion.
        // A retained indexed refusal is authoritative: never retry the root.
        let completion = match self.completion_index.get(&binding.owner()) {
            Some(row) => row,
            None => match self.root_completion.as_ref() {
                Some(row @ Ok(root)) if root.owner() == binding.owner() => row,
                Some(Err(issue)) => {
                    return Err(format!(
                        "{}: {issue:?}",
                        freeze("nullable-source/completion")
                    ))
                }
                _ => return Ok(None),
            },
        };
        let completion = completion
            .as_ref()
            .map_err(|issue| format!("{}: {issue:?}", freeze("nullable-source/completion")))?;
        if completion.owner() != binding.owner() {
            return Err(freeze("nullable-source/owner"));
        }
        let Some(flow) = completion.cleanup().root_flow() else {
            return Ok(None);
        };
        let mut calls = flow.local_calls().iter().filter(|call| {
            call.local_binding()
                .is_some_and(|(_, destination)| destination == binding)
        });
        let Some(call) = calls.next() else {
            return Ok(None);
        };
        let additional_calls = calls.count();
        if additional_calls != 0
            || call.owner() != binding.owner()
            || call.result() != expected
            || !matches!(call.local_binding(), Some((SourceBindingSiteV1::Local { .. }, destination)) if destination == binding)
        {
            return Err(format!(
                "{} binding={binding:?} additional_calls={additional_calls} call_owner={:?} site={:?} result={:?} destination={:?}",
                freeze("nullable-source/acquisition"), call.owner(), call.site(),
                call.result(), call.local_binding(),
            ));
        }
        Ok(Some(call))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn borrowed_mixed_actual_class_v1(
        &self, binding: BindingRefV1,
    ) -> Result<Option<Box<str>>, String> {
        let Some(call) = self.received_actual_observation_v1(binding, LocalCallResultClassV1::MixedObject)?
        else { return Ok(None); };
        let Some(source) = self.borrowed_formal_source.as_ref() else { return Ok(None); };
        let source = source.as_ref().map_err(Clone::clone)?;
        let Some(loan) = source.mixed_received_actual_source_v1(binding)? else { return Ok(None); };
        if call.site() != loan.call() || call.mixed() != Some(loan)
            || call.local_binding() != Some((loan.declaration(), loan.destination())) {
            return Err(freeze("mixed-actual/original-observation"));
        }
        self.callable_result_classes.recheck_mixed_local_roots_v1(loan).map_err(freeze)?;
        Ok(Some(loan.fresh_class().into()))
    }

}
