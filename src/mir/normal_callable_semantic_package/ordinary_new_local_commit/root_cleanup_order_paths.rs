//! Independently walk MIR paths against the SAME retained source obligation order.
//! Recorded MIR cannot shorten the expected Normal or Fault sequences.
use super::super::physical_boundary::FinishedBindings;
use super::super::root_home::{HomeCleanupActionV1, RootHomeCleanupOrderV1, RootHomeExitEntry};
use super::*;
use crate::mir::builder::BodyFaultExit;
use super::super::PhysicalValidationState;
use std::rc::Rc;

/// A body exit expectation and, when the caller owns an immutable
/// validation scope, its already source-checked physical suffixes.
#[derive(Default)]
pub(in crate::mir) struct BodyFaultPath<'a> {
    pub(in crate::mir) exit: BodyFaultExit,
    scope: Option<(Rc<PhysicalValidationState>, &'a MirFunction, Option<&'a FinishedBindings>)>,
    inlet: Option<(BasicBlockId, usize)>,
    localized_prefix: Rc<BTreeSet<(BasicBlockId, usize)>>,
}
impl From<BodyFaultExit> for BodyFaultPath<'_> {
    fn from(exit: BodyFaultExit) -> Self {
        Self { exit, ..Self::default() }
    }
}

impl BodyFaultPath<'_> {
    pub(in super::super) fn crosses_fault_edge(&self, from: BasicBlockId, slot: usize, to: BasicBlockId) -> bool {
        self.scope.as_ref().is_some_and(|(scope, _, _)| {
            scope.fault_paths.borrow().trace.incoming.get(&to)
                .is_some_and(|edges| edges.contains(&(from, slot)))
        })
    }

    pub(in super::super) fn covers_fault_block(&self, block: BasicBlockId) -> bool {
        self.scope.as_ref().is_some_and(|(scope, _, _)| {
            scope.fault_paths.borrow().trace.incoming.contains_key(&block)
        })
    }

    pub(in super::super) fn covers_fault_binding(&self, function: &MirFunction, binding: &(BasicBlockId, MirInstruction)) -> bool {
        let Some((scope, original, _)) = &self.scope else { return false; };
        if !std::ptr::eq(*original, function) {
            return false;
        }
        let proofs = scope.fault_paths.borrow();
        let (id, row) = binding;
        let Some(block) = function.blocks.get(id) else { return false; };
        if block.terminator.as_ref() == Some(row) {
            return proofs.contains_effect(*id, block.instructions.len())
                || proofs.trace.incoming.contains_key(id)
                    && matches!(row, MirInstruction::Jump { .. } | MirInstruction::Branch { .. } | MirInstruction::ReturnFault { .. });
        }
        block.instructions.iter().enumerate().any(|(index, actual)| {
            actual == row && proofs.contains_effect(*id, index)
        })
    }

    pub(in super::super) fn with_localized_prefix(mut self, positions: BTreeSet<(BasicBlockId, usize)>) -> Self {
        self.localized_prefix = Rc::new(positions);
        self
    }

    pub(in super::super) fn from_invoke(&self, origin: BasicBlockId) -> Self {
        self.from_outcome(origin, 1)
    }

    pub(in super::super) fn from_outcome(&self, origin: BasicBlockId, slot: usize) -> Self {
        Self {
            exit: self.exit.clone(), scope: self.scope.clone(), inlet: Some((origin, slot)),
            localized_prefix: Rc::clone(&self.localized_prefix),
        }
    }
}

#[derive(Debug, Clone)]
struct CheckedStep {
    start: CleanupCursor,
    operation: HomeCleanupActionV1,
    guarded_invoke: Option<BasicBlockId>,
    direct_array_form: bool,
}

#[derive(Debug)]
pub(super) struct CheckedSuffix {
    steps: Rc<[CheckedStep]>,
    from: usize,
    end: CleanupCursor,
    exit: Rc<BodyFaultExit>,
}

impl<'a> BodyFaultPath<'a> {
    pub(in crate::mir::normal_callable_semantic_package) fn projected(
        ledger: &super::super::OrdinaryNewClaimLedgerV1,
        function: &'a MirFunction,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        projection: Option<&'a FinishedBindings>,
    ) -> Result<BodyFaultPath<'a>, String> {
        let exit = ledger.body_fault_exit(owner, |original| match projection {
            Some(projection) => projection.destination(original.0)
                .ok_or_else(|| fault("ordered-path/missing-projection")),
            None => Ok(original.0),
        })?;
        let scope = PhysicalValidationState::current(ledger, function, projection)
            .map(|state| (state, function, projection));
        Ok(BodyFaultPath { exit, scope, ..Default::default() })
    }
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
    let (mut clean, acquisition, frame, result, acquisition_origin) = match entry {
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
                Some(fault_landing),
                Some(fault_frame),
                Some(dst),
                Some(origin),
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
                .map(|(entry, _)| coordinate(entry)).transpose()?, frame, result, None)
        }
    };
    // Root argument cleanup is owned by the same lexical packet, separately
    // checked against its source arguments. Home order begins at its suffixes.
    let (acquisition, acquisition_origin) = if let RootHomeExitEntry::Call {
        row: crate::mir::normal_callable_semantic_package::RootCallDispositionV1::Lexical(packet), ..
    } = entry {
        if let Some((normal, fault)) = packet.root_cleanup_suffixes_v1(packet_projection)? {
            clean = normal;
            (Some(fault), acquisition_origin.filter(|_| acquisition == Some(fault)))
        } else { (acquisition, acquisition_origin) }
    } else { (acquisition, acquisition_origin) };
    if let Some(acquisition) = acquisition {
        if crate::config::env::builder_debug_enabled() {
            let kind = match entry {
                RootHomeExitEntry::Call { invoke, .. } => format!("Call invoke={:?}", invoke),
                RootHomeExitEntry::MapGet { invoke, .. } => format!("MapGet invoke={:?}", invoke),

                RootHomeExitEntry::Plain { .. } => "Plain".to_owned(),
            };
            eprintln!("[ordered-path] function={} entry={kind} acquisition_fault={acquisition:?}", function.signature.name);
        }
        let inlet = acquisition_origin.map(|origin| fault_exit.from_invoke(origin));
        pending(function, acquisition, &order.acquisition_fault(), frame, inlet.as_ref().unwrap_or(fault_exit))?;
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
        fault_exit,
    )?;
    clean = cleanup_terminal(function, cursor, None, Some(&planned_arrays), &mut None, &BTreeSet::new())?;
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

    fn next_release<'f>(
        self,
        function: &'f MirFunction,
        planned_arrays: Option<&BTreeSet<crate::mir::ValueId>>,
    ) -> Result<Option<(usize, &'f MirInstruction)>, String> {
        let block = function
            .blocks
            .get(&self.block)
            .ok_or_else(|| fault("ordered-path/missing-node"))?;
        Ok(block.instructions.iter().enumerate().skip(self.next)
            .find(|(_, row)| matches!(row, MirInstruction::ArrayResidenceRelease { value }
                if planned_arrays.is_none_or(|planned| planned.contains(value)))))
    }

    fn skip_forwarding(
        mut self,
        function: &MirFunction,
        stop: Option<BasicBlockId>,
        planned_arrays: Option<&BTreeSet<crate::mir::ValueId>>,
        trace: &mut Option<FaultTrace>,
        localized_prefix: &BTreeSet<(BasicBlockId, usize)>,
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
                } => {
                    if planned_arrays.is_none() {
                        self.require_prefix(function.blocks[&self.block].instructions.len(), localized_prefix)?;
                    }
                    if let Some(trace) = trace {
                        trace.follow(self.block, 0, *target);
                        if trace.guard_owned.contains_key(&self.block) {
                            trace.guard_edge(*target, Some((self.block, 0)));
                        }
                    }
                    self = Self::at(*target);
                },
                _ => return Ok(self),
            }
        }
    }
    fn require_prefix(self, until: usize, authorized: &BTreeSet<(BasicBlockId, usize)>) -> Result<(), String> {
        if (self.next..until).any(|index| !authorized.contains(&(self.block, index))) {
            return Err(fault("ordered-path/operation"));
        }
        Ok(())
    }

}

fn cleanup_terminal(
    function: &MirFunction,
    cursor: CleanupCursor,
    stop: Option<BasicBlockId>,
    planned_arrays: Option<&BTreeSet<crate::mir::ValueId>>,
    trace: &mut Option<FaultTrace>,
    localized_prefix: &BTreeSet<(BasicBlockId, usize)>,
) -> Result<BasicBlockId, String> {
    let cursor = cursor.skip_forwarding(function, stop, planned_arrays, trace, localized_prefix)?;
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
    planned_arrays: Option<&BTreeSet<crate::mir::ValueId>>,
    trace: &mut Option<FaultTrace>,
    localized_prefix: &BTreeSet<(BasicBlockId, usize)>,
) -> Result<(CleanupCursor, Option<BasicBlockId>, Option<BasicBlockId>), String> {
    let next_release = cursor.next_release(function, planned_arrays)?;
    if planned_arrays.is_none() {
        let end = next_release.map_or(function.blocks[&cursor.block].instructions.len(), |(index, _)| index);
        cursor.require_prefix(end, localized_prefix)?;
    }
    match (expected, next_release) {
        (HomeCleanupActionV1::ArrayRelease(_), Some((index, row)))
            if expected.matches_instruction(row) =>
        {
            if let Some(trace) = trace {
                trace.effect(cursor.block, index);
            }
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
            if let Some(trace) = trace {
                trace.effect(cursor.block, function.blocks[&cursor.block].instructions.len());
                trace.follow(cursor.block, 0, normal);
                trace.follow(cursor.block, 1, fault_edge);
            }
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
            if let Some(trace) = trace.as_mut() {
                trace.follow(cursor.block, 0, *then_bb);
                trace.guard_edge(*then_bb, Some((cursor.block, 0)));
                trace.follow(cursor.block, 1, *else_bb);
            }
            let invoked = cleanup_terminal(
                function, CleanupCursor::at(*then_bb), None, planned_arrays, trace, localized_prefix,
            )?;
            if planned_arrays.is_none() {
                CleanupCursor::at(invoked).require_prefix(function.blocks[&invoked].instructions.len(), localized_prefix)?;
            }
            let (normal, fault_edge) = release(function, invoked, operation, frame)?;
            if let Some(trace) = trace.as_mut() {
                trace.effect(invoked, function.blocks[&invoked].instructions.len());
                trace.follow(invoked, 0, normal);
                trace.follow(invoked, 1, fault_edge);
            }
            let joined = CleanupCursor::at(normal).skip_forwarding(
                function, Some(*else_bb), planned_arrays, trace, localized_prefix,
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
    pending_operations_with_resolver_v2(
        function, id, expected, frame, None, &mut |_, action| Ok(action.clone()),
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
        function, start, &expected, Some(frame), None, &mut |_, action| Ok(action.clone()),
        !projected, fault_exit,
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
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    direct_array_steps: bool,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    let mut consumed = BTreeSet::new();
    let scope = fault_exit.scope.as_ref().filter(|(_, original, _)| std::ptr::eq(*original, function))
        .map(|(state, _, _)| state);
    let localized_prefix = &*fault_exit.localized_prefix;
    let memo = scope.filter(|scope| {
        localized_prefix.is_empty()
            && stop.is_none_or(|block| !scope.fault_paths.borrow().trace.incoming.contains_key(&block))
    });
    let mut trace = scope.map(|_| {
        let mut trace = FaultTrace::default();
        trace.incoming.entry(id).or_default();
        trace
    });
    if let Some((source, slot)) = fault_exit.inlet {
        let block = function.blocks.get(&source).ok_or_else(|| fault("ordered-path/ingress"))?;
        if !matches!(block.terminator, Some(MirInstruction::Invoke { .. }))
            || !block.out_edges().get(slot).is_some_and(|edge| edge.target == id && edge.args.is_none())
        {
            return Err(fault("ordered-path/ingress"));
        }
        if let Some(trace) = &mut trace {
            trace.follow(source, slot, id);
        }
    }
    let mut checked = Vec::new();
    let mut cursor = CleanupCursor::at(id);
    if !direct_array_steps {
        cursor = cursor.skip_forwarding(function, stop, None, &mut trace, localized_prefix)?;
    }
    let mut new_steps = 0;
    let mut checked_terminal = false;
    for (offset, operation) in expected.iter().map(Some).chain(std::iter::once(None)).enumerate() {
        if Some(cursor.block) == stop {
            return Err(fault("ordered-path/fault-continuation"));
        }
        if let Some((scope, frame)) = memo.zip(frame).filter(|_| cursor.next == 0) {
            let proofs = scope.fault_paths.borrow();
            if let Some(suffix) = proofs.heads.get(&(cursor.block, frame)) {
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
                break;
            }
        }
        let Some(operation) = operation else { break; };
        let start = cursor;
        consumed.insert(start.block);
        let expected = resolve(start.block, operation)?;
        let (normal, fault_edge, invoked) = cleanup_step(function, start, &expected, frame, None, &mut trace, localized_prefix)?;
        consumed.extend(invoked);
        let body = &function.blocks[&start.block].instructions[start.next..];
        let exact_array_body = body.split_first().map_or(fault_edge.is_some(), |(row, later)| {
            fault_edge.is_none() && later.is_empty() && expected.matches_instruction(row)
        });
        cursor = if direct_array_steps && fault_edge.is_none() {
            let MirInstruction::Jump { target, edge_args: None } = terminal(function, start.block)? else {
                return Err(fault("ordered-path/operation"));
            };
            if let Some(trace) = &mut trace {
                trace.follow(start.block, 0, *target);
            }
            CleanupCursor::at(*target)
        } else {
            normal.skip_forwarding(function, stop, None, &mut trace, localized_prefix)?
        };
        let direct_array_form = exact_array_body
            && (fault_edge.is_some() || matches!(terminal(function, start.block)?,
                MirInstruction::Jump { target, edge_args: None } if cursor == CleanupCursor::at(*target)));
        if direct_array_steps && !direct_array_form {
            return Err(fault("ordered-path/operation"));
        }
        if let Some(fault_edge) = fault_edge {
            if CleanupCursor::at(fault_edge).skip_forwarding(function, stop, None, &mut trace, localized_prefix)? != cursor {
                return Err(fault("ordered-path/fault-outcomes"));
            }
        }
        if memo.is_some() {
            checked.push(CheckedStep { start, operation: expected, guarded_invoke: invoked, direct_array_form });
            new_steps += 1;
        }
    }
    if !checked_terminal {
        fault_terminal(function, cursor, frame, stop, &fault_exit.exit)?;
    }
    if let Some((scope, trace)) = scope.zip(trace) {
        let mut proofs = scope.fault_paths.borrow_mut();
        for (target, incoming) in trace.incoming {
            proofs.trace.incoming.entry(target).or_default().extend(incoming);
        }
        proofs.trace.effects.extend(trace.effects);
        for (target, edges) in trace.guard_owned {
            proofs.trace.guard_edge(target, edges);
        }
    }
    if let Some((scope, frame)) = memo.zip(frame).filter(|_| new_steps > 0 || !checked_terminal) {
        let mut proofs = scope.fault_paths.borrow_mut();
        let steps: Rc<[_]> = Rc::from(checked);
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
    function: &MirFunction,
    clean: BasicBlockId,
    normal: &[HomeCleanupActionV1],
    residuals: &[Vec<HomeCleanupActionV1>],
    frame: Option<crate::mir::ValueId>,
    stop: Option<BasicBlockId>,
    planned_arrays: &BTreeSet<crate::mir::ValueId>,
    resolve: &mut impl FnMut(BasicBlockId, &HomeCleanupActionV1) -> Result<HomeCleanupActionV1, String>,
    check_normal: &mut impl FnMut(usize, BasicBlockId, &HomeCleanupActionV1) -> Result<bool, String>,
    fault_exit: &BodyFaultPath<'_>,
) -> Result<(CleanupCursor, BTreeSet<BasicBlockId>), String> {
    if normal.len() != residuals.len() { return Err(fault("ordered-path/residual-census")); }
    let mut covered = BTreeSet::new();
    let mut cursor = CleanupCursor::at(clean);
    for (step, (expected, residual)) in normal.iter().zip(residuals).enumerate() {
        cursor = cursor.skip_forwarding(function, stop, Some(planned_arrays), &mut None, &BTreeSet::new())?;
        if Some(cursor.block) == stop && cursor.next_release(function, Some(planned_arrays))?.is_none() {
            return Err(fault("ordered-path/early-continuation"));
        }
        let cover = check_normal(step, cursor.block, expected)?;
        let operation = resolve(cursor.block, expected)?;
        let (next, fault_edge, invoked) = cleanup_step(function, cursor, &operation, frame, Some(planned_arrays), &mut None, &BTreeSet::new())?;
        if cover {
            covered.insert(cursor.block);
            covered.extend(invoked);
        }
        if let Some(fault_edge) = fault_edge {
            covered.extend(pending_operations_with_resolver_v2(
                function, fault_edge, residual, frame, stop, resolve, false,
                &fault_exit.from_invoke(invoked.unwrap_or(cursor.block)),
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
    let (clean, covered) = normal_steps_with_resolver_v2(
        function, entry, normal, residuals, frame, Some(continuation), &planned_arrays, resolve, check_normal, fault_exit,
    )?;
    if cleanup_terminal(function, clean, Some(continuation), Some(&planned_arrays), &mut None, &BTreeSet::new())? != continuation {
        return Err(continuation_error.map_or_else(|| fault("ordered-path/normal-continuation"), freeze));
    }
    Ok(covered)
}
