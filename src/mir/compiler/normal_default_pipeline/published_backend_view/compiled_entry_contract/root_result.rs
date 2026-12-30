//! Process-entry result category from the retained source projection.
use super::*;

/// Backend-facing result category. Source terminal provenance stops here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompiledEntryRootResultV1 {
    I64,
    Unit,
    Unsupported(crate::mir::resolved_control_flow::ProcessResultKindV1),
}

pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn root_result_category(
    result: FinalizedRootResultAbiV1,
) -> Result<CompiledEntryRootResultV1, String> {
    match result {
        FinalizedRootResultAbiV1::ObjectReturn { .. } => {
            Err(fault("compiled-entry-object-result-unsupported"))
        }
        FinalizedRootResultAbiV1::I64Return { .. } => Ok(CompiledEntryRootResultV1::I64),
        FinalizedRootResultAbiV1::UnitReturn { .. }
        | FinalizedRootResultAbiV1::DeclarationOnlyUnit => Ok(CompiledEntryRootResultV1::Unit),
        FinalizedRootResultAbiV1::UnsupportedReturn { kind, .. } =>
            Ok(CompiledEntryRootResultV1::Unsupported(kind)),
    }
}
