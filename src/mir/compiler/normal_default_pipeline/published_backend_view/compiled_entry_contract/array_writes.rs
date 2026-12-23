//! Source-issued Array writes joined to exact final function coordinates.
use super::*;
use crate::mir::BasicBlockId;

type Coordinate = (u32, BasicBlockId, u32);

pub(super) fn issue<'module>(
    view: &PublishedMirBackendView<'module>,
    program: &PublishedLifecyclePhysicalProgramV1<'module>,
) -> Result<Vec<CompiledEntryArrayWriteV1>, String> {
    let mut writes = Vec::new();
    if let Some(source) = view.retained_root_source() {
        for (function_index, physical) in program.functions().iter().enumerate() {
            let function = view.module().functions.get(physical.name())
                .ok_or_else(|| fault("compiled-entry-field-array-function"))?;
            for write in source.finished_array_writes_v1(view.module(), function, view.validated_named_arrays()?)? {
                let MirInstruction::Invoke {
                    operation: InvokeOperation::ArrayElementWrite { site_id, kind, producer, receiver, index, value },
                    ..
                } = &write.binding.1
                else {
                    return Err(fault("compiled-entry-field-array-shape"));
                };
                // The source record issued the kind; the finished write must
                // be that write, with an operand its kind admits.
                if (*kind, *producer) != (write.kind, write.producer) || !value.valid_for(*kind, *producer, *index) {
                    return Err(fault("compiled-entry-field-array-shape"));
                }
                let coordinate = locate(program, |index, block, row| {
                    index as usize == function_index && block == write.binding.0 && row == &write.binding.1
                })?;
                // The same finalized packet above independently checks its
                // original Integer expression or Text evaluation/descriptor.
                // Opcode shape alone never issues this source-bound payload.
                let value = match value {
                    crate::mir::instruction::ArrayElementWriteValueV1::Scalar(value) => {
                        CompiledEntryArrayWriteValueV1::Scalar(*value)
                    }
                    crate::mir::instruction::ArrayElementWriteValueV1::F64(value) => {
                        CompiledEntryArrayWriteValueV1::F64(*value)
                    }
                    crate::mir::instruction::ArrayElementWriteValueV1::Text(value) => {
                        CompiledEntryArrayWriteValueV1::Text(value.clone())
                    }
                    crate::mir::instruction::ArrayElementWriteValueV1::DynamicCarrier(value) => {
                        CompiledEntryArrayWriteValueV1::DynamicCarrier(*value)
                    }
                    crate::mir::instruction::ArrayElementWriteValueV1::Bool(value) => {
                        CompiledEntryArrayWriteValueV1::Bool(*value)
                    }
                    crate::mir::instruction::ArrayElementWriteValueV1::Null(value) => {
                        CompiledEntryArrayWriteValueV1::Null(*value)
                    }
                };
                writes.push(CompiledEntryArrayWriteV1 { function_index: coordinate.0, block: coordinate.1,
                    instruction_index: coordinate.2, site: *site_id, kind: write.kind, producer: write.producer,
                    array: *receiver, index: *index, value });
            }
        }
    }
    let mut coordinates = BTreeSet::new();
    for row in &writes {
        if !coordinates.insert((row.function_index, row.block, row.instruction_index)) {
            return Err(fault("compiled-entry-array-duplicate-coordinate"));
        }
    }
    Ok(writes)
}

fn locate(
    program: &PublishedLifecyclePhysicalProgramV1<'_>,
    mut matches: impl FnMut(u32, BasicBlockId, &MirInstruction) -> bool,
) -> Result<Coordinate, String> {
    let mut found = None;
    for (index, function) in program.functions().iter().enumerate() {
        let index = u32::try_from(index).map_err(|_| fault("compiled-entry-array-function-index"))?;
        for block in function.blocks() {
            for row in block.instructions().iter().copied().chain(std::iter::once(block.terminator())) {
                if matches(index, block.id(), row.instruction()) {
                    if found.replace((index, block.id(), row.index())).is_some() {
                        return Err(fault("compiled-entry-array-coordinate-duplicate"));
                    }
                }
            }
        }
    }
    found.ok_or_else(|| fault("compiled-entry-array-coordinate-missing"))
}
