//! Function-local direct-call observation rows.

/// Facts observed for one direct-call expression before a callable target is
/// issued.  This is intentionally not a target, recipe, or physical carrier:
/// the source site remains the map key owned by `ResolvedFunctionDataV1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedDirectCallObservationV1 {
    name: Box<str>,
    arity: u32,
    argument_sites: Box<[super::source_site::SourceExprSiteV1]>,
}

impl ResolvedDirectCallObservationV1 {
    pub(super) fn from_parts(
        name: Box<str>,
        arity: u32,
        argument_sites: Box<[super::source_site::SourceExprSiteV1]>,
    ) -> Self {
        Self {
            name,
            arity,
            argument_sites,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) const fn arity(&self) -> u32 {
        self.arity
    }

    pub(crate) fn argument_sites(&self) -> &[super::source_site::SourceExprSiteV1] {
        &self.argument_sites
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolvedDirectCallVerificationErrorV1 {
    ArgumentSiteCardinalityMismatch {
        site: super::source_site::SourceExprSiteV1,
    },
    DuplicateArgumentSite {
        site: super::source_site::SourceExprSiteV1,
    },
}
