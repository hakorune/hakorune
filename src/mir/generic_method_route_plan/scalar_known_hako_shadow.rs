use crate::mir::core_method_op::{CoreMethodLoweringTier, CoreMethodOp, CoreMethodOpCarrier};
use crate::mir::generic_method_route_facts::{
    GenericMethodPublicationPolicy, GenericMethodReturnShape, GenericMethodValueDemand,
};

use super::generated::write_push_hako_policy::{HakoWritePushPolicy, WRITE_PUSH_HAKO_POLICY};
#[cfg(test)]
use super::generated::write_set_mapstore_any_hako_policy::HakoMapStoreAnyPolicy;
#[cfg(test)]
use super::generated::write_set_mapstore_any_hako_policy::WRITE_SET_MAPSTORE_ANY_HAKO_POLICY;
#[cfg(test)]
use super::generated::write_set_mapstore_i64_hako_policy::HakoMapStoreI64Policy;
#[cfg(test)]
use super::generated::write_set_mapstore_i64_hako_policy::WRITE_SET_MAPSTORE_I64_HAKO_POLICY;
use super::scalar_known_typed_direct_closeout_contract::{
    accepted_scalar_known_contracts, ScalarKnownEffectClass, ScalarKnownSurfaceId,
};
use super::{GenericMethodRouteDecision, GenericMethodRouteKind, GenericMethodRouteProof};

#[cfg(test)]
pub(super) fn mapstore_i64_shadow_consumed_decision() -> GenericMethodRouteDecision {
    mapstore_i64_hako_route_authority_pilot_decision()
}

#[cfg(test)]
pub(super) fn mapstore_i64_hako_route_authority_pilot_decision() -> GenericMethodRouteDecision {
    let policy = super::mapstore_route_policy_validator::mapstore_policy(
        GenericMethodRouteKind::MapStoreI64,
    );
    super::caller_orientation::assert_mapstore_i64_policy_row(policy.policy_row_id);
    assert_write_contract_contains(GenericMethodRouteKind::MapStoreI64, "MapStoreI64");
    super::mapstore_route_policy_validator::assert_mapstore_policy_row(policy);

    let hako_decision = GenericMethodRouteDecision::new(
        policy.route_kind,
        GenericMethodRouteProof::SetSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            policy.core_op,
            policy.lowering_tier,
        )),
        None,
        policy.value_demand,
        None,
    );
    let rust_oracle = GenericMethodRouteDecision::new(
        GenericMethodRouteKind::MapStoreI64,
        GenericMethodRouteProof::SetSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            CoreMethodOp::MapSet,
            CoreMethodLoweringTier::ColdFallback,
        )),
        None,
        GenericMethodValueDemand::WriteAny,
        None,
    );
    assert_eq!(
        hako_decision, rust_oracle,
        "MapStoreI64 .hako authority pilot diverged from Rust oracle"
    );
    hako_decision
}

fn assert_write_contract_contains(route_kind: GenericMethodRouteKind, label: &str) {
    assert!(
        accepted_scalar_known_contracts().count() >= 4,
        "ScalarKnown accepted contract boundary lost prior closeouts"
    );
    let contains_route = accepted_scalar_known_contracts().any(|contract| {
        contract.contract_id.as_str() == "WriteScalarI64RoutesScopedCloseout"
            && contract.surface_id.as_str() == "WriteScalarI64Routes"
            && contract.surface_id == ScalarKnownSurfaceId::WriteScalarI64Routes
            && contract.effect_class.as_str() == ScalarKnownEffectClass::Mutate.as_str()
            && contract.route_kind_set.contains(&route_kind)
    });
    assert!(
        contains_route,
        "ScalarKnown Write contract no longer contains {label}"
    );
}

pub(super) fn write_push_shadow_consumed_decision() -> GenericMethodRouteDecision {
    write_push_hako_route_authority_pilot_decision()
}

pub(super) fn write_push_hako_route_authority_pilot_decision() -> GenericMethodRouteDecision {
    let policy = WRITE_PUSH_HAKO_POLICY;
    super::caller_orientation::assert_push_arrayappendany_policy_row(policy.policy_row_id);
    assert_write_contract_contains(GenericMethodRouteKind::ArrayAppendAny, "ArrayAppendAny");
    assert_hako_write_push_policy_matches_rust(&policy);

    let hako_decision = GenericMethodRouteDecision::new(
        policy.route_kind,
        GenericMethodRouteProof::PushSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            policy.core_op,
            policy.lowering_tier,
        )),
        Some(GenericMethodReturnShape::ScalarI64),
        policy.value_demand,
        Some(GenericMethodPublicationPolicy::NoPublication),
    );
    let rust_oracle = GenericMethodRouteDecision::new(
        GenericMethodRouteKind::ArrayAppendAny,
        GenericMethodRouteProof::PushSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            CoreMethodOp::ArrayPush,
            CoreMethodLoweringTier::ColdFallback,
        )),
        Some(GenericMethodReturnShape::ScalarI64),
        GenericMethodValueDemand::WriteAny,
        Some(GenericMethodPublicationPolicy::NoPublication),
    );
    assert_eq!(
        hako_decision, rust_oracle,
        "Push .hako authority pilot diverged from Rust oracle"
    );
    hako_decision
}

#[cfg(test)]
pub(super) fn mapstore_any_shadow_consumed_decision() -> GenericMethodRouteDecision {
    mapstore_any_hako_route_authority_pilot_decision()
}

#[cfg(test)]
pub(super) fn mapstore_any_hako_route_authority_pilot_decision() -> GenericMethodRouteDecision {
    let policy = super::mapstore_route_policy_validator::mapstore_policy(
        GenericMethodRouteKind::MapStoreAny,
    );
    super::caller_orientation::assert_mapstore_any_policy_row(policy.policy_row_id);
    assert_write_contract_contains(GenericMethodRouteKind::MapStoreAny, "MapStoreAny");
    super::mapstore_route_policy_validator::assert_mapstore_policy_row(policy);

    let hako_decision = GenericMethodRouteDecision::new(
        policy.route_kind,
        GenericMethodRouteProof::SetSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            policy.core_op,
            policy.lowering_tier,
        )),
        None,
        policy.value_demand,
        None,
    );
    let rust_oracle = GenericMethodRouteDecision::new(
        GenericMethodRouteKind::MapStoreAny,
        GenericMethodRouteProof::SetSurfacePolicy,
        Some(CoreMethodOpCarrier::manifest(
            CoreMethodOp::MapSet,
            CoreMethodLoweringTier::ColdFallback,
        )),
        None,
        GenericMethodValueDemand::WriteAny,
        None,
    );
    assert_eq!(
        hako_decision, rust_oracle,
        "MapStoreAny .hako authority pilot diverged from Rust oracle"
    );
    hako_decision
}

fn assert_hako_write_push_policy_matches_rust(policy: &HakoWritePushPolicy) {
    assert_eq!(policy.surface, "PushSurfacePolicy");
    assert_eq!(policy.route_kind, GenericMethodRouteKind::ArrayAppendAny);
    assert_eq!(policy.core_op, CoreMethodOp::ArrayPush);
    assert_eq!(policy.lowering_tier, CoreMethodLoweringTier::ColdFallback);
    assert_eq!(policy.result_class, "ScalarI64Result");
    assert_eq!(policy.return_shape, "ScalarI64");
    assert_eq!(
        GenericMethodReturnShape::ScalarI64.as_metadata_name(),
        "scalar_i64"
    );
    assert_eq!(
        policy.value_demand,
        GenericMethodValueDemand::WriteAny,
        "Write Push .hako policy value demand drifted"
    );
    assert_eq!(
        GenericMethodValueDemand::WriteAny.as_metadata_name(),
        "write_any"
    );
    assert_eq!(policy.publication_policy, "NoPublication");
    assert_eq!(
        GenericMethodPublicationPolicy::NoPublication.as_metadata_name(),
        "no_publication"
    );
    assert_eq!(policy.effect_class, "mutate");
    assert_eq!(policy.mutation_class, "MutatesReceiverOrContainer");
    assert_eq!(policy.role, "classifier_policy_mirror_only");
}

#[cfg(test)]
fn assert_hako_policy_matches_rust(policy: &HakoMapStoreI64Policy) {
    assert_eq!(policy.surface, "SetSurfacePolicy");
    assert_eq!(policy.route_kind, GenericMethodRouteKind::MapStoreI64);
    assert_eq!(policy.core_op, CoreMethodOp::MapSet);
    assert_eq!(policy.lowering_tier, CoreMethodLoweringTier::ColdFallback);
    assert_eq!(policy.result_class, "NoneResult");
    assert_eq!(policy.return_shape, "None");
    assert_eq!(
        policy.value_demand,
        GenericMethodValueDemand::WriteAny,
        "MapStoreI64 .hako policy value demand drifted"
    );
    assert_eq!(
        GenericMethodValueDemand::WriteAny.as_metadata_name(),
        "write_any"
    );
    assert_eq!(policy.publication_policy, "NonePublication");
    assert_eq!(policy.effect_class, "mutate");
    assert_eq!(policy.mutation_class, "MutatesReceiverOrContainer");
    assert_eq!(policy.role, "classifier_policy_mirror_only");
}

#[cfg(test)]
fn assert_hako_mapstore_any_policy_matches_rust(policy: &HakoMapStoreAnyPolicy) {
    assert_eq!(policy.surface, "SetSurfacePolicy/MapStoreAny");
    assert_eq!(policy.route_kind, GenericMethodRouteKind::MapStoreAny);
    assert_eq!(policy.core_op, CoreMethodOp::MapSet);
    assert_eq!(policy.lowering_tier, CoreMethodLoweringTier::ColdFallback);
    assert_eq!(policy.result_class, "NoneResult");
    assert_eq!(policy.return_shape, "None");
    assert_eq!(
        policy.value_demand,
        GenericMethodValueDemand::WriteAny,
        "MapStoreAny .hako policy value demand drifted"
    );
    assert_eq!(policy.publication_policy, "NonePublication");
    assert_eq!(policy.effect_class, "mutate");
    assert_eq!(policy.mutation_class, "MutatesReceiverOrContainer");
    assert_eq!(policy.any_boundary_policy, "DeclaredMetadataOnly");
    assert_eq!(policy.role, "classifier_policy_mirror_only");
}

#[cfg(test)]
#[path = "scalar_known_hako_shadow/tests.rs"]
mod tests;
