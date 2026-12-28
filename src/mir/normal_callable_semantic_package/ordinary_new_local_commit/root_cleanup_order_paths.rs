//! Independently walk MIR paths against the SAME retained source obligation order.
//! Recorded MIR cannot shorten the expected Normal or Fault sequences.
use super::super::physical_boundary::FinishedBindings;
use super::super::root_home::{HomeCleanupActionV1, RootHomeCleanupOrderV1, RootHomeExitEntry};
use super::*;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate(
    function: &MirFunction,
    bindings: &Bindings,
    entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1,
    projection: Option<&FinishedBindings>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<(), String> {
    validate_with_packet_projection_v1(function, bindings, entry, order, projection, projection, text_arrays)
}

/// Root storage may already be rebound while the same source packet retains
/// its original coordinates. Never remap a finalized root binding twice.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_with_packet_projection_v1(
    function: &MirFunction, bindings: &Bindings, entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1, projection: Option<&FinishedBindings>,
    packet_projection: Option<&FinishedBindings>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<(), String> {
    let coordinate = |id| match projection {
        Some(p) => p
            .destination(id)
            .ok_or_else(|| fault("ordered-path/missing-projection")),
        None => Ok(id),
    };
    let binding = |row: &(BasicBlockId, MirInstruction)| match projection {
        Some(p) => p
            .binding(row.0, &row.1)?
            .ok_or_else(|| fault("ordered-path/missing-binding")),
        None => Ok(row.clone()),
    };
    let (mut clean, acquisition, frame, result) = match entry {
        RootHomeExitEntry::Call {
            invoke,
            projection: result_projection,
            ..
        }
        | RootHomeExitEntry::MapGet {
            invoke,
            projection: result_projection,
            ..
        } => {
            let (_, invoke) = binding(invoke)?;
            let (_, projected) = binding(result_projection)?;
            let MirInstruction::Invoke { operation, .. } = &invoke else {
                return Err(fault("ordered-path/ingress"));
            };
            let kind = order.ingress_result_for_entry(entry)
                .ok_or_else(|| fault("ordered-path/ingress-result-missing"))?;
            let (fault_frame, normal_landing, fault_landing) =
                call::check_invoke_result(&invoke, kind).ok_or_else(|| {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[root-cleanup/ingress] function={} expected={kind:?} operation={operation:?}", function.signature.name);
                    }
                    fault("ordered-path/ingress-kind")
                })?;
            let MirInstruction::InvokeNormalResult { dst, .. } = projected else {
                return Err(fault("ordered-path/result"));
            };
            (
                normal_landing,
                Some(fault_landing),
                Some(fault_frame),
                Some(dst),
            )
        }
        RootHomeExitEntry::Plain { .. } => {
            let start = bindings
                .last()
                .ok_or_else(|| fault("ordered-path/entry"))?
                .0;
            let result = bindings
                .iter()
                .find_map(|(_, i)| match i {
                    MirInstruction::Return { value } => Some(*value),
                    _ => None,
                })
                .ok_or_else(|| fault("ordered-path/return"))?;
            let frame = bindings.iter().find_map(|(_, i)| match i {
                MirInstruction::Invoke { fault_frame, .. } => Some(*fault_frame),
                _ => None,
            });
            (coordinate(start)?, order.borrowed_expression_fault_v1()
                .map(|(entry, _)| coordinate(entry)).transpose()?, frame, result)
        }
    };
    // Root argument cleanup is owned by the same lexical packet, separately
    // checked against its source arguments. Home order begins at its suffixes.
    let acquisition = if let RootHomeExitEntry::Call {
        row: crate::mir::normal_callable_semantic_package::RootCallDispositionV1::Lexical(packet), ..
    } = entry {
        if let Some((normal, fault)) = packet.root_cleanup_suffixes_v1(packet_projection)? {
            clean = normal;
            Some(fault)
        } else { acquisition }
    } else { acquisition };
    if let Some(acquisition) = acquisition {
        if crate::config::env::builder_debug_enabled() {
            let kind = match entry {
                RootHomeExitEntry::Call { invoke, .. } => format!("Call invoke={:?}", invoke),
                RootHomeExitEntry::MapGet { invoke, .. } => format!("MapGet invoke={:?}", invoke),

                RootHomeExitEntry::Plain { .. } => "Plain".to_owned(),
            };
            eprintln!("[ordered-path] function={} entry={kind} acquisition_fault={acquisition:?}", function.signature.name);
        }
        pending(function, acquisition, &order.acquisition_fault(), frame, text_arrays)?;
    }
    let normal: Vec<_> = order.normal().iter().map(|origin| origin.operation().clone()).collect();
    let residuals = (0..normal.len()).map(|step| order.fault_after_normal_step(step)
        .map(|rows| rows.into_iter().map(|origin| origin.operation().clone()).collect()))
        .collect::<Result<Vec<Vec<_>>, _>>()?;
    let planned_arrays = planned_array_releases(normal.iter().chain(residuals.iter().flatten()), text_arrays);
    let (cursor, _) = normal_steps_with_resolver_v2(
        function,
        clean,
        &normal,
        &residuals,
        frame,
        None,
        &planned_arrays,
        &mut |_, operation| Ok(operation.clone()),
        &mut |_, _, _| Ok(true),
    )?;
    clean = cleanup_terminal(function, cursor, None, &planned_arrays)?;
    if terminal(function, clean)? != &(MirInstruction::Return { value: result }) {
        return Err(fault("ordered-path/normal-terminal"));
    }
    Ok(())
}
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn terminal(function: &MirFunction, id: BasicBlockId) -> Result<&MirInstruction, String> {
    match function.blocks.get(&id).and_then(|block| block.terminator.as_ref()) {
        Some(terminal) => Ok(terminal),
        None => {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[ordered-path-missing-node] function={} block={id:?} present={} instructions={:?}",
                    function.signature.name, function.blocks.contains_key(&id),
                    function.blocks.get(&id).map(|block| &block.instructions));
            }
            Err(fault("ordered-path/missing-node"))
        }
    }
}
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn skip_until(
    function: &MirFunction, mut id: BasicBlockId, stop: Option<BasicBlockId>,
) -> Result<BasicBlockId, String> {
    let mut visited = BTreeSet::new();
    loop {
        if Some(id) == stop { return Ok(id); }
        if !visited.insert(id) {
            return Err(fault("ordered-path/cycle"));
        }
        match terminal(function, id)? {
            MirInstruction::Jump {
                target,
                edge_args: None,
            } => id = *target,
            _ => return Ok(id),
        }
    }
}
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn release(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &InvokeOperation,
    frame: Option<crate::mir::ValueId>,
) -> Result<(BasicBlockId, BasicBlockId), String> {
    match terminal(function, id)? {
        MirInstruction::Invoke {
            operation,
            fault_frame,
            normal_landing,
            fault_landing,
        } if operation == expected && Some(*fault_frame) == frame => {
            Ok((*normal_landing, *fault_landing))
        }
        other => {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[ordered-path] block={id:?} expected={expected:?} frame={frame:?} found={other:?}");
            }
            Err(fault("ordered-path/operation"))
        }
    }
}
// Raw expression validation can visit an unwind before the later Text append
// exists in the MIR. Keep the Array origins named by the retained cleanup plan.
fn planned_array_releases<'plan>(
    steps: impl IntoIterator<Item = &'plan HomeCleanupActionV1>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
) -> BTreeSet<crate::mir::ValueId> {
    steps.into_iter().filter_map(|action| match action {
        HomeCleanupActionV1::ArrayRelease(value) => Some(*value),
        HomeCleanupActionV1::Invoke(_) | HomeCleanupActionV1::GuardedInvoke { .. } => None,
    }).chain(text_arrays.iter().copied()).collect()
}

// CFG finishing can merge release effects into their predecessor or into
// the block that contains the next Invoke/Return. Keep the effect position.
#[derive(Clone, Copy, PartialEq, Eq)]
struct CleanupCursor {
    block: BasicBlockId,
    next: usize,
}

impl CleanupCursor {
    fn at(block: BasicBlockId) -> Self {
        Self { block, next: 0 }
    }

    fn next_release<'f>(
        self,
        function: &'f MirFunction,
        planned_arrays: &BTreeSet<crate::mir::ValueId>,
    ) -> Result<Option<(usize, &'f MirInstruction)>, String> {
        let block = function
            .blocks
            .get(&self.block)
            .ok_or_else(|| fault("ordered-path/missing-node"))?;
        Ok(block.instructions.iter().enumerate().skip(self.next)
            .find(|(_, row)| matches!(row, MirInstruction::ArrayResidenceRelease { value }
                if planned_arrays.contains(value))))
    }

    fn skip_forwarding(
        mut self,
        function: &MirFunction,
        stop: Option<BasicBlockId>,
        planned_arrays: &BTreeSet<crate::mir::ValueId>,
    ) -> Result<Self, String> {
        let mut visited = BTreeSet::new();
        loop {
            if Some(self.block) == stop || self.next_release(function, planned_arrays)?.is_some() {
                return Ok(self);
            }
            if !visited.insert(self.block) {
                return Err(fault("ordered-path/cycle"));
            }
            match terminal(function, self.block)? {
                MirInstruction::Jump {
                    target,
                    edge_args: None,
                } => self = Self::at(*target),
                _ => return Ok(self),
            }
        }
    }
}

fn cleanup_terminal(
    function: &MirFunction,
    cursor: CleanupCursor,
    stop: Option<BasicBlockId>,
    planned_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<BasicBlockId, String> {
    let cursor = cursor.skip_forwarding(function, stop, planned_arrays)?;
    if Some(cursor.block) != stop && cursor.next_release(function, planned_arrays)?.is_some() {
        return Err(fault("ordered-path/unexpected-array-release"));
    }
    Ok(cursor.block)
}

fn cleanup_step(
    function: &MirFunction,
    cursor: CleanupCursor,
    expected: &HomeCleanupActionV1,
    frame: Option<crate::mir::ValueId>,
    planned_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<(CleanupCursor, Option<BasicBlockId>, Option<BasicBlockId>), String> {
    match (expected, cursor.next_release(function, planned_arrays)?) {
        (HomeCleanupActionV1::ArrayRelease(_), Some((index, row)))
            if expected.matches_instruction(row) =>
        {
            Ok((
                CleanupCursor {
                    next: index + 1,
                    ..cursor
                },
                None,
                None,
            ))
        }
        (HomeCleanupActionV1::Invoke(operation), None) => {
            let (normal, fault_edge) = release(function, cursor.block, operation, frame)?;
            Ok((CleanupCursor::at(normal), Some(fault_edge), None))
        }
        (HomeCleanupActionV1::GuardedInvoke { condition, operation }, None) => {
            let MirInstruction::Branch {
                condition: actual, then_bb, else_bb, then_edge_args: None, else_edge_args: None,
            } = terminal(function, cursor.block)? else {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[ordered-path] guard {:?}: expected {expected:?}, found {:?}", cursor.block, terminal(function, cursor.block)?);
                }
                return Err(fault("ordered-path/operation"));
            };
            if condition != actual || then_bb == else_bb {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[ordered-path] guard {:?}: expected {condition:?}, found {actual:?}; targets {then_bb:?}/{else_bb:?}", cursor.block);
                }
                return Err(fault("ordered-path/operation"));
            }
            let invoked = cleanup_terminal(
                function, CleanupCursor::at(*then_bb), None, planned_arrays,
            )?;
            let (normal, fault_edge) = release(function, invoked, operation, frame)?;
            let joined = CleanupCursor::at(normal).skip_forwarding(
                function, Some(*else_bb), planned_arrays,
            )?;
            if joined != CleanupCursor::at(*else_bb) {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[ordered-path] guard {:?} joins {:?}, expected {else_bb:?}", cursor.block, joined.block);
                }
                return Err(fault("ordered-path/operation"));
            }
            Ok((joined, Some(fault_edge), Some(invoked)))
        }
        _ => Err(fault("ordered-path/operation")),
    }
}

fn pending(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &[super::super::root_home::RootHomeReleaseOriginV1],
    frame: Option<crate::mir::ValueId>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<(), String> {
    pending_operations(function, id, &expected.iter().map(|origin| origin.operation().clone()).collect::<Vec<_>>(), frame, text_arrays).map(drop)
}

/// Reused by body-expression prefixes, whose source includes String End before
/// the same prior-Home unwind. Expected operations never come from MIR census.
/// A source-issued Fault order checked on the physical edges of a retained
/// emission. Only the original writer's bindings may be lent for those edges.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn prove_recorded_fault_order_v1(
    function: &MirFunction,
    projection: &FinishedBindings,
    fault: BasicBlockId,
    frame: ValueId,
    expected: &[HomeCleanupActionV1],
    array_releases: &BTreeSet<ValueId>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let fault = projection.destination(fault).ok_or_else(|| freeze("emission-binding-drift"))?;
    pending_operations(
        function, fault, expected, Some(frame), array_releases,
    )
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn lend_recorded_text_ends_v1(
    projection: &FinishedBindings,
    bindings: &[(BasicBlockId, MirInstruction)],
    covered: &BTreeSet<BasicBlockId>,
    originals: &mut Vec<(BasicBlockId, MirInstruction)>,
) -> Result<(), String> {
    for binding in bindings.iter().filter(|binding| is_recorded_text_end_v1(binding)) {
        let finished = projection.required_binding(binding, || freeze("emission-binding-drift"))?;
        if covered.contains(&finished.0) && !originals.contains(binding) {
            originals.push(binding.clone());
        }
    }
    Ok(())
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn is_recorded_text_end_v1((_, instruction): &(BasicBlockId, MirInstruction)) -> bool {
    if let MirInstruction::Invoke { operation, .. } = instruction {
        return is_conditional_text_end_v1(operation);
    }
    false
}
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn is_conditional_text_end_v1(operation: &InvokeOperation) -> bool {
    use crate::mir::instruction::StringInvokeOperation;
    matches!(operation, InvokeOperation::String(StringInvokeOperation::EndIfOwned { .. }))
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn pending_operations(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &[HomeCleanupActionV1],
    frame: Option<crate::mir::ValueId>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let planned_arrays = planned_array_releases(expected, text_arrays);
    pending_operations_with_resolver_v2(
        function, id, expected, frame, None, &planned_arrays, &mut |_, operation| Ok(operation.clone()),
    )
}

fn pending_operations_with_resolver_v2(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &[HomeCleanupActionV1],
    frame: Option<crate::mir::ValueId>,
    stop: Option<BasicBlockId>,
    planned_arrays: &BTreeSet<crate::mir::ValueId>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let mut consumed = BTreeSet::new();
    let mut cursor = CleanupCursor::at(id);
    for operation in expected {
        cursor = cursor.skip_forwarding(function, stop, planned_arrays)?;
        if Some(cursor.block) == stop {
            return Err(fault("ordered-path/fault-continuation"));
        }
        consumed.insert(cursor.block);
        let expected = resolve(cursor.block, operation)?;
        let (normal, fault_edge, invoked) = cleanup_step(function, cursor, &expected, frame, planned_arrays)?;
        consumed.extend(invoked);
        cursor = normal.skip_forwarding(function, stop, planned_arrays)?;
        if Some(cursor.block) == stop {
            return Err(fault("ordered-path/fault-continuation"));
        }
        if let Some(fault_edge) = fault_edge {
            if CleanupCursor::at(fault_edge).skip_forwarding(function, stop, planned_arrays)? != cursor {
                return Err(fault("ordered-path/fault-outcomes"));
            }
        }
    }
    let id = cleanup_terminal(function, cursor, stop, planned_arrays)?;
    if Some(id) == stop {
        return Err(fault("ordered-path/fault-continuation"));
    }
    if !matches!(terminal(function, id)?, MirInstruction::ReturnFault { fault_frame } if Some(*fault_frame) == frame)
    {
        return Err(fault("ordered-path/fault-terminal"));
    }
    Ok(consumed)
}

/// One Normal/Fault walk for root exits and infallible Loop continuations.
/// The callback lends an original operation's exact per-origin SSA projection;
/// it never selects the expected source operation by inspecting MIR.
fn normal_steps_with_resolver_v2(
    function: &MirFunction,
    clean: BasicBlockId,
    normal: &[HomeCleanupActionV1],
    residuals: &[Vec<HomeCleanupActionV1>],
    frame: Option<crate::mir::ValueId>,
    stop: Option<BasicBlockId>,
    planned_arrays: &BTreeSet<crate::mir::ValueId>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    check_normal: &mut impl FnMut(usize, BasicBlockId, &HomeCleanupActionV1) -> Result<bool, String>,
) -> Result<(CleanupCursor, BTreeSet<BasicBlockId>), String> {
    if normal.len() != residuals.len() { return Err(fault("ordered-path/residual-census")); }
    let mut covered = BTreeSet::new();
    let mut cursor = CleanupCursor::at(clean);
    for (step, (expected, residual)) in normal.iter().zip(residuals).enumerate() {
        cursor = cursor.skip_forwarding(function, stop, planned_arrays)?;
        if Some(cursor.block) == stop && cursor.next_release(function, planned_arrays)?.is_none() {
            return Err(fault("ordered-path/early-continuation"));
        }
        let cover = check_normal(step, cursor.block, expected)?;
        let operation = resolve(cursor.block, expected)?;
        let (next, fault_edge, invoked) = cleanup_step(function, cursor, &operation, frame, planned_arrays)?;
        if cover {
            covered.insert(cursor.block);
            covered.extend(invoked);
        }
        if let Some(fault_edge) = fault_edge {
            covered.extend(pending_operations_with_resolver_v2(
                function, fault_edge, residual, frame, stop, planned_arrays, resolve,
            )?);
        }
        cursor = next;
    }
    Ok((cursor, covered))
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_to_continuation_v2(
    function: &MirFunction,
    entry: BasicBlockId,
    continuation: BasicBlockId,
    normal: &[HomeCleanupActionV1],
    residuals: &[Vec<HomeCleanupActionV1>],
    frame: Option<crate::mir::ValueId>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
    check_normal: &mut impl FnMut(usize, BasicBlockId, &HomeCleanupActionV1) -> Result<bool, String>,
    continuation_error: Option<&str>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let planned_arrays = planned_array_releases(normal.iter().chain(residuals.iter().flatten()), text_arrays);
    let (clean, covered) = normal_steps_with_resolver_v2(
        function, entry, normal, residuals, frame, Some(continuation), &planned_arrays, resolve, check_normal,
    )?;
    if cleanup_terminal(function, clean, Some(continuation), &planned_arrays)? != continuation {
        return Err(continuation_error.map_or_else(|| fault("ordered-path/normal-continuation"), freeze));
    }
    Ok(covered)
}
