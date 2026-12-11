use std::collections::HashMap;

use crate::ast::{ASTNode, DeclarationAttrs, LiteralValue, ParamDecl, RuneAttr, Span};
use crate::mir::builder::NormalRootExecutionConsumerV1;
use crate::parser::{NyashParser, ParserBuildConfig, VerifiedFinalCallableProgramSourceV1};

use super::*;

fn function(
    name: &str,
    params: &[(&str, Option<&str>)],
    result: Option<&str>,
    is_static: bool,
) -> ASTNode {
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
        body: vec![ASTNode::Return {
            value: None,
            span: Span::unknown(),
        }],
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

fn static_function(name: &str, params: &[(&str, Option<&str>)], result: Option<&str>) -> ASTNode {
    function(name, params, result, true)
}

fn instance_function(name: &str, params: &[(&str, Option<&str>)], result: Option<&str>) -> ASTNode {
    function(name, params, result, false)
}

fn box_declaration(owner: &str, functions: Vec<ASTNode>, is_static: bool) -> ASTNode {
    let methods = functions
        .into_iter()
        .map(|function| {
            let ASTNode::FunctionDeclaration { name, .. } = &function else {
                unreachable!()
            };
            (name.clone(), function)
        })
        .collect::<HashMap<_, _>>();
    ASTNode::BoxDeclaration {
        name: owner.to_string(),
        fields: Vec::new(),
        field_decls: Vec::new(),
        public_fields: Vec::new(),
        private_fields: Vec::new(),
        methods: crate::ast::BoxMethodInventoryV1::from_legacy_ast_map(methods),
        constructors: HashMap::new(),
        init_fields: Vec::new(),
        weak_fields: Vec::new(),
        delegates: Vec::new(),
        invariants: Vec::new(),
        transitions: Vec::new(),
        is_interface: false,
        is_record: false,
        extends: Vec::new(),
        implements: Vec::new(),
        type_parameters: Vec::new(),
        is_sync: false,
        is_static,
        static_init: None,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}

fn static_box(owner: &str, functions: Vec<ASTNode>) -> ASTNode {
    box_declaration(owner, functions, true)
}

fn instance_box(owner: &str, functions: Vec<ASTNode>) -> ASTNode {
    box_declaration(owner, functions, false)
}

fn program(statements: Vec<ASTNode>) -> ASTNode {
    ASTNode::Program {
        statements,
        span: Span::unknown(),
    }
}

fn scalar() -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(1),
        span: Span::unknown(),
    }
}

fn final_source(source: &str) -> VerifiedFinalCallableProgramSourceV1 {
    let parsed = NyashParser::parse_normal_callable_program_with_build_config(
        source,
        ParserBuildConfig::default(),
    )
    .expect("normal callable source");
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let transformed = crate::r#macro::transform_normal_callable_program_v1(parsed)
            .expect("exact callable transform");
        let crate::r#macro::NormalCallableTransformOutcomeV1::SourceBacked(source) = transformed
        else {
            panic!("fixture must remain source-backed")
        };
        source
    })
}

#[test]
fn seals_static_rows_with_complete_header_and_body_pairing() {
    let source = program(vec![static_box(
        "Helpers",
        vec![
            static_function("seed", &[], Some("i64")),
            static_function("project", &[("value", Some("i64"))], None),
        ],
    )]);
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&source).unwrap();

    assert_eq!(catalog.len(), 2);
    let seed = catalog
        .declaration_for(SameModuleCallableNamespaceV1::StaticBoxMethod, "Helpers", "seed", 0)
        .expect("seed declaration")
        .key();
    assert_eq!(
        seed.namespace(),
        SameModuleCallableNamespaceV1::StaticBoxMethod
    );
    assert_eq!(seed.owner(), "Helpers");
    assert_eq!(seed.name(), "seed");
    assert_eq!(seed.arity(), 0);
    assert_eq!(seed.mir_symbol_projection(), "Helpers.seed/0");
    let seed = catalog.declaration(seed).unwrap();
    assert_eq!(seed.return_type_name(), Some("i64"));
    assert_eq!(seed.body().len(), 1);

    let project = catalog
        .declaration_for(
            SameModuleCallableNamespaceV1::StaticBoxMethod,
            "Helpers",
            "project",
            1,
        )
        .unwrap();
    assert_eq!(project.params(), &["value"]);
    assert_eq!(project.param_decls()[0].name, "value");
    assert_eq!(
        project.param_decls()[0].declared_type_name.as_deref(),
        Some("i64")
    );
    assert_eq!(project.return_type_name(), None);
}

#[test]
fn separates_instance_rows_from_static_candidate_lookup() {
    let source = program(vec![
        instance_box(
            "Ordinary",
            vec![instance_function("run", &[("x", None)], Some("i64"))],
        ),
        static_box("Static", vec![static_function("run", &[("x", None)], None)]),
    ]);
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&source).unwrap();

    assert_eq!(catalog.len(), 2);
    assert_eq!(catalog.static_method_arities("Static", "run").collect::<Vec<_>>(), [1]);
    assert!(catalog.static_method_arities("Ordinary", "run").next().is_none());
    let instance = catalog
        .declaration_for(
            SameModuleCallableNamespaceV1::InstanceBoxMethod,
            "Ordinary",
            "run",
            1,
        )
        .expect("instance method declaration");
    assert_eq!(
        instance.key().namespace(),
        SameModuleCallableNamespaceV1::InstanceBoxMethod
    );
    assert_eq!(instance.return_type_name(), Some("i64"));
}

#[test]
fn retains_exact_uses_and_declaration_attrs() {
    let mut method = instance_function("run", &[("x", Some("i64"))], Some("i64"));
    let ASTNode::FunctionDeclaration { uses, attrs, .. } = &mut method else {
        unreachable!()
    };
    *uses = vec!["rawbuf".to_string(), "atomic".to_string()];
    attrs.runes.push(RuneAttr {
        name: "Inline".to_string(),
        args: vec!["prefer".to_string()],
    });

    let source = program(vec![instance_box("Worker", vec![method])]);
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&source).unwrap();
    let declaration = catalog
        .declaration_for(
            SameModuleCallableNamespaceV1::InstanceBoxMethod,
            "Worker",
            "run",
            1,
        )
        .expect("exact instance declaration");

    assert_eq!(declaration.uses(), &["rawbuf", "atomic"]);
    assert_eq!(
        declaration.attrs().runes,
        [RuneAttr {
            name: "Inline".to_string(),
            args: vec!["prefer".to_string()],
        }]
    );
}

#[test]
fn root_seal_preserves_program_single_box_and_expression_surfaces() {
    let static_root = static_box("Static", vec![static_function("run", &[], None)]);
    let static_catalog =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&static_root).unwrap();
    assert_eq!(static_catalog.len(), 1);
    assert_eq!(static_catalog.static_method_arities("Static", "run").next(), Some(0));

    let instance_root = instance_box(
        "Ordinary",
        vec![instance_function("read", &[], Some("i64"))],
    );
    let instance_catalog =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&instance_root).unwrap();
    assert_eq!(instance_catalog.len(), 1);
    assert!(instance_catalog.static_method_arities("Ordinary", "read").next().is_none());

    assert!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&scalar())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&scalar()).unwrap_err(),
        SameModuleCallableDeclarationCatalogErrorV1::ProgramRequired
    );
}

#[test]
fn declaration_reorder_preserves_normalized_inventory() {
    let attributed = |mut function: ASTNode, capability: &str, hint: &str| {
        let ASTNode::FunctionDeclaration { uses, attrs, .. } = &mut function else {
            unreachable!()
        };
        uses.push(capability.to_string());
        attrs.runes.push(RuneAttr {
            name: "Hint".to_string(),
            args: vec![hint.to_string()],
        });
        function
    };
    let beta = attributed(
        instance_function("read", &[("x", None)], None),
        "rawbuf",
        "hot",
    );
    let alpha = attributed(
        static_function("run", &[("x", None)], None),
        "atomic",
        "cold",
    );
    let left = program(vec![
        instance_box("Beta", vec![beta.clone()]),
        static_box("Alpha", vec![alpha.clone()]),
    ]);
    let right = program(vec![
        static_box("Alpha", vec![alpha]),
        instance_box("Beta", vec![beta]),
    ]);
    let normalized = |source: &ASTNode| {
        let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(source).unwrap();
        catalog
            .declarations()
            .map(|(key, declaration)| {
                (
                    key.namespace(),
                    key.owner().to_string(),
                    key.name().to_string(),
                    key.arity(),
                    declaration.uses().to_vec(),
                    declaration.attrs().clone(),
                )
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(normalized(&left), normalized(&right));
}

#[test]
fn excludes_non_catalog_callable_surfaces() {
    let mut ordinary = instance_box(
        "Ordinary",
        vec![static_function("static_member", &[], None)],
    );
    let ASTNode::BoxDeclaration { constructors, .. } = &mut ordinary else {
        unreachable!()
    };
    constructors.insert("birth".to_string(), instance_function("birth", &[], None));

    let mut record = static_box("Record", vec![static_function("run", &[], None)]);
    let ASTNode::BoxDeclaration { is_record, .. } = &mut record else {
        unreachable!()
    };
    *is_record = true;

    let mut sync = instance_box("Sync", vec![instance_function("run", &[], None)]);
    let ASTNode::BoxDeclaration { is_sync, .. } = &mut sync else {
        unreachable!()
    };
    *is_sync = true;

    let source = program(vec![
        static_function("top_level", &[], None),
        ordinary,
        record,
        sync,
    ]);
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&source).unwrap();
    // Parity with the source-backed issuer: the top-level function mints a
    // canonical FreeFunction row and the `birth` constructor mints a
    // BirthConstructor row, while record/sync surfaces and static members of
    // instance boxes stay outside the catalog.
    assert_eq!(catalog.len(), 2);
    assert!(catalog
        .declaration(&CanonicalSameModuleCallableKeyV1::free_function(
            "top_level",
            0
        ))
        .is_some());
    assert!(catalog
        .declaration(&CanonicalSameModuleCallableKeyV1::birth_constructor(
            "Ordinary", 0
        ))
        .is_some());
}

#[test]
fn birth_constructor_rows_carry_the_normalized_body_and_skip_other_kinds() {
    let mut ordinary = instance_box("Holder", vec![instance_function("seed", &[], None)]);
    let ASTNode::BoxDeclaration { constructors, .. } = &mut ordinary else {
        unreachable!()
    };
    constructors.insert(
        "birth/1".to_string(),
        instance_function("birth", &[("seed", None)], None),
    );
    constructors.insert("init/0".to_string(), instance_function("init", &[], None));
    constructors.insert("pack/0".to_string(), instance_function("pack", &[], None));

    let catalog =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![ordinary]))
            .unwrap();
    let key = CanonicalSameModuleCallableKeyV1::birth_constructor("Holder", 1);
    let declaration = catalog
        .declaration(&key)
        .expect("the birth constructor must mint a canonical row");
    assert_eq!(declaration.params(), &["seed".to_string()]);
    assert_eq!(declaration.body().len(), 1, "row carries the stored body");
    assert!(
        catalog
            .declaration(&CanonicalSameModuleCallableKeyV1::birth_constructor(
                "Holder", 0
            ))
            .is_none(),
        "init/pack kinds mint no row"
    );
    assert!(catalog.keys().all(|key| key.namespace()
        != SameModuleCallableNamespaceV1::BirthConstructor
        || *key == CanonicalSameModuleCallableKeyV1::birth_constructor("Holder", 1)));
}

#[test]
fn rejects_duplicate_owner_and_malformed_method_pairing() {
    let duplicate = program(vec![
        static_box("Helpers", vec![static_function("a", &[], None)]),
        instance_box("Helpers", vec![instance_function("b", &[], None)]),
    ]);
    assert_eq!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&duplicate).unwrap_err(),
        SameModuleCallableDeclarationCatalogErrorV1::DuplicateBoxOwner {
            owner: "Helpers".to_string(),
        }
    );

    let mut malformed = static_box("Helpers", vec![static_function("actual", &[], None)]);
    let ASTNode::BoxDeclaration { methods, .. } = &mut malformed else {
        unreachable!()
    };
    let mut compatibility = std::mem::take(methods).into_compatibility_map();
    let function = compatibility.remove("actual").unwrap();
    compatibility.insert("map_name".to_string(), function);
    *methods = crate::ast::BoxMethodInventoryV1::from_legacy_ast_map(compatibility);
    assert_eq!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![malformed]))
            .unwrap_err(),
        SameModuleCallableDeclarationCatalogErrorV1::MethodNameMismatch {
            owner: "Helpers".to_string(),
            map_name: "map_name".to_string(),
            declaration_name: "actual".to_string(),
        }
    );

    let mut non_function = static_box("Broken", Vec::new());
    let ASTNode::BoxDeclaration { methods, .. } = &mut non_function else {
        unreachable!()
    };
    let mut compatibility = std::mem::take(methods).into_compatibility_map();
    compatibility.insert("run".to_string(), scalar());
    *methods = crate::ast::BoxMethodInventoryV1::from_legacy_ast_map(compatibility);
    assert_eq!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![non_function]))
            .unwrap_err(),
        SameModuleCallableDeclarationCatalogErrorV1::MethodMustBeFunction {
            owner: "Broken".to_string(),
            method: "run".to_string(),
        }
    );
}

#[test]
fn rejects_parameter_declaration_name_and_cardinality_drift() {
    let mut name_drift = static_function("run", &[("value", None)], None);
    let ASTNode::FunctionDeclaration { param_decls, .. } = &mut name_drift else {
        unreachable!()
    };
    param_decls[0].name = "other".to_string();
    let error =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![static_box(
            "Helpers",
            vec![name_drift],
        )]))
        .unwrap_err();
    assert!(matches!(
        error,
        SameModuleCallableDeclarationCatalogErrorV1::ParameterNameMismatch { index: 0, .. }
    ));

    let mut cardinality_drift = instance_function("read", &[("value", None)], None);
    let ASTNode::FunctionDeclaration { param_decls, .. } = &mut cardinality_drift else {
        unreachable!()
    };
    param_decls.clear();
    let error =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![instance_box(
            "Ordinary",
            vec![cardinality_drift],
        )]))
        .unwrap_err();
    assert!(matches!(
        error,
        SameModuleCallableDeclarationCatalogErrorV1::ParameterDeclarationCardinality {
            params: 1,
            declarations: 0,
            ..
        }
    ));
}

#[test]
fn catalog_session_rejects_missing_and_duplicate_install_without_replacing_first() {
    use crate::mir::builder::compilation_context::CompilationContext;

    let mut context = CompilationContext::new();
    assert!(matches!(
        context.callable_declaration_catalog(),
        Err(SameModuleCallableDeclarationCatalogSessionErrorV1::QueryBeforeInstall)
    ));

    let first =
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&program(vec![static_box(
            "Helpers",
            vec![static_function("run", &[], None)],
        )]))
        .unwrap();
    context.install_callable_declaration_catalog(first).unwrap();
    assert_eq!(context.callable_declaration_catalog().unwrap().len(), 1);

    let duplicate = VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&scalar()).unwrap();
    assert_eq!(
        context
            .install_callable_declaration_catalog(duplicate)
            .unwrap_err(),
        SameModuleCallableDeclarationCatalogSessionErrorV1::DuplicateInstall
    );
    assert_eq!(context.callable_declaration_catalog().unwrap().len(), 1);

    context.clear_callable_declaration_catalog();
    assert!(matches!(
        context.callable_declaration_catalog(),
        Err(SameModuleCallableDeclarationCatalogSessionErrorV1::QueryBeforeInstall)
    ));
    let empty = VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&scalar()).unwrap();
    context.install_callable_declaration_catalog(empty).unwrap();
    assert!(context.callable_declaration_catalog().unwrap().is_empty());
}

#[test]
fn selected_install_rejects_an_occupied_catalog_without_replacing_it() {
    use crate::mir::builder::{BuilderInstallConsumerV1, CompilationContext};
    use crate::mir::normal_callable_semantic_package::{
        issue_normal_callable_semantic_package_v1, NormalCallableSemanticPackageInstallIssueV1,
    };
    use crate::mir::resolved_semantics::FunctionSemanticResolverSessionV1;

    let mut context = CompilationContext::new();
    let source = NyashParser::parse_from_string("static box Keep { value(): i64 { return 7 } }")
        .unwrap();
    let original = VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(&source).unwrap();
    context.install_callable_declaration_catalog(original).unwrap();
    let installed = context.callable_declaration_catalog().unwrap();
    let original = installed.keys().cloned().collect::<Vec<_>>();
    assert!(!original.is_empty());

    let mut resolver = FunctionSemanticResolverSessionV1::new(91).unwrap();
    let package = issue_normal_callable_semantic_package_v1(
        &mut resolver,
        final_source("static box Main { main() { return 0 } }"),
    )
    .unwrap();
    let rejected = package.with_normal_callable_install_once(
        &mut context,
        BuilderInstallConsumerV1::new(),
    );
    assert!(matches!(
        rejected,
        Err(NormalCallableSemanticPackageInstallIssueV1::CatalogSlotOccupied)
    ));
    let installed = context.callable_declaration_catalog().unwrap();
    assert_eq!(installed.keys().cloned().collect::<Vec<_>>(), original);
}

#[test]
fn source_backed_app_main_co_seal_retains_parser_identity_and_catalog_brand() {
    let source = final_source("static box Main { main() { 1 } helper() { 2 } }");
    let parser_identity = source
        .normal_root_execution()
        .ready_source()
        .expect("preserved root")
        .app_relation()
        .expect("App relation")
        .main_callable()
        .clone();
    let source = NormalRootExecutionConsumerV1::consume_once(source)
        .expect("root execution")
        .into_consumed_source();
    let catalog = super::issue_source_backed_same_module_callable_catalog_v1(&source)
        .expect("source-backed catalog");
    let co_seal = catalog
        .catalog()
        .source_backed_app_main()
        .expect("App Main identity/catalog co-seal");

    assert!(co_seal.parser_identity().same_as(&parser_identity));
    assert_eq!(
        co_seal.catalog_key().namespace(),
        SameModuleCallableNamespaceV1::StaticBoxMethod
    );
    assert_eq!(co_seal.catalog_key().owner(), "Main");
    assert_eq!(co_seal.catalog_key().name(), "main");
    assert_eq!(co_seal.catalog_key().arity(), 0);
    assert!(catalog.catalog().brand().is_same(co_seal.catalog_brand()));
    assert!(catalog.selected_identities().all(|(key, _, _)| {
        key != &SelectedNormalCallableKeyV1::Cataloged(co_seal.catalog_key().clone())
    }));
}

#[test]
fn source_backed_program_runtime_has_no_app_main_companion() {
    let source = final_source("print(1)");
    let source = NormalRootExecutionConsumerV1::consume_once(source)
        .expect("program-runtime root")
        .into_consumed_source();
    let catalog = super::issue_source_backed_same_module_callable_catalog_v1(&source)
        .expect("source-backed catalog");

    assert!(catalog.catalog().source_backed_app_main().is_none());
}

#[test]
fn source_backed_issuer_co_seals_birth_constructor_rows() {
    let source = final_source("box Holder { seed: i64 birth(seed) { me.seed = seed } }");
    let source = NormalRootExecutionConsumerV1::consume_once(source)
        .expect("program-runtime root")
        .into_consumed_source();
    let catalog = super::issue_source_backed_same_module_callable_catalog_v1(&source)
        .expect("source-backed catalog");

    let key = CanonicalSameModuleCallableKeyV1::birth_constructor("Holder", 1);
    let declaration = catalog
        .catalog()
        .declaration(&key)
        .expect("the source-backed issuer must mint a birth constructor row");
    assert_eq!(declaration.params(), &["seed".to_string()]);
    assert!(!declaration.body().is_empty(), "row carries the body");
    assert!(
        catalog
            .catalog()
            .declaration(&CanonicalSameModuleCallableKeyV1::birth_constructor(
                "Holder", 0
            ))
            .is_none(),
        "only the declared birth arity mints a row"
    );
}
