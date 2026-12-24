//! Direct Box ownership slots derived from the ordinary Invoke and CFG rows.
use super::*;
use crate::mir::instruction::{ArrayElementWriteValueV1, ArrayReadOperationV1, CountedBoxInvokeOperation as Counted,
    CountedBoxTargetV1, InvokeOperation, MapInvokeOperation, OwnedArrayInvokeOperation};
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::{MirModule, MirType};

pub(in crate::mir::ownership_ssa) fn counted_operations(
    function: &MirFunction,
) -> impl Iterator<Item = &Counted> {
    function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .filter_map(|instruction| match instruction {
            MirInstruction::Invoke {
                operation: InvokeOperation::CountedBox(operation),
                ..
            } => Some(operation),
            _ => None,
        })
}

/// The exact share survives this edge and the edge's PHI transfer. The caller
/// records it only after the destination's full ownership state has matched.
pub(super) fn record_array_edge(
    tail: BasicBlockId,
    head: BasicBlockId,
    before_phi: &ObjectStates,
    after_phi: &ObjectStates,
    edges: &mut VerifiedArrayEdges,
) {
    let array = (CountedBoxTargetV1::Array, ObjectStage::Published);
    edges.extend(before_phi.iter().filter_map(|(&value, &state)| {
        (state == array && after_phi.get(&value) == Some(&array)).then_some((tail, head, value))
    }));
}

pub(super) fn array_access_receiver(instruction: &MirInstruction) -> Option<ValueId> {
    match instruction {
        MirInstruction::ArrayRead { receiver, operation: ArrayReadOperationV1::Count, .. } =>
            Some(*receiver),
        MirInstruction::Invoke {
            operation: InvokeOperation::DynamicArrayGet { array, .. }
                | InvokeOperation::ArrayElementWrite { receiver: array,
                    value: ArrayElementWriteValueV1::Text(_) | ArrayElementWriteValueV1::DynamicCarrier(_)
                        | ArrayElementWriteValueV1::Scalar(_) | ArrayElementWriteValueV1::Bool(_)
                        | ArrayElementWriteValueV1::Null(_) | ArrayElementWriteValueV1::F64(_), .. },
            ..
        } => Some(*array),
        // A counted Array claims and fills its child slots where it lives.
        MirInstruction::Invoke { operation: InvokeOperation::OwnedArray(operation), .. }
            if operation.descriptor().target() == CountedBoxTargetV1::Array => Some(operation.array()),
        _ => None,
    }
}

pub(super) fn check_array_access(
    block: BasicBlockId, array: ValueId, live: &LiveSet, objects: &ObjectStates,
) -> Result<(), OwnershipSsaErrorV1> {
    if live.contains(&array) && objects.get(&array) == Some(&(CountedBoxTargetV1::Array, ObjectStage::Published)) {
        Ok(())
    } else {
        Err(OwnershipSsaErrorV1::InvalidCountedSlot { block, value: array })
    }
}

pub(in crate::mir::ownership_ssa) fn counted_array_get(operation: &InvokeOperation) -> bool {
    matches!(operation, InvokeOperation::OwnedArray(OwnedArrayInvokeOperation::Get {
        descriptor, ..
    }) if descriptor.target() == CountedBoxTargetV1::Map)
}

pub(in crate::mir::ownership_ssa) fn borrowed_counted_map(operation: &InvokeOperation) -> Option<bool> {
    if counted_array_get(operation) {
        Some(true)
    } else if matches!(operation, InvokeOperation::Map(MapInvokeOperation::BorrowCounted { .. })) {
        Some(false)
    } else {
        None
    }
}

/// The child Array a counted Array's Append moves into a slot.
pub(super) fn counted_child_transfer(operation: &InvokeOperation) -> Option<(ValueId, ValueId)> {
    match operation {
        InvokeOperation::OwnedArray(OwnedArrayInvokeOperation::Append { array, descriptor, candidate })
            if descriptor.target() == CountedBoxTargetV1::Array => Some((*array, *candidate)),
        _ => None,
    }
}

pub(super) fn counted_slot_transfer(operation: &InvokeOperation) -> Option<(ValueId, bool)> {
    match operation {
        InvokeOperation::OwnedArray(OwnedArrayInvokeOperation::Append { descriptor, candidate, .. })
            if descriptor.target() == CountedBoxTargetV1::Map =>
                Some((*candidate, descriptor.nullable())),
        InvokeOperation::Map(MapInvokeOperation::InstallCounted { value, .. }) =>
            Some((*value, false)),
        _ => None,
    }
}

fn borrowed_map_get(geometry: &FunctionVerificationGeometry<'_>, use_block: BasicBlockId, value: ValueId) -> Option<bool> {
    let (definition, _, MirInstruction::InvokeNormalResult { invoke_block, .. }) = geometry.definition(value)?
        else { return None; };
    let MirInstruction::Invoke { operation, normal_landing, .. } =
        geometry.as_function().blocks.get(invoke_block)?.terminator.as_ref()?
        else { return None; };
    let nullable = borrowed_counted_map(operation)?;
    (nullable || (definition == use_block && *normal_landing == use_block)).then_some(nullable)
}

pub(super) fn slots(
    function: &MirFunction,
    geometry: &FunctionVerificationGeometry<'_>,
    abi: &OwnershipFunctionAbiV1,
    module: Option<&MirModule>,
) -> Result<Option<LiveSet>, OwnershipSsaErrorV1> {
    let operations = counted_operations(function).collect::<Vec<_>>();
    let created_targets = function.blocks.values().filter_map(|block| {
        let MirInstruction::Invoke { operation, .. } = block.terminator.as_ref()? else { return None; };
        operation.counted_container_new_target()
    }).collect::<Vec<_>>();
    let map_get = function.blocks.values().any(|block| matches!(
        &block.terminator, Some(MirInstruction::Invoke { operation, .. }) if borrowed_counted_map(operation).is_some()
    ));
    if operations.is_empty() && created_targets.is_empty() && !map_get {
        return Ok(None);
    }
    let entry = function.entry_block;
    let unsupported = || OwnershipSsaErrorV1::UnsupportedManagedInstruction { block: entry };
    // A source function is checked in its exact module. A closed root was
    // proven to name local Arrays only, so it has no placement to resolve.
    let module = match abi.owner() {
        OwnershipFunctionOwnerV1::Source(_) => Some(
            module
                .filter(|module| {
                    module
                        .functions
                        .get(&function.signature.name)
                        .is_some_and(|actual| std::ptr::eq(function, actual))
                })
                .ok_or_else(unsupported)?,
        ),
        OwnershipFunctionOwnerV1::ClosedArrayRoot(_) | OwnershipFunctionOwnerV1::ClosedBoxRoot(_) => None,
        #[cfg(test)]
        OwnershipFunctionOwnerV1::Legacy(_) => return Err(unsupported()),
    };
    if abi
            .parameter_kinds()
            .iter()
            .any(|kind| *kind != MirOwnershipKindV1::None)
        || abi.result() != FunctionResultOwnershipV1::None
        || !abi.initially_published().is_empty()
    {
        return Err(unsupported());
    }
    if let Some(module) = module {
        module
            .validate_direct_object_placements()
            .map_err(|_| unsupported())?;
    }
    if operations.iter().any(|operation| operation.target().object().is_some())
        && module.is_none_or(|module| module
        .canonical_object_definitions()
        .into_iter()
        .flatten()
        .filter(|definition| definition.direct_placement().is_some())
        .count()
        != 1)
    {
        return Err(unsupported());
    }
    if !geometry.ssa_errors().is_empty()
        || !geometry.dominance_errors().is_empty()
        || !geometry.strict_edge_errors().is_empty()
    {
        return Err(OwnershipSsaErrorV1::InvalidCountedCfg { block: entry });
    }
    if let Err(errors) = crate::mir::verification::check_complete_control_flow(function) {
        let block = match errors.first() {
            Some(crate::mir::verification_types::VerificationError::ControlFlowError {
                block, ..
            }) => *block,
            _ => entry,
        };
        return Err(OwnershipSsaErrorV1::InvalidCountedCfg { block });
    }
    let mut result = LiveSet::new();
    for operation in operations {
        let value = operation.value();
        let invalid = || OwnershipSsaErrorV1::InvalidCountedSlot {
            block: entry,
            value,
        };
        let target_valid = match operation.target() {
            CountedBoxTargetV1::Object(object) => module.and_then(|module| module.canonical_object_definition(object))
                .is_some_and(|definition| definition.direct_placement().is_some()
                    && definition.destruction_disposition()
                        == crate::mir::function::ObjectDestructionDispositionV1::NUMERIC_NO_HOOK
                    && matches!(function.metadata.value_types.get(&value),
                        Some(MirType::Box(name)) if name == definition.diagnostic_name())
                    && match operation {
                        Counted::Release { end, .. } => module.is_some_and(|module|
                            crate::mir::verification::check_object_end(module, object, end)),
                        Counted::Retain { .. } => true,
                    }),
            target @ (CountedBoxTargetV1::Map | CountedBoxTargetV1::Array) => {
                (created_targets.contains(&target) || (target == CountedBoxTargetV1::Map && map_get))
                    && (target != CountedBoxTargetV1::Array || !operation.nullable())
                    && match operation {
                        Counted::Release { end, .. } => end.is_empty(),
                        Counted::Retain { .. } => true,
                    }
            }
        };
        if (operation.nullable() && operation.target().object().is_some()) || !target_valid {
            return Err(invalid());
        }
        if let Counted::Retain { .. } = operation {
            if abi.aliases().contains_key(&value)
                || !matches!(geometry.definition(value),
                    Some((_, _, MirInstruction::Copy { dst, .. })) if *dst == value)
            {
                return Err(invalid());
            }
            result.insert(value);
        }
    }
    Ok(Some(result))
}

pub(super) fn copy_support(
    block: BasicBlockId,
    source: ValueId,
    geometry: &FunctionVerificationGeometry<'_>,
    abi: &OwnershipFunctionAbiV1,
    live: &LiveSet,
    objects: &ObjectStates,
) -> Result<(CountedBoxTargetV1, bool), OwnershipSsaErrorV1> {
    let source = *abi.aliases().get(&source).unwrap_or(&source);
    match objects.get(&source) {
        Some((object, stage @ (ObjectStage::Published | ObjectStage::Retained { .. })))
            if live.contains(&source) =>
        {
            Ok((*object, *stage == ObjectStage::Retained { nullable: true }))
        }
        _ => borrowed_map_get(geometry, block, source)
            .map(|nullable| (CountedBoxTargetV1::Map, nullable))
            .ok_or(OwnershipSsaErrorV1::InvalidCountedSlot { block, value: source }),
    }
}

/// The field declaration and the live ownership slot must name the same object.
pub(super) fn readable_object(
    objects: &ObjectStates,
    live: &LiveSet,
    value: ValueId,
    expected: hakorune_mir_defs::CanonicalObjectIdV1,
) -> bool {
    live.contains(&value)
        && matches!(objects.get(&value),
            Some((object, ObjectStage::Published | ObjectStage::Retained { nullable: false })) if object.object() == Some(expected))
}

pub(super) fn invoke(
    block: BasicBlockId,
    operation: &Counted,
    geometry: &FunctionVerificationGeometry<'_>,
    abi: &OwnershipFunctionAbiV1,
    live: &mut LiveSet,
    objects: &mut ObjectStates,
) -> Result<Option<ValueId>, OwnershipSsaErrorV1> {
    let value = operation.value();
    let invalid = || OwnershipSsaErrorV1::InvalidCountedSlot { block, value };
    match operation {
        Counted::Retain { object, nullable, .. } => {
            let Some((definition, _, MirInstruction::Copy { src, .. })) = geometry.definition(value) else {
                return Err(invalid());
            };
            let (target, support_nullable) = copy_support(block, *src, geometry, abi, live, objects)?;
            if definition != block
                || live.contains(&value)
                || target != *object
                || (support_nullable && !nullable)
            {
                return Err(invalid());
            }
            Ok(Some(value))
        }
        Counted::Release { object, nullable, .. } => {
            // Do not normalize the Release operand to the pointer's Copy root.
            let acquired = matches!(objects.get(&value),
                Some((target, ObjectStage::Retained { nullable: actual })) if target == object && actual == nullable)
                || matches!(objects.get(&value),
                    Some((target @ (CountedBoxTargetV1::Map | CountedBoxTargetV1::Array), ObjectStage::Published))
                        if target == object);
            if !acquired || !live.remove(&value)
            {
                return Err(invalid());
            }
            objects.remove(&value);
            Ok(None)
        }
    }
}
