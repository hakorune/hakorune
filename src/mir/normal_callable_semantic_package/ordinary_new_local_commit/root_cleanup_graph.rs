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

/// A body exit expectation and, when the caller owns an immutable
/// validation scope, its already source-checked physical suffixes.
#[derive(Default)]
pub(in crate::mir) struct BodyFaultPath<'a> {
    pub(in crate::mir) exit: BodyFaultExit,
    scope: Option<&'a MirFunction>,
    proofs: Rc<RefCell<FaultPaths>>,
    inlet: Option<BasicBlockId>,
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
        expected: &[HomeCleanupActionV1], path: &Self,
    ) -> Result<(), String> {
        ordered_paths::pending_operations(function, landing, expected, Some(frame), &path.from_invoke(origin)).map(drop)
    }

    fn proofs(&self) -> &RefCell<FaultPaths> {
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

    pub(super) fn from_invoke(&self, origin: BasicBlockId) -> Self {
        Self {
            exit: self.exit.clone(), scope: self.scope, proofs: Rc::clone(&self.proofs), inlet: Some(origin),
            localized_prefix: Rc::clone(&self.localized_prefix),
        }
    }
}

impl<'a> BodyFaultPath<'a> {
    pub(in crate::mir::normal_callable_semantic_package) fn projected(
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &'a MirFunction,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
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

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn validate_private_incoming_v1(
        &self,
        function: &MirFunction,
        region: &std::collections::BTreeSet<BasicBlockId>,
        inlet: &(BasicBlockId, MirInstruction),
        entry: BasicBlockId,
        reason: &str,
    ) -> Result<(), String> {
        if !self.physical_validation_scope.checks_complete_function(function) { return Ok(()); }
        self.with_function_geometry_v1(function, |geometry| {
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
        let normal = normal_blocks(geometry);
        for (&target, approved) in &self.trace.incoming {
            if normal.contains(&target) {
                return Err(fault("normal-fault-overlap"));
            }
            let mut remaining = approved.clone();
            remaining.extend(entries.remove(&target).into_iter().flatten());
            let mut actual = Vec::new();
            for (source, slot, terminal, edge) in geometry.actual_incoming_edges(target) {
                if !remaining.remove(&(source, slot))
                    || edge.args.is_some()
                    || !matches!(terminal, MirInstruction::Invoke { .. }
                        | MirInstruction::Jump { .. } | MirInstruction::Branch { .. })
                {
                    return Err(format!("{} {} {source:?}:{slot} -> {target:?}",
                        fault("internal-incoming"), geometry.signature.name));
                }
                actual.push((source, slot));
            }
            if !remaining.is_empty() || self.trace.guard_owned.get(&target).is_some_and(|inner|
                !actual.iter().copied().eq(*inner))
            {
                return Err(format!("{} {} -> {target:?}", fault("internal-incoming"), geometry.signature.name));
            }
        }
        if !entries.is_empty() { return Err(fault("internal-incoming")); }
        Ok(())
    }

    pub(super) fn contains_effect(&self, block: BasicBlockId, index: usize) -> bool {
        self.trace.effects.contains(&(block, index))
    }
}

fn normal_blocks(function: &MirFunction) -> BTreeSet<BasicBlockId> {
    let mut reached = BTreeSet::new();
    let mut pending = vec![function.entry_block];
    while let Some(id) = pending.pop() {
        if !reached.insert(id) { continue; }
        let Some(block) = function.blocks.get(&id) else { continue; };
        match block.terminator.as_ref() {
            Some(MirInstruction::Invoke { normal_landing, .. }
                | MirInstruction::CheckedCallOut { normal_landing, .. }) => pending.push(*normal_landing),
            _ => pending.extend(block.successors_from_terminator()),
        }
    }
    reached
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
