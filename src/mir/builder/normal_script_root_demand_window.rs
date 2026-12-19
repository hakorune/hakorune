//! Storage and downstream transport for the selected Script root demand.
//!
//! The neutral source issuer owns source-shape decisions and calls the one
//! canonical window seal.

use super::normal_script_deferred_residual_registry::PreparedScriptDeferredResidualRegistryV1;
use crate::mir::resolved_semantics::VerifiedScriptRootDemandWindowV1;
use crate::parser::ParserInvocationWitnessV1;

/// Complete/Deferred root admission evidence prepared from one Program pass.
#[derive(Debug)]
pub(super) struct PreparedScriptRootAdmissionV1 {
    window: VerifiedScriptRootDemandWindowV1,
    deferred_residuals: PreparedScriptDeferredResidualRegistryV1,
    invocation_witness: ParserInvocationWitnessV1,
}

impl PreparedScriptRootAdmissionV1 {
    pub(super) fn from_neutral_issuer(
        window: VerifiedScriptRootDemandWindowV1,
        deferred_residuals: PreparedScriptDeferredResidualRegistryV1,
        invocation_witness: ParserInvocationWitnessV1,
    ) -> Self {
        Self {
            window,
            deferred_residuals,
            invocation_witness,
        }
    }

    pub(super) fn window(&self) -> &VerifiedScriptRootDemandWindowV1 {
        &self.window
    }

    pub(super) fn is_from_invocation(&self, witness: &ParserInvocationWitnessV1) -> bool {
        self.invocation_witness.same_as(witness)
    }

    #[cfg(test)]
    pub(super) fn deferred_residuals(&self) -> &PreparedScriptDeferredResidualRegistryV1 {
        &self.deferred_residuals
    }
}

#[cfg(test)]
mod tests {
    use crate::mir::resolved_semantics::{
        ScriptRootDemandWindowSealErrorV1, ScriptRootRuntimeDispositionV1,
        ScriptRootSemanticDispositionV1, ScriptTransparentBoundaryV1, SourcePathSegmentV1,
        SourcePathV1, VerifiedScriptRootDemandEntryV1, VerifiedScriptRootDemandWindowV1,
    };

    fn entry(ordinal: u32) -> VerifiedScriptRootDemandEntryV1 {
        VerifiedScriptRootDemandEntryV1::new(
            SourcePathV1::program_body()
                .child(SourcePathSegmentV1::ProgramBody(ordinal))
                .stmt(),
            ScriptRootSemanticDispositionV1::Transparent(ScriptTransparentBoundaryV1::UsingDirective),
            ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
        )
    }

    #[test]
    fn window_seal_refuses_duplicate_swapped_and_missing_ordinals() {
        assert!(VerifiedScriptRootDemandWindowV1::seal(vec![entry(0), entry(1)], 2).is_ok());
        for (entries, expected) in [
            (vec![entry(0), entry(0)], ScriptRootDemandWindowSealErrorV1::NonCanonicalOrder),
            (vec![entry(1), entry(0)], ScriptRootDemandWindowSealErrorV1::NonCanonicalOrder),
            (vec![entry(0)], ScriptRootDemandWindowSealErrorV1::IncompleteCoverage),
        ] {
            assert_eq!(VerifiedScriptRootDemandWindowV1::seal(entries, 2).unwrap_err(), expected);
        }
    }

    #[test]
    fn window_seal_refuses_a_non_program_statement_site() {
        let nested = VerifiedScriptRootDemandEntryV1::new(
            SourcePathV1::program_body()
                .child(SourcePathSegmentV1::ProgramBody(0))
                .child(SourcePathSegmentV1::Body(0))
                .stmt(),
            ScriptRootSemanticDispositionV1::Transparent(ScriptTransparentBoundaryV1::UsingDirective),
            ScriptRootRuntimeDispositionV1::RetainedExistingTerminal,
        );
        assert_eq!(
            VerifiedScriptRootDemandWindowV1::seal(vec![nested], 1).unwrap_err(),
            ScriptRootDemandWindowSealErrorV1::NonProgramStatementSite
        );
    }
}
