//! AST-free source products for a resolved loop forest.

use crate::mir::resolved_semantics::{
    FunctionOriginV1, FunctionOwnerIdV1, LoopExecutionFrameKeyV1, ResolvedExitRecordV1,
    SemanticOwnerSourceKindV1, SourceStmtSiteV1, VerifiedResolvedLoopSourceForestV1,
    VerifiedResolvedLoopSourceForestMemberV1,
};

/// One resolver-owned exit row retained by the bounded source forest handoff.
///
/// The source site and its transfer record stay paired so a later consumer
/// cannot join an exit by ordinal or reconstruct its target from syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedLoopCondSourceExitV1 {
    site: SourceStmtSiteV1,
    record: ResolvedExitRecordV1,
}

impl VerifiedLoopCondSourceExitV1 {
    #[cfg(test)]
    pub(crate) const fn record(&self) -> &ResolvedExitRecordV1 {
        &self.record
    }

    pub(crate) fn new(site: SourceStmtSiteV1, record: ResolvedExitRecordV1) -> Self {
        Self { site, record }
    }

    pub(crate) fn site(&self) -> &SourceStmtSiteV1 {
        &self.site
    }

}

/// AST-free co-seal for one nested LoopCond source forest.
///
/// The resolver-issued forest binding owns member order and parentage. The
/// exit rows are collected from the same resolved function and are retained
/// with their exact source sites. This product has no Recipe, route, Builder,
/// MIR, or physical identity and is consumed exactly once by a later owner.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedLoopCondBreakContinueSourceForestProjectionV1 {
    owner: FunctionOwnerIdV1,
    forest: VerifiedResolvedLoopSourceForestV1,
    exits: Box<[VerifiedLoopCondSourceExitV1]>,
    function_origin: FunctionOriginV1,
    source_kind: SemanticOwnerSourceKindV1,
    root_frame_key: LoopExecutionFrameKeyV1,
}

impl VerifiedLoopCondBreakContinueSourceForestProjectionV1 {
    pub(crate) fn new(
        owner: FunctionOwnerIdV1,
        forest: VerifiedResolvedLoopSourceForestV1,
        exits: Box<[VerifiedLoopCondSourceExitV1]>,
        function_origin: FunctionOriginV1,
        source_kind: SemanticOwnerSourceKindV1,
        root_frame_key: LoopExecutionFrameKeyV1,
    ) -> Self {
        Self {
            owner,
            forest,
            exits,
            function_origin,
            source_kind,
            root_frame_key,
        }
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) fn members(&self) -> &[VerifiedResolvedLoopSourceForestMemberV1] {
        self.forest.members()
    }

    #[cfg(test)]
    pub(crate) fn exits(&self) -> &[VerifiedLoopCondSourceExitV1] {
        &self.exits
    }

    pub(crate) fn matches_source_identity(
        &self,
        function_origin: FunctionOriginV1,
        source_kind: SemanticOwnerSourceKindV1,
        root_site: &SourceStmtSiteV1,
    ) -> bool {
        self.function_origin == function_origin
            && self.source_kind == source_kind
            && self.members().first().map(|member| member.source().site()) == Some(root_site)
    }
}
