//! Canonical function semantic resolver and draft-to-arena conversion.

use std::collections::BTreeMap;
use std::sync::Arc;

use hakorune_mir_core::BindingId;

use super::body_shape::{
    issue_resolved_method_call_sources_v1, seal_shadow_body_shape,
    ResolvedMethodCallSourceIssueV1,
    VerifiedResolvedBodyShapeInventoryV1,
};
use super::brand_source_relation::{
    seal_brand_call_source_relations_v1, BrandCallSourceRelationSealErrorV1,
};
use super::callable_index::{CallableLookupErrorV1, VerifiedCallableIndexV1};
use super::direct_call::{ResolvedDirectCallObservationV1, ResolvedDirectCallTargetV1};
use super::expression_source::seal_shadow_expression_source_v1;
#[cfg(test)]
use super::function_view::FunctionSyntaxViewV1;
use super::ids::{
    BindingRefV1, FunctionOwnerIssueExhaustedV1, FunctionOwnerIssuerV1, RegionId, ScopeId,
};
use super::ordered_capture::OrderedCaptureDemandV1;
use super::owner_forest::UpvarAccessKindV1;
use super::product::{ResolvedFunctionDataV1, ResolvedFunctionDraftV1};
use super::records::{
    BindingKindV1, BindingOriginV1, RegionKindV1, RegionOriginV1, ResolvedAssignmentTargetV1,
    ResolvedBindingRecordV1, ResolvedControlTransferV1, ResolvedExitOriginV1, ResolvedExitRecordV1,
    ResolvedLexicalRefV1, ResolvedRegionRecordV1, ResolvedScopeRecordV1, ScopeKindV1,
    ScopeOriginV1,
};
#[cfg(test)]
use super::shadow::resolve_function_shadow_view_v0;
use super::shadow::{
    ShadowAncestorCaptureAccessV0,
    ShadowAssignmentTargetV0, ShadowBindingKindV0, ShadowBindingOrdinalV0, ShadowControlExitV0,
    ShadowExitOriginV0, ShadowLexicalRefV0, ShadowRegionIdV0, ShadowRegionKindV0,
    ShadowResolveErrorV0, ShadowResolvedFunctionV0, ShadowScopeIdV0, ShadowScopeKindV0,
};
use super::source_site::{FunctionOriginV1, ResolvedExitSiteV1};
use super::source_site_inventory::ResolvedSourceSiteInventoryDraftV1;
use super::{ResolvedFunctionVerificationErrorV1, VerifiedResolvedFunctionV1};

#[path = "resolver_canonicalization.rs"]
mod canonicalization;
use canonicalization::canonicalize_draft;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolveFunctionErrorV1 {
    OwnerIssue(FunctionOwnerIssueExhaustedV1),
    FunctionOrdinalExhausted,
    Syntax(ShadowResolveErrorV0),
    DraftInvariant(&'static str),
    MethodCallSource(ResolvedMethodCallSourceIssueV1),
    Verification(ResolvedFunctionVerificationErrorV1),
    CallableLookup(CallableLookupErrorV1),
    BrandSourceRelation(BrandCallSourceRelationSealErrorV1),
    AppMainDirectCall(AppMainFreeStaticResolverIssueV1),
}

/// Typed failures for the bounded App Main FreeStatic co-issue.  These stay
/// in the resolver layer so the source forest can reject an incomplete or
/// mismatched relation without collapsing the cause into `()` or a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppMainFreeStaticResolverIssueV1 {
    NestedOwnerObservation,
    TargetMissing,
    HeaderMissing,
    IndexSeal,
    ArityMismatch,
}

/// One resolver session per compilation input.
#[derive(Debug)]
pub(crate) struct FunctionSemanticResolverSessionV1 {
    requires_explicit_file_calls: bool,
    compilation_unit_ordinal: u32,
    next_function_ordinal: u32,
    owners: FunctionOwnerIssuerV1,
}

pub(super) struct SealedOwnerConstructionV1 {
    pub(super) product: VerifiedResolvedFunctionV1,
    pub(super) binding_refs: BTreeMap<ShadowBindingOrdinalV0, BindingRefV1>,
    pub(super) scope_ids: BTreeMap<ShadowScopeIdV0, ScopeId>,
    pub(super) ordered_capture_demands: Box<[OrderedCaptureDemandV1]>,
    pub(super) body_shape: VerifiedResolvedBodyShapeInventoryV1,
}

#[derive(Debug, Clone)]
pub(super) struct AncestorBindingV1 {
    pub(super) reference: BindingRefV1,
}

/// Explicitly selects how the one shared shadow direct-call row is sealed.
/// Selected observation retains source facts without issuing a target;
/// indexed full-function sealing resolves the existing target; every other
/// unindexed path keeps its typed rejection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DirectCallCanonicalizationPolicyV1 {
    ObserveOnly,
    RequireCallableIndex,
    /// Resolve direct calls only for the current root; nested owners remain
    /// explicitly unindexed so a root relation cannot be inherited by a
    /// lambda or another recursive owner.
    RequireCallableIndexAtRoot,
    RejectUnindexed,
}

struct CanonicalizedDraftV1 {
    data: ResolvedFunctionDataV1,
    source_sites: ResolvedSourceSiteInventoryDraftV1,
    binding_refs: BTreeMap<ShadowBindingOrdinalV0, BindingRefV1>,
    scope_ids: BTreeMap<ShadowScopeIdV0, ScopeId>,
    ordered_capture_demands: Box<[OrderedCaptureDemandV1]>,
    body_shape: VerifiedResolvedBodyShapeInventoryV1,
}

// Temporary. No file reaches the lowering of a bare own-method call: every
// production compile requires an explicit receiver. Seven publication and
// lifecycle tests are still written with bare calls; this lets those seven
// through. Do not add users. Delete this marker and the seven tests together
// when the code which lowers bare calls is deleted.
#[cfg(test)]
thread_local! {
    static BARE_FILE_CALLS_PERMITTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) struct BareFileCallsPermittedForTestV1(bool);

#[cfg(test)]
impl BareFileCallsPermittedForTestV1 {
    pub(crate) fn permit() -> Self {
        Self(BARE_FILE_CALLS_PERMITTED.replace(true))
    }
}

#[cfg(test)]
impl Drop for BareFileCallsPermittedForTestV1 {
    fn drop(&mut self) {
        BARE_FILE_CALLS_PERMITTED.set(self.0);
    }
}

impl FunctionSemanticResolverSessionV1 {
    pub(crate) fn require_explicit_file_calls(&mut self) {
        #[cfg(test)]
        if BARE_FILE_CALLS_PERMITTED.get() {
            return;
        }
        self.requires_explicit_file_calls = true;
    }

    pub(crate) fn requires_explicit_file_calls(&self) -> bool {
        self.requires_explicit_file_calls
    }

    pub(crate) fn new(compilation_unit_ordinal: u32) -> Result<Self, ResolveFunctionErrorV1> {
        Ok(Self {
            requires_explicit_file_calls: false,
            compilation_unit_ordinal,
            next_function_ordinal: 0,
            owners: FunctionOwnerIssuerV1::new_for_compilation()
                .map_err(ResolveFunctionErrorV1::OwnerIssue)?,
        })
    }

    #[cfg(test)]
    pub(crate) fn resolve(
        &mut self,
        view: FunctionSyntaxViewV1<'_>,
    ) -> Result<Arc<VerifiedResolvedFunctionV1>, ResolveFunctionErrorV1> {
        let (origin, owner) = self.issue_owner()?;
        let draft =
            resolve_function_shadow_view_v0(view).map_err(ResolveFunctionErrorV1::Syntax)?;
        self.seal_owner(owner, origin, draft).map(Arc::new)
    }


    pub(super) fn issue_owner(
        &mut self,
    ) -> Result<(FunctionOriginV1, super::FunctionOwnerIdV1), ResolveFunctionErrorV1> {
        let ordinal = self.next_function_ordinal;
        self.next_function_ordinal = ordinal
            .checked_add(1)
            .ok_or(ResolveFunctionErrorV1::FunctionOrdinalExhausted)?;
        let origin = FunctionOriginV1::new(self.compilation_unit_ordinal, ordinal);
        let owner = self
            .owners
            .issue()
            .map_err(ResolveFunctionErrorV1::OwnerIssue)?;
        Ok((origin, owner))
    }

    #[cfg(test)]
    pub(super) fn seal_owner(
        &mut self,
        owner: super::FunctionOwnerIdV1,
        origin: FunctionOriginV1,
        draft: ShadowResolvedFunctionV0,
    ) -> Result<VerifiedResolvedFunctionV1, ResolveFunctionErrorV1> {
        self.seal_owner_with_maps(owner, origin, draft)
            .map(|sealed| sealed.product)
    }

    #[cfg(test)]
    pub(super) fn seal_owner_with_maps(
        &mut self,
        owner: super::FunctionOwnerIdV1,
        origin: FunctionOriginV1,
        draft: ShadowResolvedFunctionV0,
    ) -> Result<SealedOwnerConstructionV1, ResolveFunctionErrorV1> {
        self.seal_owner_with_ancestors(owner, origin, draft, &BTreeMap::new())
    }

    #[cfg(test)]
    pub(super) fn seal_owner_with_ancestors(
        &mut self,
        owner: super::FunctionOwnerIdV1,
        origin: FunctionOriginV1,
        draft: ShadowResolvedFunctionV0,
        ancestors: &BTreeMap<Box<str>, AncestorBindingV1>,
    ) -> Result<SealedOwnerConstructionV1, ResolveFunctionErrorV1> {
        self.seal_owner_with_ancestors_and_direct_call_policy(
            owner,
            origin,
            draft,
            ancestors,
            DirectCallCanonicalizationPolicyV1::RejectUnindexed,
        )
    }

    pub(super) fn seal_owner_with_ancestors_and_direct_call_policy(
        &mut self,
        owner: super::FunctionOwnerIdV1,
        origin: FunctionOriginV1,
        draft: ShadowResolvedFunctionV0,
        ancestors: &BTreeMap<Box<str>, AncestorBindingV1>,
        direct_call_policy: DirectCallCanonicalizationPolicyV1,
    ) -> Result<SealedOwnerConstructionV1, ResolveFunctionErrorV1> {
        let canonical =
            canonicalize_draft(owner, origin, draft, ancestors, None, direct_call_policy)?;
        self.seal_canonical_owner(canonical)
    }

    pub(super) fn seal_owner_with_ancestors_and_callable_index(
        &mut self,
        owner: super::FunctionOwnerIdV1,
        origin: FunctionOriginV1,
        draft: ShadowResolvedFunctionV0,
        ancestors: &BTreeMap<Box<str>, AncestorBindingV1>,
        callable_index: &VerifiedCallableIndexV1,
    ) -> Result<SealedOwnerConstructionV1, ResolveFunctionErrorV1> {
        let canonical = canonicalize_draft(
            owner,
            origin,
            draft,
            ancestors,
            Some(callable_index),
            DirectCallCanonicalizationPolicyV1::RequireCallableIndex,
        )?;
        self.seal_canonical_owner(canonical)
    }

    fn seal_canonical_owner(
        &mut self,
        canonical: CanonicalizedDraftV1,
    ) -> Result<SealedOwnerConstructionV1, ResolveFunctionErrorV1> {
        let product = ResolvedFunctionDraftV1 {
            data: canonical.data,
        }
        .seal_with_source_sites(canonical.source_sites)
        .map_err(ResolveFunctionErrorV1::Verification)?;
        Ok(SealedOwnerConstructionV1 {
            product,
            binding_refs: canonical.binding_refs,
            scope_ids: canonical.scope_ids,
            ordered_capture_demands: canonical.ordered_capture_demands,
            body_shape: canonical.body_shape,
        })
    }
}
