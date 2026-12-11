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

/// The field declaration and the live ownership slot must name the same object.
pub(super) fn readable_object(
    objects: &ObjectStates,
    live: &LiveSet,
    value: ValueId,
    expected: hakorune_mir_defs::CanonicalObjectIdV1,
) -> bool {
    live.contains(&value)
        && matches!(objects.get(&value),
            Some((object, ObjectStage::Published | ObjectStage::Retained)) if *object == expected)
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
            let Some((definition, _, MirInstruction::Copy { src, .. })) = geometry.definition(value) else {
                return Err(invalid());
            };
            if definition != block
                || live.contains(&value)
                || copy_support(block, *src, abi, live, objects)? != *object
            {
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
