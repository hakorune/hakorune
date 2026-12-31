//! Bounded physical comparison of the existing recorded Home cleanup bindings.
//! This owns no source obligations and never searches MIR for a replacement
//! release. Only a recorded Jump to a deleted, sole-predecessor node may fold.

use super::{freeze, BasicBlockId, MirFunction, MirInstruction, OrdinaryNewClaimLedgerV1, PhysicalValidationState};
use super::physical_boundary::FinishedBindings;
use super::root_home::HomeCleanupActionV1;
use crate::mir::builder::BodyFaultExit;
use std::cell::RefCell;
use std::rc::Rc;
use crate::mir::instruction::InvokeOperation;
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
use super::root_home::{RootHomeCleanupOrderV1, RootHomeExitEntry};
use crate::mir::{EdgeArgs, ValueId};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::{discriminant, Discriminant};

type Bindings = [(BasicBlockId, MirInstruction)];
type Incoming = BTreeMap<(BasicBlockId, usize), (Discriminant<MirInstruction>, Option<EdgeArgs>)>;
pub(super) type FaultEdge = (BasicBlockId, usize, BasicBlockId);

#[path = "root_call_cleanup_graph.rs"]
pub(super) mod call;

#[path = "root_cleanup_order_paths.rs"]
pub(super) mod ordered_paths;

#[path = "root_cleanup_order_structure.rs"]
pub(super) mod ordered_structure;

/// What a Fault edge owes, in execution order. The entries before `settled_from` belong to
/// the one source operation that acquired them: no other Fault edge may enter their stages.
/// The check side takes its expectation only in this form.
#[derive(Clone, Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct FaultOrderV1 {
    actions: Vec<HomeCleanupActionV1>,
    settled_from: usize,
}

impl FaultOrderV1 {
    /// Source locals only.
    pub(in crate::mir::normal_callable_semantic_package) fn locals(actions: Vec<HomeCleanupActionV1>) -> Self {
        Self { actions, settled_from: 0 }
    }

    /// `head` is private to the operation and `rest` follows it. A `moving` value keeps
    /// every entry up to the last one that reads it private too.
    pub(in crate::mir::normal_callable_semantic_package) fn owned(
        head: impl IntoIterator<Item = HomeCleanupActionV1>, rest: &Self, moving: &[ValueId],
    ) -> Self {
        let mut actions: Vec<_> = head.into_iter().collect();
        let private = actions.len() + rest.settled_from;
        actions.extend_from_slice(&rest.actions);
        let settled_from = HomeCleanupActionV1::settled_suffix(&actions, private, moving);
        Self { actions, settled_from }
    }

    pub(in crate::mir::normal_callable_semantic_package) fn actions(&self) -> &[HomeCleanupActionV1] {
        &self.actions
    }

    /// The entries at the ascending `indices`, each private where it was before.
    pub(in crate::mir::normal_callable_semantic_package) fn selecting(&self, indices: &[usize]) -> Self {
        Self {
            actions: indices.iter().map(|&index| self.actions[index].clone()).collect(),
            settled_from: indices.partition_point(|&index| index < self.settled_from),
        }
    }
}

/// A body exit expectation and, when the caller owns an immutable
/// validation scope, its already source-checked physical suffixes.
#[derive(Clone, Default)]
pub(in crate::mir) struct BodyFaultPath<'a> {
    pub(in crate::mir) exit: BodyFaultExit,
    scope: Option<&'a MirFunction>,
    proofs: Rc<RefCell<FaultPaths>>,
    inlet: Option<BasicBlockId>,
    private_group: Option<BasicBlockId>,
    localized_prefix: Rc<BTreeSet<(BasicBlockId, usize)>>,
}
impl From<BodyFaultExit> for BodyFaultPath<'_> {
    fn from(exit: BodyFaultExit) -> Self {
        Self { exit, ..Self::default() }
    }
}

impl BodyFaultPath<'_> {
    pub(in crate::mir::normal_callable_semantic_package) fn validate_inlet_v1(
        function: &MirFunction, origin: BasicBlockId, landing: BasicBlockId, frame: ValueId,
        expected: &FaultOrderV1, path: &Self,
    ) -> Result<(), String> {
        ordered_paths::pending_operations(function, landing, expected, Some(frame), &path.from_invoke(origin)).map(drop)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn validate_recorded_invoke(
        &self, function: &MirFunction, projection: Option<&FinishedBindings>,
        original: &(BasicBlockId, MirInstruction), expected: &FaultOrderV1,
    ) -> Result<(), String> {
        let (origin, row) = match projection {
            Some(projection) => projection.required_recorded_binding(original, "ordered-path/ingress")?,
            None => original.clone(),
        };
        if function.blocks.get(&origin).and_then(|block| block.terminator.as_ref()) != Some(&row) {
            return Err(fault("ordered-path/ingress"));
        }
        let MirInstruction::Invoke { fault_frame, fault_landing, .. } = row else {
            return Err(fault("ordered-path/ingress"));
        };
        Self::validate_inlet_v1(function, origin, fault_landing, fault_frame, expected, self)
    }

    pub(super) fn proofs(&self) -> &RefCell<FaultPaths> {
        &self.proofs
    }

    #[cfg(test)]
    pub(super) fn check_incoming(&self, geometry: &FunctionVerificationGeometry<'_>) -> Result<(), String> {
        self.proofs().borrow().check_incoming(geometry)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn stopped_blocks(
        &self,
        function: &MirFunction,
        stopped: &[FaultEdge],
    ) -> Result<BTreeSet<BasicBlockId>, String> {
        let proofs = self.proofs().borrow();
        proofs.require_entries(function, stopped)?;
        Ok(proofs.entry_blocks(function, stopped.iter().map(|edge| edge.2)))
    }

    pub(super) fn check_fault_binding(
        &self,
        function: &MirFunction,
        blocks: &BTreeSet<BasicBlockId>,
        (id, row): &(BasicBlockId, MirInstruction),
    ) -> bool {
        if !blocks.contains(id) { return false; }
        let Some(block) = function.blocks.get(id) else { return false; };
        if block.terminator.as_ref() == Some(row) {
            return true;
        }
        let proofs = self.proofs().borrow();
        block.instructions.iter().enumerate().any(|(index, actual)| {
            actual == row && (proofs.contains_effect(*id, index)
                || matches!(row, MirInstruction::ArrayResidenceRelease { .. })
                    && self.exit.outer.as_ref() == Some(row))
        })
    }

    pub(super) fn with_localized_prefix(mut self, positions: BTreeSet<(BasicBlockId, usize)>) -> Self {
        self.localized_prefix = Rc::new(positions);
        self
    }

    pub(in crate::mir::normal_callable_semantic_package) fn with_private_group(mut self, group: Option<BasicBlockId>) -> Self {
        self.private_group = group;
        self
    }

    pub(super) fn from_invoke(&self, origin: BasicBlockId) -> Self {
        Self { inlet: Some(origin), ..self.clone() }
    }
}

impl<'a> BodyFaultPath<'a> {
    pub(in crate::mir::normal_callable_semantic_package) fn projected(
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &'a MirFunction,
        owner: FunctionOwnerIdV1,
        projection: Option<&'a FinishedBindings>,
    ) -> Result<BodyFaultPath<'a>, String> {
        let exit = ledger.body_fault_exit(owner, |original| match projection {
            Some(projection) => projection.destination(original.0)
                .ok_or_else(|| fault("ordered-path/missing-projection")),
            None => Ok(original.0),
        })?;
        let state = PhysicalValidationState::current(ledger, function, projection);
        Ok(BodyFaultPath {
            exit,
            scope: state.as_ref().map(|_| function),
            proofs: state.map_or_else(Rc::default, |state| Rc::clone(&state.fault_paths)),
            ..Default::default()
        })
    }
}

pub(super) fn validate_integer_comparison_fault(
    ledger: &OrdinaryNewClaimLedgerV1,
    function: &MirFunction,
    projection: Option<&FinishedBindings>,
    comparison: &crate::mir::function::integer_comparison_record::ComparisonBinding,
) -> Result<(), String> {
    let owner = comparison.source.site().owner();
    let refuse = || super::freeze("borrowed-integer/source-or-cleanup");
    let prefix = ledger.completion_source_for_owner_v1(owner)
        .and_then(|completion| completion.cleanup().root_flow())
        .and_then(|flow| flow.comparison_prefix(comparison.source.site()))
        .filter(|prefix| prefix.source == comparison.source)
        .ok_or_else(refuse)?;
    let mut invokes = comparison.support.iter().filter(|(_, row)| matches!(row,
        MirInstruction::Invoke { operation: InvokeOperation::DynamicBorrowedInteger { tagged }, .. }
        if *tagged == comparison.tagged));
    let original = invokes.next().ok_or_else(refuse)?;
    if invokes.next().is_some() { return Err(refuse()); }
    let (origin, MirInstruction::Invoke { fault_frame, fault_landing, .. }) =
        FinishedBindings::required_or_original(projection, original, refuse)?
    else { return Err(refuse()); };
    let expected = FaultOrderV1::locals(ledger.prior_home_unwind_for(&prefix.homes)?);
    let path = BodyFaultPath::projected(ledger, function, owner, projection)?;
    BodyFaultPath::validate_inlet_v1(function, origin, fault_landing, fault_frame, &expected, &path)
}

pub(super) fn complete_fault_inlet_checks(
    ledger: &OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1, function: &MirFunction,
    projection: Option<&FinishedBindings>,
    scope: &super::physical_validation_scope::PhysicalValidationGuard<'_>,
) -> Result<(), String> {
    let path = BodyFaultPath::projected(ledger, function, owner, projection)?;
    super::root_home::visit_original_keys_count_reads(ledger, owner, |invoke| {
        path.validate_recorded_invoke(function, projection, invoke, &FaultOrderV1::locals(Vec::new()))
    })?;
    for comparison in &function.metadata.borrowed_integer_comparisons {
        validate_integer_comparison_fault(
            ledger, function, projection, comparison,
        )?;
    }
    // The source names every checked comparison; a missing row is not an exemption.
    let flow = ledger.completion_source_for_owner_v1(owner)
        .filter(|_| ledger.has_borrowed_ordinary_entry_v1(owner))
        .and_then(|completion| completion.cleanup().root_flow());
    if flow.is_some_and(|flow| flow.comparison_prefixes_v1().any(|prefix| !function.metadata
        .borrowed_integer_comparisons.iter().any(|row| row.source == prefix.source)))
    {
        return Err(super::freeze("borrowed-integer/source-or-cleanup"));
    }
    scope.validate_fault_incoming(owner, &path.exit)?;
    if projection.is_none() {
        scope.validate_shared_fault_draft(owner, path.exit.outer.as_ref())?;
    }
    Ok(())
}

/// Local Call owners have already corroborated the callee and original
/// actuals. They all owe the same source-ordered prior Homes on this inlet.
pub(super) fn validate_local_call_fault(
    ledger: &OrdinaryNewClaimLedgerV1,
    function: &MirFunction,
    projection: Option<&FinishedBindings>,
    source: &super::LocalCallObservationV1,
    original: &(BasicBlockId, MirInstruction),
) -> Result<(), String> {
    let (origin, row) = FinishedBindings::required_or_original(projection, original, ||
        fault("ordered-path/ingress"))?;
    let MirInstruction::Invoke { operation: InvokeOperation::Call { .. }, fault_frame, fault_landing, .. } = row
    else { return Err(fault("ordered-path/ingress")); };
    let unwind = FaultOrderV1::locals(ledger.prior_home_unwind_for(source.prior_homes())?);
    let path = BodyFaultPath::projected(ledger, function, source.owner(), projection)?;
    ordered_paths::check_array_fault(
        function, fault_landing, fault_frame, None, &unwind, projection.is_some(),
        &path.from_invoke(origin),
    ).map(drop)
}

pub(super) fn validate_private_incoming_v1(
    ledger: &OrdinaryNewClaimLedgerV1,
    function: &MirFunction,
    region: &std::collections::BTreeSet<BasicBlockId>,
    inlet: &(BasicBlockId, MirInstruction),
    entry: BasicBlockId,
    reason: &str,
) -> Result<(), String> {
    if !ledger.physical_validation_scope.checks_complete_function(function) { return Ok(()); }
    ledger.with_function_geometry_v1(function, |geometry| {
        for &target in region {
            for (source, _, terminal, _) in geometry.actual_incoming_edges(target) {
                if !region.contains(&source) && !(source == inlet.0 && target == entry && terminal == &inlet.1) {
                    return Err(freeze(reason));
                }
            }
        }
        Ok(())
    })
}

#[derive(Debug, Default)]
struct FaultTrace {
    incoming: BTreeMap<BasicBlockId, BTreeSet<(BasicBlockId, usize)>>,
    effects: BTreeSet<(BasicBlockId, usize)>,
    guard_owned: BTreeMap<BasicBlockId, Option<(BasicBlockId, usize)>>,
}
impl FaultTrace {
    fn follow(&mut self, source: BasicBlockId, slot: usize, target: BasicBlockId) {
        self.incoming.entry(target).or_default().insert((source, slot));
    }
    fn guard_edge(&mut self, target: BasicBlockId, edge: Option<(BasicBlockId, usize)>) {
        self.guard_owned.entry(target).and_modify(|previous| {
            if *previous != edge {
                *previous = None;
            }
        }).or_insert(edge);
    }
    fn effect(&mut self, block: BasicBlockId, index: usize) {
        self.effects.insert((block, index));
    }
}

#[derive(Debug, Default)]
pub(super) struct FaultPaths {
    heads: BTreeMap<(BasicBlockId, ValueId), ordered_paths::CheckedSuffix>,
    entries: BTreeMap<(BasicBlockId, usize), (BasicBlockId, ordered_paths::CheckedEntrance)>,
    trace: FaultTrace,
    entry_groups: BTreeMap<(BasicBlockId, usize), BasicBlockId>,
    private_stages: BTreeMap<BasicBlockId, BasicBlockId>,
}
impl FaultPaths {
    fn record_entry(
        &mut self,
        (source, slot, target): FaultEdge,
        expected: ordered_paths::CheckedEntrance,
    ) -> Result<(), String> {
        use std::collections::btree_map::Entry;
        match self.entries.entry((source, slot)) {
            Entry::Occupied(row) if row.get().0 != target || row.get().1 != expected => {
                Err(fault("ordered-path/conflicting-entry"))
            }
            Entry::Occupied(_) => Ok(()),
            Entry::Vacant(row) => {
                row.insert((target, expected));
                Ok(())
            }
        }
    }

    pub(super) fn require_entries(&self, function: &MirFunction, stopped: &[FaultEdge]) -> Result<(), String> {
        for &(source, slot, target) in stopped {
            if !self.entries.get(&(source, slot)).is_some_and(|entry| entry.0 == target) {
                return Err(format!("{} {} {source:?}:{slot} -> {target:?} {:?}",
                    fault("ordered-path/unproved-entry"), function.signature.name,
                    function.blocks.get(&source).and_then(|block| block.terminator.as_ref())));
            }
        }
        Ok(())
    }

    pub(super) fn entry_blocks(
        &self, function: &MirFunction, stopped: impl IntoIterator<Item = BasicBlockId>,
    ) -> BTreeSet<BasicBlockId> {
        let mut reached = BTreeSet::new();
        let mut pending: Vec<_> = stopped.into_iter().collect();
        while let Some(id) = pending.pop() {
            if !reached.insert(id) { continue; }
            if let Some(block) = function.blocks.get(&id) {
                pending.extend(block.out_edges().into_iter().enumerate().filter_map(|(slot, edge)| {
                    self.trace.incoming.get(&edge.target).is_some_and(|edges| edges.contains(&(id, slot)))
                        .then_some(edge.target)
                }));
            }
        }
        reached
    }

    pub(super) fn all_entry_blocks(&self, function: &MirFunction) -> BTreeSet<BasicBlockId> {
        self.entry_blocks(function, self.entries.values().map(|entry| entry.0))
    }

    pub(super) fn require_normal_inlets(
        &self, geometry: &FunctionVerificationGeometry<'_>, wrapper: &BodyFaultExit,
    ) -> Result<(), String> {
        let normal = geometry.normal_reachable();
        for (&origin, block) in &geometry.blocks {
            let Some(MirInstruction::Invoke { operation, fault_landing, .. }) = &block.terminator else {
                continue;
            };
            if !normal.contains(&origin) { continue; }
            // This edge belongs to the independently checked argv
            // acquisition at entry, before the body's Homes exist.
            if origin == geometry.entry_block
                && matches!(operation, InvokeOperation::ScriptArgumentsNew { .. })
                && wrapper.allocation_failure.as_ref().is_some_and(|(target, _)| target == fault_landing)
            {
                continue;
            }
            self.require_entries(geometry, &[(origin, 1, *fault_landing)])?;
        }
        Ok(())
    }

    pub(super) fn check_incoming(&self, geometry: &FunctionVerificationGeometry<'_>) -> Result<(), String> {
        if self.trace.incoming.is_empty() && self.entries.is_empty() {
            return Ok(());
        }
        let mut entries = BTreeMap::<_, BTreeSet<_>>::new();
        for (&edge, &(target, _)) in &self.entries {
            if self.trace.incoming.contains_key(&edge.0) {
                return Err(fault("ordered-path/internal-entry"));
            }
            entries.entry(target).or_default().insert(edge);
        }
        let normal = geometry.normal_reachable();
        for (&target, approved) in &self.trace.incoming {
            if normal.contains(&target) {
                return Err(fault("normal-fault-overlap"));
            }
            let external = entries.remove(&target);
            let guarded = self.trace.guard_owned.get(&target);
            let mut count = 0;
            for (source, slot, terminal, edge) in geometry.actual_incoming_edges(target) {
                let inlet = (source, slot);
                if !(approved.contains(&inlet) || external.as_ref().is_some_and(|rows| rows.contains(&inlet)))
                    || edge.args.is_some()
                    || !matches!(terminal, MirInstruction::Invoke { .. }
                        | MirInstruction::Jump { .. } | MirInstruction::Branch { .. })
                {
                    return Err(format!("{} {} {source:?}:{slot} -> {target:?} {terminal:?}",
                        fault("internal-incoming"), geometry.signature.name));
                }
                count += 1;
                if guarded.is_some_and(|owner| *owner != Some(inlet)) {
                    return Err(fault("internal-incoming"));
                }
            }
            // The actual edge iterator enumerates each predecessor slot once.
            // Sources of external inlets are disjoint from the internal graph.
            if count != approved.len() + external.as_ref().map_or(0, BTreeSet::len)
                || guarded.is_some_and(|owner| count != usize::from(owner.is_some()))
            {
                return Err(format!("{} {} -> {target:?}", fault("internal-incoming"), geometry.signature.name));
            }
        }
        if !entries.is_empty() { return Err(fault("internal-incoming")); }
        self.check_private_stages(geometry)
    }

    fn check_private_stages(&self, function: &MirFunction) -> Result<(), String> {
        if self.private_stages.is_empty() { return Ok(()); }
        // Only ancestors of a private effect can give it another inlet.
        let mut ancestors = BTreeSet::new();
        let mut pending: Vec<_> = self.private_stages.keys().copied().collect();
        while let Some(block) = pending.pop() {
            if ancestors.insert(block) {
                pending.extend(self.trace.incoming.get(&block).into_iter().flatten()
                    .filter_map(|(source, _)| self.trace.incoming.contains_key(source).then_some(*source)));
            }
        }
        // An inlet contributes its source operation to the entire certified suffix.
        // A block's state grows at most twice: one operation, then several.
        let mut reached = BTreeMap::<BasicBlockId, Option<BasicBlockId>>::new();
        let mut pending: Vec<_> = self.entries.iter().filter_map(|(edge, (target, _))| {
            ancestors.contains(target).then(|| (*target, Some(self.entry_groups.get(edge).copied().unwrap_or(edge.0))))
        }).collect();
        while let Some((id, incoming)) = pending.pop() {
            use std::collections::btree_map::Entry;
            let group = match reached.entry(id) {
                Entry::Vacant(row) => *row.insert(incoming),
                Entry::Occupied(mut row) if row.get().is_some() && *row.get() != incoming => {
                    row.insert(None);
                    None
                }
                Entry::Occupied(_) => continue,
            };
            if self.private_stages.get(&id).is_some_and(|owner| Some(*owner) != group) {
                return Err(fault("ordered-path/private-inlet"));
            }
            if let Some(block) = function.blocks.get(&id) {
                pending.extend(block.out_edges().iter().enumerate().filter_map(|(slot, edge)| {
                    (ancestors.contains(&edge.target)
                        && self.trace.incoming.get(&edge.target).is_some_and(|edges| edges.contains(&(id, slot))))
                        .then_some((edge.target, group))
                }));
            }
        }
        Ok(())
    }

    pub(super) fn checked_fault_block(&self, id: BasicBlockId) -> bool {
        self.trace.incoming.contains_key(&id)
    }

    pub(super) fn require_settled_stage(&self, id: BasicBlockId) -> Result<(), String> {
        if self.private_stages.contains_key(&id) {
            return Err(fault("ordered-path/private-shared-stage"));
        }
        if !self.checked_fault_block(id) {
            return Err(format!("{} {id:?}", fault("ordered-path/unproved-shared-stage")));
        }
        Ok(())
    }

    pub(super) fn contains_effect(&self, block: BasicBlockId, index: usize) -> bool {
        self.trace.effects.contains(&(block, index))
    }
}

/// Check both independent graph obligations at the same projected exit.
pub(super) fn validate_projected_exit_v1(
    geometry: &FunctionVerificationGeometry<'_>,
    bindings: &Bindings,
    entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1,
    projection: &super::physical_boundary::FinishedBindings,
    packet_projection: &super::physical_boundary::FinishedBindings,
    text_arrays: &BTreeSet<ValueId>,
    fault_exit: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    ordered_paths::validate_with_packet_projection_v1(
        geometry, bindings, entry, order, Some(projection), Some(packet_projection), text_arrays, fault_exit,
    )?;
    let acquisition = order.return_expression_v1()
        .map(|expression| expression.acquisition_fault_inlets(Some(packet_projection)))
        .transpose()?.unwrap_or_default();
    ordered_structure::validate_projected(
        geometry, bindings, entry, projection,
        order.ingress_result_for_entry(entry), &acquisition, fault_exit,
    )
}

// Reachability alone admits a release loop. The original emitted cleanup must
// be a DAG, including the no-opt case where no deleted node is followed.
fn require_acyclic_until(
    nodes: &BTreeMap<BasicBlockId, &MirInstruction>,
    stop: Option<BasicBlockId>,
) -> Result<(), String> {
    if stop.is_some_and(|id| nodes.contains_key(&id)) { return Err(fault("owned-stop")); }
    let mut incoming: BTreeMap<_, usize> = nodes.keys().map(|id| (*id, 0)).collect();
    for terminal in nodes.values() {
        for (_, target) in edges(terminal)? {
            if Some(target) == stop { continue; }
            *incoming
                .get_mut(&target)
                .ok_or_else(|| fault("outward-edge"))? += 1;
        }
    }
    let mut ready: Vec<_> = incoming
        .iter()
        .filter_map(|(id, count)| (*count == 0).then_some(*id))
        .collect();
    let mut consumed = 0;
    while let Some(id) = ready.pop() {
        consumed += 1;
        for (_, target) in edges(nodes[&id])? {
            if Some(target) == stop { continue; }
            let count = incoming.get_mut(&target).expect("checked internal target");
            *count -= 1;
            if *count == 0 {
                ready.push(target);
            }
        }
    }
    if consumed != nodes.len() {
        return Err(fault("original-cycle"));
    }
    Ok(())
}

/// Slot order and instruction variant preserve Normal/Fault and branch identity.
pub(super) fn boundary_incoming(
    geometry: &FunctionVerificationGeometry<'_>,
    nodes: &BTreeSet<BasicBlockId>,
    entry: BasicBlockId,
) -> Result<Incoming, String> {
    let mut incoming = BTreeMap::new();
    for &target in nodes {
        for (source, slot, terminal, edge) in geometry.actual_incoming_edges(target) {
            if nodes.contains(&source) {
                continue;
            }
            if target != entry {
                return Err(fault("internal-incoming"));
            }
            incoming.insert((source, slot), (discriminant(terminal), edge.args));
        }
    }
    Ok(incoming)
}

fn edges(terminal: &MirInstruction) -> Result<Vec<(usize, BasicBlockId)>, String> {
    match terminal {
        MirInstruction::Jump {
            target,
            edge_args: None,
        } => Ok(vec![(0, *target)]),
        MirInstruction::Branch {
            then_bb,
            else_bb,
            then_edge_args: None,
            else_edge_args: None,
            ..
        } => Ok(vec![(0, *then_bb), (1, *else_bb)]),
        MirInstruction::Invoke {
            operation:
                InvokeOperation::HomeRelease { .. }
                | InvokeOperation::HomeReleaseIfLive { .. }
                | InvokeOperation::ObjectEndIfOwned { .. }
                | InvokeOperation::OwnedFieldResidenceRelease { .. }
                | InvokeOperation::OwnedObjectFieldRelease { .. }
                | InvokeOperation::DynamicCarrierEnd { .. }
                | InvokeOperation::DynamicCarrierArray(
                    crate::mir::instruction::DynamicCarrierArrayInvokeOperation::End { .. },
                )
                | InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::End { .. }
                    | crate::mir::instruction::StringInvokeOperation::EndIfOwned { .. })
                | InvokeOperation::Map(crate::mir::instruction::MapInvokeOperation::End { .. })
                | InvokeOperation::OwnedArray(crate::mir::instruction::OwnedArrayInvokeOperation::End { .. })
                | InvokeOperation::CountedBox(crate::mir::instruction::CountedBoxInvokeOperation::Release { .. })
                | InvokeOperation::Shared(crate::mir::instruction::SharedInvokeOperation::Release { .. }),
            normal_landing,
            ..
        } => Ok(vec![(0, *normal_landing)]),
        MirInstruction::Invoke {
            operation: InvokeOperation::PluginInvoke(call),
            normal_landing,
            ..
        } if call.declaration.role == hakorune_runtime::box_callable::BoxCallableRole::Fini =>
            Ok(vec![(0, *normal_landing)]),
        MirInstruction::Return { .. } => Ok(Vec::new()),
        _ => Err(fault("terminal-vocabulary")),
    }
}

fn fault(reason: &str) -> String {
    freeze(&format!("root-cleanup-graph/{reason}"))
}


pub(crate) use shared::FunctionFaultTailV1;

mod shared {
    // The emitted shared Fault stages of one function. Source validation derives
    // each inlet's expectations independently.
    use super::*;

    pub(crate) type FunctionFaultTailV1 = Rc<RefCell<SharedFaultCleanupV1>>;

    #[derive(Debug, Default)]
    pub(crate) struct SharedFaultCleanupV1 {
        terminals: BTreeMap<ValueId, BasicBlockId>,
        stages: BTreeMap<(ValueId, BasicBlockId), Vec<(HomeCleanupActionV1, BasicBlockId)>>,
        bindings: Vec<(BasicBlockId, MirInstruction)>,
    }

    impl SharedFaultCleanupV1 {
        pub(in super::super) fn terminals(&self) -> impl Iterator<Item = BasicBlockId> + '_ {
            self.terminals.values().copied()
        }

        pub(crate) fn terminal(&self, frame: ValueId) -> Option<BasicBlockId> {
            self.terminals.get(&frame).copied()
        }

        pub(crate) fn stage(
            &self, frame: ValueId, next: BasicBlockId, action: &HomeCleanupActionV1,
        ) -> Option<BasicBlockId> {
            self.stages.get(&(frame, next))?.iter()
                .find_map(|(found, block)| (found == action).then_some(*block))
        }

        pub(crate) fn record_terminal(
            &mut self, frame: ValueId, binding: (BasicBlockId, MirInstruction),
        ) -> Result<(), String> {
            super::super::super::insert_free_v1(&mut self.terminals, frame, binding.0, ||
                freeze("shared-fault/duplicate-terminal"))?;
            self.bindings.push(binding);
            Ok(())
        }

        pub(crate) fn record_stage(
            &mut self, frame: ValueId, next: BasicBlockId, action: HomeCleanupActionV1,
            entry: BasicBlockId, bindings: Vec<(BasicBlockId, MirInstruction)>,
        ) -> Result<(), String> {
            let candidates = self.stages.entry((frame, next)).or_default();
            if candidates.iter().any(|(previous, _)| *previous == action) {
                return Err(freeze("shared-fault/duplicate-stage"));
            }
            candidates.push((action, entry));
            self.bindings.extend(bindings);
            Ok(())
        }

        /// Rebuild the exact physical census from the draft CFG and the stage keys.
        /// The ordered source walk separately checks whether each inlet owes these actions.
        pub(in super::super) fn validate_draft(
            &self, function: &MirFunction, paths: &FaultPaths,
            outer: Option<&MirInstruction>,
        ) -> Result<(), String> {
            let drift = |id| format!("{} {} {id:?}", freeze("shared-fault/binding-census"), function.signature.name);
            let mut recorded = BTreeMap::<_, Vec<_>>::new();
            for (id, instruction) in &self.bindings {
                recorded.entry(*id).or_default().push(instruction);
            }
            let mut take = |id, owned: usize, wrapper: &[&MirInstruction]| {
                let block = function.blocks.get(&id).ok_or_else(|| drift(id))?;
                let (body, outside) = block.instructions.split_at_checked(owned).ok_or_else(|| drift(id))?;
                if !outside.iter().eq(wrapper.iter().copied()) || block.terminator.is_none()
                    || recorded.remove(&id).is_none_or(|rows| !body.iter().chain(block.terminator.iter()).eq(rows))
                {
                    return Err(drift(id));
                }
                Ok(block)
            };
            for (&frame, &id) in &self.terminals {
                // The wrapper records its own post-body release separately. Its
                // source check covers the live paths that actually reach this exit.
                let wrapper = outer.filter(|_| paths.checked_fault_block(id));
                if !matches!(take(id, 0, wrapper.as_slice())?.terminator,
                    Some(MirInstruction::ReturnFault { fault_frame }) if fault_frame == frame)
                {
                    return Err(drift(id));
                }
            }
            for (&(frame, next), stages) in &self.stages {
                let forward = |row: Option<&MirInstruction>| matches!(row,
                    Some(MirInstruction::Jump { target, edge_args: None }) if *target == next);
                for (action, entry) in stages {
                    let entry = *entry;
                    paths.require_settled_stage(entry)?;
                    let (origin, operation) = match action {
                        HomeCleanupActionV1::ArrayRelease(_) => {
                            let block = take(entry, 1, &[])?;
                            if !action.matches_instruction(&block.instructions[0])
                                || !forward(block.terminator.as_ref())
                            {
                                return Err(drift(entry));
                            }
                            continue;
                        }
                        HomeCleanupActionV1::Invoke(operation) => (entry, operation),
                        HomeCleanupActionV1::GuardedInvoke { condition, operation } => {
                            let Some(MirInstruction::Branch { condition: test, then_bb, else_bb,
                                then_edge_args: None, else_edge_args: None }) = &take(entry, 0, &[])?.terminator
                            else { return Err(drift(entry)); };
                            if test != condition || *else_bb != next { return Err(drift(entry)); }
                            (*then_bb, operation)
                        }
                    };
                    let Some(MirInstruction::Invoke { operation: actual, fault_frame, normal_landing, fault_landing })
                        = &take(origin, 0, &[])?.terminator
                    else { return Err(drift(origin)); };
                    if operation != actual || *fault_frame != frame || normal_landing == fault_landing
                        || !forward(take(*normal_landing, 0, &[])?.terminator.as_ref())
                        || !forward(take(*fault_landing, 0, &[])?.terminator.as_ref())
                    {
                        return Err(drift(origin));
                    }
                }
            }
            if let Some((&extra, _)) = recorded.first_key_value() { return Err(drift(extra)); }
            Ok(())
        }

        pub(in super::super) fn bindings(&self) -> &[(BasicBlockId, MirInstruction)] {
            &self.bindings
        }

        pub(in super::super) fn stages(&self) -> impl Iterator<Item = BasicBlockId> + '_ {
            self.stages.values().flatten().map(|(_, block)| *block)
        }
    }


    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::mir::{BasicBlock, EffectMask, MirType};
        use super::super::ordered_paths::pending_operations;

        #[test]
        fn shared_stage_requires_one_record_for_each_physical_binding() {
            let [invoke, normal, stage, terminal] = [0, 1, 2, 3].map(BasicBlockId);
            let frame = ValueId(11);
            let value = ValueId(12);
            let mut function = crate::mir::test_support::function(
                "shared_fault_census".into(), vec![], MirType::Void, EffectMask::PURE, invoke,
            );
            let (release, forward, end) = (
                MirInstruction::ArrayResidenceRelease { value },
                MirInstruction::Jump { target: terminal, edge_args: None },
                MirInstruction::ReturnFault { fault_frame: frame },
            );
            let stage_rows = vec![(stage, release.clone()), (stage, forward.clone())];
            for (id, instruction) in [
                (invoke, MirInstruction::Invoke {
                    operation: InvokeOperation::DynamicCarrierEnd { carrier: ValueId(10) },
                    fault_frame: frame, normal_landing: normal, fault_landing: stage,
                }),
                (normal, MirInstruction::Return { value: None }),
                (stage, forward),
                (terminal, end.clone()),
            ] {
                let mut block = BasicBlock::new(id);
                if id == stage { block.add_instruction(release.clone()); }
                block.set_terminator(instruction);
                function.blocks.insert(id, block);
            }
            let path = BodyFaultPath::default().from_invoke(invoke);
            let action = HomeCleanupActionV1::ArrayRelease(value);
            let expected = FaultOrderV1::locals(vec![action.clone()]);
            pending_operations(&function, stage, &expected, Some(frame), &path).unwrap();

            let mut table = SharedFaultCleanupV1::default();
            table.record_terminal(frame, (terminal, end)).unwrap();
            table.record_stage(frame, terminal, action, stage, stage_rows).unwrap();
            let paths = path.proofs().borrow();
            table.validate_draft(&function, &paths, None).unwrap();
            for index in 0..table.bindings.len() {
                let removed = table.bindings.remove(index);
                assert!(table.validate_draft(&function, &paths, None).unwrap_err().contains("binding-census"));
                table.bindings.insert(index, removed.clone());
                table.bindings.push(removed);
                assert!(table.validate_draft(&function, &paths, None).unwrap_err().contains("binding-census"));
                table.bindings.pop();
            }
        }
    }
}
