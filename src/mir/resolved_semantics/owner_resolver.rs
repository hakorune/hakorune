//! Recursive owner-forest construction for non-capturing nested functions.

use crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1;
use std::collections::{BTreeMap, BTreeSet};

use super::function_view::FunctionSyntaxViewV1;
use super::ids::{BindingRefV1, FunctionOwnerIdV1, ScopeId};
use super::owner_construction_tree::{
    construct_function_owner_tree_v1, construct_selected_callable_owner_tree_v1,
    ShadowOwnerConstructionTreeV1,
};
use super::owner_forest::{
    OwnerParentEdgeV1, SemanticOwnerForestDraftV1, SemanticOwnerForestVerificationErrorV1,
    VerifiedSemanticOwnerForestV1,
};
use super::resolver::{
    AncestorBindingV1, AppMainFreeStaticResolverIssueV1,
    FunctionSemanticResolverSessionV1, ResolveFunctionErrorV1, SealedOwnerConstructionV1,
};
use super::selected_callable_deferred::{
    SelectedCallableResolverDeferredBatchV1, SelectedCallableResolverDeferredV1,
    SelectedCallableResolverInputV1, SelectedCallableResolverSourceIdentityV1,
};
use super::shadow::ShadowLambdaSyntaxV0;
use super::VerifiedResolvedBodyShapeInventoryV1;
use super::{FunctionOriginV1, OwnedExprSiteV1, SourceResolverDeferredV1};

#[path = "owner_resolver_app_main.rs"]
mod app_main;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolveOwnerForestErrorV1 {
    Function(ResolveFunctionErrorV1),
    Verification(SemanticOwnerForestVerificationErrorV1),
}

#[derive(Debug)]
#[cfg(test)]
pub(crate) enum ResolveSelectedCallableForestsOutcomeV1 {
    Complete(Box<[VerifiedSemanticOwnerForestV1]>),
    Deferred,
}

#[derive(Debug)]
#[cfg(test)]
pub(crate) enum ResolveSelectedCallableForestsWithBodyShapesOutcomeV1 {
    Complete {
        forests: Box<[VerifiedSemanticOwnerForestV1]>,
        body_shapes: BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
    },
    Deferred,
}

#[derive(Debug)]
pub(crate) enum ResolveSourceBoundSelectedCallableForestsWithBodyShapesOutcomeV1 {
    Complete {
        forests: Box<[VerifiedSemanticOwnerForestV1]>,
        body_shapes: BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
    },
    Deferred(SelectedCallableResolverDeferredBatchV1),
}

/// Source-bound owner forests sealed by one resolver session, after the file
/// call check.
#[derive(Debug)]
pub(crate) enum ResolveSourceBoundSelectedCallableForestsWithFreeStaticOutcomeV1 {
    Complete {
        forests: Box<[VerifiedSemanticOwnerForestV1]>,
        body_shapes: BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
        has_app_main_free_static_candidate: bool,
    },
    Deferred(SelectedCallableResolverDeferredBatchV1),
}

pub(crate) struct SourceBoundSelectedCallableResolverRejectV1 {
    source: SelectedCallableResolverSourceIdentityV1,
    error: ResolveOwnerForestErrorV1,
}

impl std::fmt::Debug for SourceBoundSelectedCallableResolverRejectV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SourceBoundSelectedCallableResolverRejectV1")
            .field("source", &self.source)
            .field("error", &self.error)
            .finish()
    }
}

impl SourceBoundSelectedCallableResolverRejectV1 {
    fn from_parts(
        source: SelectedCallableResolverSourceIdentityV1,
        error: ResolveOwnerForestErrorV1,
    ) -> Self {
        Self { source, error }
    }

    #[cfg(test)]
    pub(crate) const fn source(&self) -> &SelectedCallableResolverSourceIdentityV1 {
        &self.source
    }

    pub(crate) const fn error(&self) -> &ResolveOwnerForestErrorV1 {
        &self.error
    }
}

#[derive(Debug)]
struct SelectedCallableResolverKernelInputV1<'source, Identity> {
    identity: Identity,
    view: FunctionSyntaxViewV1<'source>,
}

#[derive(Debug)]
struct SelectedCallableResolverKernelDeferredV1<Identity> {
    identity: Identity,
    observation: SourceResolverDeferredV1,
}

struct SelectedCallableResolverKernelTreeV1<'source, Identity> {
    identity: Identity,
    tree: ShadowOwnerConstructionTreeV1<'source>,
}

#[derive(Debug)]
struct SelectedCallableResolverKernelRejectV1<Identity> {
    identity: Identity,
    error: ResolveOwnerForestErrorV1,
}

#[derive(Debug)]
struct NonEmptySelectedCallableResolverKernelDeferredBatchV1<Identity> {
    first: SelectedCallableResolverKernelDeferredV1<Identity>,
    rest: Box<[SelectedCallableResolverKernelDeferredV1<Identity>]>,
}

#[derive(Debug)]
enum SelectedCallableResolverKernelOutcomeV1<Identity> {
    Complete {
        forests: Box<[VerifiedSemanticOwnerForestV1]>,
        body_shapes: BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
    },
    Deferred(NonEmptySelectedCallableResolverKernelDeferredBatchV1<Identity>),
}

#[derive(Debug, Clone)]
struct PendingParentV1 {
    parent_owner: FunctionOwnerIdV1,
    definition_site: OwnedExprSiteV1,
    parent_scope: ScopeId,
}

impl FunctionSemanticResolverSessionV1 {
    /// Traverses the complete batch before issuing any canonical owner.
    #[cfg(test)]
    pub(crate) fn resolve_selected_callable_forests(
        &mut self,
        roots: &[FunctionSyntaxViewV1<'_>],
    ) -> Result<ResolveSelectedCallableForestsOutcomeV1, ResolveOwnerForestErrorV1> {
        match self.resolve_selected_callable_forests_with_body_shapes(roots)? {
            ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Complete { forests, .. } => {
                Ok(ResolveSelectedCallableForestsOutcomeV1::Complete(forests))
            }
            ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Deferred => {
                Ok(ResolveSelectedCallableForestsOutcomeV1::Deferred)
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn resolve_selected_callable_forests_with_body_shapes(
        &mut self,
        roots: &[FunctionSyntaxViewV1<'_>],
    ) -> Result<ResolveSelectedCallableForestsWithBodyShapesOutcomeV1, ResolveOwnerForestErrorV1>
    {
        self.resolve_selected_callable_forests_with_body_shapes_and_brand_catalog(roots, None)
    }

    #[cfg(test)]
    pub(crate) fn resolve_selected_callable_forests_with_body_shapes_and_brand_catalog(
        &mut self,
        roots: &[FunctionSyntaxViewV1<'_>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
    ) -> Result<ResolveSelectedCallableForestsWithBodyShapesOutcomeV1, ResolveOwnerForestErrorV1>
    {
        let inputs = roots
            .iter()
            .copied()
            .map(|view| SelectedCallableResolverKernelInputV1 { identity: (), view })
            .collect::<Vec<_>>();
        match self
            .resolve_selected_callable_kernel(&inputs, brand_catalog)
            .map_err(|rejected| rejected.error)?
        {
            SelectedCallableResolverKernelOutcomeV1::Complete {
                forests,
                body_shapes,
            } => Ok(
                ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Complete {
                    forests,
                    body_shapes,
                },
            ),
            SelectedCallableResolverKernelOutcomeV1::Deferred(_) => {
                Ok(ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Deferred)
            }
        }
    }

    /// Source-bound selected-callable entry. Every Deferred cause/site remains
    /// nested with the parser identity supplied beside the same borrowed view.
    pub(crate) fn resolve_source_bound_selected_callable_forests_with_body_shapes_and_brand_catalog(
        &mut self,
        inputs: &[SelectedCallableResolverInputV1<'_>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
    ) -> Result<
        ResolveSourceBoundSelectedCallableForestsWithBodyShapesOutcomeV1,
        SourceBoundSelectedCallableResolverRejectV1,
    > {
        let kernel_inputs = inputs
            .iter()
            .map(|input| SelectedCallableResolverKernelInputV1 {
                identity: input.source().clone(),
                view: input.view(),
            })
            .collect::<Vec<_>>();
        match self
            .resolve_selected_callable_kernel(&kernel_inputs, brand_catalog)
            .map_err(|rejected| {
                SourceBoundSelectedCallableResolverRejectV1::from_parts(
                    rejected.identity,
                    rejected.error,
                )
            })? {
            SelectedCallableResolverKernelOutcomeV1::Complete {
                forests,
                body_shapes,
            } => Ok(
                ResolveSourceBoundSelectedCallableForestsWithBodyShapesOutcomeV1::Complete {
                    forests,
                    body_shapes,
                },
            ),
            SelectedCallableResolverKernelOutcomeV1::Deferred(deferred) => {
                let first = SelectedCallableResolverDeferredV1::from_parts(
                    deferred.first.identity,
                    deferred.first.observation,
                );
                let rest = deferred
                    .rest
                    .into_vec()
                    .into_iter()
                    .map(|row| {
                        SelectedCallableResolverDeferredV1::from_parts(
                            row.identity,
                            row.observation,
                        )
                    })
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                Ok(
                    ResolveSourceBoundSelectedCallableForestsWithBodyShapesOutcomeV1::Deferred(
                        SelectedCallableResolverDeferredBatchV1::from_non_empty_parts(first, rest),
                    ),
                )
            }
        }
    }

    fn resolve_selected_callable_kernel<'source, Identity: Clone>(
        &mut self,
        inputs: &[SelectedCallableResolverKernelInputV1<'source, Identity>],
        brand_catalog: Option<&VerifiedBrandProgramDeclarationCatalogV1>,
    ) -> Result<
        SelectedCallableResolverKernelOutcomeV1<Identity>,
        SelectedCallableResolverKernelRejectV1<Identity>,
    > {
        let mut trees = Vec::with_capacity(inputs.len());
        let mut first_deferred = None;
        let mut deferred_rest = Vec::new();
        for input in inputs {
            match construct_selected_callable_owner_tree_v1(input.view, brand_catalog) {
                Ok(mut tree) => {
                    // These inputs carry no owner name, so no `me.` hint.
                    validate_file_call_observations(&mut tree, &|_: &str| false).map_err(
                        |error| SelectedCallableResolverKernelRejectV1 {
                            identity: input.identity.clone(),
                            error: ResolveOwnerForestErrorV1::Function(
                                ResolveFunctionErrorV1::Syntax(error),
                            ),
                        },
                    )?;
                    trees.push(SelectedCallableResolverKernelTreeV1 {
                        identity: input.identity.clone(),
                        tree,
                    })
                }
                Err(error) => {
                    let observation = match selected_callable_source_deferral(error) {
                        Ok(observation) => observation,
                        Err(error) => {
                            return Err(SelectedCallableResolverKernelRejectV1 {
                                identity: input.identity.clone(),
                                error,
                            })
                        }
                    };
                    let row = SelectedCallableResolverKernelDeferredV1 {
                        identity: input.identity.clone(),
                        observation,
                    };
                    if first_deferred.is_none() {
                        first_deferred = Some(row);
                    } else {
                        deferred_rest.push(row);
                    }
                }
            }
        }
        if let Some(first) = first_deferred {
            return Ok(SelectedCallableResolverKernelOutcomeV1::Deferred(
                NonEmptySelectedCallableResolverKernelDeferredBatchV1 {
                    first,
                    rest: deferred_rest.into_boxed_slice(),
                },
            ));
        }
        let mut forests = Vec::with_capacity(trees.len());
        let mut body_shapes = BTreeMap::new();
        for pending in trees {
            let mut draft = SemanticOwnerForestDraftV1::new();
            if let Err(error) = self.seal_owner_tree(
                pending.tree,
                &BTreeMap::new(),
                None,
                None,
                &mut draft,
                Some(&mut body_shapes),
            ) {
                return Err(SelectedCallableResolverKernelRejectV1 {
                    identity: pending.identity,
                    error,
                });
            }
            let forest = match draft
                .seal()
                .map_err(ResolveOwnerForestErrorV1::Verification)
            {
                Ok(forest) => forest,
                Err(error) => {
                    return Err(SelectedCallableResolverKernelRejectV1 {
                        identity: pending.identity,
                        error,
                    })
                }
            };
            forests.push(forest);
        }
        Ok(SelectedCallableResolverKernelOutcomeV1::Complete {
            forests: forests.into_boxed_slice(),
            body_shapes,
        })
    }

    #[cfg(test)]
    pub(crate) fn resolve_forest(
        &mut self,
        root: FunctionSyntaxViewV1<'_>,
    ) -> Result<VerifiedSemanticOwnerForestV1, ResolveOwnerForestErrorV1> {
        self.resolve_forest_with_body_shapes(root).map(|(forest, _)| forest)
    }

    pub(in crate::mir) fn resolve_forest_with_body_shapes(
        &mut self,
        root: FunctionSyntaxViewV1<'_>,
    ) -> Result<
        (
            VerifiedSemanticOwnerForestV1,
            BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
        ),
        ResolveOwnerForestErrorV1,
    > {
        let mut draft = SemanticOwnerForestDraftV1::new();
        let tree = construct_function_owner_tree_v1(root, &BTreeSet::new())
            .map_err(ResolveFunctionErrorV1::Syntax)
            .map_err(ResolveOwnerForestErrorV1::Function)?;
        let mut body_shapes = BTreeMap::new();
        self.seal_owner_tree(
            tree,
            &BTreeMap::new(),
            None,
            None,
            &mut draft,
            Some(&mut body_shapes),
        )?;
        let forest = draft
            .seal()
            .map_err(ResolveOwnerForestErrorV1::Verification)?;
        Ok((forest, body_shapes))
    }


    fn seal_owner_tree<'ast>(
        &mut self,
        tree: ShadowOwnerConstructionTreeV1<'ast>,
        ancestor_bindings: &BTreeMap<Box<str>, AncestorBindingV1>,
        parent: Option<PendingParentV1>,
        reserved: Option<(FunctionOriginV1, FunctionOwnerIdV1)>,
        draft: &mut SemanticOwnerForestDraftV1,
        mut body_shapes: Option<
            &mut BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
        >,
    ) -> Result<FunctionOwnerIdV1, ResolveOwnerForestErrorV1> {
        let (origin, owner) = match reserved {
            Some(identity) => identity,
            None => self
                .issue_owner()
                .map_err(ResolveOwnerForestErrorV1::Function)?,
        };
        let ShadowOwnerConstructionTreeV1 { function, children } = tree;
        let SealedOwnerConstructionV1 {
            product,
            binding_refs,
            scope_ids,
            ordered_capture_demands,
            body_shape,
        } = self
            .seal_owner_with_ancestors(owner, origin, function, ancestor_bindings)
        .map_err(ResolveOwnerForestErrorV1::Function)?;
        if let Some(shapes) = body_shapes.as_deref_mut() {
            shapes.insert(owner, body_shape);
        }

        let children = children
            .into_iter()
            .map(|child| {
                let child_bindings =
                    visible_bindings_for_child(ancestor_bindings, &binding_refs, &child.lambda);
                let child_parent = PendingParentV1 {
                    parent_owner: owner,
                    definition_site: OwnedExprSiteV1::new(
                        owner,
                        child.lambda.definition_site.clone(),
                    ),
                    parent_scope: scope_ids[&child.lambda.parent_scope],
                };
                (child.tree, child_bindings, child_parent)
            })
            .collect::<Vec<_>>();

        if let Some(parent) = parent {
            draft
                .insert_parent(
                    owner,
                    OwnerParentEdgeV1::new(
                        parent.parent_owner,
                        parent.definition_site,
                        parent.parent_scope,
                    ),
                )
                .map_err(ResolveOwnerForestErrorV1::Verification)?;
        }
        draft
            .insert_owner(owner, product)
            .map_err(ResolveOwnerForestErrorV1::Verification)?;
        draft
            .insert_ordered_capture_demands(owner, ordered_capture_demands)
            .map_err(ResolveOwnerForestErrorV1::Verification)?;

        for (child, child_bindings, child_parent) in children {
            self.seal_owner_tree(
                *child,
                &child_bindings,
                Some(child_parent),
                None,
                draft,
                body_shapes.as_deref_mut(),
            )?;
        }
        Ok(owner)
    }

}

fn selected_callable_source_deferral(
    error: super::shadow::ShadowResolveErrorV0,
) -> Result<SourceResolverDeferredV1, ResolveOwnerForestErrorV1> {
    match error.clone().into_source_resolver_deferred() {
        Some(deferred) => Ok(deferred),
        None => Err(ResolveOwnerForestErrorV1::Function(
            ResolveFunctionErrorV1::Syntax(error),
        )),
    }
}

#[cfg(test)]
mod selected_callable_tests {
    use super::selected_callable_source_deferral;
    use crate::mir::resolved_semantics::shadow::ShadowResolveErrorV0;
    use crate::mir::resolved_semantics::SourcePathV1;

    #[test]
    fn later_invariant_is_not_hidden_by_an_earlier_source_deferral() {
        let deferred = ShadowResolveErrorV0::UnsupportedStatement {
            kind: "test-deferred",
            site: SourcePathV1::function_body().stmt(),
        };
        assert!(selected_callable_source_deferral(deferred).is_ok());
        let invariant = ShadowResolveErrorV0::DuplicateExitSite {
            site: SourcePathV1::function_body().stmt(),
        };
        assert!(selected_callable_source_deferral(invariant).is_err());
    }
}

fn visible_bindings_for_child(
    ancestors: &BTreeMap<Box<str>, AncestorBindingV1>,
    binding_refs: &BTreeMap<super::shadow::ShadowBindingOrdinalV0, BindingRefV1>,
    lambda: &ShadowLambdaSyntaxV0<'_>,
) -> BTreeMap<Box<str>, AncestorBindingV1> {
    let mut visible = ancestors.clone();
    for (name, binding) in &lambda.visible_bindings {
        let reference = binding_refs[binding];
        visible.insert(name.clone(), AncestorBindingV1 { reference });
    }
    visible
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
