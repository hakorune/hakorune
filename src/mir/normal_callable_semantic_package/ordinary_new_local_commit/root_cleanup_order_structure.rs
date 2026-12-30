//! Exact cleanup graph coverage independent of any F=N node-count formula.
//! Source-order path validation separately certifies every release obligation.
use super::super::root_home::RootHomeExitEntry;
use super::*;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_original_with_wrapper(
    geometry: &FunctionVerificationGeometry<'_>, bindings: &Bindings, entry: &RootHomeExitEntry,
    expected_kind: Option<crate::mir::instruction::InvokeCallResultKind>,
    wrapper_suffix: &[(BasicBlockId, MirInstruction)],
    acquisition: &[FaultEdge],
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let nodes = collect_nodes(bindings)?;
    let (start, call_edge, projected_result) = match entry {
        RootHomeExitEntry::Plain { .. } => {
            let (id, terminal) = bindings
                .last()
                .ok_or_else(|| fault("ordered-structure/entry"))?;
            if !matches!(
                terminal,
                MirInstruction::Jump {
                    edge_args: None,
                    ..
                }
            ) {
                return Err(fault("ordered-structure/entry"));
            }
            if *id == geometry.entry_block
                && bindings
                    .iter()
                    .any(|(_, i)| matches!(i, MirInstruction::Invoke { .. }))
            {
                return Err(fault("ordered-structure/entry"));
            }
            (*id, None, None)
        }
        RootHomeExitEntry::Call {
            invoke, projection, ..
        }
        | RootHomeExitEntry::MapGet {
            invoke, projection, ..
        } => {
            let (clean, fault) = call::ingress(geometry, invoke, projection,
                expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?)?;
            (clean, Some(fault), Some(projection))
        }
    };
    let normal = topology_until(geometry, &nodes, start, None, call_edge, acquisition, fault_path)?;
    let plain_entry = call_edge.is_none().then_some(start);
    for id in &normal {
        let terminal = nodes[id];
        let block = geometry
            .blocks
            .get(id)
            .ok_or_else(|| fault("ordered-structure/missing-node"))?;
        if block.terminator.as_ref() != Some(terminal)
            // Plain ingress is the original source continuation: its prefix
            // belongs to the source/Loop owner, not this cleanup DAG. The shared
            // PhysicalBoundary independently verifies its exact source Phi role.
            || (Some(*id) != plain_entry && block
                .instructions
                .iter()
                .any(|i| matches!(i, MirInstruction::Phi { .. })))
        {
            return Err(fault("ordered-structure/original-node"));
        }
        if Some(*id) != plain_entry {
            let expected = projected_result
                .filter(|(base, _)| *base == *id)
                .map(|(_, i)| std::slice::from_ref(i))
                .unwrap_or(&[]);
            let suffix = wrapper_suffix
                .iter()
                .filter(|(block, _)| block == id)
                .map(|(_, instruction)| instruction)
                .collect::<Vec<_>>();
            let releases = bindings
                .iter()
                .filter(|(block, instruction)| {
                    block == id
                        && matches!(instruction, MirInstruction::ArrayResidenceRelease { .. })
                })
                .map(|(_, instruction)| instruction);
            if suffix.len() > 1
                || block.instructions.iter().collect::<Vec<_>>()
                    != expected
                        .iter()
                        .chain(releases)
                        .chain(suffix)
                        .collect::<Vec<_>>()
            {
                return Err(fault("ordered-structure/instructions"));
            }
        }
    }
    Ok(())
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_projected(
    geometry: &FunctionVerificationGeometry<'_>,
    original: &Bindings,
    entry: &RootHomeExitEntry,
    projection: &super::super::physical_boundary::FinishedBindings,
    expected_kind: Option<crate::mir::instruction::InvokeCallResultKind>,
    acquisition: &[FaultEdge],
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let bindings = projection.bindings(original)?;
    let nodes = collect_nodes(&bindings)?;
    let (start, call_edge) = match entry {
        RootHomeExitEntry::Plain { .. } => {
            let original_entry = original
                .last()
                .ok_or_else(|| fault("ordered-structure/entry"))?
                .0;
            let entry = projection
                .destination(original_entry)
                .ok_or_else(|| fault("ordered-structure/missing-projection"))?;
            (entry, None)
        }
        RootHomeExitEntry::Call {
            invoke,
            projection: result,
            ..
        }
        | RootHomeExitEntry::MapGet {
            invoke,
            projection: result,
            ..
        } => {
            let invoke = projection
                .binding(invoke.0, &invoke.1)?
                .ok_or_else(|| fault("ordered-structure/missing-invoke"))?;
            let result = projection
                .binding(result.0, &result.1)?
                .ok_or_else(|| fault("ordered-structure/missing-result"))?;
            let (clean, fault) = call::ingress(geometry, &invoke, &result,
                expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?)?;
            (clean, Some(fault))
        }
    };
    // Existing PhysicalBoundary::validate_complete independently checks merged
    // instruction sequences before the owner can enter FinishingChecked.
    topology_until(geometry, &nodes, start, None, call_edge, acquisition, fault_path).map(drop)
}
/// Root Call payloads are already rebound before their affine final handoff.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_finished_call(
    geometry: &FunctionVerificationGeometry<'_>,
    bindings: &Bindings,
    entry: &RootHomeExitEntry,
    expected_kind: Option<crate::mir::instruction::InvokeCallResultKind>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let RootHomeExitEntry::Call {
        invoke, projection, ..
    } = entry
    else {
        return Err(fault("ordered-structure/final-entry"));
    };
    let nodes = collect_nodes(bindings)?;
    let (clean, fault) = call::ingress(geometry, invoke, projection,
        expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?)?;
    topology_until(geometry, &nodes, clean, None, Some(fault), &[], fault_path).map(drop)
}

fn collect_nodes(bindings: &Bindings) -> Result<BTreeMap<BasicBlockId, &MirInstruction>, String> {
    let mut nodes = BTreeMap::new();
    for (id, terminal) in bindings {
        if matches!(terminal, MirInstruction::ArrayResidenceRelease { .. }) {
            continue;
        }
        if nodes.insert(*id, terminal).is_some() {
            return Err(fault("ordered-structure/duplicate-node"));
        }
    }
    Ok(nodes)
}

fn topology_until(
    geometry: &FunctionVerificationGeometry<'_>,
    nodes: &BTreeMap<BasicBlockId, &MirInstruction>,
    entry: BasicBlockId, stop: Option<BasicBlockId>,
    call_edge: Option<FaultEdge>,
    acquisition: &[FaultEdge],
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let mut normal = BTreeMap::new();
    let mut stopped: Vec<_> = call_edge.into_iter().chain(acquisition.iter().copied()).collect();
    let mut work = vec![entry];
    while let Some(id) = work.pop() {
        if Some(id) == stop || normal.contains_key(&id) { continue; }
        let terminal = *nodes.get(&id).ok_or_else(|| fault("ordered-structure/outward-edge"))?;
        if geometry.blocks.get(&id).and_then(|block| block.terminator.as_ref()) != Some(terminal) {
            return Err(fault("ordered-structure/original-node"));
        }
        normal.insert(id, terminal);
        work.extend(edges(terminal)?.into_iter().map(|(_, target)| target));
        if let MirInstruction::Invoke { fault_landing, .. } = terminal {
            stopped.push((id, 1, *fault_landing));
        }
    }
    require_acyclic_until(&normal, stop)?;
    let faults = fault_path.stopped_blocks(geometry, &stopped)?;
    for (&id, &terminal) in nodes {
        if !normal.contains_key(&id) && !fault_path.check_fault_binding(geometry, &faults, &(id, terminal.clone())) {
            return Err(fault("ordered-structure/unreachable-node"));
        }
    }
    let reached = normal.into_keys().collect();
    let incoming = boundary_incoming(geometry, &reached, entry)?;
    if let Some((source, _, _)) = call_edge {
        if !incoming.keys().copied().eq(std::iter::once((source, 0)))
            || entry == geometry.entry_block
        {
            return Err(fault("call-foreign-incoming"));
        }
    } else if entry != geometry.entry_block && incoming.is_empty() {
        return Err(fault("ordered-structure/missing-incoming"));
    }
    Ok(reached)
}

/// Exact owned terminals with one caller-owned continuation. Prefixes and
/// source operation order are corroborated by their existing physical owners.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_to_continuation_v2(
    geometry: &FunctionVerificationGeometry<'_>, terminals: &Bindings, entry: BasicBlockId, continuation: BasicBlockId,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    if !geometry.blocks.contains_key(&continuation) { return Err(fault("ordered-structure/missing-stop")); }
    let mut nodes = BTreeMap::new();
    for (id, terminal) in terminals {
        if matches!(terminal, MirInstruction::Return { .. }) { return Err(fault("ordered-structure/loop-return")); }
        if nodes.insert(*id, terminal).is_some() { return Err(fault("ordered-structure/duplicate-node")); }
    }
    topology_until(geometry, &nodes, entry, Some(continuation), None, &[], fault_path).map(drop)
}
