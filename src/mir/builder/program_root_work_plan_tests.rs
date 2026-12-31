use super::*;
use crate::ast::{DeclarationAttrs, Span};
use crate::mir::builder::callable_declaration_catalog::VerifiedSameModuleCallableDeclarationCatalogV1;


use crate::mir::test_support::ast::integer as literal;

fn function(name: &str) -> ASTNode {
    ASTNode::FunctionDeclaration {
        name: name.to_owned(),
        params: Vec::new(),
        param_decls: Vec::new(),
        return_type_name: None,
        body: vec![ASTNode::Return {
            value: Some(Box::new(literal(0))),
            span: Span::unknown(),
        }],
        uses: Vec::new(),
        contracts: Vec::new(),
        is_static: true,
        is_override: false,
        attrs: DeclarationAttrs::default(),
        span: Span::unknown(),
    }
}




#[test]
fn selected_top_level_functions_reject_duplicate_physical_projection() {
    let root = ASTNode::Program {
        statements: vec![function("same"), function("same")],
        span: Span::unknown(),
    };
    // The canonical catalog owns the earlier rejection: two top-level
    // declarations projecting to one `free_function` key collide at seal.
    assert_eq!(
        VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&root).unwrap_err(),
        crate::mir::builder::callable_declaration_catalog::SameModuleCallableDeclarationCatalogErrorV1::DuplicateCanonicalKey(
            crate::mir::builder::callable_declaration_catalog::CanonicalSameModuleCallableKeyV1::free_function("same", 0)
        )
    );
}


#[test]
fn raw_top_level_functions_do_not_issue_selected_receipts() {
    let plan = PreparedProgramRootWorkPlanV1::prepare_with_constructor_sources(
        vec![function("same")],
        false,
        ProgramRootWorkPlanAdmissionV1::RawCompatibility,
        None,
        None,
    )
    .expect("raw work plan");
    let parts = plan.into_parts();
    assert!(matches!(
        &parts.immediate[0],
        PreparedProgramRootImmediateWorkV1::TopLevelFunction(_)
    ));
}

#[test]
fn selected_normal_without_constructor_cohort_rejects_before_partition() {
    let statements = vec![literal(1)];
    let root = ASTNode::Program {
        statements: statements.clone(),
        span: Span::unknown(),
    };
    let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_program(&root)
        .expect("selected callable catalog");
    let error =
        PreparedProgramRootWorkPlanV1::prepare_with_constructor_sources(
            statements,
            true,
            ProgramRootWorkPlanAdmissionV1::SelectedNormal,
            Some(catalog.selected_source_inventory()),
            None,
        )
        .expect_err("SelectedNormal must not proceed without its constructor cohort");
    assert!(error.contains("instance-constructor-source/cohort-missing"));
}

#[test]
fn physical_constructor_demands_retain_one_parser_source_id() {
    for source in [
        "box Holder { init(value) { return value } }",
        "box Holder<T> { init(value) { return value } }",
    ] {
        let source = crate::mir::test_support::callable_source_without_macros_with_config(
            source,
            crate::parser::ParserBuildConfig::default(),
        );
        let mut resolver =
            crate::mir::resolved_semantics::FunctionSemanticResolverSessionV1::new(144).unwrap();
        let package = crate::mir::normal_callable_semantic_package::issue_normal_callable_semantic_package_v1(
            &mut resolver,
            source,
        )
        .expect("semantic package");
        let cohort =
            crate::mir::builder::package_program_source_check::verify_package_program_source_v1(
                &package,
            )
            .expect("physical source cohort");
        let statements = package
            .with_normal_program_source_loan(|loan| {
                loan.statements()
                    .map(|row| row.statement().clone())
                    .collect::<Vec<_>>()
            })
            .expect("parser source loan");
        let parts = PreparedProgramRootWorkPlanV1::prepare_with_constructor_sources(
            statements,
            false,
            ProgramRootWorkPlanAdmissionV1::SelectedNormal,
            Some(package.selected_callable_sources()),
            Some(&cohort),
        )
        .expect("physical source transfer")
        .into_parts();
        let PreparedProgramRootImmediateWorkV1::InstanceBox(immediate) = &parts.immediate[0] else {
            panic!("expected immediate instance Box")
        };
        let sources = immediate
            .normal_constructor_sources
            .as_ref()
            .expect("constructor sources");
        assert_eq!(sources.sources().len(), 1);
        assert!(sources.sources()[0]
            .source_id()
            .same_as(package.instance_constructors().rows()[0].source_id()));
        assert_eq!(
            sources.role(),
            crate::mir::builder::normal_instance_constructor_admission::InstanceConstructorDemandRoleV1::ImmediateDeclaration
        );
        assert_eq!(
            parts
                .constructor_demand_manifest
                .as_ref()
                .expect("manifest")
                .expectations()
                .len(),
            1
        );
    }
}
