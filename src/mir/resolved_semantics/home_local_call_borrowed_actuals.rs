//! Ordered passive actual candidates from the same prefix-local state.
//! Source membership and typed-object domain are verified by the package.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::BindingKindV1;

/// Source of a carrier lent for the duration of the enclosing call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BorrowedCarrierOriginV1 {
    Local(std::rc::Rc<super::super::CheckedExpressionReferenceV1>),
    ComputedRoot(std::rc::Rc<super::super::CheckedArgumentExpressionFrameV1>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BorrowedCallActualValueV1 {
    DeclaredRead(crate::mir::resolved_semantics::home_new_prefix::DeclaredReadValueV1),
    Integer(i64),
    Bool(bool),
    /// Original literal only; no Text entry, residence or execution grant.
    String(Box<str>),
    Null,
    Scalar(BindingRefV1, SourceScalarKind),
    ReceivedNullable(BindingRefV1),
    ReceivedMixed(BindingRefV1),
    Home {
        binding: BindingRefV1,
        root: BindingRefV1,
        acquisition: OwnedExprSiteV1,
        moved: Option<crate::mir::resolved_semantics::ResolvedUnaryExpressionSourceV1>,
    },
    SelfRooted {
        binding: BindingRefV1,
        root: BindingRefV1,
    },
    Binding(BindingRefV1),
    BorrowedCarrier(BorrowedCarrierOriginV1),
    /// Exact original MethodCall membership; no result class or execution proof.
    MethodCall(std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>),
    /// Original destination-less construction. The take contract and
    /// completed acquisition are both checked by their existing owners.
    FreshConstruction(crate::mir::resolved_semantics::ResolvedNewExpressionSourceV1),
    /// Original field spelling, without a live parent or execution proof.
    FieldAccess,
    /// The prefix still owns this exact definite received-call binding.
    ReceivedField {
        parent: BindingRefV1,
        acquisition: OwnedExprSiteV1,
    },
    /// Original expression membership, without value class or execution rights.
    Expression,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BorrowedCallActualCandidateV1 {
    pub(crate) ordinal: u32,
    pub(crate) site: SourceExprSiteV1,
    pub(crate) value: BorrowedCallActualValueV1,
}

impl BorrowedCallActualCandidateV1 {
    /// Corroborate a sealed lexical read without granting a storage class.
    pub(crate) fn corroborates_entry_read(&self, binding: BindingRefV1, formal: BindingRefV1) -> bool {
        match self.value {
            BorrowedCallActualValueV1::SelfRooted { binding: actual, root } => {
                actual == binding && root == formal
            }
            BorrowedCallActualValueV1::Scalar(actual, _) | BorrowedCallActualValueV1::Binding(actual) => {
                actual == binding
            }
            _ => false,
        }
    }
}

/// Original source spelling only. A Binding has no flow, Home or entry grant.
/// The same observer below supplies those proofs from the prefix-local state.
pub(crate) fn borrowed_actual_source_atom_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
) -> Option<BorrowedCallActualValueV1> {
    let source = input.core().expression_source();
    let producer = crate::mir::resolved_value_profile::expression_children::value_site_v1(input, site);
    match source.literal(&producer) {
        Some(ResolvedLiteralSourceV1::Integer(value)) => {
            Some(BorrowedCallActualValueV1::Integer(*value))
        }
        Some(ResolvedLiteralSourceV1::Bool(value)) => Some(BorrowedCallActualValueV1::Bool(*value)),
        Some(ResolvedLiteralSourceV1::Null) => Some(BorrowedCallActualValueV1::Null),
        Some(ResolvedLiteralSourceV1::String(value)) => Some(BorrowedCallActualValueV1::String(value.clone())),
        _ => source
            .negative_integer_immediate(&producer)
            .map(BorrowedCallActualValueV1::Integer)
            .or_else(|| match input.core().variable_ref(site) {
                Some(ResolvedLexicalRefV1::Local(binding)) => {
                    Some(BorrowedCallActualValueV1::Binding(binding))
                }
                _ => input.core().method_call_source_v1(site).map(|source| BorrowedCallActualValueV1::MethodCall(std::sync::Arc::clone(source)))
                    .or_else(|| matches!(input.body_shape().and_then(|shape| shape.expression_shape(site)),
                        Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }))
                        .then_some(BorrowedCallActualValueV1::FieldAccess))
                    .or_else(|| source.binary(site).is_some().then_some(BorrowedCallActualValueV1::Expression)),
            }),
    }
}

fn observe_one_borrowed_call_actuals(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    prior_homes: &[LiveHomeV1],
) -> Option<Vec<BorrowedCallActualCandidateV1>> {
    if site.owner() != input.owner() {
        return None;
    }
    let (_, call) = input
        .core()
        .method_calls()
        .find(|(observed, _)| *observed == site.site())?;
    Some(
        call.arguments()
            .iter()
            .map(|argument| {
                let site = argument.site();
                let moved = input.core().expression_source().moved(site);
                let read_site = input.core().expression_source().stored_value_operand(site);
                let value = match borrowed_actual_source_atom_v1(input, read_site) {
                    Some(BorrowedCallActualValueV1::FieldAccess) => {
                        let received = prefix_known.then(|| {
                            let crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { object, .. } =
                                input.body_shape()?.expression_shape(site)? else { return None; };
                            let ResolvedLexicalRefV1::Local(parent) = input.core().variable_ref(object)?
                                else { return None; };
                            if !prior_homes.iter().any(|home| home.binding() == parent) { return None; }
                            let (acquisition, nullable) = locals.received_call_acquisition(parent)?;
                            (!nullable).then(|| BorrowedCallActualValueV1::ReceivedField {
                                parent, acquisition: acquisition.clone(),
                            })
                        }).flatten();
                        received.unwrap_or(BorrowedCallActualValueV1::FieldAccess)
                    }
                    Some(BorrowedCallActualValueV1::Binding(_)) => {
                        if !prefix_known {
                            // An uncovered path proves no flow state, but
                            // sealed Parameter/`me` bindings are installed
                            // at entry — their self-rooted handle and
                            // trivial scalar observations are entry-stable
                            // facts, never branch-dependent evidence.
                            // Everything else stays `Unknown`.
                            match input.core().variable_ref(read_site) {
                                Some(ResolvedLexicalRefV1::Local(binding))
                                    if input.core().binding(binding).is_some_and(
                                        |record| {
                                            matches!(
                                                record.kind(),
                                                BindingKindV1::Parameter { .. }
                                                    | BindingKindV1::Receiver
                                            )
                                        },
                                    ) =>
                                {
                                    match locals.observe(read_site) {
                                        Some(OrdinaryObservation::Handle(root))
                                            if locals.is_self_rooted_handle(root) =>
                                        {
                                            BorrowedCallActualValueV1::SelfRooted { binding, root }
                                        }
                                        Some(OrdinaryObservation::TrivialLocal(
                                            actual,
                                            Some(kind),
                                        )) if actual == binding => {
                                            BorrowedCallActualValueV1::Scalar(binding, kind)
                                        }
                                        _ => BorrowedCallActualValueV1::Unknown,
                                    }
                                }
                                _ => BorrowedCallActualValueV1::Unknown,
                            }
                        } else {
                            match input.core().variable_ref(read_site) {
                                Some(ResolvedLexicalRefV1::Local(binding)) => match locals
                                    .observe(read_site)
                                {
                                    Some(OrdinaryObservation::TrivialLocal(actual, Some(kind)))
                                        if actual == binding =>
                                    {
                                        BorrowedCallActualValueV1::Scalar(binding, kind)
                                    }
                                    Some(OrdinaryObservation::Handle(root)) => {
                                        if let Some(acquisition) = locals.home_acquisition(root) {
                                            BorrowedCallActualValueV1::Home {
                                                binding,
                                                root,
                                                acquisition: acquisition.clone(),
                                                moved: moved.cloned(),
                                            }
                                        } else if locals.is_self_rooted_handle(root) {
                                            BorrowedCallActualValueV1::SelfRooted { binding, root }
                                        } else {
                                            BorrowedCallActualValueV1::Binding(binding)
                                        }
                                    }
                                    // A received nullable observes as a
                                    // bound value; the stored class alone
                                    // proves it — the non-null mark stays a
                                    // field-read concern since the actual
                                    // carries both runtime states.
                                    Some(OrdinaryObservation::BoundValue(actual))
                                        if actual == binding
                                            && locals.is_received_nullable(binding) =>
                                    {
                                        BorrowedCallActualValueV1::ReceivedNullable(binding)
                                    }
                                    Some(OrdinaryObservation::BoundValue(actual))
                                        if actual == binding && locals.is_received_mixed_v1(binding) =>
                                    {
                                        BorrowedCallActualValueV1::ReceivedMixed(binding)
                                    }
                                    _ if matches!(call.receiver(),
                                        super::super::ResolvedMethodCallReceiverSourceV1::QualifiedUnbound
                                        | super::super::ResolvedMethodCallReceiverSourceV1::CurrentOwner) => {
                                        locals.current_dynamic_argument_read_v1(read_site, prior_homes)
                                            .filter(super::super::CheckedExpressionReferenceV1::is_static_argument_local_carrier_v1)
                                            .map_or(BorrowedCallActualValueV1::Binding(binding),
                                                |read| BorrowedCallActualValueV1::BorrowedCarrier(
                                                    BorrowedCarrierOriginV1::Local(std::rc::Rc::new(read))))
                                    }
                                    _ => BorrowedCallActualValueV1::Binding(binding),
                                },
                                _ => BorrowedCallActualValueV1::Unknown,
                            }
                        }
                    }
                    Some(value) => value,
                    None => BorrowedCallActualValueV1::Unknown,
                };
                let value = if matches!(&value, BorrowedCallActualValueV1::Binding(binding) if locals.is_declared_read_binding_v1(*binding)) {
                    match prefix_known.then(|| locals.nullable_result_reference_v1(read_site)).flatten() {
                        Some(crate::mir::resolved_semantics::home_new_prefix::NullableResultReferenceV1::DeclaredFrom(read)) => BorrowedCallActualValueV1::DeclaredRead(read),
                        // An invalid read never falls back to a generic binding.
                        _ => BorrowedCallActualValueV1::Unknown,
                    }
                } else { value };
                let value = if moved.is_some() && !matches!(value, BorrowedCallActualValueV1::Home { .. }) {
                    BorrowedCallActualValueV1::Unknown
                } else { value };
                BorrowedCallActualCandidateV1 {
                    ordinal: argument.ordinal(),
                    site: site.clone(),
                    value,
                }
            })
            .collect(),
    )
}

/// Observe only calls at exact direct argument sites, in source evaluation
/// order. The callback stages each original inner call before its enclosing
/// call; this does not turn a CallResult into an opaque payload candidate.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_borrowed_call_actuals(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    prior_homes: &[LiveHomeV1],
) -> Vec<(OwnedExprSiteV1, Vec<BorrowedCallActualCandidateV1>)> {
    if site.owner() != input.owner() {
        return Vec::new();
    }
    let mut pending = vec![(site.clone(), false)];
    let mut observed = Vec::new();
    while let Some((site, children_observed)) = pending.pop() {
        if children_observed {
            if let Some(actuals) =
                observe_one_borrowed_call_actuals(input, &site, locals, prefix_known, prior_homes)
            {
                observed.push((site, actuals));
            }
            continue;
        }
        let Some((_, call)) = input
            .core()
            .method_calls()
            .find(|(candidate, _)| *candidate == site.site())
        else {
            continue;
        };
        pending.push((site, true));
        // Reverse stack insertion preserves the declared argument order.
        // A binary/condition subtree is not a direct method-call site and
        // cannot acquire coverage merely by containing a call somewhere.
        for argument in call.arguments().iter().rev() {
            pending.push((
                OwnedExprSiteV1::new(input.owner(), argument.site().clone()),
                false,
            ));
        }
    }
    observed
}

/// Only trees containing the original borrowed projection select the new Return seam.
pub(super) fn contains_borrowed_actual_v1(arguments: &[super::LocalCallArgumentV1]) -> bool {
    arguments.iter().any(|argument| match argument {
        super::LocalCallArgumentV1::BorrowedActual { .. } => true,
        super::LocalCallArgumentV1::CallResult(inner) => {
            contains_borrowed_actual_v1(inner.arguments())
        }
        _ => false,
    })
}

/// Stage calls from a statement's original source expression plan. Direct call
/// statements retain their exact root; value statements use the same
/// postorder source traversal as other whole-expression consumers.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn stage_statement_actuals<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    prior_homes: &[LiveHomeV1],
    result_sites: &std::collections::BTreeSet<OwnedExprSiteV1>,
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<(), E> {
    match statement.node() {
        crate::ast::ASTNode::Return { value: Some(_), .. } => {
            let Some(shape) = input.body_shape() else {
                return Ok(());
            };
            let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else {
                return Ok(());
            };
            let Ok(Some(source)) = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                &ledger, shape, statement.site()) else { return Ok(()); };
            // An argument-position New becomes walkable only after its
            // destination-less Home membership was issued for this call.
            let has_unowned_construction = source.nodes().iter()
                .filter_map(|node| input.core().method_call(node.site()))
                .flat_map(|call| call.arguments())
                .any(|argument| {
                    let site = argument.site();
                    input.core().expression_source().construction(site).is_some()
                        && !result_sites.contains(&OwnedExprSiteV1::new(input.owner(), site.clone()))
                });
            if has_unowned_construction {
                return Ok(());
            }
            let _ = stage_expression_actuals_v1(
                input,
                statement,
                &source,
                locals,
                prefix_known,
                prior_homes,
                local_calls,
                path_calls,
                fields,
                staged,
                port,
            )?;
        }
        crate::ast::ASTNode::MethodCall { .. } => {
            let root = OwnedExprSiteV1::new(
                input.owner(),
                SourceExprSiteV1::from_node(statement.site().node().clone()),
            );
            stage_argument_expressions(
                input,
                statement,
                &root,
                locals,
                prefix_known,
                prior_homes,
                local_calls,
                path_calls,
                fields,
                staged,
                port,
            )?;
        }
        _ => {}
    }
    Ok(())
}

/// Stage original actuals once, then qualify only from this real covered point.
/// Nested/unobserved source staging continues to use Observe without this grant.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn stage_argument_expressions<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    root: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<(), E> {
    stage_argument_roots_v1(
        input,
        statement,
        std::iter::once(root.clone()),
        locals,
        prefix_known,
        homes,
        local_calls,
        path_calls,
        fields,
        staged,
        port,
    )
}

/// Qualify actuals at the same real expression-entry Prefix. Conditional
/// subtrees retain their control owner; this grants no execution or temporary Home.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn stage_expression_actuals_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<bool, E> {
    if source.owner() != input.owner()
        || source.root().statement() != statement.site()
        || !source.children_always_known_v1()
    {
        return Ok(false);
    }
    let Ok(order) = source.ordered_postorder_v1() else {
        return Ok(false);
    };
    stage_argument_roots_v1(
        input,
        statement,
        expression_call_roots(source, order),
        locals,
        prefix_known,
        homes,
        local_calls,
        path_calls,
        fields,
        staged,
        port,
    )?;
    Ok(true)
}

/// Prepare the actuals of an already selected Call on its original control lane.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn stage_selected_call_actuals_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    call: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<(), E> {
    if source.owner() != input.owner() || !source.contains_call_site_v1(call)
        || source.root().statement() != statement.site()
    {
        return Ok(());
    }
    let Ok(order) = source.ordered_eager_subtree_v1(call.site()) else {
        return Ok(());
    };
    stage_argument_roots_v1(
        input, statement, expression_call_roots(source, order), locals, true, homes,
        local_calls, path_calls, fields, staged, port,
    )
}

fn expression_call_roots(
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    order: Vec<usize>,
) -> impl Iterator<Item = OwnedExprSiteV1> + '_ {
    use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1;

    order.into_iter().map(|index| &source.nodes()[index])
        .filter(|node| matches!(node.source(), ExpressionNodeSourceV1::MethodCall))
        .map(|node| OwnedExprSiteV1::new(source.owner(), node.site().clone()))
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn select_condition_actuals_v1<T, E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    locals: &PrefixLocalFlow<'_>,
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    prepare: impl FnOnce(
        Option<&crate::mir::compiler::located::LocatedStmtV1<'_>>,
        &mut Vec<LocalCallObservationV1>,
        &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    ) -> Result<Option<T>, E>,
) -> Result<Option<T>, E> {
    if !source.has_conditional_children_v1() {
        return prepare(None, local_calls, path_calls);
    }
    let Ok(statement) = input.source().exact_stmt(source.root().statement()) else {
        return Ok(None);
    };
    let before = local_calls.len();
    let mut prepared_calls = local_calls.clone();
    let mut prepared_path = std::collections::BTreeSet::new();
    let condition = locals.select_expression_plans_v1(|| {
        prepare(Some(&statement), &mut prepared_calls, &mut prepared_path)
    })?;
    if condition.is_some() {
        local_calls.extend(prepared_calls.drain(before..));
        path_calls.extend(prepared_path);
    }
    Ok(condition)
}

fn stage_argument_roots_v1<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    roots: impl IntoIterator<Item = OwnedExprSiteV1>,
    locals: &PrefixLocalFlow<'_>,
    prefix_known: bool,
    homes: &[LiveHomeV1],
    local_calls: &mut Vec<LocalCallObservationV1>,
    path_calls: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    fields: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    staged: &mut std::collections::BTreeSet<OwnedExprSiteV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<(), E> {
    // Direct-argument recursion and whole-expression traversal can encounter
    // the same source Call. The statement shares one observation set.
    for root in roots {
        if crate::config::env::builder_debug_enabled() {
            eprintln!(
                "[stage-expression-root] statement={:?} root={root:?} prefix_known={prefix_known}",
                statement.site()
            );
        }
        for (call_site, actuals) in
            observe_borrowed_call_actuals(input, &root, locals, prefix_known, homes)
        {
            if !staged.insert(call_site.clone()) {
                continue;
            }
            if crate::config::env::builder_debug_enabled() {
                eprintln!(
                    "[stage-expression-call] statement={:?} call={call_site:?} actuals={actuals:?}",
                    statement.site()
                );
            }
            super::super::argument_expression::observe(
                input,
                statement,
                &call_site,
                &actuals,
                locals,
                prefix_known,
                homes,
                local_calls,
                path_calls,
                fields,
                port,
            )?;
        }
    }
    Ok(())
}
