//! Selected-normal Script direct-static physical consumer.
//!
//! This box is intentionally narrow: it consumes one already-claimed Join
//! row, reuses the existing ordered argument driver, requires the existing
//! generic Call receipt, publishes only ExactI64, and completes the claim
//! last.  It never resolves a target, writes Return/signature, or retries an
//! alternate route.

use super::super::normal_script_direct_static_physical_publication::{
    PreparedScriptDirectStaticResultPublicationV1, ScriptDirectStaticPublicationErrorV1,
};
use super::super::normal_script_semantic_lowering_state::{
    ScriptDirectStaticClaimedRowV1, ScriptDirectStaticRequiredArgumentProofConsumeIssueV1,
};
use super::super::recursive_child_lowering::RecursiveChildLoweringPortV1;
use super::super::recursive_child_lowering_port::ScriptDirectStaticClaimCompletionErrorV1;
use super::super::{
    CanonicalSameModuleCallableKeyV1, MirBuilder, SameModuleCallableNamespaceV1, ValueId,
};
use super::method_call_descent::{
    AssociatedMethodCallArgumentsV1, MethodCallArgumentDescentV1, MethodCallDescentPortV1,
};
use super::method_call_terminal::emit_static_global_value_terminal_with_receipt_v1;
use super::unified_emitter::UnifiedValueCallReceiptErrorV1;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ScriptDirectStaticPhysicalBridgeErrorV1 {
    TargetMismatch,
    TargetProjection(String),
    RequiredArgumentProof(ScriptDirectStaticRequiredArgumentProofConsumeIssueV1),
    ArgumentDescent(String),
    PhysicalArity { expected: u32, actual: usize },
    CallReceipt(UnifiedValueCallReceiptErrorV1),
    Publication(ScriptDirectStaticPublicationErrorV1),
    ClaimCompletion(ScriptDirectStaticClaimCompletionErrorV1),
}

impl std::fmt::Display for ScriptDirectStaticPhysicalBridgeErrorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TargetMismatch => {
                write!(formatter, "[freeze:contract][script-direct-static/physical-target]")
            }
            Self::TargetProjection(detail) => write!(
                formatter,
                "[freeze:contract][script-direct-static/target-projection] {detail}"
            ),
            Self::RequiredArgumentProof(detail) => write!(
                formatter,
                "[freeze:contract][script-direct-static/required-argument-proof] {detail}"
            ),
            Self::ArgumentDescent(detail) => write!(
                formatter,
                "[freeze:contract][script-direct-static/argument] {detail}"
            ),
            Self::PhysicalArity { expected, actual } => write!(
                formatter,
                "[freeze:contract][script-direct-static/physical-arity] expected={expected} actual={actual}"
            ),
            Self::CallReceipt(error) => write!(
                formatter,
                "[freeze:contract][script-direct-static/call-receipt] {error:?}"
            ),
            Self::Publication(error) => write!(
                formatter,
                "[freeze:contract][script-direct-static/publication] {error}"
            ),
            Self::ClaimCompletion(detail) => write!(
                formatter,
                "[freeze:contract][script-direct-static/claim-completion] {detail}"
            ),
        }
    }
}

pub(super) fn lower_claimed_script_direct_static_v1<Port>(
    builder: &mut MirBuilder,
    port: &mut Port,
    input: &Port::MethodCallInput,
    mut claimed: ScriptDirectStaticClaimedRowV1,
) -> Result<ValueId, ScriptDirectStaticPhysicalBridgeErrorV1>
where
    Port: MethodCallDescentPortV1 + RecursiveChildLoweringPortV1,
{
    let target_key = claimed.target().clone();
    validate_claimed_target_v1(&target_key, claimed.argument_sites().len())?;
    let target = target_key
        .canonical_global_target_v1()
        .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::TargetProjection)?;
    claimed
        .consume_required_argument_proof()
        .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::RequiredArgumentProof)?;

    let mut descent = AssociatedMethodCallArgumentsV1::new(port, input);
    let argument_values = descent
        .lower_all(builder)
        .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::ArgumentDescent)?;
    if argument_values.len() != target_key.arity() as usize {
        return Err(ScriptDirectStaticPhysicalBridgeErrorV1::PhysicalArity {
            expected: target_key.arity(),
            actual: argument_values.len(),
        });
    }

    let emission =
        emit_static_global_value_terminal_with_receipt_v1(builder, target, argument_values)
            .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::CallReceipt)?;

    let publication =
        PreparedScriptDirectStaticResultPublicationV1::prepare(claimed.representation(), emission)
            .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::Publication)?;
    let value = publication
        .commit(builder)
        .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::Publication)?;
    port.complete_script_direct_static_claim_v1(claimed)
        .map_err(ScriptDirectStaticPhysicalBridgeErrorV1::ClaimCompletion)?;
    Ok(value)
}

fn validate_claimed_target_v1(
    target: &CanonicalSameModuleCallableKeyV1,
    argument_count: usize,
) -> Result<(), ScriptDirectStaticPhysicalBridgeErrorV1> {
    if target.namespace() != SameModuleCallableNamespaceV1::StaticBoxMethod
        || target.arity() as usize != argument_count
    {
        return Err(ScriptDirectStaticPhysicalBridgeErrorV1::TargetMismatch);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::super::normal_script_semantic_lowering_state::ScriptDirectStaticClaimLedgerIssueV1;
    use super::*;

    #[test]
    fn physical_bridge_accepts_only_static_target_with_exact_arity() {
        let target = CanonicalSameModuleCallableKeyV1::test_static_box_method("Helpers", "run", 2);
        assert!(validate_claimed_target_v1(&target, 2).is_ok());
        assert!(validate_claimed_target_v1(&target, 1).is_err());
    }

    #[test]
    fn physical_bridge_rejects_instance_target_before_descent() {
        let target =
            CanonicalSameModuleCallableKeyV1::test_instance_box_method("Helpers", "run", 1);
        assert!(validate_claimed_target_v1(&target, 1).is_err());
    }

    #[test]
    fn bridge_keeps_receipt_variant_until_outer_display() {
        let error = ScriptDirectStaticPhysicalBridgeErrorV1::CallReceipt(
            UnifiedValueCallReceiptErrorV1::Emission { detail: "No current basic block".into() },
        );
        assert!(error.to_string().contains("No current basic block"));
        assert!(matches!(
            error,
            ScriptDirectStaticPhysicalBridgeErrorV1::CallReceipt(
                UnifiedValueCallReceiptErrorV1::Emission { .. }
            )
        ));

        let proof_error = ScriptDirectStaticPhysicalBridgeErrorV1::RequiredArgumentProof(
            ScriptDirectStaticRequiredArgumentProofConsumeIssueV1::DuplicateConsumption,
        );
        assert!(proof_error
            .to_string()
            .contains("duplicate required-argument proof consumption"));
        assert!(matches!(
            proof_error,
            ScriptDirectStaticPhysicalBridgeErrorV1::RequiredArgumentProof(
                ScriptDirectStaticRequiredArgumentProofConsumeIssueV1::DuplicateConsumption
            )
        ));

        let completion_error = ScriptDirectStaticPhysicalBridgeErrorV1::ClaimCompletion(
            ScriptDirectStaticClaimCompletionErrorV1::Ledger(
                ScriptDirectStaticClaimLedgerIssueV1::UnknownClaimState,
            ),
        );
        assert!(completion_error.to_string().contains("UnknownClaimState"));
        assert!(matches!(
            completion_error,
            ScriptDirectStaticPhysicalBridgeErrorV1::ClaimCompletion(
                ScriptDirectStaticClaimCompletionErrorV1::Ledger(
                    ScriptDirectStaticClaimLedgerIssueV1::UnknownClaimState
                )
            )
        ));

        let unavailable = ScriptDirectStaticPhysicalBridgeErrorV1::ClaimCompletion(
            ScriptDirectStaticClaimCompletionErrorV1::Unavailable,
        );
        assert!(unavailable
            .to_string()
            .contains("claim-consumer-unavailable"));
    }
}
