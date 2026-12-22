//! Profile-neutral semantic contract for Dynamic operators.
//!
//! This module owns the complete language-wide supported operator execution envelopes.
//! It owns no source/Recipe correspondence, runtime/provider implementation,
//! Home classification, destination flow, or physical projection.

mod issuer;
mod model;

pub(crate) use issuer::{
    comparison_domain_verdict_v1, issue_dynamic_operator_execution_envelope_v1,
    issue_finite_dynamic_equality_v1, ComparisonDomainVerdictV1,
};
pub(crate) use model::{
    DynamicOperatorDomainV1, DynamicOperatorFamilyV1, DynamicOperatorFaultV1,
    DynamicOperatorNormalResultV1,
    DynamicOperatorSuspensionV1, DynamicOperatorValueClassV1,
    VerifiedDynamicOperatorExecutionEnvelopeV1,
};

#[cfg(test)]
mod tests;
