//! Immutable function syntax views and exact parent-relative navigation.

use crate::ast::ASTNode;
pub(crate) use crate::mir::resolved_semantics::{BodyChildRoleV1, ExprChildRoleV1};
use crate::mir::resolved_semantics::{
    FunctionOwnerIdV1, OwnedExprSiteV1, SourceBodyKindV1, SourceExprSiteV1, SourceNodeSiteV1,
    SourcePathV1, SourceStmtSiteV1, VerifiedCallableLoopMembershipV1,
    VerifiedSemanticOwnerForestV1,
};

use super::located::{LocatedBodyV1, LocatedExprV1, LocatedStmtV1, SourceBodySiteV1};
use super::source_projection::{
    ProjectedSourceV1, SourceNavigationErrorV1, VerifiedSourceProjectionV1,
};

/// Unforgeable safe-code capability for constructing located carriers.
///
/// The type is visible to `located.rs`, but its field and constructor remain
/// private to this module. This keeps `FunctionSourceViewV1` as the sole
/// safe-code carrier factory without relying on call-site convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SourceViewSealV1(());

impl SourceViewSealV1 {
    const fn new() -> Self {
        Self(())
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FunctionSourceViewV1<'a> {
    owner: FunctionOwnerIdV1,
    unit_syntax_root: &'a ASTNode,
    owner_root: &'a ASTNode,
    forest: &'a VerifiedSemanticOwnerForestV1,
    projection: &'a VerifiedSourceProjectionV1,
}

impl<'a> FunctionSourceViewV1<'a> {

    pub(super) fn from_exact_parts(
        unit_syntax_root: &'a ASTNode,
        owner: FunctionOwnerIdV1,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
    ) -> Result<Self, SourceNavigationErrorV1> {
        if forest.owner(owner).is_none() {
            return Err(SourceNavigationErrorV1::UnknownOwner(owner));
        }
        Self::from_known_owner(unit_syntax_root, owner, forest, projection)
    }

    /// View the forest's Script root body through the same projection.
    /// Only observations read it until the Script root lowering does.
    #[cfg(test)]
    pub(super) fn for_script_root(
        unit_syntax_root: &'a ASTNode,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
    ) -> Result<Self, SourceNavigationErrorV1> {
        let owner = forest.root();
        if forest.semantic_owner(owner).and_then(|product| product.as_script()).is_none() {
            return Err(SourceNavigationErrorV1::UnknownOwner(owner));
        }
        Self::from_known_owner(unit_syntax_root, owner, forest, projection)
    }

    fn from_known_owner(
        unit_syntax_root: &'a ASTNode,
        owner: FunctionOwnerIdV1,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
    ) -> Result<Self, SourceNavigationErrorV1> {
        let owner_root = projection.owner_root(unit_syntax_root, owner)?;
        Ok(Self {
            owner,
            unit_syntax_root,
            owner_root,
            forest,
            projection,
        })
    }

    /// Reopen another original owner through this SAME source unit projection.
    pub(super) fn for_owner(self, owner: FunctionOwnerIdV1) -> Result<Self, SourceNavigationErrorV1> {
        Self::from_exact_parts(self.unit_syntax_root, owner, self.forest, self.projection)
    }

    pub(crate) const fn owner(self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) const fn root(self) -> &'a ASTNode {
        self.owner_root
    }

    /// Re-open one exact owner-branded expression site without searching the
    /// AST or creating a second source-navigation policy.
    pub(crate) fn expr_at(
        self,
        site: &OwnedExprSiteV1,
    ) -> Result<LocatedExprV1<'a>, SourceNavigationErrorV1> {
        self.require_owner(site.owner())?;
        let site = site.site().clone();
        let node = self.project_node(site.node())?;
        Ok(LocatedExprV1::new(
            self.owner,
            site,
            node,
            SourceViewSealV1::new(),
        ))
    }

    /// Borrow the declaration's source return annotation without opening a
    /// second syntax-navigation path. The completion verifier is the sole
    /// consumer of this source fact for the F1 function-exit contract.
    pub(crate) fn declared_return_type_name(self) -> Option<&'a str> {
        match self.owner_root {
            ASTNode::FunctionDeclaration {
                return_type_name, ..
            } => return_type_name.as_deref(),
            ASTNode::Lambda { .. } => None,
            _ => None,
        }
    }

    pub(crate) fn root_body(self) -> Result<LocatedBodyV1<'a>, SourceNavigationErrorV1> {
        let kind = BodyChildRoleV1::FunctionBody
            .kind_for(self.owner_root)
            .or_else(|| BodyChildRoleV1::LambdaBody.kind_for(self.owner_root))
            .or_else(|| BodyChildRoleV1::ProgramBody.kind_for(self.owner_root))
            .ok_or_else(|| self.invalid_root_site("owner_root_has_no_body"))?;
        let seal = SourceViewSealV1::new();
        let site = SourceBodySiteV1::new_root(self.owner, kind, seal);
        let body = self.project_body(&site.root())?;
        Ok(LocatedBodyV1::new(site, body, seal))
    }

    pub(crate) fn body_stmt(
        self,
        body: &LocatedBodyV1<'a>,
        index: usize,
    ) -> Result<LocatedStmtV1<'a>, SourceNavigationErrorV1> {
        self.require_owner(body.site().owner())?;
        let index = self.checked_source_index(body.site(), index, "body_statement_index")?;
        let len = self.checked_source_index(
            body.site(),
            body.statements().len(),
            "body_statement_length",
        )?;
        if index >= len {
            return Err(SourceNavigationErrorV1::BodyIndexOutOfBounds {
                owner: self.owner,
                body: body.site().root(),
                index,
                len,
            });
        }
        let seal = SourceViewSealV1::new();
        let site = body.site().statement(index, seal);
        let node = self.project_node(site.node())?;
        Ok(LocatedStmtV1::new(self.owner, site, node, seal))
    }

    /// Re-open one resolver-issued Loop statement without scanning or
    /// reconstructing a body ordinal. The membership token carries the
    /// resolver identity/frame brand; the source view validates that brand and
    /// the sealed owner inventory before projecting the exact node.
    pub(crate) fn stmt_at(
        self,
        membership: &VerifiedCallableLoopMembershipV1,
    ) -> Result<LocatedStmtV1<'a>, SourceNavigationErrorV1> {
        let source = membership.source();
        let Some(function) = self.forest.owner(self.owner) else {
            return Err(SourceNavigationErrorV1::UnknownOwner(self.owner));
        };
        if membership.scope_region().scope().owner() != self.owner
            || membership.scope_region().region().owner() != self.owner
            || !source.matches_identity(
                function.function_origin(),
                function.source_kind(),
                source.site(),
            )
        {
            return Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: source.site().node().clone(),
                reason: "loop_source_foreign_owner",
            });
        }
        let site = source.site();
        if !self
            .forest
            .owner(self.owner)
            .is_some_and(|function| function.source_site_inventory().contains_statement(site))
        {
            return Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: site.node().clone(),
                reason: "statement_not_in_resolver_inventory",
            });
        }
        let node = self.project_node(site.node())?;
        Ok(LocatedStmtV1::new(
            self.owner,
            site.clone(),
            node,
            SourceViewSealV1::new(),
        ))
    }

    /// Re-open one exact resolver-inventoried statement site.
    ///
    /// This does not search syntax or infer a site from a name. It is the
    /// shared source-navigation boundary for sealed products such as function
    /// completion that already own the exact `SourceStmtSiteV1`.
    pub(crate) fn exact_stmt(
        self,
        site: &SourceStmtSiteV1,
    ) -> Result<LocatedStmtV1<'a>, SourceNavigationErrorV1> {
        let Some(function) = self.forest.owner(self.owner) else {
            return Err(SourceNavigationErrorV1::UnknownOwner(self.owner));
        };
        if !function.source_site_inventory().contains_statement(site) {
            return Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: site.node().clone(),
                reason: "statement_not_in_resolver_inventory",
            });
        }
        let node = self.project_node(site.node())?;
        Ok(LocatedStmtV1::new(
            self.owner,
            site.clone(),
            node,
            SourceViewSealV1::new(),
        ))
    }

    pub(crate) fn child_expr_from_stmt(
        self,
        parent: &LocatedStmtV1<'a>,
        role: ExprChildRoleV1,
    ) -> Result<LocatedExprV1<'a>, SourceNavigationErrorV1> {
        self.child_expr(parent.owner(), parent.site().node(), parent.node(), role)
    }

    pub(crate) fn child_expr_from_expr(
        self,
        parent: &LocatedExprV1<'a>,
        role: ExprChildRoleV1,
    ) -> Result<LocatedExprV1<'a>, SourceNavigationErrorV1> {
        self.child_expr(parent.owner(), parent.site().node(), parent.node(), role)
    }

    pub(crate) fn child_body_from_stmt(
        self,
        parent: &LocatedStmtV1<'a>,
        role: BodyChildRoleV1,
    ) -> Result<LocatedBodyV1<'a>, SourceNavigationErrorV1> {
        self.child_body(parent.owner(), parent.site().node(), parent.node(), role)
    }

    #[cfg(test)]
    pub(crate) fn child_function(
        self,
        lambda: &LocatedExprV1<'a>,
    ) -> Result<Self, SourceNavigationErrorV1> {
        self.require_owner(lambda.owner())?;
        if !matches!(lambda.node(), ASTNode::Lambda { .. }) {
            return Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: lambda.site().node().clone(),
                reason: "child_owner_site_is_not_lambda",
            });
        }
        let owned_site = OwnedExprSiteV1::new(self.owner, lambda.site().clone());
        let child = crate::mir::resolved_semantics::owner_forest_tests::child_for_definition(
            self.forest,
            &owned_site,
        )
        .ok_or_else(|| SourceNavigationErrorV1::InvalidSite {
            owner: self.owner,
            site: lambda.site().node().clone(),
            reason: "lambda_child_owner_missing",
        })?;
        let owner_root = self.projection.owner_root(self.unit_syntax_root, child)?;
        Ok(Self {
            owner: child,
            unit_syntax_root: self.unit_syntax_root,
            owner_root,
            forest: self.forest,
            projection: self.projection,
        })
    }

    fn child_expr(
        self,
        actual_owner: FunctionOwnerIdV1,
        parent_site: &SourceNodeSiteV1,
        parent_node: &ASTNode,
        role: ExprChildRoleV1,
    ) -> Result<LocatedExprV1<'a>, SourceNavigationErrorV1> {
        self.require_owner(actual_owner)?;
        let segment =
            role.segment_for(parent_node)
                .ok_or_else(|| SourceNavigationErrorV1::InvalidSite {
                    owner: self.owner,
                    site: parent_site.clone(),
                    reason: "expression_role_parent_mismatch",
                })?;
        let site: SourceExprSiteV1 = SourcePathV1::from_node(parent_site).child(segment).expr();
        let node = self.project_node(site.node())?;
        Ok(LocatedExprV1::new(
            self.owner,
            site,
            node,
            SourceViewSealV1::new(),
        ))
    }

    fn child_body(
        self,
        actual_owner: FunctionOwnerIdV1,
        parent_site: &SourceNodeSiteV1,
        parent_node: &ASTNode,
        role: BodyChildRoleV1,
    ) -> Result<LocatedBodyV1<'a>, SourceNavigationErrorV1> {
        self.require_owner(actual_owner)?;
        let kind =
            role.kind_for(parent_node)
                .ok_or_else(|| SourceNavigationErrorV1::InvalidSite {
                    owner: self.owner,
                    site: parent_site.clone(),
                    reason: "body_role_parent_mismatch",
                })?;
        if matches!(kind, SourceBodyKindV1::Function | SourceBodyKindV1::Lambda) {
            return Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: parent_site.clone(),
                reason: "root_body_requested_as_child",
            });
        }
        let seal = SourceViewSealV1::new();
        let site = SourceBodySiteV1::new_child(self.owner, parent_site.clone(), kind, seal);
        let body = self.project_body(&site.root())?;
        Ok(LocatedBodyV1::new(site, body, seal))
    }

    fn project_node(self, site: &SourceNodeSiteV1) -> Result<&'a ASTNode, SourceNavigationErrorV1> {
        match self.projection.project(self.owner_root, self.owner, site)? {
            ProjectedSourceV1::Node(node) => Ok(node),
            ProjectedSourceV1::Body(_) => Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: site.clone(),
                reason: "expected_node_found_body",
            }),
            ProjectedSourceV1::SyntheticName => Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: site.clone(),
                reason: "synthetic_name_has_no_ast_node",
            }),
        }
    }

    fn project_body(
        self,
        site: &SourceNodeSiteV1,
    ) -> Result<&'a [ASTNode], SourceNavigationErrorV1> {
        match self.projection.project(self.owner_root, self.owner, site)? {
            ProjectedSourceV1::Body(body) => Ok(body),
            _ => Err(SourceNavigationErrorV1::InvalidSite {
                owner: self.owner,
                site: site.clone(),
                reason: "expected_body",
            }),
        }
    }

    fn require_owner(self, actual: FunctionOwnerIdV1) -> Result<(), SourceNavigationErrorV1> {
        if actual == self.owner {
            Ok(())
        } else {
            Err(SourceNavigationErrorV1::ForeignOwner {
                expected: self.owner,
                actual,
            })
        }
    }

    fn checked_source_index(
        self,
        body: &SourceBodySiteV1,
        value: usize,
        role: &'static str,
    ) -> Result<u32, SourceNavigationErrorV1> {
        u32::try_from(value).map_err(|_| SourceNavigationErrorV1::SourceIndexOverflow {
            owner: self.owner,
            body: body.root(),
            value,
            role,
        })
    }

    fn invalid_root_site(self, reason: &'static str) -> SourceNavigationErrorV1 {
        SourceNavigationErrorV1::InvalidSite {
            owner: self.owner,
            site: SourceNodeSiteV1::from_segments(Vec::new()),
            reason,
        }
    }
}
