//! Finite opaque lifetime checks for the direct-local, acyclic Map cohort.
//! Source transfer order is validated by Completion, never inferred here.
use crate::mir::instruction::{
    CountedBoxTargetV1, InvokeNormalResultKind as Kind, InvokeOperation, MapInvokeOperation as Map, MapPlacementV1,
    OwnedArrayInvokeOperation,
};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction, ValueId};
use std::collections::{BTreeMap, BTreeSet};

type Results = BTreeMap<ValueId, (Kind, BasicBlockId)>;

/// A `: MapBox` declared formal — caller-owned storage borrowed read-only.
/// It is not a `Map` result but is a valid read operand: the checked-map
/// argument contract keeps it live for the whole call.  Where signature-
/// aligned carriers were issued, `CheckedMapStorage` is the authority and
/// the `Box("MapBox")` name must corroborate it; functions built outside
/// every signature issuer keep the existing name contract.
fn is_map_param(function: &MirFunction, value: &ValueId) -> bool {
    let Some(index) = function.params.iter().position(|param| param == value) else {
        return false;
    };
    let named_map = matches!(
        function.signature.params.get(index),
        Some(crate::mir::MirType::Box(name)) if name == "MapBox"
    );
    match function.metadata.physical_param_carriers.as_deref() {
        Some(carriers) => {
            carriers.get(index).copied()
                == Some(hakorune_mir_ir::PhysicalCallableLaneCarrierV1::CheckedMapStorage)
                && named_map
        }
        None => named_map,
    }
}

/// The borrowed-argument lane admits only edges `check_call_edge` can
/// corroborate. The module-aware lane requires the callee to resolve to its
/// cataloged definition; the function-only lane has no catalog to consult,
/// so it keeps the sealed-callee shape boundary and leaves unresolvable
/// keys to the module pass. Every other callee — constructors, dynamic or
/// foreign targets — is an unproven escape, never a borrow.
fn borrowed_map_call_edge(
    call: &crate::mir::definitions::MirCall,
    module: Option<&crate::mir::MirModule>,
) -> bool {
    match module {
        Some(module) => super::cataloged_call_target(module, call).is_some(),
        None => super::cataloged_edge_key(call).is_some(),
    }
}

pub(super) fn check(
    function: &MirFunction,
    module: Option<&crate::mir::MirModule>,
) -> Result<(), &'static str> {
    if !function.blocks.values().any(|b| {
        b.all_instructions().any(|i| {
            matches!(
                i,
                MirInstruction::Invoke {
                    operation: InvokeOperation::Map(_),
                    ..
                } | MirInstruction::Invoke {
                    operation: InvokeOperation::Call {
                        result: crate::mir::instruction::InvokeCallResultKind::Map,
                        ..
                    },
                    ..
                }
            )
        })
    }) {
        return Ok(());
    }
    let mut results = Results::new();
    let mut direct_maps = BTreeSet::new();
    let mut counted_borrows = BTreeMap::new();
    let has_counted_store = function.blocks.values().any(|block| match block.terminator.as_ref() {
        Some(MirInstruction::Invoke { operation: InvokeOperation::Map(operation), .. }) =>
            matches!(operation, Map::InstallCounted { .. }),
        _ => false,
    });
    for block in function.blocks.values() {
        for instruction in &block.instructions {
            let MirInstruction::InvokeNormalResult { invoke_block, dst } = instruction else {
                continue;
            };
            let Some(MirInstruction::Invoke { operation, .. }) = function
                .blocks
                .get(invoke_block)
                .and_then(|b| b.terminator.as_ref())
            else {
                continue;
            };
            if matches!(operation, InvokeOperation::Map(Map::BorrowCounted { .. })) {
                counted_borrows.insert(*dst, (block.id, *invoke_block));
                direct_maps.insert(*dst);
                continue;
            }
            if matches!(operation, InvokeOperation::Map(Map::New { placement: MapPlacementV1::DirectCounted }))
                || matches!(operation, InvokeOperation::OwnedArray(OwnedArrayInvokeOperation::Get {
                    descriptor, ..
                }) if descriptor.target() == CountedBoxTargetV1::Map)
            {
                direct_maps.insert(*dst);
                continue;
            }
            if let Some(
                kind @ (Kind::Map
                | Kind::MapKey
                | Kind::MapOutcome
                | Kind::MapView
                | Kind::TextView),
            ) = operation.normal_result_kind()
            {
                if results.insert(*dst, (kind, *invoke_block)).is_some() {
                    return Err("map-duplicate-result");
                }
            } else if matches!(operation, InvokeOperation::Map(Map::FieldKeys { .. })) {
                if results.insert(*dst, (Kind::Handle, *invoke_block)).is_some() {
                    return Err("map-duplicate-result");
                }
            }
        }
    }
    // This loan is consumed within its exclusive Normal landing. No effect
    // or incoming edge can intervene between reading the slot and using it.
    for (&value, &(landing, producer)) in &counted_borrows {
        let block = &function.blocks[&landing];
        let mut rows = block.instructions.iter();
        let Some(MirInstruction::InvokeNormalResult { dst, invoke_block }) = rows.next() else {
            return Err("map-counted-borrow-not-immediate");
        };
        let immediate = match (rows.next(), &block.terminator) {
            (None, Some(MirInstruction::Invoke {
                operation: InvokeOperation::Map(Map::CheckedGetI64 { map, .. }), ..
            })) => *map == value,
            (Some(MirInstruction::Copy { dst: copied, src }), Some(MirInstruction::Invoke {
                operation: InvokeOperation::CountedBox(
                    crate::mir::instruction::CountedBoxInvokeOperation::Retain {
                        object: CountedBoxTargetV1::Map, value: retained, nullable: false,
                    }
                ), ..
            })) => *src == value && copied == retained && rows.next().is_none(),
            _ => false,
        };
        if !immediate || *dst != value || *invoke_block != producer
            || !matches!(function.blocks[&producer].terminator,
                Some(MirInstruction::Invoke { normal_landing, fault_landing, .. })
                    if normal_landing == landing && fault_landing != landing)
            || function.blocks.values().any(|source| source.id != producer
                && source.successors_from_terminator().contains(&landing))
            || landing == function.entry_block
        {
            return Err("map-counted-borrow-not-immediate");
        }
    }
    // Derive operand roles from producers. The ownership walker checks the
    // individual slot, even where several slots carry the same Map pointer.
    while !direct_maps.is_empty() {
        let mut changed = false;
        for instruction in function.blocks.values().flat_map(|block| &block.instructions) {
            let next = match instruction {
                MirInstruction::Copy { dst, src } if direct_maps.contains(src) => Some(*dst),
                MirInstruction::Phi { dst, inputs, .. }
                    if inputs.iter().any(|(_, value)| direct_maps.contains(value)) => Some(*dst),
                _ => None,
            };
            changed |= next.is_some_and(|dst| direct_maps.insert(dst));
        }
        if !changed {
            break;
        }
    }
    let has_kind = |value: &ValueId, kind| results.get(value).is_some_and(|r| r.0 == kind);
    let mut borrow_uses = BTreeMap::<ValueId, usize>::new();
    let mut uses = BTreeMap::<ValueId, usize>::new();
    for block in function.blocks.values() {
        for instruction in block.all_instructions() {
            if let MirInstruction::Invoke {
                operation: InvokeOperation::Map(operation),
                ..
            } = instruction
            {
                let valid = match operation {
                    Map::New { .. } | Map::PrepareKey { .. } => true,
                    Map::FieldKeys { base, .. } => !results.contains_key(base),
                    Map::FieldHas { key, base, .. } | Map::FieldGetIndexed { key, base, .. }
                    | Map::FieldDeleteIndexed { key, base, .. } => key.is_text() && !results.contains_key(base),
                    Map::FieldInstallIndexed { key, base, value, .. } =>
                        key.is_text() && !results.contains_key(base) && !results.contains_key(value),
                    Map::InstallIndexed { map, key, value, .. } =>
                        has_kind(map, Kind::Map) && has_kind(key, Kind::MapKey)
                            && !results.contains_key(value),
                    Map::InstallCounted { map, key, value } =>
                        (has_kind(map, Kind::Map) || direct_maps.contains(map))
                            && has_kind(key, Kind::MapKey) && direct_maps.contains(value)
                            && map != value,
                    Map::BorrowCounted { map, .. } =>
                        has_kind(map, Kind::Map) || direct_maps.contains(map),
                    Map::InstallValue { map, key, value, kind } =>
                        (has_kind(map, Kind::Map) || (direct_maps.contains(map)
                            && *kind != crate::mir::instruction::MapValueKind::BorrowedHandle))
                            && has_kind(key, Kind::MapKey) && !results.contains_key(value),
                    Map::InstallText { map, key, .. } | Map::InstallEmptyArray { map, key } => {
                        has_kind(map, Kind::Map) && has_kind(key, Kind::MapKey)
                    }
                    Map::InstallBorrowedArray { map, key, elements } => {
                        has_kind(map, Kind::Map)
                            && has_kind(key, Kind::MapKey)
                            && elements.iter().all(|element| {
                                has_kind(element, Kind::Map) || is_map_param(function, element)
                            })
                    }
                    Map::CheckedGetI64 { map, .. } =>
                        has_kind(map, Kind::Map) || is_map_param(function, map) || direct_maps.contains(map),
                    Map::ArrayLength { map, .. } => {
                        has_kind(map, Kind::Map) || is_map_param(function, map)
                    }
                    Map::ArrayIndexMap { map, .. } => {
                        has_kind(map, Kind::Map) || is_map_param(function, map)
                    }
                    Map::MapGetText { map, .. } => has_kind(map, Kind::MapView),
                    Map::EndOutcome { outcome } => has_kind(outcome, Kind::MapOutcome),
                    Map::End { map } => has_kind(map, Kind::Map),
                };
                if !valid {
                    return Err("map-operand-role");
                }
            }
            for value in instruction.used_values().into_iter().filter(|v| direct_maps.contains(v)) {
                if let Some((landing, _)) = counted_borrows.get(&value) {
                    if *landing != block.id {
                        return Err("map-counted-borrow-escape");
                    }
                    *borrow_uses.entry(value).or_default() += 1;
                }
                let allowed = match instruction {
                    MirInstruction::Copy { src, .. } => value == *src,
                    MirInstruction::Phi { .. } => true,
                    MirInstruction::Invoke { operation, .. } => match operation {
                        InvokeOperation::CountedBox(operation) =>
                            operation.target() == CountedBoxTargetV1::Map && value == operation.value(),
                        InvokeOperation::OwnedArray(OwnedArrayInvokeOperation::Append { descriptor, candidate, .. }) =>
                            descriptor.target() == CountedBoxTargetV1::Map && value == *candidate,
                        InvokeOperation::Map(Map::InstallValue { map, .. } | Map::CheckedGetI64 { map, .. } | Map::BorrowCounted { map, .. }) =>
                            value == *map,
                        InvokeOperation::Map(Map::InstallCounted { map, value: candidate, .. }) =>
                            value == *map || value == *candidate,
                        _ => false,
                    },
                    _ => false,
                };
                if !allowed {
                    return Err("counted-map-opaque-escape");
                }
            }
            for value in instruction
                .used_values()
                .into_iter()
                .filter(|v| results.contains_key(v))
            {
                let allowed = matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::InstallIndexed { map, key, .. } | Map::InstallCounted { map, key, .. } | Map::InstallValue { map, key, .. } | Map::InstallText { map, key, .. } | Map::InstallEmptyArray { map, key }), .. }
                        if value == *map || value == *key)
                    // Structural role only. The module gate independently
                    // requires the same retained construction-source store.
                    || (matches!(instruction, MirInstruction::Invoke {
                        operation: InvokeOperation::FieldSet {
                            mode: crate::mir::instruction::FieldSetModeV1::DYNAMIC_MAP_INITIALIZE,
                            value: candidate, .. }, .. } if value == *candidate)
                        && results[&value].0 == Kind::Map)
                    || matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::InstallBorrowedArray { map, key, elements }), .. }
                        if value == *map || value == *key || elements.contains(&value))
                    || matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::End { map }), .. } if value == *map)
                    || matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::CheckedGetI64 { map, .. } | Map::BorrowCounted { map, .. } | Map::ArrayLength { map, .. }), .. } if value == *map)
                    || matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::ArrayIndexMap { map, .. } | Map::MapGetText { map, .. }), .. } if value == *map)
                    || matches!(instruction,
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::EndOutcome { outcome }), .. } if value == *outcome)
                    // A Map lease may cross the return boundary exactly once:
                    // the caller's out storage becomes the placement owner.
                    || (matches!(instruction, MirInstruction::Return { value: Some(returned) } if value == *returned)
                        && results[&value].0 == Kind::Map)
                    // A caller-owned Map lease borrowed across a sealed call
                    // edge: the callee reads it through its borrowed map
                    // formal while ownership stays here — the caller's
                    // cleanup chain still owes the single End. The edge must
                    // be one `check_call_edge` actually corroborates the
                    // actual/formal pair on; an uncorroborated callee is an
                    // escape, never a borrow.
                    || (matches!(instruction, MirInstruction::Invoke {
                            operation: InvokeOperation::Call { call, .. }, ..
                        } if call.args.contains(&value)
                            && borrowed_map_call_edge(call, module))
                        && results[&value].0 == Kind::Map)
                    || (results[&value].0 == Kind::Handle && (
                        matches!(instruction, MirInstruction::ArrayRead {
                            receiver, operation: crate::mir::instruction::ArrayReadOperationV1::Count, ..
                        } if *receiver == value)
                        || matches!(instruction, MirInstruction::ArrayResidenceRelease { value: released } if *released == value)));
                if !allowed {
                    return Err("map-opaque-escape");
                }
                *uses.entry(value).or_default() += 1;
            }
        }
        if block
            .return_env
            .as_ref()
            .is_some_and(|env| env.iter().any(|v| results.contains_key(v) || direct_maps.contains(v)))
        {
            return Err("map-opaque-escape");
        }
    }
    if counted_borrows.keys().any(|value| borrow_uses.get(value) != Some(&1)) {
        return Err("map-counted-borrow-escape");
    }
    // These temporaries have one immediate consumer in this source cohort.
    // Fresh/nested child evaluation and its cancellation edges are not admitted.
    for (value, (kind, producer)) in &results {
        if *kind == Kind::Map || *kind == Kind::TextView || *kind == Kind::Handle {
            continue;
        }
        let Some(MirInstruction::Invoke { normal_landing, .. }) =
            function.blocks[producer].terminator.as_ref()
        else {
            unreachable!()
        };
        let normal = function
            .blocks
            .get(normal_landing)
            .ok_or("map-normal-missing")?;
        let immediate = matches!(normal.terminator.as_ref(),
            Some(MirInstruction::Invoke { operation: InvokeOperation::Map(Map::InstallIndexed { key, .. } | Map::InstallCounted { key, .. } | Map::InstallValue { key, .. } | Map::InstallText { key, .. } | Map::InstallEmptyArray { key, .. } | Map::InstallBorrowedArray { key, .. }), .. })
                if *kind == Kind::MapKey && key == value)
            || matches!(normal.terminator.as_ref(),
            Some(MirInstruction::Invoke { operation: InvokeOperation::Map(Map::EndOutcome { outcome }), .. })
                if *kind == Kind::MapOutcome && outcome == value);
        let view_immediate = matches!(normal.terminator.as_ref(),
            Some(MirInstruction::Invoke { operation: InvokeOperation::Map(Map::MapGetText { map, .. }), .. })
                if *kind == Kind::MapView && map == value);
        if *kind == Kind::MapView {
            if normal.instructions.len() != 1 || !view_immediate || uses.get(value) != Some(&1) {
                return Err("map-view-not-immediate");
            }
            continue;
        }
        if normal.instructions.len() != 1 || !immediate || uses.get(value) != Some(&1) {
            return Err("map-temporary-consumption");
        }
    }
    visit(
        function,
        function.entry_block,
        BTreeSet::new(),
        &results,
        &direct_maps,
        has_counted_store,
        &mut BTreeMap::new(),
        &mut BTreeSet::new(),
    )
}

fn visit(
    function: &MirFunction,
    id: BasicBlockId,
    live: BTreeSet<ValueId>,
    results: &Results,
    direct_maps: &BTreeSet<ValueId>,
    has_counted_store: bool,
    seen: &mut BTreeMap<BasicBlockId, BTreeSet<ValueId>>,
    active: &mut BTreeSet<BasicBlockId>,
) -> Result<(), &'static str> {
    // Explicit DFS stack keeps long straight-line Map programs off the Rust stack.
    let mut pending = vec![(id, live, false)];
    while let Some((id, mut live, leaving)) = pending.pop() {
        if leaving {
            active.remove(&id);
            continue;
        }
        if active.contains(&id) && (direct_maps.is_empty() || !live.is_empty())
            && !(has_counted_store && live.iter().all(|value| results[value].0 == Kind::Map))
        {
            return Err("map-lifetime-cycle");
        }
        if let Some(previous) = seen.get(&id) {
            if previous != &live {
                return Err("map-lifetime-join");
            }
            continue;
        }
        seen.insert(id, live.clone());
        active.insert(id);
        let block = function.blocks.get(&id).ok_or("map-block-missing")?;
        let term = block.terminator.as_ref().ok_or("map-terminator-missing")?;
        for instruction in &block.instructions {
            match instruction {
                MirInstruction::ArrayRead { receiver, .. }
                    if results.get(receiver).is_some_and(|r| r.0 == Kind::Handle)
                        && !live.contains(receiver) => return Err("map-get-not-live"),
                MirInstruction::ArrayResidenceRelease { value }
                    if results.get(value).is_some_and(|r| r.0 == Kind::Handle)
                        && !live.remove(value) => return Err("map-end-not-live"),
                _ => {}
            }
        }
        if let MirInstruction::Invoke {
            operation: InvokeOperation::FieldSet {
                mode: crate::mir::instruction::FieldSetModeV1::DYNAMIC_MAP_INITIALIZE,
                value, .. }, ..
        } = term {
            if !live.contains(value) { return Err("map-install-not-live"); }
        }
        if let MirInstruction::Invoke {
            operation: InvokeOperation::Map(operation),
            ..
        } = term
        {
            match operation {
                Map::End { map } if !live.remove(map) => return Err("map-end-not-live"),
                Map::CheckedGetI64 { map, .. } | Map::BorrowCounted { map, .. } | Map::ArrayLength { map, .. }
                    if !live.contains(map) && !is_map_param(function, map) && !direct_maps.contains(map) =>
                {
                    return Err("map-get-not-live")
                }
                Map::ArrayIndexMap { map, .. } => {
                    if !live.contains(map) && !is_map_param(function, map) {
                        return Err("map-array-index-not-live");
                    }
                }
                Map::MapGetText { map, .. } if !live.remove(map) => {
                    return Err("map-text-view-not-live")
                }
                Map::InstallIndexed { map, .. }
                | Map::InstallCounted { map, .. }
                | Map::InstallValue { map, .. }
                | Map::InstallText { map, .. }
                | Map::InstallEmptyArray { map, .. }
                    if !live.contains(map) && !direct_maps.contains(map) =>
                {
                    return Err("map-install-not-live")
                }
                Map::InstallBorrowedArray { map, elements, .. } => {
                    if !live.contains(map) {
                        return Err("map-install-not-live");
                    }
                    if elements
                        .iter()
                        .any(|element| !live.contains(element) && !is_map_param(function, element))
                    {
                        return Err("map-borrowed-array-element-not-live");
                    }
                }
                _ => {}
            }
        }
        // A returned Map lease transfers to the caller's out storage here;
        // it is consumed by the boundary, not by an End in this function.
        if let MirInstruction::Return {
            value: Some(returned),
        } = term
        {
            if results.get(returned).is_some_and(|r| r.0 == Kind::Map) && !live.remove(returned) {
                return Err("map-return-not-live");
            }
        }
        let targets = block.successors_from_terminator();
        if targets.is_empty() && !live.is_empty() {
            return Err("map-missing-end");
        }
        pending.push((id, BTreeSet::new(), true));
        for target in targets.into_iter().rev() {
            let mut next = live.clone();
            if let MirInstruction::Invoke {
                operation: InvokeOperation::FieldSet {
                    mode: crate::mir::instruction::FieldSetModeV1::DYNAMIC_MAP_INITIALIZE,
                    value, .. }, normal_landing, ..
            } = term {
                // Empty validation makes every Fault precommit; only Normal
                // transfers the candidate to the field's sole residence.
                if *normal_landing == target { next.remove(value); }
            }
            if matches!(term, MirInstruction::Invoke {
                operation, normal_landing, ..
            } if *normal_landing == target
                && !matches!(operation, InvokeOperation::Map(Map::New { placement: MapPlacementV1::DirectCounted }))
                && (matches!(operation.normal_result_kind(), Some(Kind::Map | Kind::MapView))
                || matches!(operation, InvokeOperation::Map(Map::FieldKeys { .. }))))
            {
                let mut values = results.iter().filter(|(_, (kind, producer))| {
                    matches!(*kind, Kind::Map | Kind::MapView | Kind::Handle) && *producer == id
                });
                let (&value, _) = values.next().ok_or("map-result-missing")?;
                if values.next().is_some() || !next.insert(value) {
                    return Err("map-result-duplicate");
                }
            }
            pending.push((target, next, false));
        }
    }
    Ok(())
}
