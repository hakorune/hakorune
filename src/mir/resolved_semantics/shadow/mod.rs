//! SA1 shadow resolver and SA3 construction-local resolution core.
//!
//! This family may observe canonical syntax, but it must never construct the
//! canonical arena product or become a Planner/Lower input. SA3 may consume
//! its draft records only inside `resolver.rs`, immediately canonicalize them,
//! and seal the canonical product before publication.

mod block_expr;
mod entry;
mod expr;
mod ids;
mod lexical_observation;
pub(in crate::mir) use lexical_observation::CallableLexicalObservationV1;
mod owner_boundary;
mod path;
mod product;
pub(super) mod resolver;
mod root_traversal;
pub(in crate::mir) use root_traversal::FileCallScopeV1;
mod script_admission;
mod script_root_dispatch;
mod script_root_window;
mod stmt;
mod traversal_profile;
mod vocabulary;

#[cfg(test)]
use entry::{observe_method_calls_shadow_view_v0, resolve_function_shadow_v0};
#[cfg(test)]
pub(super) use entry::{resolve_function_shadow_view_v0, resolve_script_shadow_view_v0};
#[cfg(test)]
pub(in crate::mir) use entry::observe_qualified_receiver_shadow_view_v0;
pub(in crate::mir) use entry::{
    observe_callable_lexical_source_v1,
    observe_script_method_calls_shadow_view_v0,
};
pub(super) use entry::{
    resolve_owner_shadow_view_v0,
    resolve_owner_shadow_view_with_profile_and_brand_catalog_v1,
    resolve_owner_shadow_view_with_profile_v0,
    resolve_script_owner_shadow_view_with_brand_catalog_v1,
};
pub(super) use ids::{ShadowBindingOrdinalV0, ShadowRegionIdV0, ShadowScopeIdV0};
pub(super) use owner_boundary::ShadowLambdaSyntaxV0;
pub(crate) use product::{
    ScriptResolverDeferredCauseV1, ScriptResolverDeferredSiteV1, ScriptResolverDeferredV1,
    SourceResolverDeferredV1,
};
pub(super) use product::{
    ShadowAncestorCaptureAccessV0, ShadowAssignmentTargetV0, ShadowBindingKindV0,
    ShadowControlExitV0, ShadowExitOriginV0, ShadowLexicalRefV0, ShadowRegionKindV0, ShadowResolvedFunctionV0,
    ShadowResolvedOwnerV0, ShadowScopeKindV0,
};
pub(in crate::mir) use product::ShadowMethodCallReceiverV0;
pub(in crate::mir) use product::{ShadowQualifiedReceiverDispositionV0, ShadowResolveErrorV0};
pub(crate) use script_root_window::{
    ScriptDeferredBoundaryV1, ScriptDiagnosticBoundaryV1, ScriptRootBindingRebindAdmissionV1,
    ScriptRootDemandWindowSealErrorV1, ScriptRootIfControlAdmissionV1,
    ScriptRootIndexWriteAdmissionV1, ScriptRootMatchControlAdmissionV1,
    ScriptRootQMarkPropagationAdmissionV1, ScriptRootResolvedDemandV1,
    ScriptRootReturnExitAdmissionV1, ScriptRootRuntimeDispositionV1,
    ScriptRootSemanticDispositionV1, ScriptTransferredBoundaryV1, ScriptTransparentBoundaryV1,
    VerifiedScriptRootDemandEntryV1, VerifiedScriptRootDemandWindowV1,
};
pub(super) use traversal_profile::ShadowTraversalProfileV1;

#[cfg(test)]
mod assignment_traversal_tests;
#[cfg(test)]
mod leaf_traversal_tests;
#[cfg(test)]
mod method_call_observation_tests;
#[cfg(test)]
mod scope_container_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vocabulary_tests;
