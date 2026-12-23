//! Existing owner-indexed root Home progress and physical emission validation.
//!
//! `RootHomeExitProgress` is the sole owner of the retained Home binding,
//! completion exit, object, and physical value until selected emission has
//! recorded and final validation has checked the release operation.

use super::*;
#[path = "root_home/validation.rs"]
mod validation;
use crate::mir::resolved_semantics::home_new_prefix::{LiveHomeV1, RootHomeExitKeyV1};
#[path = "root_home_cleanup_order.rs"]
mod cleanup_order;
#[path = "root_home/loop_carrier.rs"]
mod loop_carrier;
#[path = "root_home/implicit.rs"]
mod implicit;
#[path = "root_home/prepare.rs"]
mod prepare;
#[path = "root_home/record.rs"]
mod record;

#[cfg(test)]
#[path = "root_home/recorded_order_tests.rs"]
mod recorded_order_tests;
pub(super) use cleanup_order::{prior_home_end_operations_v2, source_replacement_end_selection_v2, splice_cleanup_indices_v2};
pub(crate) use cleanup_order::{
    order_displaced_home_v2, fault_indices_after_normal_step_v2, BodyEndValueV1,
};
pub(in crate::mir::normal_callable_semantic_package) use cleanup_order::{
    source_home_end_selection_v2, RootHomeCleanupOrderV1,
};
#[path = "root_home_null_return.rs"]
mod null_return;
pub(crate) use null_return::TerminalNullReturnSourceLoanV1;
#[path = "root_home_fresh_return.rs"]
mod fresh_return;
#[path = "root_home_received_return.rs"]
mod received_return;
#[path = "root_scalar_read.rs"]
mod scalar_read;

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) enum RootHomeExitProgress {
    Unprepared,
    Unavailable,
    Prepared(RootHomeCleanupOrderV1),
    Emitting(RootHomeCleanupOrderV1),
    Emitted {
        order: RootHomeCleanupOrderV1,
        origins: Vec<RootHomeReleaseEmissionV1>,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
        entry: RootHomeExitEntry,
    },
    Finalized(RootHomeCleanupOrderV1),
}

#[derive(Debug)]
pub(crate) enum RootHomeExitEntry {
    /// A non-call terminal exit. `local_bindings` carries the source-ordered
    /// lifecycle binding groups recorded by local Call rows under this owner;
    /// the Plain exit owns them directly because no terminal Call entry
    /// exists to carry them.
    Plain {
        local_bindings: Vec<super::RootLifecyclePrefixBindingGroupV1>,
    },
    Call {
        row: crate::mir::normal_callable_semantic_package::RootCallDispositionV1,
        local_bindings: Vec<super::RootLifecyclePrefixBindingGroupV1>,
        arguments: Vec<(BasicBlockId, MirInstruction)>,
        invoke: (BasicBlockId, MirInstruction),
        projection: (BasicBlockId, MirInstruction),
        frame: (BasicBlockId, MirInstruction),
    },
    /// One checked terminal Map read, with its original Invoke and projection.
    /// The optional stored-object proof retains the exact get receiver/key scope;
    /// the existing readable-Map I64 relation keeps its sealed inline key.
    MapGet {
        stored: Option<Box<StoredMapGetReturnEmissionV1>>,
        local_bindings: Vec<super::RootLifecyclePrefixBindingGroupV1>,
        invoke: (BasicBlockId, MirInstruction),
        projection: (BasicBlockId, MirInstruction),
        frame: (BasicBlockId, MirInstruction),
    },
}

impl RootHomeExitEntry {
    /// The lifecycle local-call binding groups this exact exit claimed.
    pub(in crate::mir::normal_callable_semantic_package) fn local_call_groups(
        &self,
    ) -> &[super::RootLifecyclePrefixBindingGroupV1] {
        match self {
            Self::Plain { local_bindings }
            | Self::Call { local_bindings, .. }
            | Self::MapGet { local_bindings, .. } => local_bindings,
        }
    }
}

/// What one root-exit release operation reclaims. A `Binding` is a live
/// local Home bound before the terminal expression; an `ArgumentMap` is a
/// `%{...}` call-argument map constructed inside it — the caller keeps the
/// lease through the borrowed callee call and Ends it on both exit paths.
/// A `FieldResidence` is one owned `ArrayBox` child of a `Binding` home,
/// released in reverse declaration order before that Home's own release.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RootHomeReleaseSubjectV1 {
    Binding(BindingRefV1),
    Text(crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1),
    DirectResult {
        site: OwnedExprSiteV1,
    },
    DirectResultField {
        site: OwnedExprSiteV1,
        field: hakorune_mir_defs::CanonicalFieldRefV1,
    },
    ArgumentMap {
        site: OwnedExprSiteV1,
        ordinal: u32,
    },
    FieldResidence {
        binding: BindingRefV1,
        field: hakorune_mir_defs::CanonicalFieldRefV1,
    },
    /// A conditionally owned Text carrier with no Home of its own.
    TextCarrier(BindingRefV1),
}

/// Internal cleanup action lowered to existing MIR at the chosen exit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HomeCleanupActionV1 {
    Invoke(InvokeOperation),
    GuardedInvoke { condition: ValueId, operation: InvokeOperation },
    ArrayRelease(ValueId),
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn lexical_rebind_displaced_end_v2(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
    ) -> Result<Option<HomeCleanupActionV1>, String> {
        if let Some(initializer) = frame.replaced_carrier_v1() {
            return initializer_carrier_end_v1(&self.local_commits.borrow(), initializer).map(Some);
        }
        match frame.previous_dynamic_home_v2() {
            Some(previous) => self.lexical_dynamic_home_end_v1(&previous),
            None => Ok(self.text_rebind_displaced_end_v1(frame)?.map(Into::into)),
        }
    }

    fn lexical_dynamic_home_end_v1(&self, home: &LiveHomeV1) -> Result<Option<HomeCleanupActionV1>, String> {
        match home {
            LiveHomeV1::DynamicRebind(frame) => {
                if let Some(initializer) = frame.moved_dynamic_initializer_v2() {
                    // The move changes who owes the End.
                    return initializer_carrier_end_v1(&self.local_commits.borrow(), initializer).map(Some);
                }
                if !frame.owns_lexical_dynamic_v2() {
                    return Err(freeze("rebind-expression/dynamic-carrier-source"));
                }
                let site = OwnedExprSiteV1::new(frame.source().owner(), frame.source().nodes()[0].site().clone());
                let rows = self.local_commits.borrow();
                let Some(LocalCommitV1::ReboundCarrier { value: carrier, .. }) = rows.get(&site) else {
                    return Err(freeze("rebind-expression/packet-missing"));
                };
                let carrier = *carrier;
                Ok(Some(HomeCleanupActionV1::dynamic_end(carrier, None)))
            }
            LiveHomeV1::DynamicBranch(source) => {
                let point = self.branch_dynamic_observation_v1(source)?;
                Ok(Some(HomeCleanupActionV1::dynamic_end(
                    point.relation().values().0, Some(point.ownership()),
                )))
            }
            _ => Ok(None),
        }
    }
}

/// The End of the carrier an initializer acquired. Its acquisition is still
/// the original published initializer after sealing.
fn initializer_carrier_end_v1(
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    initializer: &crate::mir::resolved_semantics::home_new_prefix::CheckedInitializerExpressionFrameV1,
) -> Result<HomeCleanupActionV1, String> {
    let site = OwnedExprSiteV1::new(
        initializer.source().owner(), initializer.source().nodes()[0].site().clone(),
    );
    let home = rows.get(&site).filter(|home|
        matches!(home, LocalCommitV1::DynamicCarrierResidence(_)))
        .ok_or_else(|| freeze("rebind-expression/moved-acquisition-missing"))?;
    if home.binding() != Some(initializer.binding()) || home.declaration() != initializer.source()
        .root().initializer().map(|row| row.declaration_site())
    {
        return Err(freeze("rebind-expression/moved-acquisition-identity"));
    }
    let token = home.local().ok_or_else(|| freeze("rebind-expression/moved-acquisition-missing"))?;
    Ok(HomeCleanupActionV1::dynamic_end(token, None))
}

impl From<InvokeOperation> for HomeCleanupActionV1 {
    fn from(operation: InvokeOperation) -> Self {
        Self::Invoke(operation)
    }
}

impl HomeCleanupActionV1 {
    pub(in crate::mir) fn dynamic_end(carrier: ValueId, owned: Option<ValueId>) -> Self {
        let operation = InvokeOperation::DynamicCarrierEnd { carrier };
        match owned {
            Some(condition) => Self::GuardedInvoke { condition, operation },
            None => Self::Invoke(operation),
        }
    }

    pub(crate) fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Invoke(operation) => operation.rewrite_values(rewrite),
            Self::GuardedInvoke { condition, operation } => {
                rewrite(condition);
                operation.rewrite_values(rewrite);
            }
            Self::ArrayRelease(value) => rewrite(value),
        }
    }

    pub(crate) fn matches_instruction(&self, instruction: &MirInstruction) -> bool {
        match (self, instruction) {
            (Self::Invoke(expected), MirInstruction::Invoke { operation, .. }) => {
                expected == operation
            }
            (Self::GuardedInvoke { condition, .. }, MirInstruction::Branch {
                condition: observed, then_edge_args: None, else_edge_args: None, ..
            }) => condition == observed,
            (Self::ArrayRelease(expected), MirInstruction::ArrayResidenceRelease { value }) => {
                expected == value
            }
            _ => false,
        }
    }
}

/// One source-issued root Home obligation after its existing local value has
/// been physically bound. The source binding and explicit return stay intact;
/// neither block identity nor an emitted instruction issues this origin.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RootHomeReleaseOriginV1 {
    subject: RootHomeReleaseSubjectV1,
    exit: RootHomeExitKeyV1,
    operation: HomeCleanupActionV1,
}

impl RootHomeReleaseOriginV1 {
    pub(crate) const fn subject(&self) -> &RootHomeReleaseSubjectV1 {
        &self.subject
    }

    pub(crate) fn binding(&self) -> Option<BindingRefV1> {
        match &self.subject {
            RootHomeReleaseSubjectV1::Binding(binding)
            | RootHomeReleaseSubjectV1::FieldResidence { binding, .. }
            | RootHomeReleaseSubjectV1::TextCarrier(binding) => Some(*binding),
            RootHomeReleaseSubjectV1::Text(source) => Some(source.binding()),
            RootHomeReleaseSubjectV1::ArgumentMap { .. }
            | RootHomeReleaseSubjectV1::DirectResult { .. }
            | RootHomeReleaseSubjectV1::DirectResultField { .. } => None,
        }
    }

    pub(crate) fn exit(&self) -> &RootHomeExitKeyV1 {
        &self.exit
    }

    pub(crate) fn operation(&self) -> &HomeCleanupActionV1 {
        &self.operation
    }
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct RootHomeReleaseEmissionV1 {
    origin: RootHomeReleaseOriginV1,
    block: BasicBlockId,
    instruction: MirInstruction,
}

impl RootHomeReleaseEmissionV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn binding(
        &self,
    ) -> (BasicBlockId, MirInstruction) {
        (self.block, self.instruction.clone())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn origin(
        &self,
    ) -> &RootHomeReleaseOriginV1 {
        &self.origin
    }
}

/// Temporary immutable emission projection of the SAME retained root order.
/// Indices identify original obligations, never operation-payload equivalence.
#[derive(Clone, PartialEq)]
pub(crate) struct RootHomeFaultSequencesV1 {
    pub(crate) full: Vec<RootHomeReleaseOriginV1>,
    pub(crate) acquisition: Vec<usize>,
    pub(crate) after_normal: Vec<Vec<usize>>,
}

impl RootHomeCleanupOrderV1 {
    fn fault_sequences(&self) -> Result<RootHomeFaultSequencesV1, String> {
        Ok(RootHomeFaultSequencesV1 {
            full: self.full().to_vec(),
            acquisition: self.acquisition_fault_indices().to_vec(),
            after_normal: (0..self.normal().len())
                .map(|index| self.fault_indices_after_normal_step(index))
                .collect::<Result<_, _>>()?,
        })
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn root_home_exit_is_complete(
        &self,
    ) -> bool {
        let exits = self.root_exits.borrow();
        let pending =
            |completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1| {
                completion.cleanup().root_flow().is_some_and(|_| {
                    self.root_home_flow_ready_v1(completion).unwrap_or(false)
                        && !completion.explicit_sites().iter().all(|site| {
                            matches!(
                                exits.get(&(completion.owner(), site.clone().into())),
                                Some(
                                    RootHomeExitProgress::Unavailable
                                        | RootHomeExitProgress::Emitted { .. }
                                        | RootHomeExitProgress::Finalized(_)
                                )
                            )
                        })
                })
            };
        let indexed_pending = self.completion_index.values().any(|row| {
            row.as_ref()
                .ok()
                .is_some_and(|completion| pending(completion))
        });
        let root_pending = self
            .root_completion
            .as_ref()
            .and_then(|row| row.as_ref().ok())
            .is_some_and(|completion| pending(completion));
        let implicit_pending = self
            .completion_index
            .keys()
            .copied()
            .chain(
                self.root_completion
                    .iter()
                    .filter_map(|row| row.as_ref().ok().map(|row| row.owner())),
            )
            .any(
                |owner| match self.implicit_unit_completion_source_v1(owner) {
                    Ok(Some(_)) => !matches!(
                        exits.get(&(owner, RootHomeExitKeyV1::ImplicitBodyEnd)),
                        Some(RootHomeExitProgress::Emitted { .. })
                    ),
                    Ok(None) => false,
                    Err(_) => true,
                },
            );
        !indexed_pending && !root_pending && !implicit_pending
    }

    pub(crate) fn prepare_root_home_exit(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Result<bool, String> {
        let preview = self.preview_root_home_exit_v1(owner, site)?;
        if matches!(preview, prepare::RootHomePreparationV1::NotSelected) {
            return Ok(false);
        }
        let exit = RootHomeExitKeyV1::from(SourceStmtSiteV1::from_node(site.clone()));
        let mut exits = self.root_exits.borrow_mut();
        let progress = exits
            .entry((owner, exit.clone()))
            .or_insert(RootHomeExitProgress::Unprepared);
        if !matches!(*progress, RootHomeExitProgress::Unprepared) {
            return Err(freeze("duplicate-root-exit-prepare"));
        }
        *progress = match preview {
            prepare::RootHomePreparationV1::NotSelected => unreachable!(),
            prepare::RootHomePreparationV1::Unavailable => RootHomeExitProgress::Unavailable,
            prepare::RootHomePreparationV1::Prepared { mut order, .. } => {
                self.adopt_return_text_ends_v1(owner, &exit, &mut order)?;
                RootHomeExitProgress::Prepared(order)
            }
        };
        Ok(matches!(*progress, RootHomeExitProgress::Prepared(_)))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn root_home_exit_not_selected_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
    ) -> Result<bool, String> {
        Ok(matches!(
            self.preview_root_home_exit_v1(owner, site)?,
            prepare::RootHomePreparationV1::NotSelected
        ))
    }

    pub(crate) fn bind_root_direct_result_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
        value: ValueId,
        kind: crate::mir::instruction::InvokeCallResultKind,
    ) -> Result<(), String> {
        let mut exits = self.root_exits.borrow_mut();
        let Some(RootHomeExitProgress::Emitting(order)) =
            exits.get_mut(&(owner, exit.clone().into()))
        else {
            return Err(freeze("direct-result-not-emitting"));
        };
        order.bind_direct_result(value, kind)
    }

    /// Borrow the SAME older Home order for a scalar expression with no
    /// independent argument/result cleanup. This lends no affine progress.
    pub(crate) fn expression_root_cleanup_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    ) -> Result<Option<(Vec<RootHomeReleaseOriginV1>, RootHomeFaultSequencesV1)>, String> {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        if frame.materializes_dynamic_root_v1()
            || !matches!(frame.root_class(), Leaf::Value(Class::I64 | Class::Bool))
            || !frame.calls().is_empty()
            || !frame.owned_result_nodes().is_empty()
            || frame
                .cores()
                .values()
                .any(|core| core.source().target().frame_free_read_law_v1().is_none())
        {
            return Ok(None);
        }
        let owner = frame.source().owner();
        let site = frame.source().root().statement();
        if self
            .return_expression_evaluation_v1(owner, site)?
            .is_none_or(|source| !std::ptr::eq(source.as_ref(), frame))
        {
            return Ok(None);
        }
        let exits = self.root_exits.borrow();
        let order = match exits.get(&(owner, site.clone().into())) {
            Some(
                RootHomeExitProgress::Prepared(order)
                | RootHomeExitProgress::Emitting(order)
                | RootHomeExitProgress::Finalized(order),
            )
            | Some(RootHomeExitProgress::Emitted { order, .. }) => order,
            _ => return Ok(None),
        };
        if order.normal().is_empty() || order.text_return_hold.is_some() {
            return Ok(None);
        }
        let faults = order.fault_sequences()?;
        let older: Vec<_> = faults
            .acquisition
            .iter()
            .map(|index| faults.full[*index].operation().clone())
            .collect();
        if older != self.expression_home_unwind_at_v1(frame, frame.prior_homes(), None)? {
            return Ok(None);
        }
        Ok(Some((order.normal().to_vec(), faults)))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn expression_root_continuation_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        continuation: &(BasicBlockId, MirInstruction),
    ) -> Result<bool, String> {
        let Some((normal, _)) = self.expression_root_cleanup_v1(frame)? else {
            return Ok(false);
        };
        Ok(normal
            .first()
            .is_some_and(|origin| origin.operation().matches_instruction(&continuation.1)))
    }

    pub(crate) fn root_home_fault_sequences(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Result<RootHomeFaultSequencesV1, String> {
        self.root_home_fault_sequences_for_exit_v1(owner, &site.clone().into())
    }

    pub(crate) fn root_home_fault_sequences_for_exit_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
    ) -> Result<RootHomeFaultSequencesV1, String> {
        let exits = self.root_exits.borrow();
        let Some(RootHomeExitProgress::Emitting(order)) = exits.get(&(owner, exit.clone())) else {
            return Err(freeze("root-exit-not-emitting"));
        };
        order.fault_sequences()
    }

    pub(in crate::mir) fn requires_lexical_text_handoff_v1(&self) -> bool {
        !self.branch_text_phis.borrow().is_empty()
    }

    pub(in crate::mir) fn record_lexical_text_phi_v1(
        &self,
        observed: &Rc<BranchTextPhiObservationV1>,
    ) -> Result<(), String> {
        let source = observed.source();
        let selected = self.completion_for_owner(source.binding().owner())
            .and_then(|completion| completion.cleanup().root_flow())
            .is_some_and(|flow| flow.branch_text_ends_v1()
                .any(|end| end.source.includes_branch_v1(source)));
        if selected && self.branch_text_phis.borrow_mut()
            .insert((source.site().clone(), source.binding()), observed.clone()).is_some()
        {
            return Err(freeze("source-loop/text-branch-obligation"));
        }
        Ok(())
    }

    pub(in crate::mir) fn branch_dynamic_sources_v1(
        &self, owner: FunctionOwnerIdV1, site: &SourceStmtSiteV1,
    ) -> Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>> {
        self.completion_for_owner(owner).and_then(|row| row.cleanup().root_flow())
            .map_or_else(Vec::new, |flow| flow.branch_dynamic_sources_v1(site))
    }

    pub(super) fn require_branch_dynamic_source_v1(
        &self, source: &Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
    ) -> Result<(), String> {
        (source.corroborates_original() && self.branch_dynamic_sources_v1(source.binding().owner(), source.site())
            .iter().any(|original| Rc::ptr_eq(original, source)))
            .then_some(()).ok_or_else(|| freeze("source-loop/dynamic-branch-source"))
    }

    pub(in crate::mir) fn branch_dynamic_observation_v1(
        &self,
        source: &Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
    ) -> Result<Rc<BranchDynamicPhiObservationV1>, String> {
        self.branch_dynamic_phis.borrow()
            .get(&(source.site().clone(), source.binding()))
            .filter(|point| Rc::ptr_eq(point.source(), source))
            .cloned()
            .ok_or_else(|| freeze("source-loop/dynamic-branch-source"))
    }

    pub(in crate::mir) fn record_branch_dynamic_phi_v1(
        &self, observation: &Rc<BranchDynamicPhiObservationV1>,
    ) -> Result<(), String> {
        let source = observation.source();
        let mut points = self.branch_dynamic_phis.borrow_mut();
        let key = (source.site().clone(), source.binding());
        insert_free_v1(&mut points, key, Rc::clone(observation), || freeze("source-loop/dynamic-branch-source"))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn lexical_text_end_operation_v1(
        &self,
        end: &crate::mir::resolved_semantics::home_new_prefix::BranchTextEndV1,
    ) -> Result<HomeCleanupActionV1, String> {
        self.require_branch_text_source_v1(&end.source)?;
        let phis = self.branch_text_phis.borrow();
        let observation = phis.get(&(end.source.site().clone(), end.source.binding()))
            .filter(|observation| observation.source() == &end.source)
            .ok_or_else(|| freeze("expression/text-producer-kind"))?;
        Ok(observation.end_operation_v1().into())
    }

    fn insert_lexical_text_ends_v1<'a, Older>(
        &self,
        unwind: &mut Vec<HomeCleanupActionV1>,
        ends: impl Iterator<Item = (&'a crate::mir::resolved_semantics::home_new_prefix::BranchTextEndV1, Older)>,
    ) -> Result<(), String>
    where
        Older: Iterator<Item = crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1>,
    {
        let mut insertions = Vec::new();
        for (end, older) in ends {
            let at = self.text_end_insertion_v1(unwind, older, "root-exit-origin-order")?;
            insertions.push((at, self.lexical_text_end_operation_v1(end)?));
        }
        // Insert oldest first so entries at one boundary run youngest first.
        for (at, operation) in insertions {
            unwind.insert(at, operation);
        }
        Ok(())
    }

    pub(in crate::mir) fn branch_acquisition_unwind_v1(
        &self,
        prior: &crate::mir::resolved_semantics::home_new_prefix::HomesV1,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let mut unwind = self.prior_home_unwind_for(prior)?;
        let ends = prior.text_ends_v1();
        self.insert_lexical_text_ends_v1(
            &mut unwind, ends.iter().map(|end| (end, end.older.iter().cloned())),
        )?;
        Ok(unwind)
    }

    fn with_lexical_text_ends_at_state_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceNodeSiteV1,
        current: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        unwind: &mut Vec<HomeCleanupActionV1>,
    ) -> Result<(), String> {
        let Some(flow) = self.completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow()) else {
            return Ok(());
        };
        let ends = flow.branch_text_ends_at_v1(site).iter().map(|end| {
            (end, current.iter().filter(|home| end.older.contains(home)).cloned())
        });
        self.insert_lexical_text_ends_v1(unwind, ends)
    }

    /// The recorded prefix identifies the loop boundary, while only the
    /// evaluation's current responsibilities contribute cleanup operations.
    pub(crate) fn with_loop_call_text_ends_at_state_v1(
        &self,
        call: &OwnedExprSiteV1,
        original: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        current: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        unwind: &mut Vec<HomeCleanupActionV1>,
    ) -> Result<(), String> {
        let recorded = self.loop_call_text_ends.borrow();
        let Some((prior_len, ends)) = recorded.get(call) else {
            return self.with_lexical_text_ends_at_state_v1(call.owner(), call.site().node(), current, unwind);
        };
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[loop-call-ends] apply call={call:?} unwind={unwind:?}");
        }
        let prefix = original
            .get(..*prior_len)
            .ok_or_else(|| freeze("loop-call-text-ends/homes"))?;
        let retained = current.iter().filter(|home| prefix.contains(home)).cloned();
        let at = self.text_end_insertion_v1(unwind, retained, "loop-call-text-ends/suffix")?;
        let mut additions = Vec::new();
        for (entry, end) in ends {
            if let Some(home) = entry {
                self.replace_loop_entry_end_v2(home, unwind, end.clone())?;
            } else {
                additions.push(end.clone());
            }
        }
        unwind.splice(at..at, additions);
        Ok(())
    }

    pub(super) fn replace_loop_entry_end_v2(
        &self,
        home: &crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1,
        unwind: &mut [HomeCleanupActionV1],
        end: HomeCleanupActionV1,
    ) -> Result<(), String> {
        let original = self.prior_home_unwind_for(std::slice::from_ref(home))?;
        let mut original = original.iter();
        let old = original.next().ok_or_else(|| freeze("source-loop/cleanup-carrier-source"))?;
        if original.next().is_some() {
            return Err(freeze("source-loop/cleanup-carrier-source"));
        }
        let mut matches = unwind.iter_mut().filter(|operation| **operation == *old);
        let entry = matches.next().ok_or_else(|| freeze("source-loop/cleanup-carrier-source"))?;
        if matches.next().is_some() {
            return Err(freeze("source-loop/cleanup-carrier-source"));
        }
        *entry = end;
        Ok(())
    }

    pub(crate) fn begin_root_home_exit(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
    ) -> Result<Vec<RootHomeReleaseOriginV1>, String> {
        self.begin_root_home_exit_for_key_v1(owner, &site.clone().into())
    }

    pub(crate) fn begin_root_home_exit_for_key_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
    ) -> Result<Vec<RootHomeReleaseOriginV1>, String> {
        let mut exits = self.root_exits.borrow_mut();
        let progress = exits
            .get_mut(&(owner, exit.clone()))
            .ok_or_else(|| freeze("root-exit-not-prepared"))?;
        if !matches!(*progress, RootHomeExitProgress::Prepared(_)) {
            return Err(freeze("root-exit-not-prepared"));
        }
        let RootHomeExitProgress::Prepared(order) =
            std::mem::replace(&mut *progress, RootHomeExitProgress::Unprepared)
        else {
            unreachable!()
        };
        *progress = RootHomeExitProgress::Emitting(order);
        drop(exits);
        let mut exits = self.root_exits.borrow_mut();
        let Some(RootHomeExitProgress::Emitting(order)) = exits.get_mut(&(owner, exit.clone()))
        else {
            return Err(freeze("root-exit-not-emitting"));
        };
        self.prepend_root_argument_maps_v1(owner, exit, order)?;
        Ok(order.normal())
    }

    /// Borrow the same Plain FunctionExit graph; its normal/fault cleanup is
    /// still independently checked by the existing root final consumers.
    pub(in crate::mir) fn source_loop_return_bindings_v2(
        &self,
        product: &std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        source: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::SourceLoopReturnV1>,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let owner = source.terminal.owner();
        let terminal_matches = match (
            &source.terminal,
            self.terminal_relation_for_owner_at(owner, &source.site),
        ) {
            (TerminalRelationV1::Scalar(expected), Some(TerminalRelationV1::Scalar(original))) => {
                expected == original
            }
            (
                TerminalRelationV1::IntegerLiteral(expected),
                Some(TerminalRelationV1::IntegerLiteral(original)),
            ) => expected == original,
            (TerminalRelationV1::Value(expected), Some(TerminalRelationV1::Value(original))) => {
                expected == original
            }
            _ => false,
        };
        if self
            .retained_source_loop_recipe_v2(owner, product.source.source.site())?
            .is_none_or(|original| !std::rc::Rc::ptr_eq(original, product))
            || !product
                .schedule()
                .returns_v2()
                .any(|row| std::rc::Rc::ptr_eq(row, source))
            || !terminal_matches
            || self
                .completion_for_owner(owner)
                .and_then(|completion| completion.cleanup().root_flow())
                .and_then(|flow| flow.exit_row(&source.site))
                .and_then(Result::ok)
                != Some(&source.homes)
        {
            return Err(freeze("source-loop/frame-source"));
        }
        let rows = self.root_exits.borrow();
        let Some(RootHomeExitProgress::Emitted {
            order,
            bindings,
            entry: RootHomeExitEntry::Plain { .. },
            ..
        }) = rows.get(&(owner, source.site.clone().into()))
        else {
            return Err(freeze("source-loop/original-write"));
        };
        let mut bindings = bindings.clone();
        let literal = self.terminal_literal_producer_v1(owner, &source.site)?;
        // Null is already retained by the same prepared exit's source loan;
        // include that exact append in Loop accounting, without re-emission.
        for producer in literal
            .as_ref()
            .into_iter()
            .chain(order.null_return_binding())
        {
            if !bindings.contains(producer) {
                let entry_jump = bindings
                    .len()
                    .checked_sub(1)
                    .ok_or_else(|| freeze("source-loop/original-write"))?;
                bindings.insert(entry_jump, producer.clone());
            }
        }
        Ok(bindings)
    }

    pub(crate) fn record_root_home_exit(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
        origins: Vec<(RootHomeReleaseOriginV1, BasicBlockId, MirInstruction)>,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        // A Plain exit claims exactly the lifecycle local-call binding
        // groups this exit's `covered_calls` names — never the whole owner
        // pool, which sibling exits still need.
        let local_bindings = self.select_local_call_binding_groups(owner, site)?;
        self.record_root_home_exit_with_entry(
            owner,
            site,
            origins,
            bindings,
            RootHomeExitEntry::Plain { local_bindings },
        )
    }
}

#[path = "root_call_entry.rs"]
mod call_entry;
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) use call_entry::{CarrierHandoffV1, ExpressionContinuationPolicyV1};
#[path = "root_map_field_install.rs"]
mod map_field_install;
pub(crate) use map_field_install::{MapFieldInstallEmissionV1, PreparedMapFieldInstallV1};
#[path = "root_map_get_entry.rs"]
mod map_get_entry;
#[path = "root_map_key_read.rs"]
mod map_key_read;
pub(crate) use map_get_entry::{
    StoredMapGetLocalEmissionV1, StoredMapGetReadEmissionV1, StoredMapGetReturnEmissionV1,
};

pub(in crate::mir) use call_entry::EmittedDynamicInvocationCallProjectionV1;
pub(crate) use call_entry::PreparedStaticTerminalPacketV1;
pub(in crate::mir) use call_entry::{
    CallPacketSourceLoanV1, CallPacketSourceV1, EmittedLexicalCallProjectionV1,
    LexicalCallArgumentProjectionV1,
    PreparedLexicalCallProjectionV1,
    StoredReceiverFaultV1, StoredReceiverReadV1, TakenObjectArgumentOriginV1,
};

pub(in crate::mir) use call_entry::ExpressionPhysicalProjectionRefV1;
pub(crate) use call_entry::PreparedRootLexicalCallBindingGroupV1;
pub(crate) use call_entry::RootLifecyclePrefixBindingGroupV1;
pub(crate) use call_entry::{
    checked_expression_core_with_index_v1, checked_scalar_invoke_operation_v1,
    FrameFreeExpressionReadV1,
};
pub(in crate::mir) use call_entry::{
    validate_expression_acquisition_prefix_v1, validate_expression_acquisition_scope_v1,
    BranchDynamicAcquisitionV1, BranchDynamicPhiObservationV1, BranchReadPhiObservationV1, BranchScalarPhiObservationV1, BranchTextPhiObservationV1,
    EvaluatedExpressionValueV1, ExpressionCallArgumentSourceV1, ExpressionCallTransientPrefixV1,
    ExpressionReferenceReadV1,
};
pub(crate) use call_entry::{
    BindingRebindExpressionContractV1, EmittedFieldArrayAppendV1, EmittedOwnedArrayAppendV1,
    ExpressionEmissionV1, FieldAppendTextProjectionV1, InitializerExpressionContractV1,
    OwnedArrayAppendCandidateV1,
};

pub(in crate::mir) use call_entry::{
    borrowed_source_loop_phi_relations_v2, BoolConditionCursorV1, BoolConditionNodeProjectionV1,
    BoolConditionSealV1, BoolConditionValueProofV1, EmittedBoolConditionProjectionV1,
    SourceCleanupPlanV2, SourceLoopCleanupPlanV2, SourceLoopExitV2, SourceLoopPhysicalProofV2,
};

pub(crate) use call_entry::{CheckedFieldWriteGraphV1, EmittedBorrowedFieldWriteV1};
pub(in crate::mir) use call_entry::{
    EmittedFieldWriteRhsV1, FieldWriteRhsNodeV1, FieldWriteRhsProofV1, FieldWriteValueV1,
};
