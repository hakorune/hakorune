//! Existing owner-indexed root Home progress and physical emission validation.
//!
//! `RootHomeExitProgress` is the sole owner of the retained Home binding,
//! completion exit, object, and physical value until selected emission has
//! recorded and final validation has checked the release operation.

use super::*;
#[path = "root_home/validation.rs"]
mod validation;
use crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1;
#[path = "root_home_cleanup_order.rs"]
mod cleanup_order;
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
    order_displaced_home_v2, fault_indices_after_normal_step_v2,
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

impl From<InvokeOperation> for HomeCleanupActionV1 {
    fn from(operation: InvokeOperation) -> Self {
        Self::Invoke(operation)
    }
}

impl HomeCleanupActionV1 {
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

    /// Record the Header/Residence Text carriers an in-loop `return` still owes
    /// (older than the loop's own Homes, younger than its prior Homes).
    pub(crate) fn attach_loop_return_carrier_ends_v2(
        &self,
        owner: FunctionOwnerIdV1,
        site: &SourceStmtSiteV1,
        prior: Vec<BindingRefV1>,
        ends: Vec<(RootHomeReleaseSubjectV1, HomeCleanupActionV1)>,
    ) -> Result<(), String> {
        if ends.is_empty() {
            return Ok(());
        }
        let exit: RootHomeExitKeyV1 = site.clone().into();
        let origins = ends
            .into_iter()
            .map(|(subject, operation)| RootHomeReleaseOriginV1 {
                subject,
                exit: exit.clone(),
                operation,
            })
            .collect();
        if self
            .loop_return_text_ends
            .borrow_mut()
            .insert((owner, exit), (prior, origins))
            .is_some()
        {
            return Err(freeze("loop-return-text-ends/duplicate"));
        }
        Ok(())
    }

    pub(crate) fn record_loop_call_text_carrier_ends_v2(
        &self,
        call: OwnedExprSiteV1,
        prior_len: usize,
        ends: Vec<HomeCleanupActionV1>,
    ) -> Result<(), String> {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[loop-call-ends] record call={call:?} prior_len={prior_len} ends={ends:?}");
        }
        if ends.is_empty() {
            return Ok(());
        }
        if self
            .loop_call_text_ends
            .borrow_mut()
            .insert(call, (prior_len, ends))
            .is_some()
        {
            return Err(freeze("loop-call-text-ends/duplicate"));
        }
        Ok(())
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
        let mut insertions = Vec::new();
        for end in flow.branch_text_ends_at_v1(site) {
            let older = current.iter().filter(|home| end.older.contains(home)).cloned();
            let at = self.text_end_insertion_v1(unwind, older, "root-exit-origin-order")?;
            insertions.push((at, self.lexical_text_end_operation_v1(end)?));
        }
        // Insert oldest first so entries at one boundary run youngest first.
        for (at, operation) in insertions {
            unwind.insert(at, operation);
        }
        Ok(())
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
        unwind.splice(at..at, ends.iter().cloned());
        Ok(())
    }

    /// Project source-owned responsibilities; the optional override retains
    /// loop carrier cleanup, which is not an expression Home transfer.
    pub(crate) fn expression_home_unwind_at_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        current: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        override_unwind: Option<&[HomeCleanupActionV1]>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        if current
            .iter()
            .any(|home| !frame.prior_homes().contains(home))
        {
            return Err(freeze("borrowed-actual/source-identity"));
        }
        if let Some(original) = override_unwind {
            let mut projected = original.to_vec();
            for home in frame
                .prior_homes()
                .iter()
                .filter(|home| !current.contains(home))
            {
                for operation in self.prior_home_unwind_for(std::slice::from_ref(home))? {
                    let mut positions =
                        projected
                            .iter()
                            .enumerate()
                            .filter_map(|(index, candidate)| {
                                (candidate == &operation).then_some(index)
                            });
                    let position = positions
                        .next()
                        .ok_or_else(|| freeze("borrowed-actual/source-identity"))?;
                    if positions.next().is_some() {
                        return Err(freeze("borrowed-actual/source-identity"));
                    }
                    projected.remove(position);
                }
            }
            return Ok(projected);
        }
        let mut unwind = self.prior_home_unwind_for(current)?;
        use crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1 as Root;
        if let Root::CallArgument { call, .. } = frame.source().root() {
            let site = OwnedExprSiteV1::new(frame.source().owner(), call.site().clone());
            self.with_loop_call_text_ends_at_state_v1(
                &site,
                frame.prior_homes(),
                current,
                &mut unwind,
            )?;
        } else {
            self.with_lexical_text_ends_at_state_v1(
                frame.source().owner(),
                frame.source().root().statement().node(),
                current,
                &mut unwind,
            )?;
        }
        Ok(unwind)
    }

    /// Apply the recorded Text carrier Ends to the same return order that
    /// validators reconstruct from the original sources.
    pub(in crate::mir::normal_callable_semantic_package) fn adopt_return_text_ends_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &RootHomeExitKeyV1,
        order: &mut RootHomeCleanupOrderV1,
    ) -> Result<(), String> {
        let recorded = self.loop_return_text_ends.borrow();
        if let Some((prior, ends)) = recorded.get(&(owner, exit.clone())) {
            order.insert_text_carrier_ends(prior, ends)?;
        }
        let Some(completion) = self.completion_for_owner(owner) else {
            return Ok(());
        };
        let Some(flow) = completion.cleanup().root_flow() else {
            return Ok(());
        };
        let site = match exit.explicit_site() {
            Some(site) => site.node().clone(),
            None => match completion.implicit_body_end() {
                Some((body, _)) => body.root(),
                None => return Ok(()),
            },
        };
        for end in flow.branch_text_ends_at_v1(&site).iter().rev() {
            let prior: Vec<_> = end.older.iter().map(|home| home.binding()).collect();
            let origin = RootHomeReleaseOriginV1 {
                subject: RootHomeReleaseSubjectV1::TextCarrier(end.source.binding()),
                exit: exit.clone(),
                operation: self.lexical_text_end_operation_v1(end)?,
            };
            order.insert_text_carrier_ends(&prior, &[origin])?;
        }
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
    BranchReadPhiObservationV1, BranchScalarPhiObservationV1, BranchTextPhiObservationV1,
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
