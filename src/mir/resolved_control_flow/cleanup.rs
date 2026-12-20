//! Ordered crossed-scope cleanup vocabulary for verified control exits.

use crate::mir::resolved_semantics::home_new_prefix::{HomePrefixUnavailableV1, RootHomeFlow};
use crate::mir::resolved_semantics::ScopeId;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, ResolvedInitializerRelationV1, SourceExprSiteV1, SourceStmtSiteV1,
};

/// The displaced value of one exact local write carries no Home obligation.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir) struct NoDisplacedHomeV1 {
    statement: SourceStmtSiteV1,
    target: SourceExprSiteV1,
    initializer: ResolvedInitializerRelationV1,
}

impl NoDisplacedHomeV1 {
    pub(in crate::mir) fn new(
        statement: SourceStmtSiteV1,
        target: SourceExprSiteV1,
        initializer: ResolvedInitializerRelationV1,
    ) -> Self {
        Self { statement, target, initializer }
    }

    pub(in crate::mir) fn statement(&self) -> &SourceStmtSiteV1 { &self.statement }
    pub(in crate::mir) fn target(&self) -> &SourceExprSiteV1 { &self.target }
    pub(in crate::mir) fn binding(&self) -> BindingRefV1 { self.initializer.binding() }
}

/// Immutable cleanup order sealed before canonical materialization.
///
/// E0's crossed-scope list remains empty. The selected App Main New loan can
/// additionally seal terminal Home bindings, or explicit analysis unavailability.
/// Neither absent nor unavailable Home analysis authorizes empty cleanup.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ResolvedCleanupObligationsV1 {
    crossed_scopes: Box<[ScopeId]>,
    root_flow: Option<RootHomeFlow>,
    no_displaced_homes: Box<[NoDisplacedHomeV1]>,
}

impl ResolvedCleanupObligationsV1 {
    pub(super) fn explicit_empty() -> Self {
        Self {
            crossed_scopes: Box::new([]),
            root_flow: None,
            no_displaced_homes: Box::new([]),
        }
    }

    #[cfg(test)]
    pub(crate) fn crossed_scopes(&self) -> &[ScopeId] {
        &self.crossed_scopes
    }

    pub(super) fn attach_root_flow(&mut self, flow: RootHomeFlow) {
        self.root_flow = Some(flow);
    }
    pub(crate) fn root_flow(&self) -> Option<&RootHomeFlow> {
        self.root_flow.as_ref()
    }
    pub(super) fn attach_no_displaced_homes(&mut self, rows: Vec<NoDisplacedHomeV1>) {
        self.no_displaced_homes = rows.into_boxed_slice();
    }
    pub(in crate::mir) fn no_displaced_home(&self, site: &SourceExprSiteV1) -> Option<&NoDisplacedHomeV1> {
        self.no_displaced_homes.iter().find(|row| row.target() == site)
    }
    #[cfg(test)]
    pub(crate) fn terminal_homes(
        &self,
    ) -> Option<Result<&[LiveHomeV1], &HomePrefixUnavailableV1>> {
        self.root_flow.as_ref().map(RootHomeFlow::terminal_homes)
    }
}
