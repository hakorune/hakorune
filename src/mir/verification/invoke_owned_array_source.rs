//! The counted pass of a module verify and the owned-Array walk that reads it.
use super::FunctionVerificationGeometry;

#[cfg(test)]
#[path = "invoke_owned_array_source_tests.rs"]
mod tests;
use crate::mir::verification_types::VerificationError;

/// Runs after every function's structure passed, so a broken CFG never gets
/// an ownership diagnostic. A source-bound verify proves each counted
/// function once with its real owner, whose diagnostics `ownership_ssa`
/// names, and lends that proof to the owned-Array back edges; any other
/// function keeps the on-demand edge walk.
pub(in crate::mir::verification) fn check_counted_function(
    module: &crate::mir::MirModule,
    function: &FunctionVerificationGeometry<'_>,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    source_bound: bool,
) -> Result<(), Vec<VerificationError>> {
    use crate::mir::ownership_ssa::{verify_array_edges, verify_counted_function_edges};
    let entry = function.entry_block;
    let proof = match source_bound
        .then(|| verify_counted_function_edges(function.as_function(), module, root))
        .flatten()
    {
        Some(Ok(proof)) => Some(proof),
        Some(Err(issue)) => {
            return Err(vec![VerificationError::ControlFlowError {
                block: issue.block().unwrap_or(entry),
                reason: issue.diagnostic(&function.as_function().signature.name),
            }])
        }
        None => None,
    };
    super::check(function, || match (proof, root) {
        (Some(proof), _) => Ok(proof),
        (None, Some(root)) => verify_array_edges(function.as_function(), module, root)
            .map_err(|_| "owned-array-counted-edge-unverified"),
        (None, None) => Ok(Default::default()),
    })
    .map_err(|reason| vec![super::super::error(entry, reason)])
}

/// The standalone function verify has no module or root to lend edges.
pub(in crate::mir::verification) fn check_without_source(
    function: &FunctionVerificationGeometry<'_>,
) -> Result<(), &'static str> {
    super::check(function, || Ok(Default::default()))
}
