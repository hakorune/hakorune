//! Per-statement source walk inside `scan_new_home_flow`: the loop owns no
//! separate authority — every observation still lands in the caller's rows.
use crate::mir::loop_recipe_contract::RetainedSourceLoopProductV1;
use crate::mir::resolved_control_flow::NoDisplacedHomeV1;
use crate::mir::resolved_semantics::{
    ResolvedAssignmentTargetV1, ResolvedLocalWriteV1,
};
use super::*;

fn no_displaced_home(
    function: &crate::mir::resolved_semantics::VerifiedResolvedOwnerCoreV1,
    write: ResolvedLocalWriteV1<'_>,
    locals: &PrefixLocalFlow<'_>,
    homes: &HomesV1,
) -> Option<NoDisplacedHomeV1> {
    let assignment = write.replacement?;
    let initializer = function.expression_source().sole_initializer(write.binding)?;
    let initial_write = ResolvedLocalWriteV1::from_initializer(initializer)?;
    let target = assignment.target_site();
    if initial_write.declaration != write.declaration
        || !write.is_direct_root()
        || !initial_write.is_direct_root()
        || !initial_write.value.node().precedes_in_sequence(target.node())
        || !locals.displaced_home_absent(write.binding, homes)
    {
        return None;
    }
    // The original declaration must still reach this write. A write anywhere
    // before it or within its own RHS can change that generation.
    if function.assignment_targets().any(|(site, destination)| {
        site != target
            && *destination == ResolvedAssignmentTargetV1::BindingRebind(write.binding)
            && !target.node().precedes_in_sequence(site.node())
    }) {
        return None;
    }
    Some(NoDisplacedHomeV1::new(
        assignment.statement_site().clone(), target.clone(), initializer.clone(),
    ))
}

/// Inputs and observation destinations shared by every path of the scan.
/// Each branch and Loop keeps its own local and Home state.
pub(super) struct PrefixWalkContext<'walk, 'source, E, Field> {
    pub(super) input: ResolvedOwnerLoweringInputV1<'source>,
    pub(super) exit_sites: &'walk BTreeSet<SourceStmtSiteV1>,
    pub(super) selected: &'walk BTreeMap<OwnedExprSiteV1, BindingRefV1>,
    pub(super) result_sites: &'walk BTreeSet<OwnedExprSiteV1>,
    pub(super) results: &'walk mut BTreeMap<OwnedExprSiteV1, Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>>,
    pub(super) exit_homes: &'walk mut BTreeMap<SourceStmtSiteV1, Result<RootHomeExitV1, HomePrefixUnavailableV1>>,
    pub(super) maps: &'walk mut Vec<MapHomeObservation>,
    pub(super) local_calls: &'walk mut Vec<LocalCallObservationV1>,
    pub(super) terminal_relations: &'walk mut BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
    pub(super) no_displaced_homes: &'walk mut Vec<NoDisplacedHomeV1>,
    pub(super) argument_observations: &'walk mut BTreeMap<OwnedExprSiteV1, SelectedNewArgumentObservationV1>,
    pub(super) result_prefixes: &'walk mut BTreeMap<
        OwnedExprSiteV1,
        Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>,
    >,
    pub(super) map_compatible: &'walk mut dyn FnMut(&OwnedExprSiteV1, BindingRefV1) -> Result<bool, E>,
    pub(super) terminal_call: &'walk mut dyn FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    pub(super) local_call_route: &'walk mut dyn FnMut(&OwnedExprSiteV1) -> Result<Option<LocalCallRouteV1>, E>,
    pub(super) scalar_field: &'walk mut Field,
    pub(super) borrowed_actuals: &'walk mut dyn FnMut(
        &OwnedExprSiteV1, BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
    pub(super) view_use: &'walk mut dyn FnMut(&OwnedExprSiteV1, BorrowedViewUseRequestV1<'_>) -> Result<bool, E>,
    pub(super) loop_prestate: &'walk mut dyn FnMut(
        LoopI64PreStateRequestV1,
    ) -> Result<Option<std::rc::Rc<RetainedSourceLoopProductV1>>, E>,
    pub(super) object_return: &'walk mut dyn FnMut(
        &OwnedExprSiteV1,
    ) -> Result<Option<ObjectReturnCallQualificationV1>, E>,
}

/// The mutable path shared by ordinary statement and expression descent.
pub(super) struct PrefixWalkPath<'path, 'source> {
    pub(super) calls: &'path mut BTreeSet<OwnedExprSiteV1>,
    pub(super) locals: &'path mut PrefixLocalFlow<'source>,
    pub(super) homes: &'path mut HomesV1,
    pub(super) covered: &'path mut Vec<SourceStmtSiteV1>,
    pub(super) selected_seen: &'path mut Vec<OwnedExprSiteV1>,
    pub(super) unavailable: &'path mut Option<HomePrefixUnavailableV1>,
}

impl<'source> PrefixWalkPath<'_, 'source> {
    fn reborrow(&mut self) -> PrefixWalkPath<'_, 'source> {
        PrefixWalkPath {
            calls: self.calls,
            locals: self.locals,
            homes: self.homes,
            covered: self.covered,
            selected_seen: self.selected_seen,
            unavailable: self.unavailable,
        }
    }
}

fn scan_lexical_body_with_result_v1<'a, E, Field: HomeFieldSourceConsultV1<E>>(
    walk: &mut PrefixWalkContext<'_, 'a, E, Field>,
    body: &crate::mir::compiler::located::LocatedBodyV1<'a>,
    mut path: PrefixWalkPath<'_, 'a>,
    scope: impl FnOnce() -> Option<crate::mir::resolved_semantics::ScopeId>,
    result: impl FnOnce(&mut PrefixWalkContext<'_, 'a, E, Field>, &mut PrefixWalkPath<'_, 'a>) -> Result<(), E>,
) -> Result<bool, E> {
    if scan_statement_flow(walk, body, path.reborrow())? {
        return Ok(true);
    }
    if let Some(scope) = scope() {
        result(walk, &mut path)?;
        path.locals.finish_lexical_body_v1(body.site(), scope, path.homes, path.unavailable);
    } else {
        path.unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
    }
    Ok(false)
}

/// Returns `true` when this path terminated at an explicit exit site —
/// statements past it are unreachable on this path and are never walked.
pub(super) fn scan_statement_flow<'a, E>(
    walk: &mut PrefixWalkContext<'_, 'a, E, impl HomeFieldSourceConsultV1<E>>,
    body: &crate::mir::compiler::located::LocatedBodyV1<'a>,
    path: PrefixWalkPath<'_, 'a>,
) -> Result<bool, E> {
    let PrefixWalkPath {
        calls: path_calls, locals, homes, covered: covered_statements, selected_seen, unavailable,
    } = path;
    let input = walk.input;
    let function = input.core();
    for index in 0..body.statements().len() {
        let Ok(statement) = input.source().body_stmt(body, index) else {
            *unavailable = Some(HomePrefixUnavailableV1::SourceMismatch);
            return Ok(false);
        };
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[home-prefix-step] owner={:?} statement={:?} kind={:?} prior_issue={unavailable:?}",
                input.owner(), statement.site(), statement.node());
        }
        covered_statements.push(statement.site().clone());
        locals.record_comparison_operand_classes_v1(statement.site());
        if matches!(statement.node(), ASTNode::Program { .. }) {
            let Ok(child) = input.source().child_body_from_stmt(
                &statement, crate::mir::resolved_semantics::BodyChildRoleV1::ProgramBody,
            ) else {
                unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
                return Ok(false);
            };
            if scan_lexical_body_with_result_v1(
                walk,
                &child,
                PrefixWalkPath {
                    calls: path_calls, locals, homes, covered: covered_statements,
                    selected_seen, unavailable,
                },
                || function.program_body_scope(&child.site().root()),
                |_, _| Ok(()),
            )? {
                return Ok(true);
            }
            continue;
        }
        if locals.has_moved_out() {
            let statement_path = statement.site().node().segments();
            if let Some(issue) = function.variable_refs().find_map(|(site, reference)| {
                let suffix = site.node().segments().strip_prefix(statement_path)?;
                // Branch/loop bodies are checked by their own path-sensitive
                // walks after any earlier reinitialization in that body.
                if suffix.iter().any(|segment| matches!(segment,
                    SourcePathSegmentV1::IfThenBody | SourcePathSegmentV1::IfThen(_)
                    | SourcePathSegmentV1::IfElseBody | SourcePathSegmentV1::IfElse(_)
                    | SourcePathSegmentV1::LoopBodyRoot | SourcePathSegmentV1::LoopBody(_))) {
                    return None;
                }
                match reference {
                    ResolvedLexicalRefV1::Local(binding) => locals.use_after_move_v1([*binding], site),
                    _ => None,
                }
            }) {
                unavailable.get_or_insert(issue);
            }
        }
        let assignment = if matches!(statement.node(), ASTNode::Assignment { .. }) {
            input.body_shape().and_then(|shape| {
                shape.assignment_sources().iter()
                    .find(|row| row.statement_site() == statement.site())
                    .and_then(|row| function.local_assignment_write(row))
            })
        } else {
            None
        };
        if unavailable.is_none() {
            // A `new` write's own replacement row answers what it displaces.
            if let Some(row) = assignment
                .filter(|write| !walk.selected.contains_key(&OwnedExprSiteV1::new(input.owner(), write.value.clone())))
                .and_then(|write| no_displaced_home(function, write, locals, homes))
            {
                walk.no_displaced_homes.push(row);
            }
            locals.observe_comparison_prefix_homes(statement.site(), homes);
        }
        locals.invalidate_dynamic_field_sources(&statement);
        let mut staged_actuals = BTreeSet::new();
        local_call_flow::stage_statement_actuals(
            input, &statement, locals, unavailable.is_none(), homes, walk.result_sites,
            walk.local_calls, path_calls, walk.scalar_field, &mut staged_actuals, &mut walk.borrowed_actuals,
        )?;
        // Membership already proves the destination-less New belongs to a
        // declared take argument. Every sink borrows that same acquisition.
        let taken_news: Vec<_> = walk.result_sites.iter().filter_map(|site| {
            if site.owner() != input.owner()
                || function.source_site_inventory().containing_statement(site.site()) != Some(statement.site())
            { return None; }
            let (last, parent) = site.site().node().segments().split_last()?;
            let SourcePathSegmentV1::Argument(ordinal) = last else { return None; };
            let call_site = SourceExprSiteV1::from_node(
                crate::mir::resolved_semantics::SourceNodeSiteV1::from_segments(parent.to_vec()));
            let call = function.method_call(&call_site)?;
            if call.arguments().get(*ordinal as usize)?.site() != site.site() { return None; }
            let construction = function.expression_source().construction(site.site())?;
            Some((OwnedExprSiteV1::new(input.owner(), call_site), *ordinal,
                site.clone(), construction.arguments().len()))
        }).collect();
        for (call, ordinal, site, arity) in taken_news {
            let (observation, moved, issue) = super::new_local::observe_new_arguments_v1(
                input, &site, arity, locals, homes, walk.local_calls, walk.scalar_field, &mut walk.borrowed_actuals,
            )?;
            let prefix = match (unavailable.as_ref(), issue, moved.is_empty()) {
                (None, None, true) => crate::mir::resolved_control_flow::issue_taken_new_fault_continuation_v1(
                    input, &site, &call, ordinal,
                ).map_err(|_| HomePrefixUnavailableV1::SourceMismatch).map(|outward_fault|
                    ResultNewHomePrefixV1::from_transition(
                        ResultNewPurposeV1::TakenArgument { call, ordinal },
                        homes, &[], outward_fault, covered_statements,
                    )),
                (prior, issue, _) => Err(prior.cloned().or(issue).unwrap_or(HomePrefixUnavailableV1::SourceMismatch)),
            };
            if walk.argument_observations.insert(site.clone(), observation).is_some()
                || walk.result_prefixes.insert(site, prefix).is_some()
            {
                return Ok(false);
            }
        }

        if let Some(available) = locals.observe_source_loop_exit_v1(
            statement.site(),
            homes,
            covered_statements,
            path_calls,
            unavailable,
        ) {
            if !available {
                locals.note_source_loop_refusal_v1(unavailable.clone().unwrap_or_else(|| {
                    HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), Some("loop-exit-port-unavailable"))
                }));
                unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
            }
            return Ok(true);
        }

        if walk.exit_sites.contains(statement.site()) {
            super::terminal::observe_terminal_statement(
                walk,
                &statement,
                path_calls,
                locals,
                homes,
                covered_statements,
                selected_seen,
                unavailable,
            )?;
            if let Some(issue) = unavailable.as_ref() {
                locals.note_source_loop_refusal_v1(issue.clone());
            }
            return Ok(true);
        }
        if matches!(statement.node(), ASTNode::If { .. }) {
            use crate::mir::resolved_semantics::SourceBodyKindV1 as BodyKind;
            let closing_scope = (index + 1 == body.statements().len()
                && matches!(body.site().kind(), BodyKind::IfThen | BodyKind::IfElse))
                .then(|| function.exact_scope_containing(statement.site().node())).flatten();
            let terminated = super::branch::observe_if_statement(
                walk,
                &statement,
                closing_scope,
                path_calls,
                locals,
                homes,
                covered_statements,
                selected_seen,
                unavailable,
            )?;
            if terminated {
                return Ok(true);
            }
            continue;
        }
        if matches!(statement.node(), ASTNode::Print { .. }) {
            let printed = super::print::observe(
                walk,
                &statement,
                PrefixWalkPath {
                    calls: path_calls, locals, homes, covered: covered_statements,
                    selected_seen, unavailable,
                },
                &mut staged_actuals,
            )?;
            if !matches!(printed, Ok(true)) {
                unavailable.get_or_insert_with(|| {
                    let reason = printed.err().or_else(|| locals.in_source_loop_v1().then_some("print-prefix-unavailable"));
                    HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), reason)
                });
            }
            continue;
        }
        // A literal statement acquires and consumes nothing.
        if matches!(statement.node(), ASTNode::Literal { .. }) {
            continue;
        }
        let expression_site = SourceExprSiteV1::from_node(statement.site().node().clone());
        // A bare Local read neither acquires nor consumes.
        if matches!(statement.node(), ASTNode::Variable { .. })
            && !locals.in_source_loop_v1()
            && matches!(function.variable_ref(&expression_site), Some(ResolvedLexicalRefV1::Local(_)))
        {
            continue;
        }
        if let Some(call) = input.plugin_call(&expression_site) {
            if unavailable.is_none()
                && !observe_plugin_call_v1(locals, homes, call, &expression_site)
            {
                unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
            }
            continue;
        }
        let ASTNode::Local { variables, .. } = statement.node() else {
            if let Some(write) = assignment {
                if observe_external_write_v1(input, write, locals, homes, unavailable) {
                    continue;
                }
                let owned = OwnedExprSiteV1::new(input.owner(), write.value.clone());
                if super::named_array::observe_initializer(
                    input, &statement, &owned, write.binding, write.replacement, locals, homes,
                    unavailable, walk.local_calls, path_calls, walk.scalar_field, &mut walk.borrowed_actuals,
                )? {
                    continue;
                }
                if walk.selected.contains_key(&owned) {
                    local_call_flow::stage_argument_expressions(
                        input, &statement, &owned, locals, unavailable.is_none(), homes,
                        walk.local_calls, path_calls, walk.scalar_field, &mut staged_actuals, &mut walk.borrowed_actuals,
                    )?;
                    super::new_local::observe_selected_new_local(
                        input, write, &owned, walk.selected, walk.results, walk.argument_observations,
                        locals, homes, selected_seen, unavailable, walk.scalar_field,
                        walk.local_calls, &mut walk.borrowed_actuals,
                    )?;
                    continue;
                }
            }
            let mut rebind_refusal = None;
            if super::binding_rebind::observe(
                walk,
                &statement,
                PrefixWalkPath {
                    calls: path_calls, locals, homes, covered: covered_statements,
                    selected_seen, unavailable,
                },
                &mut staged_actuals,
                &mut rebind_refusal,
            )? {
                continue;
            }
            if rebind_refusal == Some(TEXT_ACQUISITION_OUTSIDE_DECLARATION_ORDER) {
                unavailable.get_or_insert_with(|| HomePrefixUnavailableV1::PrefixNotCovered(
                    statement.site().clone(), rebind_refusal,
                ));
                continue;
            }
            if unavailable.is_none()
                && map_flow::observe_local_store_v1(input, &statement, locals, homes, walk.maps)
            {
                continue;
            }
            if map_flow::observe_field_install_v1(
                input,
                &statement,
                locals,
                homes,
                unavailable.is_none(),
                walk.local_calls,
                walk.maps,
                &mut walk.borrowed_actuals,
            )? {
                continue;
            }
            if super::named_array::observe_append(
                input,
                &statement,
                locals,
                homes,
                covered_statements,
                unavailable,
                walk.local_calls,
                path_calls,
                walk.maps,
                walk.scalar_field,
                &mut walk.borrowed_actuals,
            )? {
                continue;
            }
            // Why a lane that owned this statement could not take it.
            let mut declined = None;
            // An operator only needs a frame while something is held.
            let transparent = matches!(statement.node(), ASTNode::BlockExpr { .. })
                && crate::mir::resolved_value_profile::expression_children::value_site_v1(input, &expression_site)
                    != expression_site;
            if transparent || matches!(statement.node(), ASTNode::MethodCall { .. })
                || matches!(statement.node(), ASTNode::BinaryOp { .. }) && !homes.is_empty()
            {
                if let Some(call) = local_call_flow::issue_lexical_i64_discard_call(
                    input,
                    &statement,
                    homes,
                    locals,
                    &mut super::local_call_route::lexical_i64_of(&mut walk.local_call_route),
                    &mut walk.borrowed_actuals,
                )? {
                    path_calls.insert(call.site().clone());
                    walk.local_calls.push(call);
                    locals.commit_statement_takes_v1(statement.site(), walk.local_calls, homes, unavailable, &mut walk.borrowed_actuals)?;
                    continue;
                }
                // A result-owning call or operator whose value is dropped at the statement end.
                let printed = super::print::observe(
                    walk,
                    &statement,
                    PrefixWalkPath {
                        calls: path_calls, locals, homes, covered: covered_statements,
                        selected_seen, unavailable,
                    },
                    &mut staged_actuals,
                )?;
                if matches!(printed, Ok(true)) {
                    continue;
                }
                declined = printed.err();
            }
            // The source effect and its original RHS plan share this Home
            // walk. The existing raw writer remains the sole FieldSet emitter.
            if field_write::observe(
                input,
                &statement,
                locals,
                homes,
                unavailable.is_none(),
                walk.local_calls,
                path_calls,
                &mut staged_actuals,
                &mut walk.borrowed_actuals,
                walk.scalar_field,
                &mut walk.view_use,
            )? {
                // The admitted write commits on this Normal successor, after
                // its RHS. Every writer shares the same borrow invalidation.
                if let Some(shape) = input.body_shape() {
                    if let Some(assignment) = shape.assignment_sources().iter()
                        .find(|row| row.statement_site() == statement.site()) {
                        if let Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::FieldWrite { receiver }) =
                            input.core().assignment_target(assignment.target_site()) {
                            locals.invalidate_declared_read_write_v1(receiver);
                        }
                    }
                }
                continue;
            }
            // A `me.<ArrayBox field>.m(..)` statement whose manifest row
            // returns `NoValue` and whose arguments are Home-neutral is
            // covered without ledger rows — the raw lane already owns
            // `Callee::Method{RuntimeData}`/`ArrayElementWrite` emission.
            if let Some(ready) = field_call::observe_text_append(
                input,
                &statement,
                locals,
                homes,
                unavailable.is_none(),
                walk.local_calls,
                walk.scalar_field,
                &mut walk.borrowed_actuals,
            )? {
                if !ready {
                    unavailable.get_or_insert_with(|| {
                        HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), None)
                    });
                }
                continue;
            }
            if field_call::observe_statement_field_call(
                input,
                &statement,
                locals,
                homes,
                walk.scalar_field,
                &mut walk.view_use,
            )? {
                continue;
            }
            // The current Home prefix lends proven scalar classes at the
            // exact Loop point. Only a complete source-bound After loan can
            // advance this walk; a typed refusal keeps the old first-stop.
            if matches!(statement.node(), ASTNode::Loop { .. }) && unavailable.is_none() {
                if let Some(request) = locals.loop_i64_prestate(statement.site()) {
                    let owner = request.owner();
                    let site = request.site().clone();
                    let selected_loan = (walk.loop_prestate)(request)?;
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!(
                            "[loop-home-scan] owner={owner:?} site={site:?} loan={}",
                            selected_loan.is_some()
                        );
                    }
                    match selected_loan {
                        Some(row) => {
                            let Some(source) = row.observation_source_v1(input) else {
                                unavailable.get_or_insert_with(|| {
                                    HomePrefixUnavailableV1::PrefixNotCovered(
                                        statement.site().clone(), None,
                                    )
                                });
                                continue;
                            };
                            let mut skipped = None;
                            let (summary, loop_reason) = super::source_loop::observe(
                                walk,
                                &statement,
                                &source,
                                path_calls,
                                locals,
                                homes,
                                covered_statements,
                                selected_seen,
                                unavailable,
                                &mut skipped,
                            )?;
                            if let Some(label) = skipped { row.note_scan_refusal_v1(label); }
                            let mut source_refusal = summary.as_ref().and_then(|pending| pending.summary.refused.clone());
                            if let Some(summary) = summary {
                                if let Ok(product) = row.retain_source_product_v2(input, summary) {
                                    match locals.publish_source_loop_v2(std::rc::Rc::clone(&product), homes) {
                                        Ok(outcome) => {
                                            if outcome.is_break() {
                                                return Ok(true);
                                            }
                                            continue;
                                        }
                                        Err(reason) => { source_refusal = Some(reason.into()); }
                                    }
                                }
                            }
                            unavailable.get_or_insert_with(|| {
                                HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), loop_reason)
                            });
                            locals.note_source_loop_refusal_v1(source_refusal.unwrap_or_else(|| {
                                HomePrefixUnavailableV1::PrefixNotCovered(
                                    statement.site().clone(), Some("nested-loop-continuation-unavailable"),
                                ).into()
                            }));
                            continue;
                        }
                        None => {}
                    }
                }
            }
            // Statement kinds this lane does not admit (loop, assignment,
            // match, ...) still contain real call edges — stage their
            // actuals from the sealed call inventory on the pre-statement
            // basis before the prefix marker. Facts only, no Home joins.
            super::branch::stage_unobserved_statement_actuals(
                input,
                &statement,
                locals,
                unavailable.is_none(),
                homes,
                &mut staged_actuals,
                &mut walk.borrowed_actuals,
            )?;
            unavailable.get_or_insert_with(|| {
                let reason = declined.or_else(|| locals.in_source_loop_v1()
                    .then(|| rebind_refusal.unwrap_or("statement-prefix-unavailable")));
                HomePrefixUnavailableV1::PrefixNotCovered(statement.site().clone(), reason)
            });
            // Expression statements still evaluate — contained map literals
            // under the subtree consume Homes and need one flow row each.
            map_descendant_flow::observe_descendant_maps(
                input,
                statement.site(),
                locals,
                homes,
                walk.maps,
                &mut walk.map_compatible,
            )?;
            continue;
        };
        super::local_statement::observe(
            walk,
            &statement,
            path_calls,
            locals,
            homes,
            covered_statements,
            selected_seen,
            unavailable,
        )?;
        locals.commit_statement_takes_v1(statement.site(), walk.local_calls, homes, unavailable, &mut walk.borrowed_actuals)?;
        for ordinal in 0..variables.len() {
            let declaration = SourceBindingSiteV1::Local {
                statement: statement.site().clone(),
                ordinal: ordinal as u32,
            };
            if let Some(binding) = function.declaration_binding(&declaration) {
                locals.record_dynamic_declaration_v1(binding, homes);
            }
        }
    }
    Ok(false)
}
