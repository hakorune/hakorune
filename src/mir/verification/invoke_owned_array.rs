//! Independent physical holder/candidate lifetimes. Source admission remains
//! on the original Recipe; a borrowed Get never creates a caller-owned lease.
//! This checks affine outer resources, not child teardown completeness: the
//! existing source/root cleanup correspondence must still prove complete End.
use super::FunctionVerificationGeometry;
use crate::mir::instruction::{
    ArrayElementWriteValueV1 as WriteValue, CountedBoxInvokeOperation, CountedBoxTargetV1,
    DynamicCarrierArrayInvokeOperation as CarrierArray,
    InvokeCallResultKind, InvokeNormalResultKind, InvokeOperation, OwnedArrayInvokeOperation as Op,
    OwnedArraySlotDescriptorV1 as Descriptor,
};
use crate::mir::value_origin::{trace_value_origin_with, AcyclicUnanimousValueOrigins};

use crate::mir::{BasicBlockId, ConstValue, MirInstruction, ValueId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    outer: BTreeSet<ValueId>,
    holders: BTreeMap<ValueId, Descriptor>,
    candidates: BTreeSet<ValueId>,
    carrier_holders: BTreeSet<ValueId>,
    carriers: BTreeSet<ValueId>,
}

struct Inventory<'f, 'g> {
    function: &'g FunctionVerificationGeometry<'f>,
    identities: AcyclicUnanimousValueOrigins,
    arrays: BTreeSet<ValueId>,
    candidates: BTreeMap<ValueId, BTreeSet<ValueId>>,
    candidate_objects: BTreeMap<ValueId, hakorune_mir_defs::CanonicalObjectIdV1>,
    carrier_arrays: BTreeSet<ValueId>,
    plain_arrays: BTreeSet<ValueId>,
    counted_uses: BTreeMap<BasicBlockId, ValueId>,
    append_borrows: BTreeSet<ValueId>,
    borrows: BTreeMap<ValueId, (ValueId, Descriptor)>,
    retained_map_shares: BTreeSet<ValueId>,
    results: BTreeMap<BasicBlockId, ValueId>,
}
impl<'f, 'g> Inventory<'f, 'g> {
    fn origin(&self, value: ValueId) -> ValueId {
        if let Some(root) = self
            .identities
            .origin(value)
            .filter(|root| self.arrays.contains(root) || self.append_borrows.contains(root))
        {
            return root;
        }
        trace_value_origin_with(value, None, |value| {
            if self.retained_map_shares.contains(&value) { None } else { self.definition(value) }
        }).0
    }
    fn definition(&self, value: ValueId) -> Option<&'f MirInstruction> {
        let (block, index, row) = self.function.definition(value)?;
        (index < self.function.blocks.get(&block)?.instructions.len()).then_some(row)
    }
    fn producer(&self, value: ValueId) -> Option<&'f InvokeOperation> {
        let MirInstruction::InvokeNormalResult { invoke_block, .. } = self.definition(value)?
        else {
            return None;
        };
        let MirInstruction::Invoke { operation, .. } = self
            .function
            .as_function()
            .blocks
            .get(invoke_block)?
            .terminator
            .as_ref()?
        else {
            return None;
        };
        Some(operation)
    }
    fn null(&self, value: ValueId) -> bool {
        matches!(
            self.definition(value),
            Some(MirInstruction::Const {
                value: ConstValue::Null,
                ..
            })
        )
    }
    fn intrinsic_array_source(
        &self, value: ValueId, identity: &'static str, allocation: &'static str,
    ) -> Result<ValueId, &'static str> {
        let array = self.identities.origin(value).ok_or(identity)?;
        if self.producer(array) != Some(&InvokeOperation::RAW_ARRAY_NEW) {
            return Err(allocation);
        }
        Ok(array)
    }

    fn record_claimed_array(&mut self, array: ValueId) -> Result<(), &'static str> {
        if self.plain_arrays.contains(&array) {
            return Err("owned-array-profile-overlap");
        }
        self.arrays.insert(array);
        Ok(())
    }

    fn issue(function: &'g FunctionVerificationGeometry<'f>) -> Result<Option<Self>, &'static str> {
        if !function.blocks.values().any(|b| {
            b.all_instructions().any(|i| {
                matches!(
                    i,
                    MirInstruction::Invoke {
                        operation: InvokeOperation::OwnedArray(_)
                            | InvokeOperation::DynamicCarrierArray(_)
                            | InvokeOperation::ArrayElementWrite {
                                value: WriteValue::Text(_) | WriteValue::DynamicCarrier(_),
                                ..
                            },
                        ..
                    }
                )
            })
        }) {
            return Ok(None);
        }
        if !function.conflicts().is_empty() {
            return Err("owned-array-duplicate-result");
        }
        let mut row = Self {
            function,
            identities: AcyclicUnanimousValueOrigins::new(function),
            arrays: BTreeSet::new(),
            candidates: BTreeMap::new(),
            candidate_objects: BTreeMap::new(),
            carrier_arrays: BTreeSet::new(),
            plain_arrays: BTreeSet::new(),
            counted_uses: BTreeMap::new(),
            append_borrows: BTreeSet::new(),
            borrows: BTreeMap::new(),
            retained_map_shares: BTreeSet::new(),
            results: BTreeMap::new(),
        };
        for block in function.blocks.values() {
            for instruction in &block.instructions {
                if let MirInstruction::InvokeNormalResult { invoke_block, dst } = instruction {
                    if row.results.insert(*invoke_block, *dst).is_some() {
                        return Err("owned-array-duplicate-result");
                    }
                }
            }
        }
        let invocations = function.blocks.values().filter_map(|block| {
            let MirInstruction::Invoke { operation, .. } = block.terminator.as_ref()? else { return None; };
            Some((block.id, operation))
        });
        for (block, operation) in invocations.clone() {
            let InvokeOperation::ArrayElementWrite { receiver, value, .. } = operation else {
                continue;
            };
            let direct = row.identities.origin(*receiver)
                .and_then(|receiver| row.producer(receiver))
                .and_then(InvokeOperation::counted_container_new_target) == Some(CountedBoxTargetV1::Array);
            // A plain I64 element of a direct counted local joins the counted
            // walk; other Scalar writes keep their own (field) checks.
            if matches!(value, WriteValue::Scalar(_)) && !direct {
                continue;
            }
            let raw = if direct {
                // The counted walk checks this exact receive slot and its edges.
                row.counted_uses.insert(block, *receiver);
                None
            } else {
                let array = row.intrinsic_array_source(
                    *receiver, "owned-array-holder-identity", "owned-array-original-allocation",
                );
                Some(match value {
                    WriteValue::Text(_) => {
                        let Ok(array) = array else { continue };
                        array
                    }
                    _ => array?,
                })
            };
            if let WriteValue::DynamicCarrier(value) = value {
                let carrier = row.identities.origin(*value)
                    .ok_or("owned-array-borrowed-value-identity")?;
                if row.producer(carrier).and_then(InvokeOperation::normal_result_kind)
                    != Some(InvokeNormalResultKind::DynamicCarrier)
                {
                    return Err("owned-array-borrowed-value-producer");
                }
                row.append_borrows.insert(carrier);
            }
            if let Some(array) = raw {
                row.plain_arrays.insert(array);
                row.arrays.insert(array);
            }
        }
        // A read keeps the same direct local alive across a loop as an append.
        for (&block, data) in &function.blocks {
            for instruction in data.all_instructions() {
                let receiver = match instruction {
                    MirInstruction::ArrayRead { receiver, .. }
                    | MirInstruction::Invoke {
                        operation: InvokeOperation::DynamicArrayGet { array: receiver, .. }, ..
                    } => *receiver,
                    _ => continue,
                };
                if row.identities.origin(receiver)
                    .and_then(|origin| row.producer(origin))
                    .and_then(InvokeOperation::counted_container_new_target) == Some(CountedBoxTargetV1::Array)
                {
                    row.counted_uses.insert(block, receiver);
                }
            }
        }
        // Determine overlap before validating the owned lane's operations.
        let owned_origins: BTreeSet<_> = invocations.clone().filter_map(|(_, op)| {
            let InvokeOperation::OwnedArray(owned) = op else { return None; };
            row.identities.origin(owned.array())
        }).collect();
        for (_, op) in invocations.clone() {
            let InvokeOperation::DynamicCarrierArray(operation) = op else { continue; };
            let array = row.intrinsic_array_source(
                operation.array(), "carrier-array-holder-identity", "carrier-array-original-allocation",
            )?;
            if owned_origins.contains(&array) {
                return Err("carrier-array-profile-overlap");
            }
            row.record_claimed_array(array)?;
            row.carrier_arrays.insert(array);
        }
        row.retained_map_shares.extend(invocations.clone().filter_map(|(_, operation)| {
            let InvokeOperation::CountedBox(CountedBoxInvokeOperation::Retain {
                object: CountedBoxTargetV1::Map, value, ..
            }) = operation else { return None; };
            Some(*value)
        }));
        for (id, op) in invocations {
            let InvokeOperation::OwnedArray(operation) = op else { continue; };
            let array = row.intrinsic_array_source(
                operation.array(), "owned-array-holder-identity", "owned-array-original-allocation",
            )?;
            row.record_claimed_array(array)?;
            match operation {
                Op::Get {
                    descriptor, index, ..
                } => {
                    // This original append-only source cohort has literal
                    // integer indices. Copies preserve that producer; a
                    // handle's physical word cannot serve as an index.
                    if !matches!(
                        row.definition(row.origin(*index)),
                        Some(MirInstruction::Const {
                            value: ConstValue::Integer(_),
                            ..
                        })
                    ) {
                        return Err("owned-array-index-source");
                    }
                    let dst = *row
                        .results
                        .get(&id)
                        .ok_or("owned-array-get-result-missing")?;
                    row.borrows.insert(dst, (array, *descriptor));
                }
                Op::Append {
                    candidate,
                    descriptor,
                    ..
                } => {
                    if descriptor.target() == CountedBoxTargetV1::Map {
                        // Counted ownership consumes an exact share, not the
                        // Copy origin used by the indexed object contract.
                        if !row.retained_map_shares.contains(candidate) {
                            return Err("owned-array-counted-candidate-producer");
                        }
                        continue;
                    }
                    let object = descriptor.target().object().ok_or("owned-array-candidate-descriptor-drift")?;
                    let candidate = row.origin(*candidate);
                    if row.null(candidate) {
                        if !descriptor.nullable() {
                            return Err("owned-array-null-candidate");
                        }
                    } else {
                        match row.producer(candidate) {
                            Some(InvokeOperation::NewBox { object: emitted })
                                if *emitted == object => {}
                            Some(InvokeOperation::Call {
                                result: InvokeCallResultKind::Handle,
                                ..
                            }) => {}
                            Some(InvokeOperation::Call {
                                result: InvokeCallResultKind::NullableHandle,
                                ..
                            }) if descriptor.nullable() => {}
                            _ => return Err("owned-array-candidate-producer"),
                        }
                        if row
                            .candidate_objects
                            .insert(candidate, object)
                            .is_some_and(|previous| previous != object)
                        {
                            return Err("owned-array-candidate-descriptor-drift");
                        }
                        row.candidates.entry(candidate).or_default().insert(array);
                    }
                }
                Op::Claim { .. } | Op::End { .. } => {}
            }
        }
        // Copy never changes a Get's holder dependence. A Get cannot become
        // an owned candidate merely by acquiring an equal-looking Box type.
        if row.borrows.keys().any(|v| row.candidates.contains_key(v)) {
            return Err("owned-array-borrow-transfer");
        }
        Ok(Some(row))
    }
    fn borrow_use(&self, instruction: &MirInstruction, value: ValueId) -> bool {
        match instruction {
            MirInstruction::Copy { src, .. } => *src == value,
            MirInstruction::Invoke {
                operation: InvokeOperation::Call { call, .. },
                ..
            }
            | MirInstruction::Call(call) => {
                // Structural corroboration only. Module verification below
                // additionally demands the exact original Call argument slot.
                super::cataloged_edge_key(call).is_some() && call.args.contains(&value) && {
                    let mut receiver = false;
                    call.callee
                        .for_each_value_operand(|v| receiver |= v == value);
                    !receiver
                }
            }
            _ => false,
        }
    }
    fn uses(
        &self,
        instruction: &MirInstruction,
        state: &State,
        faulted: bool,
    ) -> Result<(), &'static str> {
        for value in instruction.used_values() {
            let root = self.origin(value);
            if let Some((holder, descriptor)) = self.borrows.get(&root) {
                if faulted {
                    return Err("owned-array-borrow-use-after-fault");
                }
                if state.holders.get(holder) != Some(descriptor) {
                    return Err("owned-array-borrow-not-live");
                }
                if !self.borrow_use(instruction, value) {
                    return Err("owned-array-borrow-escape");
                }
            }
            if self.arrays.contains(&root) {
                if !state.outer.contains(&root)
                    && !state.holders.contains_key(&root)
                    && !state.carrier_holders.contains(&root)
                {
                    return Err("owned-array-holder-not-live");
                }
                let allowed = matches!(instruction, MirInstruction::Copy { src, .. } if *src == value)
                    || matches!(instruction, MirInstruction::Phi { dst, .. }
                        if self.identities.origin(*dst) == Some(root))
                    || (self.plain_arrays.contains(&root)
                        && state.outer.contains(&root)
                        && !faulted
                        && (matches!(instruction,
                        MirInstruction::Invoke { operation:
                            InvokeOperation::ArrayElementWrite {
                                kind: crate::mir::ArrayElementWriteKind::Push,
                                producer: crate::mir::ArrayWriteProducerKind::MethodCall,
                                receiver: array, index: None, value: WriteValue::Text(_) | WriteValue::DynamicCarrier(_), ..
                            } | InvokeOperation::DynamicArrayGet { array, .. },
                        .. } if *array == value)
                            || matches!(instruction, MirInstruction::ArrayRead {
                            receiver, operation: crate::mir::instruction::ArrayReadOperationV1::Count, ..
                        } if *receiver == value)))
                    || matches!(instruction, MirInstruction::Invoke { operation: InvokeOperation::OwnedArray(op), .. } if op.array() == value)
                    || matches!(instruction, MirInstruction::Invoke { operation: InvokeOperation::DynamicCarrierArray(op), .. } if op.array() == value)
                    || matches!(instruction, MirInstruction::Return { value: Some(returned), .. }
                        if *returned == value && self.carrier_arrays.contains(&root))
                    || matches!(instruction, MirInstruction::Invoke {
                        operation: InvokeOperation::FieldSet {
                            mode: crate::mir::instruction::FieldSetModeV1::DynamicValue(contract),
                            value: stored, ..
                        }, ..
                    } if *stored == value && self.carrier_arrays.contains(&root)
                        && contract.intent() == crate::mir::instruction::DynamicFieldWriteIntentV1::Initialize
                        && contract.value_tag() == crate::mir::instruction::DynamicFieldValueTagV1::Array
                        && contract.residence() == crate::mir::instruction::DynamicFieldResidenceV1::EmptyArrayHome
                        && state.carrier_holders.contains(&root))
                    || matches!(instruction, MirInstruction::ArrayResidenceRelease { value: released } if *released == value && state.outer.contains(&root));
                if !allowed {
                    if crate::config::env::builder_mir_compile_trace() {
                        let site = self.function.blocks.iter().find_map(|(id, block)| {
                            block
                                .all_instructions()
                                .enumerate()
                                .find_map(|(index, row)| {
                                    std::ptr::eq(row, instruction).then_some((*id, index))
                                })
                        });
                        hakorune_runtime::runtime::get_global_ring0().log.debug(&format!(
                            "[owned-array/holder-use] function={} site={site:?} root=%{} instruction={instruction:?}",
                            self.function.signature.name, root.0));
                    }
                    return Err("owned-array-holder-escape");
                }
            }
            if self.candidates.contains_key(&root) {
                if !state.candidates.contains(&root) {
                    return Err("owned-array-candidate-not-live");
                }
                let allowed = matches!(instruction, MirInstruction::Copy { src, .. } if *src == value)
                    || matches!(instruction, MirInstruction::Invoke { operation: InvokeOperation::OwnedArray(Op::Append { candidate, .. }), .. } if *candidate == value)
                    || matches!(instruction, MirInstruction::Invoke { operation:
                        InvokeOperation::HomeRelease { value: released, .. }
                        | InvokeOperation::HomeReleaseIfLive { value: released, .. }
                        | InvokeOperation::ReclaimUnpublished { value: released, .. }, .. } if *released == value)
                    || matches!(instruction, MirInstruction::Invoke { operation:
                        InvokeOperation::OwnedFieldResidenceRelease { base, .. }
                        | InvokeOperation::OwnedObjectFieldRelease { base, .. }, .. } if *base == value);
                if !allowed {
                    return Err("owned-array-candidate-escape");
                }
            }
            if self.append_borrows.contains(&root) && !state.carriers.contains(&root) {
                return Err("owned-array-borrowed-value-not-live");
            }
        }
        Ok(())
    }
}

/// Exact original Call coordinates are lent before the existing verifier
/// consumes them. A cataloged callee or the new result tag is never authority.
pub(super) fn check_source_uses(
    function: &FunctionVerificationGeometry<'_>,
    original_slot: impl Fn(BasicBlockId, usize, usize) -> bool,
) -> Result<(), &'static str> {
    let Some(row) = Inventory::issue(function)? else {
        return Ok(());
    };
    for (id, block) in &function.blocks {
        for (index, instruction) in block.all_instructions().enumerate() {
            let call = match instruction {
                MirInstruction::Call(call)
                | MirInstruction::Invoke {
                    operation: InvokeOperation::Call { call, .. },
                    ..
                } => call,
                _ => continue,
            };
            for (ordinal, argument) in call.args.iter().enumerate() {
                if row.borrows.contains_key(&row.origin(*argument))
                    && !original_slot(*id, index, ordinal)
                {
                    return Err("owned-array-original-borrow-slot-missing");
                }
            }
        }
    }
    Ok(())
}

#[path = "invoke_owned_array_source.rs"]
mod source;
pub(in crate::mir::verification) use source::{check_counted_function, check_without_source};

fn check(
    function: &FunctionVerificationGeometry<'_>,
    counted_array_edges: impl FnOnce() -> Result<crate::mir::ownership_ssa::VerifiedArrayEdges, &'static str>,
) -> Result<(), &'static str> {
    let Some(row) = Inventory::issue(function)? else {
        return Ok(());
    };
    let mut pending = vec![(function.entry_block, State::default(), false)];
    let mut seen = BTreeMap::new();
    while let Some((id, mut state, faulted)) = pending.pop() {
        if let Some(previous) = seen.get(&(id, faulted)) {
            if previous != &state {
                return Err("owned-array-lifetime-join");
            }
            continue;
        }
        seen.insert((id, faulted), state.clone());
        let block = function
            .blocks
            .get(&id)
            .ok_or("owned-array-block-missing")?;
        for instruction in &block.instructions {
            row.uses(instruction, &state, faulted)?;
            if let MirInstruction::ArrayResidenceRelease { value } = instruction {
                let root = row.origin(*value);
                if row.arrays.contains(&root) && !state.outer.remove(&root) {
                    return Err("owned-array-unclaimed-release");
                }
            }
        }
        if block.return_env.as_ref().is_some_and(|env| {
            env.iter().any(|v| {
                let v = row.origin(*v);
                row.arrays.contains(&v)
                    || row.candidates.contains_key(&v)
                    || row.borrows.contains_key(&v)
            })
        }) {
            return Err("owned-array-return-env-escape");
        }
        let term = block
            .terminator
            .as_ref()
            .ok_or("owned-array-terminator-missing")?;
        row.uses(term, &state, faulted)?;
        let mut normal = state.clone();
        if let MirInstruction::Invoke { operation, .. } = term {
            if let InvokeOperation::OwnedArray(operation) = operation {
                let array = row.origin(operation.array());
                let descriptor = operation.descriptor();
                if faulted && !matches!(operation, Op::End { .. }) {
                    return Err("owned-array-effect-after-fault");
                }
                match operation {
                    Op::Claim { .. } => {
                        if !normal.outer.remove(&array)
                            || normal.holders.insert(array, descriptor).is_some()
                        {
                            return Err("owned-array-duplicate-or-unacquired-claim");
                        }
                    }
                    Op::Append { candidate, .. } => {
                        if state.holders.get(&array) != Some(&descriptor) {
                            return Err("owned-array-descriptor-or-holder-drift");
                        }
                        if descriptor.target() != CountedBoxTargetV1::Map {
                            let candidate = row.origin(*candidate);
                            if !row.null(candidate) && !normal.candidates.remove(&candidate) {
                                return Err("owned-array-candidate-not-live");
                            }
                        }
                    }
                    Op::Get { .. } => {
                        if state.holders.get(&array) != Some(&descriptor) {
                            return Err("owned-array-descriptor-or-holder-drift");
                        }
                    }
                    Op::End { .. } => {
                        if state.holders.get(&array) != Some(&descriptor) {
                            return Err("owned-array-descriptor-or-holder-drift");
                        }
                        if state
                            .candidates
                            .iter()
                            .any(|v| row.candidates[v].contains(&array))
                        {
                            return Err("owned-array-candidate-before-holder-end");
                        }
                        normal.holders.remove(&array);
                        state.holders.remove(&array);
                    }
                }
            } else if let InvokeOperation::DynamicCarrierArray(operation) = operation {
                let array = row.origin(operation.array());
                if faulted && !matches!(operation, CarrierArray::End { .. }) {
                    return Err("carrier-array-effect-after-fault");
                }
                match operation {
                    CarrierArray::Claim { .. } => {
                        if !normal.outer.remove(&array)
                            || !row.carrier_arrays.contains(&array)
                            || !normal.carrier_holders.insert(array)
                        {
                            return Err("carrier-array-duplicate-or-unacquired-claim");
                        }
                    }
                    CarrierArray::End { .. } => {
                        if !state.carrier_holders.contains(&array) {
                            return Err("carrier-array-end-before-candidate-disposition");
                        }
                        normal.carrier_holders.remove(&array);
                        state.carrier_holders.remove(&array);
                    }
                }
            } else if let InvokeOperation::FieldSet {
                mode: crate::mir::instruction::FieldSetModeV1::DynamicValue(contract),
                value,
                ..
            } = operation
            {
                if contract.intent()
                    == crate::mir::instruction::DynamicFieldWriteIntentV1::Initialize
                    && contract.value_tag()
                        == crate::mir::instruction::DynamicFieldValueTagV1::Array
                    && contract.residence()
                        == crate::mir::instruction::DynamicFieldResidenceV1::EmptyArrayHome
                {
                    let array = row.origin(*value);
                    if !row.carrier_arrays.contains(&array)
                        || !state.carrier_holders.contains(&array)
                    {
                        return Err("empty-array-field-transfer-not-live");
                    }
                    // The checked slot takes the Home only on Normal. The
                    // untouched `state` is the Invoke Fault edge and keeps
                    // the array available to its caller cleanup.
                    normal.carrier_holders.remove(&array);
                }
            }
            if let Some(result) = row.results.get(&id) {
                if row.arrays.contains(result) {
                    if faulted || !normal.outer.insert(*result) {
                        return Err("owned-array-allocation-not-fresh");
                    }
                }
                if row.candidates.contains_key(result) {
                    if faulted || !normal.candidates.insert(*result) {
                        return Err("owned-array-candidate-not-fresh");
                    }
                }
                if row.append_borrows.contains(result) {
                    if faulted || !normal.carriers.insert(*result) {
                        return Err("owned-array-borrowed-value-not-fresh");
                    }
                }
            }
            if let InvokeOperation::HomeRelease { value, object }
            | InvokeOperation::HomeReleaseIfLive { value, object }
            | InvokeOperation::ReclaimUnpublished { value, object } = operation
            {
                let candidate = row.origin(*value);
                if row.candidates.contains_key(&candidate) {
                    if row.candidate_objects.get(&candidate) != Some(object)
                        || matches!(operation, InvokeOperation::ReclaimUnpublished { .. })
                            && !matches!(
                                row.producer(candidate),
                                Some(InvokeOperation::NewBox { .. })
                            )
                        || matches!(
                            row.producer(candidate),
                            Some(InvokeOperation::Call {
                                result: InvokeCallResultKind::NullableHandle,
                                ..
                            })
                        ) && !matches!(operation, InvokeOperation::HomeReleaseIfLive { .. })
                    {
                        return Err("owned-array-candidate-cleanup-drift");
                    }
                    state.candidates.remove(&candidate);
                    normal.candidates.remove(&candidate);
                }
            }
            if let InvokeOperation::DynamicCarrierEnd { carrier } = operation {
                let carrier = row.origin(*carrier);
                if row.append_borrows.contains(&carrier) {
                    if !state.carriers.remove(&carrier) || !normal.carriers.remove(&carrier) {
                        return Err("owned-array-borrowed-value-end-drift");
                    }
                }
            }
        }
        if let MirInstruction::Return {
            value: Some(value), ..
        } = term
        {
            let array = row.origin(*value);
            if row.carrier_arrays.contains(&array) {
                if !state.carrier_holders.remove(&array) {
                    return Err("carrier-array-return-not-live");
                }
            }
        }
        let targets = block.successors_from_terminator();
        if targets.is_empty()
            && (!state.outer.is_empty()
                || !state.holders.is_empty()
                || !state.candidates.is_empty()
                || !state.carrier_holders.is_empty()
                || !state.carriers.is_empty())
        {
            return Err("owned-array-missing-end");
        }
        for target in targets.into_iter().rev() {
            let (next, next_faulted) = match term {
                MirInstruction::Invoke { normal_landing, .. } if target == *normal_landing => {
                    (normal.clone(), faulted)
                }
                MirInstruction::Invoke { fault_landing, .. } if target == *fault_landing => {
                    (state.clone(), true)
                }
                _ => (state.clone(), faulted),
            };
            pending.push((target, next, next_faulted));
        }
    }
    // Source Loop admission is separate. Independently validate only natural
    // backedges whose exact resource state already reached a fixed point:
    // claimed holders may survive an iteration, pending acquisitions may not.
    // A conditional normal exit is not a proof of termination.
    let dominators = function.dominators();
    // Dominators use the cached CFG; certificates require the same edges as
    // the terminators traversed by this independent lifetime check.
    let consistent_cfg = function.blocks.values().all(|block| {
        block.successors.iter().copied().collect::<BTreeSet<_>>()
            == block
                .successors_from_terminator()
                .into_iter()
                .collect::<BTreeSet<_>>()
    });
    let predecessors = function.actual_predecessors();
    let mut backedges = BTreeSet::new();
    let mut counted_array_edges = Some(counted_array_edges);
    let mut verified_counted_edges = None;
    for (tail, block) in &function.blocks {
        if !consistent_cfg || !dominators.is_reachable(*tail) {
            continue;
        }
        for header in block.successors_from_terminator() {
            if !dominators.dominates(header, *tail) || seen.contains_key(&(header, true)) {
                continue;
            }
            let Some(state) = seen.get(&(header, false)) else {
                continue;
            };
            let has_plain_holder = state
                .outer
                .iter()
                .any(|array| row.plain_arrays.contains(array));
            let raw_holder = !state.holders.is_empty() || !state.carrier_holders.is_empty() || has_plain_holder;
            if state
                    .outer
                    .iter()
                    .any(|array| !row.plain_arrays.contains(array))
                || !state.candidates.is_empty()
            {
                continue;
            }
            let mut members = BTreeSet::from([header]);
            let mut pending = vec![*tail];
            while let Some(id) = pending.pop() {
                if members.insert(id) {
                    pending.extend(predecessors.get(&id).into_iter().flatten().copied());
                }
            }
            if members
                .iter()
                .any(|id| !dominators.is_reachable(*id) || !dominators.dominates(header, *id))
            {
                continue;
            }
            let normal_exit = members.iter().any(|id| {
                matches!(function.blocks[id].terminator.as_ref(),
                Some(MirInstruction::Branch { then_bb, else_bb, .. })
                    if members.contains(then_bb) != members.contains(else_bb))
            });
            if !normal_exit {
                continue;
            }
            if !raw_holder {
                let receivers = || members.iter().filter_map(|id| row.counted_uses.get(id));
                if !state.carriers.is_empty() || receivers().next().is_none() {
                    continue;
                }
                if let Some(verify) = counted_array_edges.take() {
                    verified_counted_edges = Some(verify()?);
                }
                if !receivers().any(|value| verified_counted_edges.as_ref()
                    .is_some_and(|edges| edges.contains(&(*tail, header, *value))))
                {
                    continue;
                }
            }
            backedges.insert((*tail, header));
        }
    }
    // Unknown, faulted, irreducible and post-End cycles keep the existing
    // refusal. No revisit or unreachable-block omission supplies a certificate.
    let mut active = BTreeSet::new();
    let mut complete = BTreeSet::new();
    let mut stack = vec![(function.entry_block, false)];
    while let Some((id, exit)) = stack.pop() {
        if exit {
            active.remove(&id);
            complete.insert(id);
            continue;
        }
        if complete.contains(&id) {
            continue;
        }
        if !active.insert(id) {
            return Err("owned-array-lifetime-cycle");
        }
        stack.push((id, true));
        for next in function
            .blocks
            .get(&id)
            .ok_or("owned-array-block-missing")?
            .successors_from_terminator()
            .into_iter()
            .rev()
        {
            if backedges.contains(&(id, next)) {
                continue;
            }
            stack.push((next, false));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "invoke_owned_array_tests.rs"]
mod tests;
