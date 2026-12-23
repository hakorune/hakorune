//! Object definitions referenced by the finalized physical program.

use super::{
    fault, InvokeOperation, MapInvokeOperation, MirInstruction, PublishedLifecyclePhysicalProgramV1,
};
use std::collections::BTreeSet;

pub(super) fn referenced_objects(
    program: &PublishedLifecyclePhysicalProgramV1<'_>,
) -> Result<BTreeSet<u32>, String> {
    let mut ids = program
        .dynamic_dispatch_layout_ids_v1()
        .collect::<BTreeSet<_>>();
    for function in program.functions() {
        for block in function.blocks() {
            for row in block
                .instructions()
                .iter()
                .copied()
                .chain(std::iter::once(block.terminator()))
            {
                match row.instruction() {
                    MirInstruction::ObjectFieldGet { field, .. } => {
                        ids.insert(field.object().declaration_index());
                    }
                    MirInstruction::FieldGet { .. } => {
                        let field = row
                            .field_ref()
                            .ok_or_else(|| fault("field-get-route-missing"))?;
                        ids.insert(field.object().declaration_index());
                    }
                    MirInstruction::Invoke { operation, .. } => {
                        match operation {
                            InvokeOperation::Map(MapInvokeOperation::InstallIndexed {
                                object,
                                ..
                            })
                            | InvokeOperation::NewBox { object }
                            | InvokeOperation::HomeRelease { object, .. }
                            | InvokeOperation::HomeReleaseIfLive { object, .. }
                            | InvokeOperation::ReclaimUnpublished { object, .. } => {
                                ids.insert(object.declaration_index());
                            }
                            InvokeOperation::Map(
                                MapInvokeOperation::FieldInstallIndexed { field, object, .. }
                                | MapInvokeOperation::FieldDeleteIndexed { field, object, .. },
                            ) => {
                                ids.insert(field.object().declaration_index());
                                ids.insert(object.declaration_index());
                            }
                            InvokeOperation::ObjectEndIfOwned { object, end, .. } => {
                                ids.insert(object.declaration_index());
                                for step in end.iter() {
                                    match step {
                                    crate::mir::instruction::ObjectEndStepV1::FieldResidence { field, .. } => { ids.insert(field.object().declaration_index()); }
                                    crate::mir::instruction::ObjectEndStepV1::ObjectField { field, child } => {
                                        ids.insert(field.object().declaration_index());
                                        ids.insert(child.declaration_index());
                                    }
                                    crate::mir::instruction::ObjectEndStepV1::ReleaseOuter => {},
                                }
                                }
                            }
                            InvokeOperation::FieldGet { field, .. }
                            | InvokeOperation::FieldSet { field, .. }
                            | InvokeOperation::OwnedFieldResidenceRelease { field, .. } => {
                                ids.insert(field.object().declaration_index());
                            }
                            InvokeOperation::OwnedObjectFieldRelease { field, child, .. }
                            | InvokeOperation::ObjectFieldBorrow { field, child, .. }
                            | InvokeOperation::ObjectFieldSet { field, child, .. } => {
                                ids.insert(field.object().declaration_index());
                                ids.insert(child.declaration_index());
                            }
                            InvokeOperation::CountedBox(operation) => {
                                if let Some(object) = operation.target().object() {
                                    ids.insert(object.declaration_index());
                                }
                            }
                            InvokeOperation::Shared(operation) => {
                                let descriptor = operation.descriptor();
                                ids.insert(descriptor.payload.declaration_index());
                                for step in descriptor.end.iter() {
                                    match step {
                                    crate::mir::instruction::ObjectEndStepV1::FieldResidence { field, .. } => { ids.insert(field.object().declaration_index()); }
                                    crate::mir::instruction::ObjectEndStepV1::ObjectField { field, child } => { ids.insert(field.object().declaration_index()); ids.insert(child.declaration_index()); }
                                    crate::mir::instruction::ObjectEndStepV1::ReleaseOuter => {}
                                }
                                }
                            }
                            InvokeOperation::OwnedArray(operation) => {
                                if let Some(object) = operation.descriptor().target().object() {
                                    ids.insert(object.declaration_index());
                                }
                            }
                            InvokeOperation::Birth(_)
                            | InvokeOperation::Call { .. }
                            | InvokeOperation::Map(_)
                            | InvokeOperation::String(_)
                            | InvokeOperation::PluginInvoke(_)
                            | InvokeOperation::DynamicInvocation(_)
                            | InvokeOperation::DynamicArrayGet { .. }
                            | InvokeOperation::DynamicCarrierInteger { .. }
                            | InvokeOperation::DynamicBorrowedInteger { .. }
                            | InvokeOperation::DynamicMaterializeBorrowed { .. }
                            | InvokeOperation::DynamicCarrierSubI64 { .. }
                            | InvokeOperation::DynamicAdd { .. }
                            | InvokeOperation::DynamicTruthy { .. }
                            | InvokeOperation::DynamicCarrierEnd { .. }
                            | InvokeOperation::DynamicCarrierArray(_) => {}
                            InvokeOperation::IntrinsicArrayNew { .. }
                            | InvokeOperation::ScriptArgumentsNew { .. }
                            | InvokeOperation::ArrayStateContractClaim { .. }
                            | InvokeOperation::ArrayElementWrite { .. } => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(ids)
}
