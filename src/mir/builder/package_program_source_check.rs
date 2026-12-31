//! Cross-checks of one installed callable package against the Program source
//! it was issued from.  They run once, before the package lowers anything, and
//! yield the constructor source cohort the work plan consumes.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::ASTNode;
use crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1;
use crate::parser::{
    ParserNormalProgramBodySourceRowV1, ParserNormalProgramBodySyntaxKindV1,
    ParserNormalProgramSourceLoanRejectV1, ParserNormalProgramSourceLoanV1,
};
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;

use super::callable_declaration_catalog::{
    SameModuleCallableNamespaceV1, SelectedNormalCallableKeyV1, SelectedNormalCallableSourceSiteV1,
    VerifiedSameModuleCallableDeclarationCatalogV1, VerifiedSelectedNormalCallableSourceInventoryV1,
};
use super::normal_instance_constructor_admission::{
    InstanceConstructorPhysicalSourceIssueV1, VerifiedInstanceConstructorPhysicalSourceCohortV1,
};

/// The variant names are part of the refusal text.
#[derive(Debug)]
pub(super) enum PackageProgramSourceIssueV1 {
    SourceLoan {
        _reject: ParserNormalProgramSourceLoanRejectV1,
    },
    InstanceTransfer {
        _issue: InstanceBoxCoverageIssueV1,
    },
    ConstructorSource {
        _issue: InstanceConstructorPhysicalSourceIssueV1,
    },
    CatalogedStaticBoxSource {
        _detail: Box<str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InstanceBoxCoverageIssueV1 {
    MethodCoverage,
    ConstructorCoverage,
    ForeignConstructor,
    StatementPositionOverflow,
}

pub(super) fn verify_package_program_source_v1(
    package: &VerifiedNormalCallableSemanticPackageV1,
) -> Result<VerifiedInstanceConstructorPhysicalSourceCohortV1, PackageProgramSourceIssueV1> {
    package
        .with_normal_program_source_loan(|loan| verify_program_loan_v1(&loan, package))
        .map_err(|_reject| PackageProgramSourceIssueV1::SourceLoan { _reject })?
}

fn verify_program_loan_v1(
    loan: &ParserNormalProgramSourceLoanV1<'_>,
    package: &VerifiedNormalCallableSemanticPackageV1,
) -> Result<VerifiedInstanceConstructorPhysicalSourceCohortV1, PackageProgramSourceIssueV1> {
    let statements = loan
        .statements()
        .map(|row| (row.source_row(), row.statement()))
        .collect::<Vec<_>>();
    verify_instance_box_coverage_v1(&statements, package)
        .map_err(|_issue| PackageProgramSourceIssueV1::InstanceTransfer { _issue })?;
    let cohort =
        VerifiedInstanceConstructorPhysicalSourceCohortV1::issue_from_program_loan(loan, package)
            .map_err(|_issue| PackageProgramSourceIssueV1::ConstructorSource { _issue })?;
    for row in loan.statements() {
        if matches!(
            row.statement(),
            ASTNode::BoxDeclaration { name, is_static: true, is_sync: false, .. }
                if name != "Main"
        ) {
            validate_cataloged_static_box_source(
                package.declaration_catalog(),
                package.selected_callable_sources(),
                |key| package.omitted_closed_app_static_key(key),
                row.position() as usize,
                row.statement(),
            )?;
        }
    }
    Ok(cohort)
}

fn verify_instance_box_coverage_v1(
    statements: &[(ParserNormalProgramBodySourceRowV1, &ASTNode)],
    package: &VerifiedNormalCallableSemanticPackageV1,
) -> Result<(), InstanceBoxCoverageIssueV1> {
    let mut method_keys = BTreeMap::<usize, BTreeMap<Box<str>, usize>>::new();
    for (_, site) in package.selected_callable_sources().entries() {
        if let SelectedNormalCallableSourceSiteV1::ProgramBoxMethod {
            statement_index,
            method_key,
        } = site
        {
            *method_keys
                .entry(*statement_index)
                .or_default()
                .entry(method_key.clone())
                .or_default() += 1;
        }
    }
    let mut constructor_keys = BTreeMap::<usize, BTreeSet<Box<str>>>::new();
    for semantic in package.instance_constructors().rows() {
        let ordinal = semantic.final_box_ordinal() as usize;
        let Some((source_row, ASTNode::BoxDeclaration { name, .. })) = statements
            .iter()
            .find(|(row, _)| usize::try_from(row.position()).ok() == Some(ordinal))
        else {
            return Err(InstanceBoxCoverageIssueV1::ForeignConstructor);
        };
        if source_row.kind() != ParserNormalProgramBodySyntaxKindV1::BoxDeclaration {
            return Err(InstanceBoxCoverageIssueV1::ForeignConstructor);
        }
        if name != semantic.box_name()
            || !constructor_keys
                .entry(ordinal)
                .or_default()
                .insert(semantic.key().into())
        {
            return Err(InstanceBoxCoverageIssueV1::ForeignConstructor);
        }
    }

    for (row, statement) in statements {
        let ordinal = usize::try_from(row.position())
            .map_err(|_| InstanceBoxCoverageIssueV1::StatementPositionOverflow)?;
        let ASTNode::BoxDeclaration {
            is_static: false,
            is_sync: false,
            methods,
            constructors,
            ..
        } = statement
        else {
            continue;
        };
        let mut expected_methods = BTreeMap::<Box<str>, usize>::new();
        for entry in methods.iter_compat_name_order() {
            let ASTNode::FunctionDeclaration { name, .. } = entry.declaration() else {
                return Err(InstanceBoxCoverageIssueV1::MethodCoverage);
            };
            *expected_methods.entry(name.as_str().into()).or_default() += 1;
        }
        if method_keys.remove(&ordinal).unwrap_or_default() != expected_methods {
            return Err(InstanceBoxCoverageIssueV1::MethodCoverage);
        }
        let expected_constructors = constructors
            .keys()
            .map(|key| Box::<str>::from(key.as_str()))
            .collect::<BTreeSet<_>>();
        if constructor_keys.remove(&ordinal).unwrap_or_default() != expected_constructors {
            return Err(InstanceBoxCoverageIssueV1::ConstructorCoverage);
        }
    }
    Ok(())
}

fn validate_cataloged_static_box_source(
    declaration_catalog: &VerifiedSameModuleCallableDeclarationCatalogV1,
    selected_callable_sources: &VerifiedSelectedNormalCallableSourceInventoryV1,
    is_omitted: impl Fn(&CanonicalSameModuleCallableKeyV1) -> bool,
    statement_index: usize,
    statement: &ASTNode,
) -> Result<(), PackageProgramSourceIssueV1> {
    let ASTNode::BoxDeclaration {
        name,
        methods,
        is_interface: false,
        is_record: false,
        is_sync: false,
        is_static: true,
        ..
    } = statement
    else {
        return Err(
            PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                _detail: "cataloged static-box transfer shape mismatch".into(),
            },
        );
    };

    let expected = methods
        .iter_compat_name_order()
        .map(|entry| {
            let ASTNode::FunctionDeclaration { params, .. } = entry.declaration() else {
                return Err(
                    PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                        _detail: format!("cataloged method is not a FunctionDeclaration: {name}")
                            .into(),
                    },
                );
            };
            let arity = u32::try_from(params.len()).map_err(|_| {
                PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                    _detail: format!("cataloged method arity overflow: {name}.{}", entry.name())
                        .into(),
                }
            })?;
            Ok((entry.name().to_owned(), arity))
        })
        .collect::<Result<BTreeSet<_>, PackageProgramSourceIssueV1>>()?;

    let actual = declaration_catalog
        .declarations()
        .filter(|(key, _)| {
            key.namespace() == SameModuleCallableNamespaceV1::StaticBoxMethod && key.owner() == name
        })
        .map(|(key, _)| (key.name().to_owned(), key.arity()))
        .collect::<BTreeSet<_>>();

    let selected_count = selected_callable_sources
        .entries()
        .filter(|(_, site)| {
            matches!(
                site,
                SelectedNormalCallableSourceSiteV1::ProgramBoxMethod {
                    statement_index: selected_statement_index,
                    ..
                } if *selected_statement_index == statement_index
            )
        })
        .count();
    let omitted_count = declaration_catalog
        .declarations()
        .filter(|(key, _)| {
            key.namespace() == SameModuleCallableNamespaceV1::StaticBoxMethod
                && key.owner() == name
                && is_omitted(key)
        })
        .count();
    if selected_count + omitted_count != expected.len() {
        return Err(
            PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                _detail: format!(
                    "cataloged source inventory cardinality mismatch for {name}: expected={} actual={selected_count}",
                    expected.len().saturating_sub(omitted_count)
                )
                .into(),
            },
        );
    }

    for (key, _) in declaration_catalog.declarations().filter(|(key, _)| {
        key.namespace() == SameModuleCallableNamespaceV1::StaticBoxMethod && key.owner() == name
    }) {
        let selected_key = SelectedNormalCallableKeyV1::Cataloged(key.clone());
        if is_omitted(key) {
            if selected_callable_sources.site(&selected_key).is_some() {
                return Err(
                    PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                        _detail: format!(
                            "omitted static source remains selected: {}.{}",
                            key.owner(),
                            key.name()
                        )
                        .into(),
                    },
                );
            }
            continue;
        }
        let Some(SelectedNormalCallableSourceSiteV1::ProgramBoxMethod {
            statement_index: selected_statement_index,
            method_key,
        }) = selected_callable_sources.site(&selected_key)
        else {
            return Err(
                PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                    _detail: format!(
                        "cataloged source inventory missing {}.{}",
                        key.owner(),
                        key.name()
                    )
                    .into(),
                },
            );
        };
        if *selected_statement_index != statement_index || method_key.as_ref() != key.name() {
            return Err(
                PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                    _detail: format!(
                        "cataloged source inventory site mismatch for {}.{}",
                        key.owner(),
                        key.name()
                    )
                    .into(),
                },
            );
        }
    }

    if expected != actual {
        return Err(
            PackageProgramSourceIssueV1::CatalogedStaticBoxSource {
                _detail: format!(
                    "cataloged method partition mismatch for {name}: expected={expected:?} actual={actual:?}"
                )
                .into(),
            },
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "package_program_source_check_tests.rs"]
mod tests;
