use super::*;

use crate::mir::resolved_semantics::FunctionSemanticResolverSessionV1;

const HOLDER: &str = "box Holder { init(value) { return value } get(value) { return value } }";

fn holder_package() -> VerifiedNormalCallableSemanticPackageV1 {
    let source = crate::mir::test_support::callable_source_without_macros_with_config(
        HOLDER,
        crate::parser::ParserBuildConfig::default(),
    );
    let mut resolver = FunctionSemanticResolverSessionV1::new(143).unwrap();
    crate::mir::normal_callable_semantic_package::issue_normal_callable_semantic_package_v1(
        &mut resolver,
        source,
    )
    .expect("semantic package")
}

/// The coverage check over the parser's own rows, with the Box changed by
/// `change` after the package was issued.
fn coverage_after(change: impl FnOnce(&mut ASTNode)) -> Result<(), InstanceBoxCoverageIssueV1> {
    let package = holder_package();
    let mut rows = package
        .with_normal_program_source_loan(|loan| {
            loan.statements()
                .map(|row| (row.source_row(), row.statement().clone()))
                .collect::<Vec<_>>()
        })
        .expect("parser source loan");
    change(&mut rows[0].1);
    let statements = rows
        .iter()
        .map(|(row, statement)| (*row, statement))
        .collect::<Vec<_>>();
    verify_instance_box_coverage_v1(&statements, &package)
}

#[test]
fn every_instance_box_member_has_an_installed_owner() {
    verify_package_program_source_v1(&holder_package()).expect("exact coverage");
    assert_eq!(coverage_after(|_| {}), Ok(()));
}

#[test]
fn a_constructor_without_an_installed_owner_is_not_covered() {
    let issue = coverage_after(|statement| {
        let ASTNode::BoxDeclaration { constructors, .. } = statement else {
            panic!("Box source")
        };
        let foreign = constructors.get("init/1").expect("init source").clone();
        constructors.insert("foreign/1".to_owned(), foreign);
    });
    assert_eq!(issue, Err(InstanceBoxCoverageIssueV1::ConstructorCoverage));
}
