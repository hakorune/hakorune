//! Function-owned, path-sensitive Ownership SSA verification.

mod classify;
mod closed_root;
mod error;
mod model;
mod published_homes;
mod verify;

#[cfg(test)]
mod tests;

pub(crate) use closed_root::verify_closed_array_homes;
pub(crate) use error::OwnershipSsaErrorV1;
#[cfg(test)]
pub(crate) use model::OwnershipOperationKindV1;
pub(crate) use model::{
    FunctionResultOwnershipV1, MirOwnershipKindV1, OwnershipFunctionAbiV1, OwnershipFunctionOwnerV1,
};
#[cfg(test)]
pub(crate) use model::VerifiedOwnershipSsaV1;
pub(crate) use published_homes::verify_published_object_homes_v1;
#[cfg(test)]
pub(crate) use published_homes::PublishedHomeVerdictV1;

pub(in crate::mir) use published_homes::verify_array_edges;
pub(crate) use published_homes::{counted_function_owner, verify_counted_function_edges};
pub(in crate::mir) use verify::VerifiedArrayEdges;

use crate::mir::MirFunction;

pub(crate) fn contains_counted_box_v1(function: &MirFunction) -> bool {
    verify::counted::counted_operations(function).next().is_some()
        || function.blocks.values().any(|block| matches!(
            &block.terminator, Some(crate::mir::MirInstruction::Invoke { operation, .. })
                if operation.counted_container_new_target().is_some()
        ))
}

/// The full witness of one walk. Production reads only the walk's success
/// and edges; the dispositions, operations and ABI copy are for tests.
#[cfg(test)]
pub(crate) fn verify_ownership_ssa_v1(
    function: &MirFunction,
    abi: &OwnershipFunctionAbiV1,
) -> Result<VerifiedOwnershipSsaV1, OwnershipSsaErrorV1> {
    let walked = verify::verify(function, abi, None)?;
    Ok(VerifiedOwnershipSsaV1::new(
        abi.clone(),
        walked.kinds.clone(),
        verify::collect_dispositions(function, &walked.kinds),
        model::collect_ownership_operations(function),
        walked.array_edges,
    ))
}

/// Public module definitions enable a checked local child view. Production
/// supplies the exact final module after its mandatory strict String lifetime
/// check; this verifies object responsibilities, not a second Text lifetime.
/// The standalone API above does not grant that cross-domain delegation.
pub(crate) fn verify_ownership_ssa_with_module_v1(
    function: &MirFunction,
    abi: &OwnershipFunctionAbiV1,
    module: &crate::mir::MirModule,
) -> Result<(), OwnershipSsaErrorV1> {
    verify::verify(function, abi, Some(module)).map(|_| ())
}
