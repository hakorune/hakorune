//! Direct Box ownership slots derived from the ordinary Invoke and CFG rows.
use super::*;
use crate::mir::instruction::{CountedBoxInvokeOperation as Counted, InvokeOperation};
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

pub(super) fn slots(
    function: &MirFunction,
    geometry: &FunctionVerificationGeometry<'_>,
    abi: &OwnershipFunctionAbiV1,
    module: Option<&MirModule>,
) -> Result<Option<LiveSet>, OwnershipSsaErrorV1> {
    let mut operations = counted_operations(function).peekable();
    if operations.peek().is_none() {
        return Ok(None);
    }
    let entry = function.entry_block;
    let unsupported = || OwnershipSsaErrorV1::UnsupportedManagedInstruction { block: entry };
    let module = module
        .filter(|module| {
            module
                .functions
                .get(&function.signature.name)
                .is_some_and(|actual| std::ptr::eq(function, actual))
        })
        .ok_or_else(unsupported)?;
    if !abi.owner().is_source()
        || abi
            .parameter_kinds()
            .iter()
            .any(|kind| *kind != MirOwnershipKindV1::None)
        || abi.result() != FunctionResultOwnershipV1::None
        || !abi.initially_published().is_empty()
    {
        return Err(unsupported());
    }
    module
        .validate_direct_object_placements()
        .map_err(|_| unsupported())?;
    if module
        .canonical_object_definitions()
        .into_iter()
        .flatten()
        .filter(|definition| definition.direct_placement().is_some())
        .count()
        != 1
    {
        return Err(unsupported());
    }
    if !geometry.ssa_errors().is_empty()
        || !geometry.dominance_errors().is_empty()
        || !geometry.strict_edge_errors().is_empty()
    {
        return Err(OwnershipSsaErrorV1::InvalidCountedCfg { block: entry });
    }
    for block in function.blocks.values() {
        let successors = block.successors_from_terminator();
        if block.terminator.is_none()
            || block.successors != successors
            || successors
                .iter()
                .any(|target| !function.blocks.contains_key(target))
            || block
                .instructions
                .iter()
                .any(|instruction| block.is_terminator(instruction))
            || matches!(
                &block.terminator,
                Some(MirInstruction::Invoke {
                    operation: InvokeOperation::Shared(_),
                    ..
                })
            )
            || matches!(&block.terminator, Some(MirInstruction::Invoke {
                normal_landing, fault_landing, ..
            }) if normal_landing == fault_landing)
        {
            return Err(OwnershipSsaErrorV1::InvalidCountedCfg { block: block.id });
        }
    }
    let mut result = LiveSet::new();
    for operation in operations {
        let value = operation.value();
        let invalid = || OwnershipSsaErrorV1::InvalidCountedSlot {
            block: entry,
            value,
        };
        let definition = module
            .canonical_object_definition(operation.object())
            .ok_or_else(invalid)?;
        if definition.direct_placement().is_none()
            || definition.destruction_disposition()
                != crate::mir::function::ObjectDestructionDispositionV1::NUMERIC_NO_HOOK
            || operation.nullable()
            || !matches!(function.metadata.value_types.get(&value),
                Some(MirType::Box(name)) if name == definition.diagnostic_name())
            || matches!(operation, Counted::Release { object, end, .. } if
                !crate::mir::verification::check_object_end(module, *object, end))
        {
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
    abi: &OwnershipFunctionAbiV1,
    live: &LiveSet,
    objects: &ObjectStates,
) -> Result<hakorune_mir_defs::CanonicalObjectIdV1, OwnershipSsaErrorV1> {
    let source = *abi.aliases().get(&source).unwrap_or(&source);
    match objects.get(&source) {
        Some((object, ObjectStage::Published | ObjectStage::Retained))
            if live.contains(&source) =>
        {
            Ok(*object)
        }
        _ => Err(OwnershipSsaErrorV1::InvalidCountedSlot {
            block,
            value: source,
        }),
    }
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
        Counted::Retain { object, .. } => {
            let Some((_, _, MirInstruction::Copy { src, .. })) = geometry.definition(value) else {
                return Err(invalid());
            };
            if live.contains(&value) || copy_support(block, *src, abi, live, objects)? != *object {
                return Err(invalid());
            }
            Ok(Some(value))
        }
        Counted::Release { object, .. } => {
            // Do not normalize the Release operand to the pointer's Copy root.
            if objects.get(&value) != Some(&(*object, ObjectStage::Retained))
                || !live.remove(&value)
            {
                return Err(invalid());
            }
            objects.remove(&value);
            Ok(None)
        }
    }
}

/// The normal owned PHI transfer has checked simultaneous consumes/produces.
pub(super) fn transfer_object_phi_edge(
    function: &MirFunction,
    source: BasicBlockId,
    target: BasicBlockId,
    kinds: &BTreeMap<ValueId, MirOwnershipKindV1>,
    abi: &OwnershipFunctionAbiV1,
    objects: &mut ObjectStates,
) -> Result<(), OwnershipSsaErrorV1> {
    let mut transferred = Vec::new();
    for instruction in &function.blocks[&target].instructions {
        let MirInstruction::Phi { dst, inputs, .. } = instruction else {
            continue;
        };
        if kinds.get(dst) != Some(&MirOwnershipKindV1::Owned) {
            continue;
        }
        let value = inputs
            .iter()
            .find(|(pred, _)| *pred == source)
            .map(|(_, value)| *abi.aliases().get(value).unwrap_or(value))
            .ok_or(OwnershipSsaErrorV1::PhiInputMissing {
                source,
                target,
                dst: *dst,
            })?;
        let row = objects
            .remove(&value)
            .filter(|(_, stage)| matches!(stage, ObjectStage::Published | ObjectStage::Retained))
            .ok_or(OwnershipSsaErrorV1::InvalidCountedSlot {
                block: source,
                value,
            })?;
        transferred.push((*dst, row));
    }
    for (value, row) in transferred {
        if objects.insert(value, row).is_some() {
            return Err(OwnershipSsaErrorV1::InvalidCountedSlot {
                block: target,
                value,
            });
        }
    }
    Ok(())
}
