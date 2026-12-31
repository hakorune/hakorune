//! Source-unit selected-callable resolution with the App Main caller.
//!
//! This is kept outside the general owner-forest owner so the bounded
//! traversal does not inflate the common resolver module.

use super::*;
use crate::mir::resolved_semantics::callable_header_profile::is_app_main_free_static_profile_v1;

impl FunctionSemanticResolverSessionV1 {
    /// Resolve every selected callable in one session. The App Main identity
    /// refuses any recorded direct call; every other owner only records it.
    pub(crate) fn resolve_source_bound_selected_callable_forests_with_main_freestatic_targets(
        &mut self,
        inputs: &[SelectedCallableResolverInputV1<'_>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
        app_main_identity: &crate::parser::CallableDeclarationIdentityV1,
    ) -> Result<
        ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1,
        SourceBoundSelectedCallableResolverRejectV1,
    > {
        self.resolve_source_bound_selected_callable_forests_with_freestatic_targets_and_app_main(
            inputs,
            brand_catalog,
            Some(app_main_identity),
        )
    }

    /// Co-issue the same source-unit FreeStatic index for selected roots when
    /// no App Main root exists. Generic observer-only batch callers stay on
    /// their existing resolver entry.
    pub(crate) fn resolve_source_bound_selected_callable_forests_with_freestatic_targets(
        &mut self,
        inputs: &[SelectedCallableResolverInputV1<'_>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
    ) -> Result<
        ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1,
        SourceBoundSelectedCallableResolverRejectV1,
    > {
        self.resolve_source_bound_selected_callable_forests_with_freestatic_targets_and_app_main(
            inputs,
            brand_catalog,
            None,
        )
    }

    fn resolve_source_bound_selected_callable_forests_with_freestatic_targets_and_app_main(
        &mut self,
        inputs: &[SelectedCallableResolverInputV1<'_>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
        app_main_identity: Option<&crate::parser::CallableDeclarationIdentityV1>,
    ) -> Result<
        ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1,
        SourceBoundSelectedCallableResolverRejectV1,
    > {
        let mut trees = Vec::with_capacity(inputs.len());
        let mut first_deferred = None;
        let mut deferred_rest = Vec::new();
        for input in inputs {
            match construct_selected_callable_owner_tree_v1(input.view(), brand_catalog) {
                Ok(mut tree) => {
                    let same_owner_has_method = |name: &str| {
                        let Some(owner) = static_owner(input) else { return false; };
                        inputs.iter().any(|candidate| {
                            static_owner(candidate) == Some(owner)
                                && candidate.header().is_some_and(|header| header.name() == name)
                        })
                    };
                    validate_file_call_observations(&mut tree, &same_owner_has_method)
                        .map_err(|error| SourceBoundSelectedCallableResolverRejectV1::from_parts(
                            input.source().clone(),
                            ResolveOwnerForestErrorV1::Function(ResolveFunctionErrorV1::Syntax(error)),
                        ))?;
                    trees.push((input, tree));
                }
                Err(error) => match selected_callable_source_deferral(error) {
                    Ok(observation) => {
                        let deferred = SelectedCallableResolverDeferredV1::from_parts(
                            input.source().clone(),
                            observation,
                        );
                        if first_deferred.is_none() {
                            first_deferred = Some(deferred);
                        } else {
                            deferred_rest.push(deferred);
                        }
                    }
                    Err(error) => {
                        return Err(SourceBoundSelectedCallableResolverRejectV1::from_parts(
                            input.source().clone(),
                            error,
                        ));
                    }
                },
            }
        }
        if let Some(first) = first_deferred {
            return Ok(
                ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1::Deferred(
                    SelectedCallableResolverDeferredBatchV1::from_non_empty_parts(
                        first,
                        deferred_rest.into_boxed_slice(),
                    ),
                ),
            );
        }

        // Reserve every root owner before sealing any forest. This is the sole
        // owner/identity assignment for the batch and the index below refers
        // to exactly the same resolver session.
        let mut reserved = Vec::with_capacity(trees.len());
        for (input, tree) in trees {
            let (origin, owner) = self.issue_owner().map_err(|error| {
                SourceBoundSelectedCallableResolverRejectV1::from_parts(
                    input.source().clone(),
                    ResolveOwnerForestErrorV1::Function(error),
                )
            })?;
            reserved.push((input, tree, origin, owner));
        }

        // File-mode static methods belong to the qualified declaration
        // catalog; the header check only scopes the App Main import relation.
        let mut has_app_main_free_static_candidate = false;
        if app_main_identity.is_some() {
            for (input, ..) in &reserved {
                if !input.is_free_static_index_candidate() {
                    continue;
                }
                let Some(header) = input.header() else {
                    return Err(Self::reject_app_main(
                        input.source().clone(),
                        AppMainFreeStaticResolverIssueV1::HeaderMissing,
                    ));
                };
                if is_app_main_free_static_profile_v1(header, !input.is_top_level_callable()) {
                    has_app_main_free_static_candidate = true;
                }
            }
        }

        let mut forests = Vec::with_capacity(reserved.len());
        let mut body_shapes = BTreeMap::new();
        for (input, tree, origin, owner) in reserved {
            let is_app_main = app_main_identity.is_some_and(|identity| {
                input
                    .source()
                    .callable_identity()
                    .is_some_and(|candidate| candidate.same_as(identity))
            });
            let policy = if is_app_main {
                DirectCallCanonicalizationPolicyV1::RejectUnindexed
            } else {
                DirectCallCanonicalizationPolicyV1::ObserveOnly
            };
            let mut draft = SemanticOwnerForestDraftV1::new();
            if let Err(error) = self.seal_owner_tree(
                tree,
                &BTreeMap::new(),
                None,
                Some((origin, owner)),
                policy,
                &mut draft,
                Some(&mut body_shapes),
            ) {
                return Err(SourceBoundSelectedCallableResolverRejectV1::from_parts(
                    input.source().clone(),
                    error,
                ));
            }
            let forest = draft.seal().map_err(|error| {
                SourceBoundSelectedCallableResolverRejectV1::from_parts(
                    input.source().clone(),
                    ResolveOwnerForestErrorV1::Verification(error),
                )
            })?;
            forests.push(forest);
        }
        Ok(
            ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1::Complete {
                forests: forests.into_boxed_slice(),
                body_shapes,
                has_app_main_free_static_candidate,
            },
        )
    }

    fn reject_app_main(
        source: SelectedCallableResolverSourceIdentityV1,
        issue: AppMainFreeStaticResolverIssueV1,
    ) -> SourceBoundSelectedCallableResolverRejectV1 {
        SourceBoundSelectedCallableResolverRejectV1::from_parts(
            source,
            ResolveOwnerForestErrorV1::Function(ResolveFunctionErrorV1::AppMainDirectCall(issue)),
        )
    }
}

fn static_owner<'a>(input: &'a SelectedCallableResolverInputV1<'_>) -> Option<&'a str> {
    if input.view().receiver_policy() != crate::mir::resolved_semantics::ReceiverPolicyV1::StaticCurrentOwner {
        return None;
    }
    match input.source() {
        SelectedCallableResolverSourceIdentityV1::Callable { diagnostic_owner, .. } => {
            diagnostic_owner.as_deref()
        }
        _ => None,
    }
}

/// The selected-owner traversal can see calls beyond the method inventory's
/// observation profile. Keep its remaining file observations out of FreeStatic
/// unless they belong to an existing reserved form.
fn validate_file_call_observations(
    tree: &mut ShadowOwnerConstructionTreeV1<'_>,
    same_owner_has_method: &impl Fn(&str) -> bool,
) -> Result<(), crate::mir::resolved_semantics::ShadowResolveErrorV0> {
    use crate::mir::policies::call_name_classification::is_reserved_source_function_call_v1;
    use crate::mir::resolved_semantics::ShadowResolveErrorV0;

    tree.function.direct_calls.retain(|_, call| {
        !call.has_lexical_binding || is_reserved_source_function_call_v1(&call.name)
    });
    if let Some((site, call)) = tree.function.direct_calls.first_key_value() {
        return Err(ShadowResolveErrorV0::reserved_file_call_refusal(
            &call.name,
            site.clone(),
            call.arity as usize,
        )
        .unwrap_or_else(|| ShadowResolveErrorV0::BareCallTargetMissing {
            name: call.name.clone(),
            site: site.clone(),
            suggest_me: same_owner_has_method(&call.name),
        }));
    }
    for child in &mut tree.children {
        validate_file_call_observations(&mut child.tree, same_owner_has_method)?;
    }
    Ok(())
}
