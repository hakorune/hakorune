//! The owned-Array walk of a source-bound verify and its counted proof.
use super::FunctionVerificationGeometry;

/// The owned-Array walk of a source-bound verify. When asked, a counted
/// function's one ownership proof is taken first and then lent to its back
/// edges; a lane whose publication proves counted functions itself does not ask.
pub(in crate::mir::verification) fn check_with_source(
    function: &FunctionVerificationGeometry<'_>,
    source: Option<(&crate::mir::MirModule, &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1)>,
    prove_counted: bool,
) -> Result<(), &'static str> {
    use crate::mir::ownership_ssa::{verify_array_edges, verify_counted_function_edges};
    let unverified = |_| "owned-array-counted-edge-unverified";
    let proof = source
        .filter(|_| prove_counted)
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

/// A source-bound final verify without a retained root has no real owner to
/// prove a counted function with, so such a function is not left unverified.
/// Unreached today: counted rows come only from the OrdinaryNew ledger, whose root every lane seals.
pub(in crate::mir::verification) fn check_unrooted_counted_functions(
    module: &crate::mir::MirModule,
) -> Result<(), Vec<crate::mir::verification_types::VerificationError>> {
    let errors = module
        .functions
        .values()
        .filter(|function| crate::mir::ownership_ssa::contains_counted_box_v1(function))
        .map(|function| super::super::error(function.entry_block, "owned-array-counted-edge-unverified"))
        .collect::<Vec<_>>();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}
