//! Original Loop Header/body/exit walk through the existing recursive scanner.
//! This source summary is deliberately not Home After or physical permission.
use super::*;
use crate::mir::resolved_semantics::BodyChildRoleV1;

pub(super) fn observe<'a, E>(
    walk: &mut PrefixWalkContext<'_, 'a, E, impl HomeFieldSourceConsultV1<E>>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'a>,
    source: &std::rc::Rc<crate::mir::builder::RetainedCallableLoopSourceV1>,
    path_calls: &mut BTreeSet<OwnedExprSiteV1>,
    locals: &mut PrefixLocalFlow<'a>,
    homes: &mut HomesV1,
    covered_statements: &mut Vec<SourceStmtSiteV1>,
    selected_seen: &mut Vec<OwnedExprSiteV1>,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
    skipped: &mut Option<&'static str>,
) -> Result<(Option<super::local_flow::source_loop::PendingSourceLoopScanV1>, Option<&'static str>), E> {
    let input = walk.input;
    if unavailable.is_some() || source.owner() != input.owner() || source.site() != statement.site() {
        return Ok((None, None));
    }
    let mut header = locals.clone();
    let Some(checkpoint) =
        header.stage_source_loop_headers_v1(std::rc::Rc::clone(source), homes, walk.local_calls)
    else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[source-loop] owner={:?} site={:?} Header basis unavailable",
                input.owner(),
                source.site()
            );
        }
        *skipped = Some("header-basis-unavailable");
        return Ok((None, None));
    };
    let mut child_homes = checkpoint.header_homes.clone();
    let mut child_calls = path_calls.clone();
    let condition = match super::condition::observe_loop(
        input,
        source,
        &header,
        &child_homes,
        walk.local_calls,
        &mut child_calls,
        walk.scalar_field,
        &mut walk.borrowed_actuals,
    )? {
        Ok(Some(condition)) => condition,
        Ok(None) => {
            if crate::config::env::builder_debug_enabled() {
                eprintln!(
                    "[source-loop] owner={:?} site={:?} original Loop condition unavailable",
                    input.owner(),
                    source.site()
                );
            }
            *skipped = Some("loop-condition-unavailable");
            return Ok((None, None));
        }
        Err(reason) => { *skipped = Some(reason); return Ok((None, Some(reason))) }
    };
    let mut child_locals = header.clone();
    if let Some(root) = condition.source().root().expression_site() {
        if let Some((binding, crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::NotEqual)) =
            super::branch::null_guarded_local(input.core(), root)
        {
            child_locals.mark_nonnull(binding);
        }
    }
    let Ok(body) = input
        .source()
        .child_body_from_stmt(statement, BodyChildRoleV1::LoopBody)
    else {
        return Ok((None, None));
    };
    let mut child_covered = covered_statements.clone();
    let mut child_selected = selected_seen.clone();
    let mut child_issue = None;
    let terminated = super::scan::scan_statement_flow(
        walk,
        &body,
        PrefixWalkPath {
            calls: &mut child_calls,
            locals: &mut child_locals,
            homes: &mut child_homes,
            covered: &mut child_covered,
            selected_seen: &mut child_selected,
            unavailable: &mut child_issue,
        },
    )?;
    if !terminated
        && !child_locals.observe_source_loop_backedge_v1(
            &child_homes,
            &child_covered,
            &child_calls,
            &child_issue,
        )
    {
        child_locals.note_source_loop_refusal_v1(child_issue.clone().unwrap_or_else(|| {
            HomePrefixUnavailableV1::PrefixNotCovered(source.site().clone(), Some("loop-backedge-unavailable"))
        }));
    } else if let Some(issue) = &child_issue {
        child_locals.note_source_loop_refusal_v1(issue.clone());
    }
    let prefix_reason = child_issue.as_ref().and_then(HomePrefixUnavailableV1::prefix_reason_v1);
    let Some(mut pending) =
        child_locals.finish_source_loop_headers_v1(checkpoint, &header, condition, walk.local_calls)
    else {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[source-loop] owner={:?} site={:?} scoped Header finish unavailable path={child_issue:?}", input.owner(), source.site());
        }
        *skipped = Some("header-finish-unavailable");
        return Ok((None, prefix_reason));
    };
    let summary = &mut pending.summary;
    if let Err(reason) = summary.validate_original_loop_v2(input) {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[source-loop] owner={:?} function={:?} site={:?} reason={} path={child_issue:?} incoming={:?}",
                input.owner(), crate::mir::resolved_semantics::CallableHeaderSyntaxViewV1::from_function_ast(input.source().root()).map(|header| header.name()), source.site(), reason.label(),
                summary.incoming.as_ref().err());
        }
        summary.refused = Some(reason);
    }
    // Retain failed ports as well: the whole-loop verifier needs the complete
    // source census and must never turn an omitted failed path into success.
    Ok((Some(pending), prefix_reason))
}
