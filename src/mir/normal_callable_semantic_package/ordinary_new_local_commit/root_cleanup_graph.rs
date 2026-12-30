//! Bounded physical comparison of the existing recorded Home cleanup bindings.
//! This owns no source obligations and never searches MIR for a replacement
//! release. Only a recorded Jump to a deleted, sole-predecessor node may fold.

use super::{freeze, BasicBlockId, MirFunction, MirInstruction};
use crate::mir::instruction::InvokeOperation;
use super::root_home::{RootHomeCleanupOrderV1, RootHomeExitEntry};
use crate::mir::{EdgeArgs, ValueId};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::{discriminant, Discriminant};

type Bindings = [(BasicBlockId, MirInstruction)];
type Incoming = BTreeMap<(BasicBlockId, usize), (Discriminant<MirInstruction>, Option<EdgeArgs>)>;

#[path = "root_call_cleanup_graph.rs"]
pub(super) mod call;

#[path = "root_cleanup_order_paths.rs"]
pub(super) mod ordered_paths;

#[path = "root_cleanup_order_structure.rs"]
pub(super) mod ordered_structure;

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
    trace: FaultTrace,
}
impl FaultPaths {
    pub(super) fn check_incoming(&self, geometry: &FunctionVerificationGeometry<'_>) -> Result<(), String> {
        for (&target, approved) in &self.trace.incoming {
            if target == geometry.entry_block {
                return Err(fault("internal-incoming"));
            }
            let mut actual = BTreeSet::new();
            for (source, slot, terminal, edge) in geometry.actual_incoming_edges(target) {
                if !approved.contains(&(source, slot))
                    || edge.args.is_some()
                    || !matches!(terminal, MirInstruction::Invoke { .. }
                        | MirInstruction::Jump { .. } | MirInstruction::Branch { .. })
                {
                    return Err(format!("{} {} {source:?}:{slot} -> {target:?}",
                        fault("internal-incoming"), geometry.signature.name));
                }
                actual.insert((source, slot));
            }
            if &actual != approved || self.trace.guard_owned.get(&target).is_some_and(|inner|
                !actual.iter().copied().eq(*inner))
            {
                return Err(format!("{} {} -> {target:?}", fault("internal-incoming"), geometry.signature.name));
            }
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
    ordered_structure::validate_projected(
        geometry, bindings, entry, projection,
        order.ingress_result_for_entry(entry), order.borrowed_expression_fault_v1(), fault_exit,
    )
}

// Reachability alone admits a release loop. The original emitted cleanup must
// be a DAG, including the no-opt case where no deleted node is followed.
fn require_acyclic_until(
    nodes: &BTreeMap<BasicBlockId, &MirInstruction>,
    stop: Option<BasicBlockId>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    if stop.is_some_and(|id| nodes.contains_key(&id)) { return Err(fault("owned-stop")); }
    let mut incoming: BTreeMap<_, usize> = nodes.keys().map(|id| (*id, 0)).collect();
    for (&source, terminal) in nodes {
        for (slot, target) in edges(terminal)? {
            if Some(target) == stop || fault_path.crosses_fault_edge(source, slot, target) { continue; }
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
        for (slot, target) in edges(nodes[&id])? {
            if Some(target) == stop || fault_path.crosses_fault_edge(id, slot, target) { continue; }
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
fn boundary_incoming(
    geometry: &FunctionVerificationGeometry<'_>,
    nodes: &BTreeSet<BasicBlockId>,
    entry: BasicBlockId,
    borrowed: Option<(BasicBlockId, &Bindings)>,
) -> Result<Incoming, String> {
    let mut incoming = BTreeMap::new();
    for &target in nodes {
        for (source, slot, terminal, edge) in geometry.actual_incoming_edges(target) {
            if nodes.contains(&source) {
                continue;
            }
            if target != entry {
                if borrowed.is_some_and(|(fault, rows)| target == fault
                    && rows.iter().any(|row| row.0 == source && &row.1 == terminal))
                {
                    continue;
                }
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[root-cleanup/incoming] function={} source={source:?} target={target:?} entry={entry:?} borrowed={:?} instruction={terminal:?}",
                        geometry.signature.name, borrowed.map(|(entry, _)| entry));
                }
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
            fault_landing,
            ..
        } => Ok(vec![(0, *normal_landing), (1, *fault_landing)]),
        MirInstruction::Invoke {
            operation: InvokeOperation::PluginInvoke(call),
            normal_landing,
            fault_landing,
            ..
        } if call.declaration.role == hakorune_runtime::box_callable::BoxCallableRole::Fini =>
            Ok(vec![(0, *normal_landing), (1, *fault_landing)]),
        MirInstruction::Return { .. } | MirInstruction::ReturnFault { .. } => Ok(Vec::new()),
        _ => Err(fault("terminal-vocabulary")),
    }
}

fn fault(reason: &str) -> String {
    freeze(&format!("root-cleanup-graph/{reason}"))
}

pub(super) fn validate_projected_ingress(
    geometry: &FunctionVerificationGeometry<'_>,
    bindings: &Bindings,
    entry: BasicBlockId,
    borrowed: Option<(BasicBlockId, &Bindings)>,
) -> Result<(), String> {
    let nodes = bindings.iter().map(|(id, _)| *id).collect();
    boundary_incoming(geometry, &nodes, entry, borrowed).map(drop)
}
