//! Checks shared by the Static seal of the affine direct-call inventory.
use super::*;

/// The local-call contract of a Static seal, which adds its own lane evidence
/// (callee completion).
pub(super) fn local_call_gate(
    local: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
    site: &OwnedExprSiteV1,
    argument_count: usize,
) -> Result<(), &'static str> {
    if local.owner() != site.owner() || local.site() != site {
        Err("local-site-mismatch")
    } else if local.result().invoke_result().is_none() {
        Err("result-not-carried")
    } else if local.local_binding().is_none() {
        Err("not-local-bound")
    } else if local.arguments().len() != argument_count {
        Err("argument-cardinality")
    } else {
        Ok(())
    }
}

/// The caller's own exit evidence: it returns a value and every exit is ready.
pub(super) fn completion_ready(
    completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
) -> bool {
    completion.returns_value()
        && completion.cleanup().root_flow().is_some_and(|flow| flow.explicit_exits_only_ready())
}

impl DirectCallDispositionLoanV1 {
    /// The affine loan is spent product evidence: any consumed slot at
    /// install means the package crossed a boundary it must not have.
    pub(in crate::mir::normal_callable_semantic_package) fn has_taken_slot(&self) -> bool {
        self.rows
            .values()
            .any(|slot| matches!(slot, DirectCallDispositionSlotV1::Taken))
    }
}
