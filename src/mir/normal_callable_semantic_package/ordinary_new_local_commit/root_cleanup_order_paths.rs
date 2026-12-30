//! Independently walk MIR paths against the SAME retained source obligation order.
//! Recorded MIR cannot shorten the expected Normal or Fault sequences.
use super::super::physical_boundary::FinishedBindings;
use super::super::root_home::{HomeCleanupActionV1, RootHomeCleanupOrderV1, RootHomeExitEntry};
use super::*;
use crate::mir::builder::BodyFaultExit;
use std::rc::Rc;

pub(in crate::mir) use super::BodyFaultPath;

#[derive(Debug, Clone, PartialEq)]
struct CheckedStep {
    start: CleanupCursor,
    operation: HomeCleanupActionV1,
    guarded_invoke: Option<BasicBlockId>,
    direct_array_form: bool,
}

#[derive(Debug, PartialEq)]
pub(super) struct CheckedEntrance {
    steps: Rc<[CheckedStep]>,
    frame: Option<ValueId>,
    end: CleanupCursor,
    exit: BodyFaultExit,
}

#[derive(Debug)]
pub(super) struct CheckedSuffix {
    steps: Rc<[CheckedStep]>,
    from: usize,
    end: CleanupCursor,
    exit: Rc<BodyFaultExit>,
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate(
    function: &MirFunction,
    bindings: &Bindings,
    entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1,
    projection: Option<&FinishedBindings>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<(), String> {
    validate_with_packet_projection_v1(function, bindings, entry, order, projection, projection, text_arrays, fault_exit)
}

/// Root storage may already be rebound while the same source packet retains
/// its original coordinates. Never remap a finalized root binding twice.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_with_packet_projection_v1(
    function: &MirFunction, bindings: &Bindings, entry: &RootHomeExitEntry,
    order: &RootHomeCleanupOrderV1, projection: Option<&FinishedBindings>,
    packet_projection: Option<&FinishedBindings>,
    text_arrays: &BTreeSet<crate::mir::ValueId>,
    fault_exit: &BodyFaultPath<'_>,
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
            let (origin, invoke) = binding(invoke)?;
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
                Some((origin, fault_landing)),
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
            (coordinate(start)?, None, frame, result)
        }
    };
    // Root argument cleanup is owned by the same lexical packet, separately
    // checked against its source arguments. Home order begins at its suffixes.
    let argument_suffixes = match entry {
        RootHomeExitEntry::Call {
            row: crate::mir::normal_callable_semantic_package::RootCallDispositionV1::Lexical(packet), ..
        } => packet.root_cleanup_suffixes_v1(packet_projection)?,
        _ => None,
    };
    let fault_ops: Vec<_> = order.full().iter().map(|origin| origin.operation().clone()).collect();
    let private = order.full().iter().rposition(|origin| origin.binding().is_none())
        .map_or(0, |index| index + 1);
    let moving = order.return_hold_value_v1();
    let cutoff = HomeCleanupActionV1::settled_suffix(&fault_ops, private, moving.as_slice());
    let private_steps = |indices: &[usize]| indices.partition_point(|index| *index < cutoff);
    if let Some((normal, _)) = argument_suffixes {
        clean = normal;
    } else if let Some((origin, landing)) = acquisition {
        pending(function, landing, &order.acquisition_fault(), frame, &fault_exit.from_invoke(origin).with_private_steps(private_steps(order.acquisition_fault_indices())))?;
    }
    let normal: Vec<_> = order.normal().iter().map(|origin| origin.operation().clone()).collect();
    let mut residuals = Vec::with_capacity(normal.len());
    let mut residual_private = Vec::with_capacity(normal.len());
    for step in 0..normal.len() {
        let indices = order.fault_indices_after_normal_step(step)?;
        residual_private.push(private_steps(&indices));
        residuals.push(indices.into_iter().map(|index| fault_ops[index].clone()).collect());
    }
    let planned_arrays = planned_array_releases(normal.iter().chain(residuals.iter().flatten()), text_arrays);
    let mut walk = CleanupWalk { function, mode: CleanupMode::Normal(&planned_arrays) };
    let (cursor, _) = normal_steps_with_resolver_v2(
        &mut walk,
        clean,
        &normal,
        &residuals,
        frame,
        None,
        &mut |_, operation| Ok(operation.clone()),
        &mut |_, _, _| Ok(true),
        &fault_exit.clone().with_residual_private_steps(residual_private),
    )?;
    clean = walk.end(cursor, None)?;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CleanupCursor {
    block: BasicBlockId,
    next: usize,
}

impl CleanupCursor {
    fn at(block: BasicBlockId) -> Self {
        Self { block, next: 0 }
    }

    fn require_prefix(self, until: usize, authorized: &BTreeSet<(BasicBlockId, usize)>) -> Result<(), String> {
        if (self.next..until).any(|index| !authorized.contains(&(self.block, index))) {
            return Err(fault("ordered-path/operation"));
        }
        Ok(())
    }
}

enum CleanupMode<'a> {
    Normal(&'a BTreeSet<ValueId>),
    Fault {
        prefix: &'a BTreeSet<(BasicBlockId, usize)>,
        trace: FaultTrace,
    },
}

struct CleanupWalk<'f, 'a> {
    function: &'f MirFunction,
    mode: CleanupMode<'a>,
}

impl<'f> CleanupWalk<'f, '_> {
    fn next_release(&self, cursor: CleanupCursor) -> Result<Option<(usize, &'f MirInstruction)>, String> {
        let block = self.function.blocks.get(&cursor.block)
            .ok_or_else(|| fault("ordered-path/missing-node"))?;
        Ok(block.instructions.iter().enumerate().skip(cursor.next).find(|(_, row)| {
            let MirInstruction::ArrayResidenceRelease { value } = row else { return false };
            match self.mode {
                CleanupMode::Normal(planned) => planned.contains(value),
                CleanupMode::Fault { .. } => true,
            }
        }))
    }

    fn require_prefix(&self, cursor: CleanupCursor, until: usize) -> Result<(), String> {
        if let CleanupMode::Fault { prefix, .. } = self.mode {
            cursor.require_prefix(until, prefix)?;
        }
        Ok(())
    }

    fn follow_jump(&mut self, source: BasicBlockId, target: BasicBlockId) {
        if let CleanupMode::Fault { trace, .. } = &mut self.mode {
            trace.follow(source, 0, target);
            if trace.guard_owned.contains_key(&source) {
                trace.guard_edge(target, Some((source, 0)));
            }
        }
    }

    fn skip_forwarding(
        &mut self,
        mut cursor: CleanupCursor,
        stop: Option<BasicBlockId>,
    ) -> Result<CleanupCursor, String> {
        let mut visited = BTreeSet::new();
        while Some(cursor.block) != stop && self.next_release(cursor)?.is_none() {
            if !visited.insert(cursor.block) {
                return Err(fault("ordered-path/cycle"));
            }
            let MirInstruction::Jump { target, edge_args: None } = terminal(self.function, cursor.block)?
                else { break };
            self.require_prefix(cursor, self.function.blocks[&cursor.block].instructions.len())?;
            self.follow_jump(cursor.block, *target);
            cursor = CleanupCursor::at(*target);
        }
        Ok(cursor)
    }

    fn end(&mut self, cursor: CleanupCursor, stop: Option<BasicBlockId>) -> Result<BasicBlockId, String> {
        let cursor = self.skip_forwarding(cursor, stop)?;
        if Some(cursor.block) != stop && self.next_release(cursor)?.is_some() {
            return Err(fault("ordered-path/unexpected-array-release"));
        }
        Ok(cursor.block)
    }

    fn invoke(
        &mut self, id: BasicBlockId, expected: &InvokeOperation, frame: Option<ValueId>,
    ) -> Result<(BasicBlockId, BasicBlockId), String> {
        let (normal, fault_edge) = release(self.function, id, expected, frame)?;
        if let CleanupMode::Fault { trace, .. } = &mut self.mode {
            trace.effect(id, self.function.blocks[&id].instructions.len());
            trace.follow(id, 0, normal);
            trace.follow(id, 1, fault_edge);
        }
        Ok((normal, fault_edge))
    }

    fn step(
        &mut self,
        cursor: CleanupCursor,
        expected: &HomeCleanupActionV1,
        frame: Option<ValueId>,
    ) -> Result<(CleanupCursor, Option<BasicBlockId>, Option<BasicBlockId>), String> {
        let next_release = self.next_release(cursor)?;
        let end = next_release.map_or(self.function.blocks[&cursor.block].instructions.len(), |(index, _)| index);
        self.require_prefix(cursor, end)?;
        match (expected, next_release) {
            (HomeCleanupActionV1::ArrayRelease(_), Some((index, row)))
                if expected.matches_instruction(row) =>
            {
                if let CleanupMode::Fault { trace, .. } = &mut self.mode {
                    trace.effect(cursor.block, index);
                }
                Ok((CleanupCursor { next: index + 1, ..cursor }, None, None))
            }
            (HomeCleanupActionV1::Invoke(operation), None) => {
                let (normal, fault_edge) = self.invoke(cursor.block, operation, frame)?;
                Ok((CleanupCursor::at(normal), Some(fault_edge), None))
            }
            (HomeCleanupActionV1::GuardedInvoke { condition, operation }, None) => {
                let MirInstruction::Branch {
                    condition: actual, then_bb, else_bb, then_edge_args: None, else_edge_args: None,
                } = *terminal(self.function, cursor.block)? else {
                    return Err(fault("ordered-path/operation"));
                };
                if *condition != actual || then_bb == else_bb {
                    return Err(fault("ordered-path/operation"));
                }
                if let CleanupMode::Fault { trace, .. } = &mut self.mode {
                    trace.follow(cursor.block, 0, then_bb);
                    trace.guard_edge(then_bb, Some((cursor.block, 0)));
                    trace.follow(cursor.block, 1, else_bb);
                }
                let invoked = self.end(CleanupCursor::at(then_bb), None)?;
                self.require_prefix(CleanupCursor::at(invoked), self.function.blocks[&invoked].instructions.len())?;
                let (normal, fault_edge) = self.invoke(invoked, operation, frame)?;
                let joined = self.skip_forwarding(CleanupCursor::at(normal), Some(else_bb))?;
                if joined != CleanupCursor::at(else_bb) {
                    return Err(fault("ordered-path/operation"));
                }
                Ok((joined, Some(fault_edge), Some(invoked)))
            }
            _ => Err(fault("ordered-path/operation")),
        }
    }
}

fn pending(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &[super::super::root_home::RootHomeReleaseOriginV1],
    frame: Option<crate::mir::ValueId>,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<(), String> {
    pending_operations(function, id, &expected.iter().map(|origin| origin.operation().clone()).collect::<Vec<_>>(), frame, fault_exit).map(drop)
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
    fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let fault = projection.destination(fault).ok_or_else(|| freeze("emission-binding-drift"))?;
    pending_operations(
        function, fault, expected, Some(frame), fault_exit,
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
    frame: Option<ValueId>,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    pending_operations_with_checkpoint(function, id, expected, frame, None, fault_exit)
}

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn pending_operations_with_checkpoint(
    function: &MirFunction, id: BasicBlockId, expected: &[HomeCleanupActionV1],
    frame: Option<ValueId>, checkpoint: Option<(usize, BasicBlockId)>, fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    pending_operations_with_resolver_v2(
        function, id, expected, frame, None, checkpoint, &mut |_, action| Ok(action.clone()),
        false, fault_exit,
    )
}

/// Original Array receipts require a direct first step and a dedicated Jump
/// after each inline release. Seal can pack inline releases in the final CFG.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn check_array_fault(
    function: &MirFunction,
    start: BasicBlockId,
    frame: ValueId,
    unclaimed: Option<ValueId>,
    expected: &[HomeCleanupActionV1],
    projected: bool,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let expected: Vec<_> = unclaimed.into_iter().map(HomeCleanupActionV1::ArrayRelease)
        .chain(expected.iter().cloned()).collect();
    pending_operations_with_resolver_v2(
        function, start, &expected, Some(frame), None, None, &mut |_, action| Ok(action.clone()),
        !projected, &fault_exit.clone().with_private_steps(fault_exit.private_steps + usize::from(unclaimed.is_some())),
    )
}

fn fault_terminal(
    function: &MirFunction,
    cursor: CleanupCursor,
    frame: Option<ValueId>,
    stop: Option<BasicBlockId>,
    expected: &BodyFaultExit,
) -> Result<(), String> {
    let id = cursor.block;
    if Some(id) == stop {
        return Err(fault("ordered-path/fault-continuation"));
    }
    let block = function.blocks.get(&id).ok_or_else(|| fault("ordered-path/missing-node"))?;
    if expected.allocation_failure.as_ref().is_some_and(|(failed, _)| *failed == id)
        || &block.instructions[cursor.next..] != expected.outer.as_slice()
        || !matches!(block.terminator, Some(MirInstruction::ReturnFault { fault_frame }) if Some(fault_frame) == frame)
    {
        return Err(fault("ordered-path/fault-terminal"));
    }
    Ok(())
}

fn pending_operations_with_resolver_v2(
    function: &MirFunction,
    id: BasicBlockId,
    expected: &[HomeCleanupActionV1],
    frame: Option<ValueId>,
    stop: Option<BasicBlockId>,
    checkpoint: Option<(usize, BasicBlockId)>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    direct_array_steps: bool,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let mut consumed = BTreeSet::new();
    if fault_exit.scope.is_some_and(|original| !std::ptr::eq(original, function)) {
        return Err(fault("ordered-path/foreign-function"));
    }
    let proofs = fault_exit.proofs();
    let localized_prefix = &*fault_exit.localized_prefix;
    let memo = fault_exit.scope.filter(|_| localized_prefix.is_empty() && checkpoint.is_none()
        && !expected.iter().any(|action| matches!(action, HomeCleanupActionV1::Invoke(InvokeOperation::ReclaimUnpublished { .. }))));
    let mut trace = FaultTrace::default();
    trace.incoming.entry(id).or_default();
    if let Some(source) = fault_exit.inlet {
        let block = function.blocks.get(&source).ok_or_else(|| fault("ordered-path/ingress"))?;
        if !matches!(block.terminator, Some(MirInstruction::Invoke { fault_frame, fault_landing, .. })
            if Some(fault_frame) == frame && fault_landing == id)
            || !block.out_edges().get(1).is_some_and(|edge| edge.args.is_none())
        {
            return Err(fault("ordered-path/ingress"));
        }
    }
    let mut walk = CleanupWalk {
        function,
        mode: CleanupMode::Fault { prefix: localized_prefix, trace },
    };
    let mut checked = Vec::new();
    let mut cursor = CleanupCursor::at(id);
    if !direct_array_steps {
        cursor = walk.skip_forwarding(cursor, stop)?;
    }
    let checkpoint = checkpoint.map(|(step, anchor)| {
        let mut boundary = CleanupWalk { function, mode: CleanupMode::Fault {
            prefix: localized_prefix, trace: FaultTrace::default(),
        } };
        Ok::<_, String>((step, boundary.skip_forwarding(CleanupCursor::at(anchor), stop)?))
    }).transpose()?;
    let mut new_steps = 0;
    let mut checked_terminal = false;
    for (offset, operation) in expected.iter().map(Some).chain(std::iter::once(None)).enumerate() {
        if checkpoint.is_some_and(|(step, anchor)| offset == step && cursor != anchor) {
            return Err(fault("ordered-path/cleanup-delimiters"));
        }
        if Some(cursor.block) == stop {
            return Err(fault("ordered-path/fault-continuation"));
        }
        if let Some((_, frame)) = memo.zip(frame).filter(|_| cursor.next == 0) {
            let remembered = proofs.borrow();
            // Every visited node of a cached suffix is in the trace. If stop was
            // ever in that trace, walk this suffix again to locate it precisely.
            if let Some(suffix) = remembered.heads.get(&(cursor.block, frame))
                .filter(|_| stop.is_none_or(|stop| !remembered.trace.incoming.contains_key(&stop))) {

                if *suffix.exit != fault_exit.exit {
                    return Err(fault("ordered-path/fault-terminal"));
                }
                let steps = &suffix.steps[suffix.from..];
                let rest = &expected[offset..];
                if steps.len() != rest.len() {
                    return Err(fault("ordered-path/operation"));
                }
                for (step, original) in steps.iter().zip(rest) {
                    if step.operation != resolve(step.start.block, original)?
                        || direct_array_steps && !step.direct_array_form
                    {
                        return Err(fault("ordered-path/operation"));
                    }
                    consumed.insert(step.start.block);
                    consumed.extend(step.guarded_invoke);
                }
                checked.extend_from_slice(steps);
                cursor = suffix.end;
                checked_terminal = true;
                break;
            }
        }
        let Some(operation) = operation else { break; };
        let start = cursor;
        consumed.insert(start.block);
        let expected = resolve(start.block, operation)?;
        if matches!(expected, HomeCleanupActionV1::Invoke(InvokeOperation::ReclaimUnpublished { .. })) {
            let CleanupMode::Fault { trace, .. } = &mut walk.mode else { unreachable!(); };
            let incoming = trace.incoming.get(&start.block).into_iter().flatten().copied();
            let direct = (start.block == id).then_some(fault_exit.inlet).flatten().map(|origin| (origin, 1));
            let mut candidates = incoming.chain(direct);
            let owner = candidates.next();
            if candidates.next().is_some() {
                return Err(fault("ordered-path/reclaim-entry"));
            }
            if owner.is_some() { trace.guard_edge(start.block, owner); }
        }
        let (normal, fault_edge, invoked) = walk.step(start, &expected, frame)?;
        consumed.extend(invoked);
        let body = &function.blocks[&start.block].instructions[start.next..];
        let exact_array_body = body.split_first().map_or(fault_edge.is_some(), |(row, later)| {
            fault_edge.is_none() && later.is_empty() && expected.matches_instruction(row)
        });
        cursor = if direct_array_steps && fault_edge.is_none() {
            let MirInstruction::Jump { target, edge_args: None } = terminal(function, start.block)? else {
                return Err(fault("ordered-path/operation"));
            };
            walk.follow_jump(start.block, *target);
            CleanupCursor::at(*target)
        } else {
            walk.skip_forwarding(normal, stop)?
        };
        let direct_array_form = exact_array_body
            && (fault_edge.is_some() || matches!(terminal(function, start.block)?,
                MirInstruction::Jump { target, edge_args: None } if cursor == CleanupCursor::at(*target)));
        if direct_array_steps && !direct_array_form {
            return Err(fault("ordered-path/operation"));
        }
        if let Some(fault_edge) = fault_edge {
            if walk.skip_forwarding(CleanupCursor::at(fault_edge), stop)? != cursor {
                return Err(fault("ordered-path/fault-outcomes"));
            }
        }
        if memo.is_some() || fault_exit.inlet.is_some() {
            checked.push(CheckedStep { start, operation: expected, guarded_invoke: invoked, direct_array_form });
            new_steps += 1;
        }
    }
    if !checked_terminal {
        fault_terminal(function, cursor, frame, stop, &fault_exit.exit)?;
    }
    let steps: Rc<[_]> = Rc::from(checked);
    let mut proofs = proofs.borrow_mut();
    if let Some(source) = fault_exit.inlet {
        let group = fault_exit.private_group.unwrap_or(source);
        if group != source {
            if proofs.entry_groups.insert((source, 1), group).is_some_and(|old| old != group) {
                return Err(fault("ordered-path/private-inlet"));
            }
        }
        if fault_exit.private_steps > steps.len() { return Err(fault("ordered-path/private-census")); }
        for step in steps.iter().take(fault_exit.private_steps) {
            if proofs.private_stages.insert(step.start.block, group).is_some_and(|old| old != group) {
                return Err(fault("ordered-path/private-inlet"));
            }
        }
        proofs.record_entry((source, 1, id), CheckedEntrance {
            steps: Rc::clone(&steps), frame, end: cursor, exit: fault_exit.exit.clone(),
        })?;
    }
    if let CleanupMode::Fault { trace, .. } = walk.mode {
        for (target, incoming) in trace.incoming {
            proofs.trace.incoming.entry(target).or_default().extend(incoming);
        }
        proofs.trace.effects.extend(trace.effects);
        for (target, edges) in trace.guard_owned {
            proofs.trace.guard_edge(target, edges);
        }
    }
    if let Some((_, frame)) = memo.zip(frame).filter(|_| new_steps > 0 || !checked_terminal) {
        let exit = Rc::new(fault_exit.exit.clone());
        for (from, step) in steps.iter().take(new_steps).enumerate() {
            if step.start.next == 0 {
                proofs.heads.entry((step.start.block, frame)).or_insert_with(|| CheckedSuffix {
                    steps: Rc::clone(&steps), from, end: cursor, exit: Rc::clone(&exit),
                });
            }
        }
        if cursor.next == 0 {
            proofs.heads.entry((cursor.block, frame)).or_insert_with(|| CheckedSuffix {
                from: steps.len(), steps, end: cursor, exit,
            });
        }
    }
    Ok(consumed)
}

/// One Normal/Fault walk for root exits and infallible Loop continuations.
/// The callback lends an original operation's exact per-origin SSA projection;
/// it never selects the expected source operation by inspecting MIR.
fn normal_steps_with_resolver_v2(
    walk: &mut CleanupWalk<'_, '_>,
    clean: BasicBlockId,
    normal: &[HomeCleanupActionV1],
    residuals: &[Vec<HomeCleanupActionV1>],
    frame: Option<crate::mir::ValueId>,
    stop: Option<BasicBlockId>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    check_normal: &mut impl FnMut(usize, BasicBlockId, &HomeCleanupActionV1) -> Result<bool, String>,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<(CleanupCursor, BTreeSet<BasicBlockId>), String> {
    if normal.len() != residuals.len() { return Err(fault("ordered-path/residual-census")); }
    let mut covered = BTreeSet::new();
    let mut cursor = CleanupCursor::at(clean);
    for (step, (expected, residual)) in normal.iter().zip(residuals).enumerate() {
        cursor = walk.skip_forwarding(cursor, stop)?;
        if Some(cursor.block) == stop && walk.next_release(cursor)?.is_none() {
            return Err(fault("ordered-path/early-continuation"));
        }
        let cover = check_normal(step, cursor.block, expected)?;
        let operation = resolve(cursor.block, expected)?;
        let (next, fault_edge, invoked) = walk.step(cursor, &operation, frame)?;
        if cover {
            covered.insert(cursor.block);
            covered.extend(invoked);
        }
        if let Some(fault_edge) = fault_edge {
            covered.extend(pending_operations_with_resolver_v2(
                walk.function, fault_edge, residual, frame, stop, None, resolve, false,
                &fault_exit.from_invoke(invoked.unwrap_or(cursor.block))
                    .with_private_steps(fault_exit.residual_private_steps.get(step).copied().unwrap_or(0)),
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
    fault_exit: &BodyFaultPath<'_>,
    check_normal: &mut impl FnMut(usize, BasicBlockId, &HomeCleanupActionV1) -> Result<bool, String>,
    continuation_error: Option<&str>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let planned_arrays = planned_array_releases(normal.iter().chain(residuals.iter().flatten()), text_arrays);
    let mut walk = CleanupWalk { function, mode: CleanupMode::Normal(&planned_arrays) };
    let (clean, covered) = normal_steps_with_resolver_v2(
        &mut walk, entry, normal, residuals, frame, Some(continuation), resolve, check_normal, fault_exit,
    )?;
    if walk.end(clean, Some(continuation))? != continuation {
        return Err(continuation_error.map_or_else(|| fault("ordered-path/normal-continuation"), freeze));
    }
    Ok(covered)
}
