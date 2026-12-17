//! The one source-bound verification of a finished module, at its fixed
//! point (after the post-Verify normalization and, for an artifact, after
//! placement), with the root it was sealed with and that seal's exit rows.
//! The verdict, the proven-violation walk and the ownership coverage are
//! all read from this value, so no verdict can be bound to another module
//! or root.

use super::ownership_coverage::{ExitOwnershipRowsV1, OwnershipCoverageV1};
use crate::mir::finalized_root_handoff::FinalizedRootHandoffV1;
use crate::mir::verification_types::VerificationError;
use crate::mir::MirModule;

pub(crate) struct FinalVerificationV1<'a> {
    module: &'a MirModule,
    root: Option<&'a FinalizedRootHandoffV1>,
    rows: &'a ExitOwnershipRowsV1,
    /// The check was source-bound, so the walk may own managed Text.
    lends_module: bool,
    /// The strict sealed artifact policy, the only one that proves a handoff.
    strict: bool,
    result: Result<(), Vec<VerificationError>>,
}

impl<'a> FinalVerificationV1<'a> {
    /// The dump. `pre` is the pre-transform report: only a rootless
    /// diagnostic keeps it as its verdict; it is never a published pass.
    pub(crate) fn diagnostic(module: &'a MirModule, root: Option<&'a FinalizedRootHandoffV1>,
        rows: &'a ExitOwnershipRowsV1, pre: Result<(), Vec<VerificationError>>) -> Self {
        let mut verifier = super::MirVerifier::new_strict();
        let result = match root {
            Some(root) => verifier.verify_diagnostic_module_with_finalized_root(module, root),
            None => pre.and_then(|()| verifier.verify_unrooted_counted_functions(module)),
        };
        Self { module, root, rows, lends_module: root.is_some(), strict: false, result }
    }

    /// MIR JSON publication: the document policy, without the D19 corridor rule.
    pub(crate) fn document(module: &'a MirModule, root: Option<&'a FinalizedRootHandoffV1>,
        rows: &'a ExitOwnershipRowsV1) -> Self {
        let result = super::MirVerifier::new_strict().verify_document_module_with_finalized_root(module, root);
        Self { module, root, rows, lends_module: true, strict: false, result }
    }

    /// Physical output, object and EXE: the strict sealed policy.
    pub(crate) fn artifact(module: &'a MirModule, root: Option<&'a FinalizedRootHandoffV1>,
        rows: &'a ExitOwnershipRowsV1) -> Self {
        let result = super::MirVerifier::new_strict().verify_module_with_finalized_root(module, root);
        Self { module, root, rows, lends_module: true, strict: true, result }
    }

    pub(crate) fn module(&self) -> &'a MirModule { self.module }
    pub(crate) fn root(&self) -> Option<&'a FinalizedRootHandoffV1> { self.root }
    pub(crate) fn result(&self) -> &Result<(), Vec<VerificationError>> { &self.result }
    pub(crate) fn into_result(self) -> Result<(), Vec<VerificationError>> { self.result }

    /// A passing strict artifact verdict: the only one that proves its root.
    pub(crate) fn proves_root(&self) -> bool { self.strict && self.result.is_ok() }

    /// Proven exit violations, walked only after this verdict passed.
    pub(crate) fn proven_violations(&self) -> Result<(), Vec<VerificationError>> {
        if self.result.is_err() { return Ok(()); }
        super::proven_object_exit_violations(self.module, self.rows, self.lends_module)
    }

    pub(crate) fn coverage(&self) -> OwnershipCoverageV1 {
        OwnershipCoverageV1::for_module(self.module, self.rows)
    }
}
