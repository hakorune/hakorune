//! The static call result publication owner of one installed callable package.
//! It is issued before any Builder effect, so the generic catalogs are not
//! observed again after lowering starts.

use crate::mir::callable_result_representation::{
    VerifiedSameModuleCallableResultCatalogV1, VerifiedStaticCallResultPublicationOwnerV1,
};
use crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1;
use crate::mir::source_call_target::{
    VerifiedStaticImportAliasViewV1, VerifiedWholeSourceStaticCallTargetInventoryV1,
};

/// The variant names are part of the refusal text.
#[derive(Debug)]
pub(super) enum StaticResultPublicationPreflightIssueV1 {
    Import { _detail: Box<str> },
    Targets { _detail: Box<str> },
    Results { _detail: Box<str> },
    PublicationOwner { _detail: Box<str> },
}

pub(super) fn issue_static_result_publication_owner_v1(
    package: &VerifiedNormalCallableSemanticPackageV1,
    imports: &VerifiedStaticImportAliasViewV1<'_>,
) -> Result<VerifiedStaticCallResultPublicationOwnerV1, StaticResultPublicationPreflightIssueV1> {
    let declarations = package.declaration_catalog();
    if !imports.is_branded_by(declarations) {
        return Err(StaticResultPublicationPreflightIssueV1::Import {
            _detail: "[freeze:contract][mir/script-static-lookup/import-brand]".into(),
        });
    }
    let targets = VerifiedWholeSourceStaticCallTargetInventoryV1::verify(declarations, imports)
        .map_err(|error| StaticResultPublicationPreflightIssueV1::Targets {
            _detail: format!("{error:?}").into(),
        })?
        .into_targets();
    let results = VerifiedSameModuleCallableResultCatalogV1::verify(declarations, &targets)
        .map_err(|error| StaticResultPublicationPreflightIssueV1::Results {
            _detail: format!("{error:?}").into(),
        })?;
    VerifiedStaticCallResultPublicationOwnerV1::issue_for_completed_package(package, &targets, &results)
        .map_err(|error| StaticResultPublicationPreflightIssueV1::PublicationOwner {
            _detail: format!("{error:?}").into(),
        })
}

#[cfg(test)]
#[path = "static_result_publication_preflight_tests.rs"]
mod tests;
