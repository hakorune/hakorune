use super::*;
use crate::ast::{ASTNode, DeclarationAttrs, ParamDecl, Span};

fn function(name: &str, params: &[(&str, Option<&str>)], result: Option<&str>) -> ASTNode {
    ASTNode::FunctionDeclaration {
        name: name.to_string(),
        params: params.iter().map(|(name, _)| (*name).to_string()).collect(),
        param_decls: params
            .iter()
            .map(|(name, ty)| ParamDecl {
                name: (*name).to_string(),
                declared_type_name: ty.map(str::to_string),
            })
            .collect(),
        return_type_name: result.map(str::to_string),
        body: Vec::new(),
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static: true,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

fn admits(tree: &ASTNode) -> bool {
    is_app_main_free_static_profile_v1(
        CallableHeaderSyntaxViewV1::from_function_ast(tree).unwrap(),
        true,
    )
}

#[test]
fn admits_exact_i64_and_map_formals_only() {
    assert!(admits(&function("countdown", &[("n", Some("i64"))], Some("i64"))));
    assert!(admits(&function("size", &[("m", Some("MapBox"))], Some("i64"))));
    // The unannotated result profile also allows zero parameters.
    assert!(admits(&function("make_map", &[], None)));
    assert!(admits(&function("make_map", &[("n", Some("i64"))], None)));
    for spelling in ["int", "Integer", "I64", " i64", "i64 "] {
        assert!(!admits(&function("f", &[("x", Some(spelling))], Some("i64"))));
        assert!(!admits(&function("f", &[("x", Some("i64"))], Some(spelling))));
    }
}

#[test]
fn rejects_missing_or_mismatched_parameter_declarations() {
    assert!(!admits(&function("f", &[], Some("i64"))));

    let mut missing = function("f", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { param_decls, .. } = &mut missing else {
        unreachable!()
    };
    param_decls.clear();
    assert!(!admits(&missing));

    let mut mismatch = function("f", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { param_decls, .. } = &mut mismatch else {
        unreachable!()
    };
    param_decls[0].name = "y".to_string();
    assert!(!admits(&mismatch));
}

#[test]
fn rejects_owner_families_and_metadata_outside_the_profile() {
    let mut instance = function("f", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { is_static, .. } = &mut instance else {
        unreachable!()
    };
    *is_static = false;
    assert!(!admits(&instance));

    assert!(!admits(&function("main", &[("x", Some("i64"))], Some("i64"))));
    assert!(!admits(&function("f/1", &[("x", Some("i64"))], Some("i64"))));

    let mut overridden = function("f", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { is_override, .. } = &mut overridden else {
        unreachable!()
    };
    *is_override = true;
    assert!(!admits(&overridden));

    let mut attributed = function("f", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { uses, .. } = &mut attributed else {
        unreachable!()
    };
    uses.push("io".to_string());
    assert!(!admits(&attributed));
}
