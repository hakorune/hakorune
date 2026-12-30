//! Exact cleanup graph coverage independent of any F=N node-count formula.
//! Source-order path validation separately certifies every release obligation.
use super::super::root_home::RootHomeExitEntry;
use super::*;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_original_with_wrapper(
    geometry: &FunctionVerificationGeometry<'_>, bindings: &Bindings, entry: &RootHomeExitEntry,
    expected_kind: Option<crate::mir::instruction::InvokeCallResultKind>,
    wrapper_suffix: &[(BasicBlockId, MirInstruction)],
    borrowed: Option<(BasicBlockId, &Bindings)>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let nodes = collect_nodes(bindings, fault_path)?;
    let (starts, plain_entry, projected_result) = match entry {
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
            (vec![*id], Some(*id), None)
        }
        RootHomeExitEntry::Call {
            invoke, projection, ..
        }
        | RootHomeExitEntry::MapGet {
            invoke, projection, ..
        } => {
            let (clean, pending, _, _) =
                call::ingress(geometry, bindings, invoke, projection,
                    expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?, fault_path)?;
            (vec![clean, pending], None, Some(projection))
        }
    };
    topology(geometry, &nodes, starts, plain_entry, borrowed, fault_path)?;
    for (id, terminal) in &nodes {
        let block = geometry
            .blocks
            .get(id)
            .ok_or_else(|| fault("ordered-structure/missing-node"))?;
        if block.terminator.as_ref() != Some(*terminal)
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
    borrowed: Option<(BasicBlockId, &Bindings)>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let bindings = projection.bindings(original)?;
    let nodes = collect_nodes(&bindings, fault_path)?;
    let (starts, plain_entry) = match entry {
        RootHomeExitEntry::Plain { .. } => {
            let original_entry = original
                .last()
                .ok_or_else(|| fault("ordered-structure/entry"))?
                .0;
            let entry = projection
                .destination(original_entry)
                .ok_or_else(|| fault("ordered-structure/missing-projection"))?;
            (vec![entry], Some(entry))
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
            let (clean, pending, _, _) =
                call::ingress(geometry, &bindings, &invoke, &result,
                    expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?, fault_path)?;
            (vec![clean, pending], None)
        }
    };
    // Existing PhysicalBoundary::validate_complete independently checks merged
    // instruction sequences before the owner can enter FinishingChecked.
    let mapped_borrowed = borrowed.map(|(entry, original)| {
        Ok::<_, String>((projection.destination(entry).ok_or_else(|| fault("ordered-structure/missing-projection"))?,
            projection.bindings(original)?))
    }).transpose()?;
    topology(geometry, &nodes, starts, plain_entry,
        mapped_borrowed.as_ref().map(|(entry, rows)| (*entry, rows.as_slice())), fault_path)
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
    let nodes = collect_nodes(bindings, fault_path)?;
    let (clean, pending, _, _) =
        call::ingress(geometry, bindings, invoke, projection,
                    expected_kind.ok_or_else(|| fault("ordered-structure/ingress-result-missing"))?, fault_path)?;
    topology(geometry, &nodes, vec![clean, pending], None, None, fault_path)
}

fn collect_nodes<'a>(bindings: &'a Bindings, fault_path: &ordered_paths::BodyFaultPath<'_>) -> Result<BTreeMap<BasicBlockId, &'a MirInstruction>, String> {
    let mut nodes = BTreeMap::new();
    for (id, terminal) in bindings {
        if matches!(terminal, MirInstruction::ArrayResidenceRelease { .. }) {
            continue;
        }
        if nodes.insert(*id, terminal).is_some() {
            return Err(fault("ordered-structure/duplicate-node"));
        }
        edges(terminal)?;
    }
    nodes.retain(|block, _| !fault_path.covers_fault_block(*block));
    Ok(nodes)
}
fn topology(
    geometry: &FunctionVerificationGeometry<'_>,
    nodes: &BTreeMap<BasicBlockId, &MirInstruction>,
    starts: Vec<BasicBlockId>,
    plain_entry: Option<BasicBlockId>,
    borrowed: Option<(BasicBlockId, &Bindings)>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    let mut starts = starts;
    let borrowed = borrowed.filter(|(entry, _)| !fault_path.covers_fault_block(*entry));
    if let Some((entry, _)) = borrowed { starts.push(entry); }
    topology_until(geometry, nodes, starts, plain_entry, None, borrowed, fault_path)
}
fn topology_until(
    geometry: &FunctionVerificationGeometry<'_>, nodes: &BTreeMap<BasicBlockId, &MirInstruction>,
    starts: Vec<BasicBlockId>, plain_entry: Option<BasicBlockId>, stop: Option<BasicBlockId>,
    borrowed: Option<(BasicBlockId, &Bindings)>,
    fault_path: &ordered_paths::BodyFaultPath<'_>,
) -> Result<(), String> {
    require_acyclic_until(nodes, stop, fault_path)?;
    let mut reached = BTreeSet::new();
    let mut work = starts;
    while let Some(id) = work.pop() {
        if Some(id) == stop || fault_path.covers_fault_block(id) { continue; }
        if reached.insert(id) {
            let terminal = nodes
                .get(&id)
                .ok_or_else(|| fault("ordered-structure/outward-edge"))?;
            work.extend(edges(terminal)?.into_iter().filter_map(|(slot, target)|
                (!fault_path.crosses_fault_edge(id, slot, target)).then_some(target)));
        }
    }
    if reached.len() != nodes.len() {
        return Err(fault("ordered-structure/unreachable-node"));
    }
    for (id, terminal) in nodes {
        if geometry
            .blocks
            .get(id)
            .and_then(|block| block.terminator.as_ref())
            != Some(*terminal)
        {
            return Err(fault("ordered-structure/original-node"));
        }
    }
    if let Some(entry) = plain_entry {
        let incoming = boundary_incoming(geometry, &reached, entry, borrowed)?;
        if entry != geometry.entry_block && incoming.is_empty() {
            return Err(fault("ordered-structure/missing-incoming"));
        }
    }
    Ok(())
}

/// Exact owned terminals with one caller-owned continuation. Prefixes and
/// source operation order are corroborated by their existing physical owners.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_to_continuation_v2(
    geometry: &FunctionVerificationGeometry<'_>, terminals: &Bindings, entry: BasicBlockId, continuation: BasicBlockId,
) -> Result<(), String> {
    if !geometry.blocks.contains_key(&continuation) { return Err(fault("ordered-structure/missing-stop")); }
    let mut nodes = BTreeMap::new();
    for (id, terminal) in terminals {
        if matches!(terminal, MirInstruction::Return { .. }) { return Err(fault("ordered-structure/loop-return")); }
        if nodes.insert(*id, terminal).is_some() { return Err(fault("ordered-structure/duplicate-node")); }
        edges(terminal)?;
    }
    topology_until(geometry, &nodes, vec![entry], Some(entry), Some(continuation), None, &Default::default())
}
