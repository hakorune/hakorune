use super::*;

fn environment(name: &str) -> ResolverNominalTypeEnvironmentV1 {
    ResolverNominalTypeEnvironmentV1::issue([ResolverNominalBoxDeclarationInputV1::new(0, name)])
        .expect("nominal environment should issue")
}

#[test]
fn declaration_issuer_uses_a_fresh_resolver_brand_per_catalog() {
    let first = environment("TextLike");
    let second = environment("TextLike");
    let (_, first_type) = first.source_declaration(0).expect("first nominal Box");
    let (_, second_type) = second.source_declaration(0).expect("second nominal Box");

    assert_ne!(first_type.brand(), second_type.brand());
    assert_ne!(first_type, second_type);
}

#[test]
fn nominal_environment_rejects_duplicate_source_identity() {
    let error = ResolverNominalTypeEnvironmentV1::issue([
        ResolverNominalBoxDeclarationInputV1::new(0, "TextLike"),
        ResolverNominalBoxDeclarationInputV1::new(0, "Other"),
    ])
    .expect_err("source statement identity must be unique");

    assert!(matches!(
        error,
        ResolverNominalTypeEnvironmentIssueV1::DuplicateSourceStatement { .. }
    ));
}

#[test]
fn nominal_environment_rejects_duplicate_nominal_name() {
    let error = ResolverNominalTypeEnvironmentV1::issue([
        ResolverNominalBoxDeclarationInputV1::new(0, "TextLike"),
        ResolverNominalBoxDeclarationInputV1::new(1, "TextLike"),
    ])
    .expect_err("nominal type name must not alias two source declarations");

    assert!(matches!(
        error,
        ResolverNominalTypeEnvironmentIssueV1::DuplicateSourceName { .. }
    ));
}
