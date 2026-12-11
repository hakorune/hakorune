use crate::ast::ASTNode;
use crate::mir::builder::{
    CanonicalSameModuleCallableKeyV1, SameModuleCallableNamespaceV1,
    VerifiedSameModuleCallableDeclarationCatalogV1,
};
use crate::mir::resolved_semantics::{SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1};
use crate::parser::NyashParser;

pub(crate) fn site(segments: Vec<SourcePathSegmentV1>) -> SourceExprSiteV1 {
    SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(segments))
}

pub(crate) fn return_site() -> SourceExprSiteV1 {
    site(vec![SourcePathSegmentV1::Body(0), SourcePathSegmentV1::Value])
}

pub(crate) fn parse(source: &str) -> ASTNode {
    NyashParser::parse_from_string(source).expect("source-call target fixture must parse")
}

pub(crate) fn catalog_from_ast(root: &ASTNode) -> VerifiedSameModuleCallableDeclarationCatalogV1 {
    VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(root)
        .expect("declaration catalog must seal")
}

pub(crate) fn catalog(source: &str) -> VerifiedSameModuleCallableDeclarationCatalogV1 {
    catalog_from_ast(&parse(source))
}

pub(crate) fn key(
    declarations: &VerifiedSameModuleCallableDeclarationCatalogV1,
    namespace: SameModuleCallableNamespaceV1,
    owner: &str,
    method: &str,
    arity: usize,
) -> CanonicalSameModuleCallableKeyV1 {
    declarations
        .declaration_for(namespace, owner, method, arity)
        .unwrap_or_else(|| panic!("missing declaration {owner}.{method}/{arity}"))
        .key()
        .clone()
}

pub(crate) fn static_key(
    declarations: &VerifiedSameModuleCallableDeclarationCatalogV1,
    owner: &str,
    method: &str,
    arity: usize,
) -> CanonicalSameModuleCallableKeyV1 {
    key(declarations, SameModuleCallableNamespaceV1::StaticBoxMethod, owner, method, arity)
}

pub(crate) fn caller_static_key(
    declarations: &VerifiedSameModuleCallableDeclarationCatalogV1,
    method: &str,
    arity: usize,
) -> CanonicalSameModuleCallableKeyV1 {
    static_key(declarations, "Caller", method, arity)
}
