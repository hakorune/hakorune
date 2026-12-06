//! Source-only demand for the bounded static-call result publication bridge.
//!
//! This product deliberately stops before Builder/MIR.  It normalizes the
//! already sealed exact-i64 source requirement into one AST-free identity that
//! a later physical receipt consumer may borrow.  It does not contain a
//! `ValueId`, a `MirType`, or a callable name selector.

use crate::mir::builder::CanonicalSameModuleCallableKeyV1;
use crate::mir::resolved_semantics::SourceExprSiteV1;

use super::{
    VerifiedCallableResultCallSiteV1, VerifiedCallableResultRepresentationV1,
    VerifiedStaticExactI64RequirementV1,
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedStaticCallResultPublicationDemandV1 {
    caller: CanonicalSameModuleCallableKeyV1,
    site: SourceExprSiteV1,
    target: CanonicalSameModuleCallableKeyV1,
    representation: VerifiedCallableResultRepresentationV1,
    _seal: VerifiedStaticCallResultPublicationDemandSealV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VerifiedStaticCallResultPublicationDemandSealV1;

impl VerifiedStaticCallResultPublicationDemandV1 {
    pub(crate) fn from_exact_i64_requirement(
        requirement: VerifiedStaticExactI64RequirementV1<'_, '_>,
    ) -> Self {
        Self {
            caller: requirement.caller().clone(),
            site: requirement.site().clone(),
            target: requirement.target().clone(),
            representation: requirement.representation().clone(),
            _seal: VerifiedStaticCallResultPublicationDemandSealV1,
        }
    }

    pub(crate) const fn caller(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.caller
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) const fn target(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.target
    }

    pub(crate) const fn representation(&self) -> &VerifiedCallableResultRepresentationV1 {
        &self.representation
    }
}

/// Owned, source-bound activation handoff for one exact static result row.
///
/// This is deliberately smaller than the disconnected activation plan: the
/// declaration/target/result proofs are borrowed only while issuing it, and
/// no AST, Builder, ValueId, or catalog clone crosses the handoff boundary.
/// The caller scope owns its lifetime and consumes it at most once.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedStaticCallResultPublicationHandoffV1 {
    catalog_identity: usize,
    demand: VerifiedStaticCallResultPublicationDemandV1,
    required_callee_i64_arguments: Box<[u32]>,
}

impl VerifiedStaticCallResultPublicationHandoffV1 {
    pub(crate) fn from_exact_i64_requirement(
        requirement: VerifiedStaticExactI64RequirementV1<'_, '_>,
    ) -> Self {
        let catalog_identity = requirement.catalog_identity();
        let required_callee_i64_arguments = requirement
            .required_i64_arguments()
            .to_vec()
            .into_boxed_slice();
        let demand =
            VerifiedStaticCallResultPublicationDemandV1::from_exact_i64_requirement(requirement);
        Self {
            catalog_identity,
            demand,
            required_callee_i64_arguments,
        }
    }

    /// Project an unconditional String/Bool result without inventing a general call row.
    pub(super) fn project_unconditional_result(
        declarations: &crate::mir::builder::VerifiedSameModuleCallableDeclarationCatalogV1,
        caller: &CanonicalSameModuleCallableKeyV1,
        site: &SourceExprSiteV1,
        targets: &crate::mir::source_call_target::VerifiedSourceStaticCallTargetCatalogV1<'_>,
        results: &super::VerifiedSameModuleCallableResultCatalogV1<'_, '_>,
    ) -> Result<Self, super::StaticExactI64RequirementErrorV1> {
        use super::StaticExactI64RequirementErrorV1 as Error;
        if !targets.is_branded_by(declarations) {
            return Err(Error::TargetCatalogBrandMismatch);
        }
        if !results.is_branded_by(declarations, targets) {
            return Err(Error::ResultCatalogBrandMismatch);
        }
        let caller = declarations
            .declaration(caller)
            .ok_or(Error::CallerOutsideCatalog)?
            .key();
        let target = targets
            .target(caller, site)
            .ok_or(Error::SourceTargetUnavailable)?
            .target();
        if target.namespace() != crate::mir::builder::SameModuleCallableNamespaceV1::StaticBoxMethod
        {
            return Err(Error::TargetMustBeStatic);
        }
        let representation = match results.disposition(target) {
            Some(super::VerifiedCallableResultDispositionV1::ExactString) => {
                VerifiedCallableResultRepresentationV1::ExactString
            }
            Some(super::VerifiedCallableResultDispositionV1::ExactBool { required_i64_arguments })
                if required_i64_arguments.is_empty() =>
            {
                VerifiedCallableResultRepresentationV1::ExactBool
            }
            _ => return Err(Error::TargetResultUnavailable),
        };
        if results.call_result(caller, site).is_some() {
            return Err(Error::GeneralCallResultAlreadyAvailable);
        }
        Ok(Self {
            catalog_identity: declarations.brand().identity(),
            demand: VerifiedStaticCallResultPublicationDemandV1 {
                caller: caller.clone(),
                site: site.clone(),
                target: target.clone(),
                representation,
                _seal: VerifiedStaticCallResultPublicationDemandSealV1,
            },
            // Unconditional normal-result proof has no I64 argument requirements.
            required_callee_i64_arguments: Box::new([]),
        })
    }

    /// Complete an unavailable catalog output from the same package Return owner.
    /// The old catalog and source target remain unchanged.
    pub(super) fn project_completed_text_result(
        package: &crate::mir::normal_callable_semantic_package::VerifiedNormalCallableSemanticPackageV1,
        declarations: &crate::mir::builder::VerifiedSameModuleCallableDeclarationCatalogV1,
        caller: &CanonicalSameModuleCallableKeyV1, site: &SourceExprSiteV1,
        targets: &crate::mir::source_call_target::VerifiedSourceStaticCallTargetCatalogV1<'_>,
        results: &super::VerifiedSameModuleCallableResultCatalogV1<'_, '_>,
    ) -> Result<Option<Self>, super::StaticExactI64RequirementErrorV1> {
        use super::StaticExactI64RequirementErrorV1 as Error;
        if !targets.is_branded_by(declarations) { return Err(Error::TargetCatalogBrandMismatch); }
        if !results.is_branded_by(declarations, targets) { return Err(Error::ResultCatalogBrandMismatch); }
        let caller = declarations.declaration(caller).ok_or(Error::CallerOutsideCatalog)?.key();
        let target = targets.target(caller, site).ok_or(Error::SourceTargetUnavailable)?.target();
        if !matches!(results.disposition(target), Some(super::VerifiedCallableResultDispositionV1::Unavailable(_))) {
            return Ok(None);
        }
        let Some(representation) = package.completed_static_text_result_v1(declarations.brand(), target)
            .and_then(|result| result.completed_text_representation_v1())
        else { return Ok(None); };
        if target.namespace() != crate::mir::builder::SameModuleCallableNamespaceV1::StaticBoxMethod {
            return Err(Error::TargetMustBeStatic);
        }
        if results.call_result(caller, site).is_some() { return Err(Error::GeneralCallResultAlreadyAvailable); }
        Ok(Some(Self {
            catalog_identity: declarations.brand().identity(),
            demand: VerifiedStaticCallResultPublicationDemandV1 { caller: caller.clone(), site: site.clone(),
                target: target.clone(), representation,
                _seal: VerifiedStaticCallResultPublicationDemandSealV1 },
            required_callee_i64_arguments: Box::new([]),
        }))
    }

    pub(super) fn from_completed_carrier(
        catalog_identity: usize,
        caller: &CanonicalSameModuleCallableKeyV1,
        site: &SourceExprSiteV1,
        target: &CanonicalSameModuleCallableKeyV1,
    ) -> Self {
        Self {
            catalog_identity,
            demand: VerifiedStaticCallResultPublicationDemandV1 {
                caller: caller.clone(),
                site: site.clone(),
                target: target.clone(),
                representation: VerifiedCallableResultRepresentationV1::OwnedDynamicCarrier,
                _seal: VerifiedStaticCallResultPublicationDemandSealV1,
            },
            required_callee_i64_arguments: Box::new([]),
        }
    }

    pub(super) fn from_general_call_result(
        catalog_identity: usize,
        caller: &CanonicalSameModuleCallableKeyV1,
        site: &SourceExprSiteV1,
        result: &VerifiedCallableResultCallSiteV1<'_>,
    ) -> Option<Self> {
        let target = result.static_target_key()?.clone();
        let (_, required_callee_i64_arguments) = result.same_module_static_evidence()?;
        Some(Self {
            catalog_identity,
            demand: VerifiedStaticCallResultPublicationDemandV1 {
                caller: caller.clone(),
                site: site.clone(),
                target,
                representation: result.result_representation(),
                _seal: VerifiedStaticCallResultPublicationDemandSealV1,
            },
            required_callee_i64_arguments: required_callee_i64_arguments
                .to_vec()
                .into_boxed_slice(),
        })
    }

    pub(crate) const fn catalog_identity(&self) -> usize {
        self.catalog_identity
    }

    pub(crate) const fn caller(&self) -> &CanonicalSameModuleCallableKeyV1 {
        self.demand.caller()
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        self.demand.site()
    }

    pub(crate) const fn target(&self) -> &CanonicalSameModuleCallableKeyV1 {
        self.demand.target()
    }

    pub(crate) const fn representation(&self) -> &VerifiedCallableResultRepresentationV1 {
        self.demand.representation()
    }

    pub(crate) fn required_callee_i64_arguments(&self) -> &[u32] {
        &self.required_callee_i64_arguments
    }

    pub(crate) fn consume(self) -> (VerifiedStaticCallResultPublicationDemandV1, Box<[u32]>) {
        (self.demand, self.required_callee_i64_arguments)
    }
}

#[cfg(test)]
impl VerifiedStaticCallResultPublicationHandoffV1 {
    pub(crate) fn from_test_parts(
        catalog_identity: usize,
        demand: VerifiedStaticCallResultPublicationDemandV1,
        required_callee_i64_arguments: &[u32],
    ) -> Self {
        Self {
            catalog_identity,
            demand,
            required_callee_i64_arguments: required_callee_i64_arguments
                .to_vec()
                .into_boxed_slice(),
        }
    }
}

#[cfg(test)]
impl VerifiedStaticCallResultPublicationDemandV1 {
    pub(crate) fn from_test_parts(
        caller: CanonicalSameModuleCallableKeyV1,
        site: SourceExprSiteV1,
        target: CanonicalSameModuleCallableKeyV1,
    ) -> Self {
        Self {
            caller,
            site,
            target,
            representation: VerifiedCallableResultRepresentationV1::ExactI64,
            _seal: VerifiedStaticCallResultPublicationDemandSealV1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::resolved_semantics::SourcePathSegmentV1;

    fn key(owner: &str, name: &str, arity: usize) -> CanonicalSameModuleCallableKeyV1 {
        CanonicalSameModuleCallableKeyV1::test_static_box_method(owner, name, arity)
    }

    #[test]
    fn source_demand_retains_only_sealed_identity() {
        let caller = key("StringHelpers", "int_to_str", 1);
        let target = key("StringHelpers", "to_i64", 1);
        let site = SourceExprSiteV1::from_node(
            crate::mir::resolved_semantics::SourceNodeSiteV1::from_segments(vec![
                SourcePathSegmentV1::Body(0),
                SourcePathSegmentV1::Initializer(0),
            ]),
        );
        let demand = VerifiedStaticCallResultPublicationDemandV1::from_test_parts(
            caller.clone(),
            site.clone(),
            target.clone(),
        );
        assert_eq!(demand.caller(), &caller);
        assert_eq!(demand.site(), &site);
        assert_eq!(demand.target(), &target);
    }

    #[test]
    fn handoff_is_owned_and_single_use_by_move() {
        let caller = key("StringHelpers", "int_to_str", 1);
        let target = key("StringHelpers", "to_i64", 1);
        let site = SourceExprSiteV1::from_node(
            crate::mir::resolved_semantics::SourceNodeSiteV1::from_segments(vec![
                SourcePathSegmentV1::Body(0),
                SourcePathSegmentV1::Initializer(0),
            ]),
        );
        let handoff = VerifiedStaticCallResultPublicationHandoffV1::from_test_parts(
            17,
            VerifiedStaticCallResultPublicationDemandV1::from_test_parts(
                caller.clone(),
                site.clone(),
                target.clone(),
            ),
            &[0, 2],
        );
        assert_eq!(handoff.catalog_identity(), 17);
        assert_eq!(handoff.caller(), &caller);
        assert_eq!(handoff.site(), &site);
        assert_eq!(handoff.target(), &target);
        assert_eq!(handoff.required_callee_i64_arguments(), &[0, 2]);
        let (demand, ordinals) = handoff.consume();
        assert_eq!(demand.caller(), &caller);
        assert_eq!(ordinals.as_ref(), &[0, 2]);
    }
}
