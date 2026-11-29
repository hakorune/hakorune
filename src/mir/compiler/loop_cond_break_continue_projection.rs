//! Project the resolver-owned forest and exits for a source loop.
//!
//! `FunctionSourceViewV1` is the only syntax observer. The returned product
//! keeps resolver-owned sites and typed exit evidence; it contains no AST,
//! Recipe, route, Builder, CFG, PHI, or physical identity.

use crate::ast::ASTNode;
use crate::mir::loop_structural_facts::{
    VerifiedLoopCondBreakContinueSourceForestProjectionV1, VerifiedLoopCondSourceExitV1,
};
use crate::mir::resolved_semantics::ResolvedExitSiteV1;

use super::function_input::ResolvedFunctionLoweringInputV1;
use super::located::LocatedStmtV1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoopCondBreakContinueForestProjectionRejectV1 {
    ForeignOwner,
    ForestLookup,
    ForestEmpty,
    RootIdentity,
    MemberNotLoop,
    ExitSiteOutsideOwner,
}

/// Co-seal the resolver's complete nested Loop forest and all exits below its
/// root. The forest and exit inventory come from one verified function; no
/// source path is inferred from an AST ordinal or line number.
pub(crate) fn issue_loop_cond_break_continue_source_forest_projection_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    root_loop: &LocatedStmtV1<'_>,
) -> Result<
    VerifiedLoopCondBreakContinueSourceForestProjectionV1,
    LoopCondBreakContinueForestProjectionRejectV1,
> {
    if input.owner() != root_loop.owner() {
        return Err(LoopCondBreakContinueForestProjectionRejectV1::ForeignOwner);
    }
    let function = input.function();
    let forest = function
        .resolved_loop_source_forest(root_loop.site())
        .map_err(|_| LoopCondBreakContinueForestProjectionRejectV1::ForestLookup)?;
    let Some(root) = forest.members().first() else {
        return Err(LoopCondBreakContinueForestProjectionRejectV1::ForestEmpty);
    };
    let root_site = root.source().site();
    let root_frame_key = root.source().frame_key();
    if root_site != root_loop.site() {
        return Err(LoopCondBreakContinueForestProjectionRejectV1::RootIdentity);
    }
    for member in forest.members() {
        let site = member.source().site();
        let located = input
            .source()
            .exact_stmt(site)
            .map_err(|_| LoopCondBreakContinueForestProjectionRejectV1::MemberNotLoop)?;
        if !matches!(located.node(), ASTNode::Loop { .. }) {
            return Err(LoopCondBreakContinueForestProjectionRejectV1::MemberNotLoop);
        }
    }

    let root_segments = root_site.node().segments();
    let mut exits = Vec::new();
    for (exit_site, record) in function.resolved_exits() {
        let ResolvedExitSiteV1::Statement(site) = exit_site else {
            continue;
        };
        if !site.node().segments().starts_with(root_segments) {
            continue;
        }
        if !function.source_site_inventory().contains_statement(site) {
            return Err(LoopCondBreakContinueForestProjectionRejectV1::ExitSiteOutsideOwner);
        }
        exits.push(VerifiedLoopCondSourceExitV1::new(site.clone(), *record));
    }

    Ok(VerifiedLoopCondBreakContinueSourceForestProjectionV1::new(
        input.owner(),
        forest,
        exits.into_boxed_slice(),
        function.function_origin(),
        function.source_kind(),
        root_frame_key,
    ))
}
