use crate::analysis::brand_program_declaration_catalog::{
    BrandDeclarationSourceIdV1, BrandProgramDeclarationCatalogDraftV1,
};
use crate::ast::{ASTNode, DeclarationAttrs, Span};

use super::shadow::{
    resolve_owner_shadow_view_with_brand_catalog_v1, ShadowResolveErrorV0,
};
use super::{
    BrandCallSourceRelationKindV1, FunctionSemanticResolverSessionV1, FunctionSyntaxViewV1,
};

use crate::mir::test_support::ast::integer as int;

use crate::mir::test_support::ast::variable as var;

fn call(name: &str, arguments: Vec<ASTNode>) -> ASTNode {
    ASTNode::FunctionCall {
        name: name.into(),
        arguments,
        span: Span::unknown(),
    }
}

use crate::mir::test_support::ast::method_call as method;

use crate::mir::test_support::ast::fixture_function as function;

fn catalog(
) -> crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1 {
    let mut draft = BrandProgramDeclarationCatalogDraftV1::default();
    draft
        .record_effective_declaration(
            BrandDeclarationSourceIdV1::from_program_item_ordinal(4).unwrap(),
            "PageId",
            "i64",
        )
        .unwrap();
    draft.seal()
}

#[test]
fn callable_shadow_excludes_constructor_from_direct_calls_and_seals_unwrap() {
    let catalog = catalog();
    let tree = function(vec![
        call("PageId", vec![int(7)]),
        method(var("PageId"), "unwrap", vec![int(7)]),
    ]);
    let view = FunctionSyntaxViewV1::from_ast(&tree).unwrap();
    let shadow = resolve_owner_shadow_view_with_brand_catalog_v1(
        view,
        Default::default(),
        &catalog,
    )
    .unwrap()
    .function;

    assert_eq!(shadow.brand_calls.len(), 2);
    assert!(shadow.direct_calls.is_empty());

    let mut resolver = FunctionSemanticResolverSessionV1::new(811).unwrap();
    let outcome = resolver
        .resolve_selected_callable_forests_with_body_shapes_and_brand_catalog(
            &[view],
            Some(&catalog),
        )
        .unwrap();
    let super::ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Complete { forests, .. } =
        outcome
    else {
        panic!("catalog-owned Brand calls must not defer")
    };
    let [forest] = forests.as_ref() else {
        panic!("one forest")
    };
    let owner = &forest.root();
    let product = forest.owner(*owner).unwrap();
    let relations = product
        .brand_call_relations()
        .map(|(site, row)| {
            assert_eq!(row.owner(), *owner);
            assert_eq!(row.call_site(), site);
            assert_eq!(row.name(), "PageId");
            row
        })
        .collect::<Vec<_>>();
    assert_eq!(relations.len(), 2);
    assert_eq!(
        relations[0].kind(),
        BrandCallSourceRelationKindV1::Constructor
    );
    assert_eq!(relations[1].kind(), BrandCallSourceRelationKindV1::Unwrap);
    assert_eq!(relations[0].declaration().program_item_ordinal(), 4);
    assert_eq!(relations[0].underlying_type(), "i64");
    assert!(relations[0].receiver_site().is_none());
    assert!(relations[1].receiver_site().is_some());
}

#[test]
fn selected_callable_retains_direct_call_observation_without_issuing_target() {
    let tree = function(vec![call("helper", vec![int(7)])]);
    let view = FunctionSyntaxViewV1::from_ast(&tree).unwrap();
    let mut resolver = FunctionSemanticResolverSessionV1::new(812).unwrap();
    let outcome = resolver
        .resolve_selected_callable_forests_with_body_shapes(&[view])
        .unwrap();
    let super::ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Complete { forests, .. } =
        outcome
    else {
        panic!("ordinary FunctionCall observation must complete")
    };
    let [forest] = forests.as_ref() else {
        panic!("one forest")
    };
    let owner = &forest.root();
    let product = forest.owner(*owner).unwrap();
    let observations = product.direct_call_observations().collect::<Vec<_>>();
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].1.name(), "helper");
    assert_eq!(observations[0].1.arity(), 1);
    assert_eq!(observations[0].1.argument_sites().len(), 1);
    assert!(product.expression_sites().all(|site| product.direct_call_target(site).is_none()));
}

#[test]
fn selected_callable_keeps_direct_call_argument_sites_in_source_order() {
    let tree = function(vec![call("helper", vec![int(1), int(2)])]);
    let view = FunctionSyntaxViewV1::from_ast(&tree).unwrap();
    let mut resolver = FunctionSemanticResolverSessionV1::new(813).unwrap();
    let outcome = resolver
        .resolve_selected_callable_forests_with_body_shapes(&[view])
        .unwrap();
    let super::ResolveSelectedCallableForestsWithBodyShapesOutcomeV1::Complete { forests, .. } =
        outcome
    else {
        panic!("ordinary FunctionCall observation must complete")
    };
    let [forest] = forests.as_ref() else {
        panic!("one forest")
    };
    let owner = &forest.root();
    let product = forest.owner(*owner).unwrap();
    let observations = product.direct_call_observations().collect::<Vec<_>>();
    let [(_, observation)] = observations.as_slice() else {
        panic!("expected one direct-call observation")
    };
    let sites = observation.argument_sites();
    assert_eq!(sites.len(), 2);
    assert!(sites[0] < sites[1]);
}

#[test]
fn invalid_brand_forms_reject_before_argument_traversal() {
    let catalog = catalog();
    let invalid_constructor = function(vec![call("PageId", vec![var("missing"), int(1)])]);
    let error = resolve_owner_shadow_view_with_brand_catalog_v1(
        FunctionSyntaxViewV1::from_ast(&invalid_constructor).unwrap(),
        Default::default(),
        &catalog,
    )
    .unwrap_err();
    assert!(matches!(
        error,
        ShadowResolveErrorV0::BrandConstructorArity { actual: 2, .. }
    ));

    let unsupported = function(vec![method(var("PageId"), "other", vec![var("missing")])]);
    let error = resolve_owner_shadow_view_with_brand_catalog_v1(
        FunctionSyntaxViewV1::from_ast(&unsupported).unwrap(),
        Default::default(),
        &catalog,
    )
    .unwrap_err();
    assert!(matches!(
        error,
        ShadowResolveErrorV0::UnsupportedBrandStaticMethod { .. }
    ));
}
