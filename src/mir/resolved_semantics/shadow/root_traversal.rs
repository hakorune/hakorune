//! Private root input for the shared shadow traversal.
//!
//! FunctionSyntaxViewV1 is the public Function/Lambda seam.

use crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1;
use crate::ast::ASTNode;
use crate::mir::resolved_semantics::function_view::{FunctionBodyOriginV1, ReceiverPolicyV1};
use crate::mir::resolved_semantics::{FunctionSyntaxViewV1, SemanticOwnerRootProfileV1};

use super::path::ShadowSourcePathV0;

#[derive(Clone, Copy)]
pub(in crate::mir) struct FileCallScopeV1<'a> {
    pub(in crate::mir) declarations: &'a crate::mir::builder::VerifiedSameModuleCallableDeclarationCatalogV1,
    pub(in crate::mir) static_owner: Option<&'a str>,
    pub(in crate::mir) brands: &'a VerifiedBrandProgramDeclarationCatalogV1,
}

pub(super) struct ShadowRootTraversalInputV1<'ast, 'schema> {
    params: &'ast [String],
    body: &'ast [ASTNode],
    origin: FunctionBodyOriginV1,
    receiver_policy: ReceiverPolicyV1,
    root_profile: SemanticOwnerRootProfileV1,
    brand_catalog: Option<&'schema VerifiedBrandProgramDeclarationCatalogV1>,
    file_calls: Option<FileCallScopeV1<'schema>>,
}

impl<'ast, 'schema> ShadowRootTraversalInputV1<'ast, 'schema> {
    pub(super) fn dense(view: FunctionSyntaxViewV1<'ast>) -> Self {
        Self {
            params: view.params(),
            body: view.body(),
            origin: view.body_origin(),
            receiver_policy: view.receiver_policy(),
            root_profile: view.root_profile(),
            brand_catalog: None,
            file_calls: None,
        }
    }

    pub(super) fn with_file_calls(mut self, scope: Option<FileCallScopeV1<'schema>>) -> Self {
        self.file_calls = scope;
        self
    }

    pub(super) fn file_calls(&self) -> Option<FileCallScopeV1<'schema>> {
        self.file_calls
    }

    pub(super) fn with_brand_catalog(
        mut self,
        catalog: &'schema VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Self {
        self.brand_catalog = Some(catalog);
        self
    }

    pub(super) const fn params(&self) -> &'ast [String] {
        self.params
    }

    pub(super) const fn receiver_policy(&self) -> ReceiverPolicyV1 {
        self.receiver_policy
    }

    pub(super) const fn root_profile(&self) -> SemanticOwnerRootProfileV1 {
        self.root_profile
    }

    pub(super) const fn brand_catalog(
        &self,
    ) -> Option<&'schema VerifiedBrandProgramDeclarationCatalogV1> {
        self.brand_catalog
    }

    pub(super) fn body_path(&self) -> ShadowSourcePathV0 {
        match self.origin {
            FunctionBodyOriginV1::Function => ShadowSourcePathV0::function_body(),
            FunctionBodyOriginV1::Lambda => ShadowSourcePathV0::lambda_body(),
        }
    }

    pub(super) fn resolve_body(
        &self,
        resolver: &mut super::resolver::ShadowResolverV0<'ast, 'schema>,
    ) -> Result<(), super::product::ShadowResolveErrorV0> {
        match self.origin {
            FunctionBodyOriginV1::Function => {
                resolver.resolve_body(self.body, ShadowSourcePathV0::root_body)
            }
            FunctionBodyOriginV1::Lambda => {
                resolver.resolve_body(self.body, ShadowSourcePathV0::lambda_body_item)
            }
        }
    }
}
