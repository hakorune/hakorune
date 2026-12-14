//! The owned-Array walk of a source-bound verify and its counted proof.
use super::FunctionVerificationGeometry;

/// The owned-Array walk of a source-bound verify. A counted function's one
/// ownership proof is taken first and then lent to its back edges.
pub(in crate::mir::verification) fn check_with_source(
    function: &FunctionVerificationGeometry<'_>,
    source: Option<(&crate::mir::MirModule, &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1)>,
) -> Result<(), &'static str> {
    use crate::mir::ownership_ssa::{verify_array_edges, verify_counted_function_edges};
    let unverified = |_| "owned-array-counted-edge-unverified";
    let proof = source
        .and_then(|(module, root)| verify_counted_function_edges(function.as_function(), module, root))
        .transpose()
        .map_err(unverified)?;
    super::check(function, || match (proof, source) {
        (Some(proof), _) => Ok(proof),
        (None, Some((module, root))) =>
            verify_array_edges(function.as_function(), module, root).map_err(unverified),
        (None, None) => Ok(Default::default()),
    })
}
