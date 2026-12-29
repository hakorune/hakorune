//! Retain original exit obligations across the existing affine root progress.
//! Sequence membership uses exact source origins, never emitted MIR discovery.
#[path = "root_home/loop_carrier_order.rs"]
mod loop_carrier_order;

use crate::mir::resolved_control_flow::ProcessResultKindV1;
use crate::mir::resolved_semantics::BindingRefV1;
use super::{
    freeze, CallValidationContextV1, FunctionOwnerIdV1, HomeCleanupActionV1, HomeLookupError,
    RootHomeExitProgress,
    RootHomeReleaseOriginV1, SourceStmtSiteV1, TerminalRelationV1, TerminalReturnedSourceV1,
    ValueId,
};
use crate::mir::instruction::InvokeOperation;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1;
use crate::mir::{BasicBlockId, MirInstruction};

fn conflicting_home(earlier: &LiveHomeV1, current: &LiveHomeV1) -> bool {
    if earlier == current {
        return true;
    }
    let involves_move =
        matches!(earlier, LiveHomeV1::Moved { .. }) || matches!(current, LiveHomeV1::Moved { .. });
    involves_move
        && (earlier.binding() == current.binding()
            || current
                .stable_origin()
                .is_some_and(|origin| earlier.stable_origin() == Some(origin)))
}

/// What the value returned at an implicit body end means, as the caller's
/// root result rule defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyEndValueV1 {
    /// A declared body's implicit Unit: its producer is the Void constant.
    Unit,
    /// A value the root computed before the body end and keeps across cleanup.
    Retained,
    /// Unit, for a root whose source result cannot be a process result: the
    /// root Faults with this kind once cleanup is done.
    Unsupported(ProcessResultKindV1),
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct RootHomeCleanupOrderV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) original_frame:
        Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) body_end_value:
        Option<(
            std::rc::Rc<crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1>,
            (crate::mir::BasicBlockId, crate::mir::MirInstruction),
            BodyEndValueV1,
        )>,
    pub(super) installed_map_return: Option<super::map_field_install::InstalledMapReturnEmissionV1>,
    pub(super) null_return: Option<super::null_return::TerminalNullReturnProducerV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) scalar_return_read:
        Option<super::call_entry::ScalarBindingReadProofV1>,
    pub(super) return_expression: Option<
        Box<super::ExpressionEmissionV1<super::received_return::ReturnExpressionContractV1>>,
    >,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) return_read:
        Option<crate::mir::builder::ExactLexicalReadV1>,
    pub(super) text_return_hold: Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
    direct: Option<(
        super::super::super::completion_index::DirectRootCleanupSourceV1,
        Option<crate::mir::ValueId>,
    )>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) stored_map_get:
        Option<crate::mir::normal_callable_semantic_package::StoredMapGetReturnSourceLoanV1>,
    scalar: Option<(
        super::SourceStmtSiteV1,
        crate::mir::normal_callable_semantic_package::BorrowedScalarResultSourceLoanV1,
        Option<crate::mir::ValueId>,
    )>,
    full: Box<[RootHomeReleaseOriginV1]>,
    normal: Box<[usize]>,
    acquisition_fault: Box<[usize]>,
}
type HomeEndPlan = Vec<(
    LiveHomeV1,
    super::RootHomeReleaseSubjectV1,
    HomeCleanupActionV1,
)>;

/// An End expansion that could not be completed, kept before it is dropped:
/// every Home that cannot End and the plans of all the others, in caller
/// order. An explicit root exit reads it to name what a return would lose.
pub(in crate::mir::normal_callable_semantic_package) struct IncompleteHomeEndsV1 {
    pub(in crate::mir::normal_callable_semantic_package) unavailable: Vec<LiveHomeV1>,
    pub(in crate::mir::normal_callable_semantic_package) planned: HomeEndPlan,
}

/// Expand complete installed End plans in the original caller-supplied order.
/// No exit identity is invented for a Call Fault; unavailable never becomes
/// empty. The whole list is expanded, so the answer does not depend on order.
fn source_home_end_plans_v1(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    homes: &[LiveHomeV1],
    lookup_reason: fn(HomeLookupError) -> &'static str,
) -> Result<Result<HomeEndPlan, IncompleteHomeEndsV1>, String> {
    let mut result = Vec::new();
    let mut unavailable = Vec::new();
    for binding in homes {
        let plans = if let LiveHomeV1::LoopCarrier { binding, producer } = binding {
            ledger.loop_carrier_home_end_v2(*binding, producer)?.into_iter().collect()
        } else if let LiveHomeV1::TextBranch(source) = binding {
            vec![(
                super::RootHomeReleaseSubjectV1::TextCarrier(source.binding()),
                ledger.lexical_text_end_operation_v1(source)?,
            )]
        } else if let Some(plan) = ledger.lexical_dynamic_home_end_v1(binding)? {
            vec![(super::RootHomeReleaseSubjectV1::Binding(binding.binding()), plan)]
        } else if let LiveHomeV1::DynamicLoopAfter { product, binding } = binding {
            let (carrier, condition) = ledger.dynamic_loop_after_home_v2(product, *binding)?
                .ok_or_else(|| freeze("source-loop/dynamic-after-home"))?;
            vec![(
                super::RootHomeReleaseSubjectV1::Binding(*binding),
                HomeCleanupActionV1::dynamic_end(carrier, Some(condition)),
            )]
        } else if let Some((subject, end)) = ledger.installed_external_home_end_v1(binding) {
            vec![(super::RootHomeReleaseSubjectV1::Binding(subject), end.into())]
        } else if let Some(plans) = ledger.take_entry_home_end_plan_v1(binding)? {
            plans
                .into_iter()
                .map(|(subject, op)| (subject, op.into()))
                .collect()
        } else {
            let home = super::installed_source_home(rows, binding)
                .map_err(|error| freeze(lookup_reason(error)))?;
            if let super::LocalCommitV1::CallReceived(row) = home {
                if let Some(parents) = &row.field_support_parents {
                    for parent in parents.iter() {
                        if homes
                            .iter()
                            .filter(|home| home.binding() == *parent)
                            .count()
                            != 1
                            || homes.iter().position(|home| home.binding() == *parent)
                                <= homes.iter().position(|candidate| candidate == binding)
                        {
                            return Err(freeze("field-end/anchor-cleanup-order"));
                        }
                    }
                }
            }
            if !home.end_available() {
                unavailable.push(binding.clone());
                continue;
            }
            home.end_plan().into_vec()
        };
        for (subject, operation) in plans {
            let subject = match binding {
                LiveHomeV1::Text(acquisition) => {
                    super::RootHomeReleaseSubjectV1::Text(acquisition.clone())
                }
                LiveHomeV1::Stable(_) | LiveHomeV1::Acquired { .. }
                | LiveHomeV1::DynamicRebind(_) | LiveHomeV1::DynamicBranch(_)
                | LiveHomeV1::DynamicLoopAfter { .. } | LiveHomeV1::TextBranch(_)
                | LiveHomeV1::LoopCarrier { .. } => subject,
                LiveHomeV1::Moved { binding, .. } => match subject {
                    super::RootHomeReleaseSubjectV1::Binding(_) => {
                        super::RootHomeReleaseSubjectV1::Binding(*binding)
                    }
                    super::RootHomeReleaseSubjectV1::FieldResidence { field, .. } => {
                        super::RootHomeReleaseSubjectV1::FieldResidence {
                            binding: *binding,
                            field,
                        }
                    }
                    _ => return Err(freeze("moved-home/unexpected-end-subject")),
                },
            };
            result.push((binding.clone(), subject, operation));
        }
    }
    Ok(if unavailable.is_empty() {
        Ok(result)
    } else {
        Err(IncompleteHomeEndsV1 { unavailable, planned: result })
    })
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn splice_cleanup_indices_v2(
    indices: &mut Vec<usize>, at: usize, inserted: usize, include: bool,
) {
    let position = indices.partition_point(|index| *index < at);
    for index in &mut indices[position..] {
        *index += inserted;
    }
    if include {
        indices.splice(position..position, at..at + inserted);
    }
}

/// Select complete Home plans with the same subset, order and retained-anchor
/// policy for root exits and Loop ports. No synthetic exit identity is needed.
pub(in crate::mir::normal_callable_semantic_package) fn source_home_end_selection_v2(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    full_homes: &[LiveHomeV1],
    normal_homes: &[LiveHomeV1],
) -> Result<Option<(HomeEndPlan, Vec<usize>)>, String> {
    root_home_end_selection_v2(ledger, rows, full_homes, normal_homes).map(Result::ok)
}

fn root_home_end_selection_v2(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    full_homes: &[LiveHomeV1],
    normal_homes: &[LiveHomeV1],
) -> Result<Result<(HomeEndPlan, Vec<usize>), IncompleteHomeEndsV1>, String> {
    select_source_home_ends_v2(ledger, rows, full_homes, normal_homes, |error| match error {
        HomeLookupError::Missing => "root-home-not-installed",
        HomeLookupError::Duplicate => "duplicate-root-home",
    })
}

/// A prior-Home unwind uses the same complete End selection. Keep the
/// installed-Home lookup diagnostics of the prior-Home boundary.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn prior_home_end_operations_v2(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    homes: &[LiveHomeV1],
) -> Result<Option<Vec<HomeCleanupActionV1>>, String> {
    let selected = select_source_home_ends_v2(ledger, rows, homes, homes, |error| match error {
        HomeLookupError::Missing => "prior-home-not-installed",
        HomeLookupError::Duplicate => "duplicate-prior-home",
    })?;
    Ok(selected.ok().map(|(full, _)| full.into_iter().map(|(_, _, operation)| operation).collect()))
}

/// The displaced object's full End group is attempted on Normal. The
/// live replacement and other Homes are obligations of an End fault.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn source_replacement_end_selection_v2(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    previous: &LiveHomeV1,
    live: &[LiveHomeV1],
) -> Result<Option<(HomeEndPlan, Vec<usize>)>, String> {
    let old = std::slice::from_ref(previous);
    let Some((mut full, normal)) = source_home_end_selection_v2(ledger, rows, old, old)? else {
        return Ok(None);
    };
    let Some((residual, _)) = source_home_end_selection_v2(ledger, rows, live, &[])? else {
        return Ok(None);
    };
    full.extend(residual);
    Ok(Some((full, normal)))
}

fn select_source_home_ends_v2(
    ledger: &super::OrdinaryNewClaimLedgerV1,
    rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
    full_homes: &[LiveHomeV1],
    normal_homes: &[LiveHomeV1],
    lookup_reason: fn(HomeLookupError) -> &'static str,
) -> Result<Result<(HomeEndPlan, Vec<usize>), IncompleteHomeEndsV1>, String> {
    for (index, binding) in full_homes.iter().enumerate() {
        if full_homes[..index]
            .iter()
            .any(|earlier| conflicting_home(earlier, binding))
        {
            return Err(freeze("root-cleanup-order/duplicate-home"));
        }
    }
    let mut previous = None;
    for binding in normal_homes {
        let index = full_homes
            .iter()
            .position(|home| home == binding)
            .ok_or_else(|| freeze("root-cleanup-order/foreign-home"))?;
        if previous.is_some_and(|prior| prior >= index) {
            return Err(freeze("root-cleanup-order/home-order"));
        }
        previous = Some(index);
    }
    for row in rows.values() {
        if let super::LocalCommitV1::CallReceived(row) = row {
            if full_homes.iter().any(|home| home.binding() == row.binding)
                && !normal_homes
                    .iter()
                    .any(|home| home.binding() == row.binding)
                && row.field_support_parents.as_ref().is_some_and(|parents| {
                    parents
                        .iter()
                        .any(|parent| normal_homes.iter().any(|home| home.binding() == *parent))
                })
            {
                return Err(freeze("field-end/escaping-local-anchor"));
            }
        }
    }
    let full = match source_home_end_plans_v1(ledger, rows, full_homes, lookup_reason)? {
        Ok(full) => full,
        Err(incomplete) => return Ok(Err(incomplete)),
    };
    for (index, (_, subject, _)) in full.iter().enumerate() {
        if full[..index].iter().any(|(_, prior, _)| prior == subject) {
            return Err(freeze("root-cleanup-order/duplicate-subject"));
        }
    }
    let normal = full
        .iter()
        .enumerate()
        .filter_map(|(index, (binding, _, _))| normal_homes.contains(binding).then_some(index))
        .collect();
    Ok(Ok((full, normal)))
}

/// Fault keeps every obligation except Normal operations already attempted.
pub(crate) fn fault_indices_after_normal_step_v2(
    full_len: usize,
    normal: &[usize],
    step: usize,
) -> Result<Vec<usize>, String> {
    let attempted = normal
        .get(..=step)
        .ok_or_else(|| freeze("root-cleanup-order/normal-step"))?;
    Ok((0..full_len)
        .filter(|index| !attempted.contains(index))
        .collect())
}

/// The End comes from the resolved binding's previous acquisition. Its SSA
/// value identifies that generation in the projected order. The action at
/// that slot must also have the expected kind and ownership guard.
pub(crate) fn select_replacement_end_v2(
    full: &[HomeCleanupActionV1],
    normal: &mut Vec<usize>,
    old: &HomeCleanupActionV1,
) -> Result<(), String> {
    let index = replacement_end_index_v2(full, old)?;
    if normal.last().is_some_and(|last| *last >= index) {
        return Err(freeze("rebind-expression/old-home-order"));
    }
    normal.push(index);
    Ok(())
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit)
fn replacement_end_index_v2(
    full: &[HomeCleanupActionV1], old: &HomeCleanupActionV1,
) -> Result<usize, String> {
    let value = end_acquisition_v1(old)
        .ok_or_else(|| freeze("rebind-expression/old-home-missing"))?;
    let mut entries = full.iter().enumerate()
        .filter(|(_, action)| end_acquisition_v1(action) == Some(value));
    let (index, action) = entries.next()
        .ok_or_else(|| freeze("rebind-expression/old-home-missing"))?;
    if action != old || entries.next().is_some() {
        return Err(freeze("rebind-expression/old-home-duplicate"));
    }
    Ok(index)
}

fn end_acquisition_v1(action: &HomeCleanupActionV1) -> Option<ValueId> {
    use crate::mir::instruction::StringInvokeOperation as StringOp;
    match action {
        HomeCleanupActionV1::Invoke(InvokeOperation::String(
            StringOp::End { value } | StringOp::EndIfOwned { value },
        ))
        | HomeCleanupActionV1::Invoke(InvokeOperation::DynamicCarrierEnd { carrier: value })
        | HomeCleanupActionV1::GuardedInvoke {
            operation: InvokeOperation::DynamicCarrierEnd { carrier: value }, ..
        } => Some(*value),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(crate) enum CarrierHandoffV1 {
    Pending,
    Rebind,
}

impl CarrierHandoffV1 {
    /// A pending result is still the newest temporary. A rebind has a
    /// replacement to cancel after the remaining temporaries on Fault.
    pub(crate) fn place_fault_end(
        self, value: ValueId, full: &mut Vec<HomeCleanupActionV1>, normal: &mut Vec<usize>,
    ) {
        let index = match self {
            Self::Pending => {
                splice_cleanup_indices_v2(normal, 0, 1, false);
                0
            }
            Self::Rebind => normal.len(),
        };
        full.insert(index, HomeCleanupActionV1::dynamic_end(value, None));
    }
}

impl RootHomeCleanupOrderV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn text_return_hold_binding(
        &self,
    ) -> Option<&(crate::mir::BasicBlockId, crate::mir::MirInstruction)> {
        self.text_return_hold.as_ref()
    }

    /// Expand original full exit Homes once; Normal selects whole Home plans.
    pub(super) fn from_home_end_plans(
        ledger: &super::OrdinaryNewClaimLedgerV1,
        rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
        exit: &super::SourceStmtSiteV1,
        full_homes: &[LiveHomeV1],
        normal_homes: &[LiveHomeV1],
    ) -> Result<Option<Self>, String> {
        Self::from_home_end_plans_for_exit(
            ledger,
            rows,
            &RootHomeExitKeyV1::Explicit(exit.clone()),
            full_homes,
            normal_homes,
        )
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn from_home_end_plans_for_exit(
        ledger: &super::OrdinaryNewClaimLedgerV1,
        rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
        exit: &RootHomeExitKeyV1,
        full_homes: &[LiveHomeV1],
        normal_homes: &[LiveHomeV1],
    ) -> Result<Option<Self>, String> {
        Self::from_home_end_plans_or_incomplete(ledger, rows, exit, full_homes, normal_homes)
            .map(Result::ok)
    }

    /// The same expansion for an explicit root exit, which keeps what could
    /// not End so its refusal can name the Homes and the shares it would drop.
    pub(super) fn from_explicit_exit_plans(
        ledger: &super::OrdinaryNewClaimLedgerV1,
        rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
        exit: &super::SourceStmtSiteV1,
        full_homes: &[LiveHomeV1],
        normal_homes: &[LiveHomeV1],
    ) -> Result<Result<Self, IncompleteHomeEndsV1>, String> {
        let exit = RootHomeExitKeyV1::Explicit(exit.clone());
        Self::from_home_end_plans_or_incomplete(ledger, rows, &exit, full_homes, normal_homes)
    }

    fn from_home_end_plans_or_incomplete(
        ledger: &super::OrdinaryNewClaimLedgerV1,
        rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
        exit: &RootHomeExitKeyV1,
        full_homes: &[LiveHomeV1],
        normal_homes: &[LiveHomeV1],
    ) -> Result<Result<Self, IncompleteHomeEndsV1>, String> {
        let mut full = Vec::new();
        let mut normal = Vec::new();
        let (plans, selected) = match root_home_end_selection_v2(ledger, rows, full_homes, normal_homes)? {
            Ok(selection) => selection,
            Err(incomplete) => return Ok(Err(incomplete)),
        };
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[root-home] plans exit={exit:?} {:?}",
                plans
                    .iter()
                    .map(|(home, _, operation)| (home.binding(), operation))
                    .collect::<Vec<_>>()
            );
        }
        for (index, (_, subject, operation)) in plans.into_iter().enumerate() {
            let origin = RootHomeReleaseOriginV1 {
                subject,
                exit: exit.clone(),
                operation,
            };
            if selected.contains(&index) {
                normal.push(origin.clone());
            }
            full.push(origin);
        }
        Self::from_sequences(full.clone(), &normal, &full).map(Ok)
    }

    fn from_sequences(
        full: Vec<RootHomeReleaseOriginV1>,
        normal: &[RootHomeReleaseOriginV1],
        acquisition_fault: &[RootHomeReleaseOriginV1],
    ) -> Result<Self, String> {
        for (index, origin) in full.iter().enumerate() {
            if full[..index]
                .iter()
                .any(|prior| prior.subject() == origin.subject())
            {
                return Err(freeze("root-cleanup-order/duplicate-subject"));
            }
            if full
                .first()
                .is_some_and(|first| first.exit() != origin.exit())
            {
                return Err(freeze("root-cleanup-order/foreign-exit"));
            }
        }
        let indices = |sequence: &[RootHomeReleaseOriginV1]| {
            let mut result = Vec::with_capacity(sequence.len());
            for origin in sequence {
                let index = full
                    .iter()
                    .position(|original| original == origin)
                    .ok_or_else(|| freeze("root-cleanup-order/foreign-origin"))?;
                if result.last().is_some_and(|prior| *prior >= index) {
                    return Err(freeze("root-cleanup-order/sequence-order"));
                }
                result.push(index);
            }
            Ok::<_, String>(result.into_boxed_slice())
        };
        let normal = indices(normal)?;
        let acquisition_fault = indices(acquisition_fault)?;
        Ok(Self {
            direct: None,
            scalar: None,
            stored_map_get: None,
            installed_map_return: None,
            null_return: None,
            return_expression: None,
            scalar_return_read: None,
            return_read: None,
            text_return_hold: None,
            body_end_value: None,
            original_frame: None,
            full: full.into_boxed_slice(),
            normal,
            acquisition_fault,
        })
    }

    pub(in crate::mir) fn result_cancellation_v1(
        &self,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        super::RootHomeFaultSequencesV1::result_cancellation_from_sources_v1(
            &self.full,
            &self.acquisition_fault,
        )
    }

    pub(super) fn prepend_argument_maps(
        &mut self,
        prefix: Vec<RootHomeReleaseOriginV1>,
    ) -> Result<(), String> {
        if self
            .direct
            .as_ref()
            .is_some_and(|(_, value)| value.is_some())
            || self
                .scalar
                .as_ref()
                .is_some_and(|(_, _, value)| value.is_some())
        {
            return Err(freeze("direct-result-arguments-after-bind"));
        }
        let mut full = prefix.clone();
        full.extend_from_slice(&self.full);
        let mut normal = prefix.clone();
        normal.extend(self.normal());
        let mut acquisition_fault = prefix;
        acquisition_fault.extend(self.acquisition_fault());
        self.replace_sequences(full, &normal, &acquisition_fault)
    }

    /// Younger than the loop's prior Homes, older than its own: the carrier
    /// Ends sit just before the first prior-Home obligation (or last).
    pub(super) fn validate_fault_only_result(
        &self,
        expected: &[RootHomeReleaseOriginV1],
    ) -> Result<(), String> {
        if expected.is_empty()
            || !self.full.starts_with(expected)
            || self
                .normal()
                .iter()
                .chain(self.acquisition_fault().iter())
                .any(|origin| {
                    expected
                        .iter()
                        .any(|pending| pending.subject() == origin.subject())
                })
        {
            return Err(freeze("result-cleanup/order-drift"));
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn borrowed_expression_fault_v1(
        &self,
    ) -> Option<(BasicBlockId, &[(BasicBlockId, MirInstruction)])> {
        self.return_expression
            .as_ref()
            .and_then(|row| row.borrowed_root_boundary_v1())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn normal(
        &self,
    ) -> Vec<RootHomeReleaseOriginV1> {
        self.normal
            .iter()
            .map(|index| self.full[*index].clone())
            .collect()
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn full(
        &self,
    ) -> &[RootHomeReleaseOriginV1] {
        &self.full
    }

    pub(super) fn acquisition_fault_indices(&self) -> &[usize] {
        &self.acquisition_fault
    }

    pub(super) fn fault_indices_after_normal_step(
        &self,
        step: usize,
    ) -> Result<Vec<usize>, String> {
        fault_indices_after_normal_step_v2(self.full.len(), &self.normal, step)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn acquisition_fault(
        &self,
    ) -> Vec<RootHomeReleaseOriginV1> {
        self.acquisition_fault
            .iter()
            .map(|index| self.full[*index].clone())
            .collect()
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn fault_after_normal_step(
        &self,
        step: usize,
    ) -> Result<Vec<RootHomeReleaseOriginV1>, String> {
        Ok(self
            .fault_indices_after_normal_step(step)?
            .into_iter()
            .map(|index| self.full[index].clone())
            .collect())
    }
}

#[cfg(test)]
#[path = "root_home_cleanup_order_tests.rs"]
mod tests;

#[path = "root_home_direct_result.rs"]
mod direct_result;

impl super::RootHomeFaultSequencesV1 {
    /// The result is acquired only on Call Normal. Its source-issued prefix
    /// precedes the unchanged acquisition-Fault Home suffix on cleanup Fault.
    pub(in crate::mir) fn result_cancellation_v1(
        &self,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        Self::result_cancellation_from_sources_v1(&self.full, &self.acquisition)
    }
    pub(super) fn result_cancellation_from_sources_v1(
        full: &[RootHomeReleaseOriginV1],
        acquisition: &[usize],
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        let split = full
            .len()
            .checked_sub(acquisition.len())
            .ok_or_else(|| freeze("root-fault-sequence-shape"))?;
        if acquisition.iter().copied().ne(split..full.len())
            || full[..split].iter().any(|origin| {
                !matches!(
                    origin.subject(),
                    super::RootHomeReleaseSubjectV1::DirectResult { .. }
                        | super::RootHomeReleaseSubjectV1::DirectResultField { .. }
                )
            })
        {
            return Err(freeze("root-fault-sequence-shape"));
        }
        Ok(full[..split]
            .iter()
            .map(|origin| origin.operation().clone())
            .collect())
    }
}

// Entry values are the same once-recorded parameter correspondence used by
// reads. Only the original take declaration grants this Home and complete End.
impl super::OrdinaryNewClaimLedgerV1 {
    /// A Loop's existing carrier transport borrows the boundary between the
    /// live entry prefix and the Homes acquired in the body.
    pub(super) fn loop_entry_cleanup_boundary_v1(
        &self,
        unwind: &[HomeCleanupActionV1],
        current: &[LiveHomeV1],
        entry: &[LiveHomeV1],
        reason: &str,
    ) -> Result<usize, String> {
        if !current.starts_with(entry) {
            return Err(freeze(reason));
        }
        let newest_first: Vec<_> = current.iter().rev().cloned().collect();
        let rows = self.local_commits.borrow();
        let (plans, _) = source_home_end_selection_v2(self, &rows, &newest_first, &newest_first)?
            .ok_or_else(|| freeze(reason))?;
        let suffix: Vec<_> = plans.into_iter()
            .filter(|(home, _, _)| entry.contains(home))
            .map(|(_, _, action)| action)
            .collect();
        unwind.strip_suffix(&suffix[..])
            .map(|prefix| prefix.len())
            .ok_or_else(|| freeze(reason))
    }

    fn loop_carrier_home_end_v2(
        &self,
        binding: BindingRefV1,
        producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1,
    ) -> Result<Option<(super::RootHomeReleaseSubjectV1, HomeCleanupActionV1)>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::{
            SourceLoopDynamicProducerV1 as Dynamic, SourceLoopTextProducerV1 as Text,
            SourceLoopValueProducerV1 as Producer,
        };
        use super::RootHomeReleaseSubjectV1 as Subject;
        let text_end = |value| (Subject::TextCarrier(binding), InvokeOperation::String(
            crate::mir::instruction::StringInvokeOperation::EndIfOwned { value }
        ).into());
        Ok(match producer {
            Producer::Text(Text::Header(basis)) if basis.binding() == binding =>
                Some(text_end(self.source_loop_header_home_v2(basis)?.0)),
            Producer::Text(Text::After { product, binding: source }) if *source == binding => {
                let roles = self.loop_cond_after_roles.borrow();
                let role = roles.get(&(binding.owner(), product.source.source.site().clone()))
                    .ok_or_else(|| freeze("source-loop/after-home-missing"))?;
                let proof = role.source_proof_v2();
                if !std::rc::Rc::ptr_eq(proof.product(), product) {
                    return Err(freeze("source-loop/after-home-drift"));
                }
                let phi = proof.points().text_phi_v2(binding, proof.after())?;
                Some(text_end(phi.1.dst_value().ok_or_else(|| freeze("source-loop/after-home-value"))?))
            }
            Producer::Dynamic(Dynamic::Header(basis)) if basis.binding() == binding => {
                let (value, flag) = self.source_loop_header_home_v2(basis)?;
                flag.map(|flag| (Subject::Binding(binding), HomeCleanupActionV1::dynamic_end(value, Some(flag))))
            }
            _ => return Err(freeze("source-loop/invalid-carrier-home")),
        })
    }

    fn dynamic_loop_after_home_v2(
        &self,
        product: &std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        binding: crate::mir::resolved_semantics::BindingRefV1,
    ) -> Result<Option<(ValueId, ValueId)>, String> {
        let roles = self.loop_cond_after_roles.borrow();
        let Some(role) = roles.get(&(binding.owner(), product.source.source.site().clone())) else {
            return Ok(None);
        };
        let proof = role.source_proof_v2();
        if !std::rc::Rc::ptr_eq(proof.product(), product) {
            return Err(freeze("source-loop/dynamic-after-home"));
        }
        proof.points().dynamic_carrier_after_v2(binding).map(Some)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn source_home_installed_v1(
        &self,
        rows: &std::collections::BTreeMap<super::OwnedExprSiteV1, super::LocalCommitV1>,
        home: &LiveHomeV1,
    ) -> Result<bool, String> {
        if let LiveHomeV1::LoopCarrier { binding, producer } = home {
            return self.loop_carrier_home_end_v2(*binding, producer).map(|_| true);
        }
        if let LiveHomeV1::TextBranch(source) = home {
            return self.lexical_text_end_operation_v1(source).map(|_| true);
        }
        if matches!(home, LiveHomeV1::DynamicRebind(_) | LiveHomeV1::DynamicBranch(_)) {
            return Ok(self.lexical_dynamic_home_end_v1(home)?.is_some());
        }
        if let LiveHomeV1::DynamicLoopAfter { product, binding } = home {
            return Ok(self.dynamic_loop_after_home_v2(product, *binding)?.is_some());
        }
        if self.installed_external_home_end_v1(home).is_some() {
            return Ok(true);
        }
        match self.take_entry_home_end_plan_v1(home)? {
            Some(_) => Ok(true),
            None => Ok(super::installed_source_home(rows, home).is_ok()),
        }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn take_entry_home_end_plan_v1(
        &self,
        home: &LiveHomeV1,
    ) -> Result<Option<Vec<(super::RootHomeReleaseSubjectV1, InvokeOperation)>>, String> {
        let Some(binding) = home.stable_origin() else {
            return Ok(None);
        };
        let catalog = self.original_parameter_contracts.as_ref();
        let mut declarations = catalog.for_owner(binding.owner());
        let Some(declaration) = declarations.next() else {
            return Ok(None);
        };
        if declarations.next().is_some() {
            return Err(freeze("borrowed-entry/original-contract-duplicate"));
        }
        let mut parameters = declaration
            .parameters
            .iter()
            .filter(|row| row.binding == binding);
        let Some(parameter) = parameters.next() else {
            return Ok(None);
        };
        if parameters.next().is_some() {
            return Err(freeze("borrowed-entry/actuals-identity"));
        }
        if parameter.demand != crate::mir::resolved_semantics::HomeDemandV1::Home {
            return Ok(None);
        }
        let crate::mir::callable_parameter_contract::CallableParameterContractKindV1::DeclaredObject(class) = &parameter.kind
            else { return Err(freeze("root-home-not-installed")); };
        let values = self.borrowed_ordinary_entry_values_v1(binding.owner())?;
        let mut actuals = values
            .iter()
            .filter(|(ordinal, actual, _)| *ordinal == parameter.ordinal && *actual == binding);
        let Some((_, _, value)) = actuals.next() else {
            return Err(freeze("borrowed-entry/entry-values-missing"));
        };
        if actuals.next().is_some() {
            return Err(freeze("borrowed-entry/actuals-identity"));
        }
        let entry = self.finalized_borrowed_ordinary_entry_source_v1(binding.owner())?;
        let view = entry
            .formal_object_view(binding)?
            .ok_or_else(|| freeze("root-home-not-installed"))?;
        if !view.is_declared()
            || view.class() != class.as_ref()
            || !view.destruction_disposition().has_no_hook()
        {
            return Err(freeze("root-home-not-installed"));
        }
        let children = match self.owned_field_children_for(view.object()) {
            Some(Some(children)) => children,
            None if !view.destruction_disposition().requires_field_end() => &[],
            _ => return Err(freeze("root-home-not-installed")),
        };
        Ok(Some(
            super::super::super::object_end::operations_v1(view.object(), false, children, *value)
                .map(|(field, operation)| {
                    (
                        match field {
                            Some(field) => {
                                super::RootHomeReleaseSubjectV1::FieldResidence { binding, field }
                            }
                            None => super::RootHomeReleaseSubjectV1::Binding(binding),
                        },
                        operation,
                    )
                })
                .collect(),
        ))
    }
}

impl super::OrdinaryNewClaimLedgerV1 {
    pub(crate) fn check_declared_return_value_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &SourceStmtSiteV1,
        value: ValueId,
    ) -> Result<(), String> {
        let rows = self.root_exits.borrow();
        let Some(RootHomeExitProgress::Prepared(order)) = rows.get(&(owner, exit.clone().into()))
        else {
            return Err(freeze("root-exit-record-without-prepare"));
        };
        if order
            .return_read
            .as_ref()
            .is_some_and(|read| read.binding_observation_v2().binding_value().1 != value)
        {
            return Err(freeze("borrowed-return/source-kind"));
        }
        Ok(())
    }

    /// Keep the actual one-shot terminal read in the existing exit owner.
    /// Nonterminal reads and legacy returns retain their original lowering.
    pub(crate) fn emit_return_read_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &crate::mir::resolved_semantics::SourceNodeSiteV1,
        emit: impl FnOnce() -> Result<crate::mir::builder::ExactLexicalReadV1, String>,
    ) -> Result<Option<ValueId>, String> {
        use crate::mir::resolved_semantics::{SourceNodeSiteV1, SourcePathSegmentV1};
        let Some((SourcePathSegmentV1::Value, parent)) = site.segments().split_last() else {
            return Ok(None);
        };
        let exit = SourceStmtSiteV1::from_node(SourceNodeSiteV1::from_segments(parent.to_vec()));
        let terminal = self.terminal_relation_for_owner_at(owner, &exit);
        let declared = match terminal {
            Some(TerminalRelationV1::Value(terminal)) => {
                let TerminalReturnedSourceV1::BorrowedNullableLocal(source) = terminal.returned()
                else {
                    return Ok(None);
                };
                let Some(view) = source.read_v1() else {
                    return Ok(None);
                };
                if terminal.value_site().node() != site
                    || view.read().site().node() != site
                    || self.checked_borrowed_nullable_return_source_v1(owner, &exit)?
                        != Some(source.as_ref())
                {
                    return Err(freeze("borrowed-return/source-kind"));
                }
                Some(view)
            }
            Some(TerminalRelationV1::Scalar(terminal)) if terminal.evaluation().is_none() => {
                let Some(read) = terminal.original_read_v1() else {
                    return Ok(None);
                };
                if terminal.value_site().node() != site || read.read().node() != site
                    || read.binding().owner() != owner || read.kind() != crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer {
                    return Err(freeze("expression/scalar-binding-observation"));
                }
                None
            }
            _ => return Ok(None),
        };
        {
            let rows = self.root_exits.borrow();
            if !matches!(rows.get(&(owner, exit.clone().into())),
                Some(RootHomeExitProgress::Prepared(order)) if order.return_read.is_none())
            {
                return Err(freeze("root-exit-record-without-emission"));
            }
        }
        let read = emit()?;
        let value = match declared {
            Some(view) => {
                CallValidationContextV1::Lowering(self)
                    .declared_result_read_v1(view, &read)?
                    .0
            }
            None => {
                let Some(TerminalRelationV1::Scalar(terminal)) = terminal else {
                    unreachable!()
                };
                let source = terminal.original_read_v1().unwrap();
                read.value_for(owner, site, source.binding())
                    .map_err(|error| error.to_string())?
            }
        };
        let mut rows = self.root_exits.borrow_mut();
        let Some(RootHomeExitProgress::Prepared(order)) = rows.get_mut(&(owner, exit.into()))
        else {
            return Err(freeze("root-exit-record-without-emission"));
        };
        if order.return_read.is_some() {
            return Err(freeze("expression/scalar-binding-observation"));
        }
        order.return_read = Some(read);
        Ok(Some(value))
    }
}

#[cfg(test)]
mod test_fixtures {
    use super::*;

    impl RootHomeCleanupOrderV1 {
        pub(in crate::mir::normal_callable_semantic_package) fn ordinary(
            full: Vec<RootHomeReleaseOriginV1>,
        ) -> Result<Self, String> {
            Self::from_sequences(full.clone(), &full, &full)
        }
    }
}
