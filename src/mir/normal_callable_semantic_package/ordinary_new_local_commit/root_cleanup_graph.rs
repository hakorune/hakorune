//! Bounded physical comparison of the existing recorded Home cleanup bindings.
//! This owns no source obligations and never searches MIR for a replacement
//! release. Only a recorded Jump to a deleted, sole-predecessor node may fold.

use super::{freeze, BasicBlockId, MirFunction, MirInstruction};
use crate::mir::instruction::InvokeOperation;
use super::root_home::{RootHomeCleanupOrderV1, RootHomeExitEntry};
use crate::mir::{EdgeArgs, ValueId};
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

/// Check both independent graph obligations at the same projected exit.
pub(super) fn validate_projected_exit_v1(
    function: &MirFunction,
    bindings: &Bindings,
    entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1,
    projection: &super::physical_boundary::FinishedBindings,
    packet_projection: &super::physical_boundary::FinishedBindings,
    text_arrays: &BTreeSet<ValueId>,
) -> Result<(), String> {
    ordered_paths::validate_with_packet_projection_v1(
        function, bindings, entry, order, Some(projection), Some(packet_projection), text_arrays,
    )?;
    ordered_structure::validate_projected(
        function, bindings, entry, projection,
        order.ingress_result_for_entry(entry), order.borrowed_expression_fault_v1(),
    )
}

// Reachability alone admits a release loop. The original emitted cleanup must
// be a DAG, including the no-opt case where no deleted node is followed.
fn require_acyclic_until(nodes: &BTreeMap<BasicBlockId, &MirInstruction>, stop: Option<BasicBlockId>) -> Result<(), String> {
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
fn boundary_incoming(
    function: &MirFunction,
    nodes: &BTreeSet<BasicBlockId>,
    entry: BasicBlockId,
    borrowed: Option<(BasicBlockId, &Bindings)>,
) -> Result<Incoming, String> {
    let mut incoming = BTreeMap::new();
    for (id, block) in &function.blocks {
        if nodes.contains(id) {
            continue;
        }
        for (slot, edge) in block.out_edges().into_iter().enumerate() {
            if !nodes.contains(&edge.target) {
                continue;
            }
            if edge.target != entry {
                let allowed = borrowed.is_some_and(|(fault, rows)| edge.target == fault
                    && block.terminator.as_ref().is_some_and(|instruction| rows.contains(&(*id, instruction.clone()))));
                if allowed { continue; }
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[root-cleanup/incoming] function={} source={id:?} target={:?} entry={entry:?} borrowed={:?} instruction={:?}",
                        function.signature.name, edge.target, borrowed.map(|(entry, _)| entry), block.terminator);
                }
                return Err(fault("internal-incoming"));
            }
            let terminal = block
                .terminator
                .as_ref()
                .ok_or_else(|| fault("incoming-terminal"))?;
            incoming.insert((*id, slot), (discriminant(terminal), edge.args));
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
    function: &MirFunction,
    bindings: &Bindings,
    entry: BasicBlockId,
    borrowed: Option<(BasicBlockId, &Bindings)>,
) -> Result<(), String> {
    let nodes = bindings.iter().map(|(id, _)| *id).collect();
    boundary_incoming(function, &nodes, entry, borrowed).map(drop)
}
