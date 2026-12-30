//! Context-free source exit snapshots. The collector never owns a Prefix clone
//! or the shared expression inventory, so completed Loop products cannot cycle.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::{
    refusal_with_cause_v1, HomePrefixUnavailableV1, LiveHomeV1, SourceNullExclusionV1,
};
use crate::mir::resolved_semantics::{
    ResolvedControlTransferV1 as Transfer, ResolvedExitOriginV1 as Origin, ResolvedExitSiteV1,
    ScopeId, ScopeKindV1, SourceStmtSiteV1,
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum SourceLoopPortKindV1 {
    Backedge,
    Break(SourceStmtSiteV1),
    Continue(SourceStmtSiteV1),
}

impl SourceLoopPortKindV1 {
    pub(crate) fn edge_v1(&self) -> Edge {
        match self {
            Self::Backedge => Edge::Backedge,
            Self::Break(site) => Edge::Break(site.clone()),
            Self::Continue(site) => Edge::Continue(site.clone()),
        }
    }
}

#[derive(Clone)]
pub(crate) struct SourceLoopPortSnapshotV1 {
    pub(crate) kind: SourceLoopPortKindV1,
    // Exact path classes, not the mutable Loop collector or an After class.
    locals: BTreeMap<BindingRefV1, StoredLocal>,
    nonnull: BTreeSet<BindingRefV1>,
    null_exclusions: BTreeMap<BindingRefV1, Rc<SourceNullExclusionV1>>,
    homes: Box<[LiveHomeV1]>,
    crossed: Box<[ScopeId]>,
    normal_ends: Box<[LiveHomeV1]>,
    covered: Box<[SourceStmtSiteV1]>,
    calls: BTreeSet<OwnedExprSiteV1>,
    pub(crate) unavailable: Option<HomePrefixUnavailableV1>,
}

impl SourceLoopPortSnapshotV1 {
    pub(crate) fn homes(&self) -> &[LiveHomeV1] {
        &self.homes
    }
    pub(crate) fn normal_ends(&self) -> &[LiveHomeV1] {
        &self.normal_ends
    }
    pub(crate) fn crossed_scopes(&self) -> &[ScopeId] {
        &self.crossed
    }

    /// Check the surviving outer responsibilities after lexical Ends.
    /// Only edges returning to Header must preserve its narrowing and loans.
    pub(super) fn verify_retained_homes_and_header(
        &self, header: &PrefixLocalFlow<'_>, header_homes: &[LiveHomeV1],
    ) -> Result<(), &'static str> {
        let retained = || self.homes.iter().filter(|home| !self.normal_ends.contains(home));
        if !retained().map(LiveHomeV1::binding).eq(header_homes.iter().map(LiveHomeV1::binding)) {
            return Err("execution-normal-home-closure");
        }
        for (actual, before) in retained().zip(header_homes) {
            let carried_here = matches!(before, LiveHomeV1::LoopCarrier { .. })
                && header.source_loop_header_basis_v1(before.binding()).is_some();
            if !carried_here && actual != before {
                return Err("execution-normal-home-generation");
            }
        }
        if matches!(self.kind, SourceLoopPortKindV1::Break(_)) {
            return Ok(());
        }
        if !header.nonnull.is_subset(&self.nonnull) || header.null_exclusions.iter()
            .any(|(binding, proof)| self.null_exclusions.get(binding) != Some(proof))
        {
            return Err("source Loop Header narrowing not preserved");
        }

        let function = header.input.core();
        let mut edge = header.clone();
        edge.locals.clone_from(&self.locals);
        let available = |value: Option<&StoredLocal>| {
            !matches!(value, None | Some(StoredLocal::Uninitialized | StoredLocal::MovedOut | StoredLocal::Consumed))
        };
        let retained_support = |root| {
            function.binding(root).is_some_and(|row| !self.crossed.contains(&row.owner_scope()))
                && available(edge.locals.get(&root))
                && header.home_acquisition(root) == edge.home_acquisition(root)
        };
        for (&binding, before) in &header.locals {
            if !available(Some(before)) {
                continue;
            }
            let after = edge.locals.get(&binding);
            if !available(after) {
                return Err("source Loop Header binding unavailable");
            }
            let same_loan = || after.is_some_and(|other| stored_local_same(before, other));
            let supports_header = match before {
                StoredLocal::Handle(root) | StoredLocal::FieldAlias { root, .. }
                | StoredLocal::BorrowedArray { root, .. } => same_loan() && retained_support(*root),
                StoredLocal::BorrowedNullable(state) if state.read_valid()
                    && header.has_declared_read_origin_v1(binding)
                    && state.loans().all(|loan| header.declared_read_support_live_v1(loan)) =>
                {
                    same_loan() && state.loans().all(|loan| edge.declared_read_support_live_v1(loan))
                }
                StoredLocal::ReceivedMixed(_) if header.is_received_mixed_v1(binding) =>
                    same_loan() && edge.is_received_mixed_v1(binding),
                StoredLocal::StoredMapGet(frame) =>
                    same_loan() && retained_support(frame.source().receiver().receiver()),
                StoredLocal::BorrowedMap => same_loan(),
                _ => true,
            };
            if !supports_header {
                return Err("source Loop Header borrow support unavailable");
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceLoopRefusalV1 {
    Path(HomePrefixUnavailableV1),
    Check(&'static str),
}

impl From<HomePrefixUnavailableV1> for SourceLoopRefusalV1 {
    fn from(issue: HomePrefixUnavailableV1) -> Self {
        Self::Path(issue)
    }
}

impl From<&'static str> for SourceLoopRefusalV1 {
    fn from(reason: &'static str) -> Self {
        Self::Check(reason)
    }
}

impl SourceLoopRefusalV1 {
    pub(crate) const UNAVAILABLE: &'static str = "source Loop has an unavailable path";

    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Path(_) => Self::UNAVAILABLE,
            Self::Check(reason) => reason,
        }
    }

    pub(crate) fn append_cause(&self, refusal: String, loop_site: &SourceStmtSiteV1) -> String {
        let (site, reason) = match self {
            Self::Path(issue) => issue.reason_v1(),
            Self::Check(reason) => (None, *reason),
        };
        let site = site.unwrap_or_else(|| loop_site.node());
        refusal_with_cause_v1(format!("{refusal} site={site:?}"), Some(reason))
    }
}

pub(super) fn first_path_issue(
    ports: &[SourceLoopPortSnapshotV1], first: Option<&SourceLoopRefusalV1>,
) -> Option<SourceLoopRefusalV1> {
    first.cloned().or_else(|| ports.iter().find_map(|port| port.unavailable.clone().map(Into::into)))
}

/// The source walk has checked every port. Only a successful seal lets the
/// loop summary enter Recipe assembly. The pending port checks stay out of
/// the retained product.
pub(crate) struct PendingSourceLoopScanV1 {
    pub(crate) summary: SourceLoopScanSummaryV1,
    port_checks: Result<(), SourceLoopRefusalV1>,
}
impl PendingSourceLoopScanV1 {
    pub(super) fn new(
        summary: SourceLoopScanSummaryV1, port_checks: Result<(), SourceLoopRefusalV1>,
    ) -> Self {
        Self { summary, port_checks }
    }

    pub(crate) fn seal(self) -> Result<SourceLoopScanSummaryV1, SourceLoopRefusalV1> {
        self.port_checks?;
        Ok(self.summary)
    }
}

pub(crate) struct SourceLoopScanSummaryV1 {
    pub(crate) entry_homes: Box<[LiveHomeV1]>,
    pub(crate) split_static_entries: Vec<BindingRefV1>,
    pub(crate) condition: Rc<super::super::super::CheckedBoolConditionFrameV1>,
    pub(crate) refused: Option<SourceLoopRefusalV1>,
    pub(crate) source: Rc<RetainedCallableLoopSourceV1>,
    pub(crate) headers: BTreeMap<BindingRefV1, Rc<LoopHeaderValueBasisV1>>,
    pub(crate) ports: Vec<SourceLoopPortSnapshotV1>,
    pub(crate) incoming: Result<Box<[CheckedSourceLoopBindingIncomingV1]>, SourceLoopRefusalV1>,
    // Original body expression roots, including roots with no carrier write.
    // Own immutable frames, never the shared inventory or this Loop's slot.
    pub(crate) body_expressions: Box<[super::super::super::HomeExpressionPlanV1]>,
    pub(super) rebound_dynamic_carriers: BTreeSet<BindingRefV1>,
}

/// Complete original predecessor relations and their checked source producers.
/// These are inputs to Recipe construction, never a Home After/physical grant.
#[derive(Debug)]
pub(crate) struct CheckedSourceLoopBindingIncomingV1 {
    pub(crate) basis: Rc<LoopHeaderValueBasisV1>,
    pub(crate) after: Option<SourceValueRefV1>,
    header_incoming: Box<[CheckedSourceLoopIncomingValueV1]>,
    after_incoming: Box<[CheckedSourceLoopIncomingValueV1]>,
}

impl CheckedSourceLoopBindingIncomingV1 {
    pub(crate) fn header_incoming(&self) -> &[CheckedSourceLoopIncomingValueV1] {
        &self.header_incoming
    }

    pub(crate) fn after_incoming(&self) -> &[CheckedSourceLoopIncomingValueV1] {
        &self.after_incoming
    }

    pub(crate) fn incoming_at_v1<'a>(&'a self, edge: &'a Edge)
        -> impl Iterator<Item = &'a CheckedSourceLoopIncomingValueV1> {
        self.header_incoming.iter().chain(&self.after_incoming)
            .filter(move |row| &row.edge == edge)
    }
}

#[derive(Debug)]
pub(crate) struct CheckedSourceLoopIncomingValueV1 {
    pub(crate) edge: Edge,
    pub(crate) value: SourceValueRefV1,
    pub(crate) origin: SourceValueRefV1,
    pub(crate) producer: SourceLoopValueProducerV1,
}

fn exact_edges(incoming: &[(Edge, SourceValueRefV1)], expected: &[Edge]) -> bool {
    incoming.len() == expected.len()
        && expected.iter().enumerate().all(|(index, edge)| {
            !expected[..index].contains(edge)
                && incoming.iter().filter(|(actual, _)| actual == edge).count() == 1
        })
}

// Source coordinates identify recursive producers; retained witness identity
// keeps separately issued frames distinct. Leaves are immutable borrowed rows.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum CoverageNodeV1 {
    Branch(
        crate::mir::resolved_semantics::source_value_flow::SourceBranchIdentityV1,
        usize,
    ),
    Initializer(
        BindingRefV1,
        crate::mir::resolved_semantics::SourceNodeSiteV1,
        usize,
    ),
    Rebind(
        BindingRefV1,
        crate::mir::resolved_semantics::SourceNodeSiteV1,
        usize,
    ),
    Leaf(usize),
}
fn producer_is_covered(
    producer: &CurrentScalarProducerV1,
    port: &SourceLoopPortSnapshotV1,
) -> bool {
    producer_is_covered_in_query(producer, port, &mut BTreeSet::new(), &mut BTreeMap::new())
}

fn producer_is_covered_in_query(
    producer: &CurrentScalarProducerV1,
    port: &SourceLoopPortSnapshotV1,
    active: &mut BTreeSet<CoverageNodeV1>,
    completed: &mut BTreeMap<CoverageNodeV1, bool>,
) -> bool {
    let key = match producer {
        CurrentScalarProducerV1::BranchNormal(source) => {
            CoverageNodeV1::Branch(source.identity_v1(), Rc::as_ptr(source) as usize)
        }
        CurrentScalarProducerV1::Initializer(frame) => CoverageNodeV1::Initializer(
            frame.binding(),
            frame.source().root().statement().node().clone(),
            Rc::as_ptr(frame) as usize,
        ),
        CurrentScalarProducerV1::BindingRebind(frame) => CoverageNodeV1::Rebind(
            frame.target(),
            frame.source().root().statement().node().clone(),
            Rc::as_ptr(frame) as usize,
        ),
        _ => CoverageNodeV1::Leaf(producer as *const _ as usize),
    };
    crate::mir::resolved_semantics::source_value_flow::with_completed_source_node_v1(
        key,
        active,
        completed,
        || (),
        |active, completed| {
            Ok((|| {
                let evaluation = match producer {
                    CurrentScalarProducerV1::Initializer(frame) => frame.evaluation(),
                    CurrentScalarProducerV1::BindingRebind(frame) => frame.evaluation(),
                    CurrentScalarProducerV1::Call(call) => return port.calls.contains(call.site()),
                    CurrentScalarProducerV1::Operation(source) => {
                        return port.covered.contains(source.statement())
                            && !source.plan().has_opaque_obligations();
                    }
                    CurrentScalarProducerV1::FieldRead(source) => {
                        return port.covered.contains(source.statement_v1())
                    }
                    CurrentScalarProducerV1::CheckedInteger(_) | CurrentScalarProducerV1::ExternalScalar { .. } => return false,
                    CurrentScalarProducerV1::Integer { .. }
                    | CurrentScalarProducerV1::Bool { .. }
                    | CurrentScalarProducerV1::SignedEntry(_)
                    | CurrentScalarProducerV1::LoopHeader(_) => return true,
                    CurrentScalarProducerV1::LoopAfter { product, .. } => {
                        return port.covered.contains(product.source.source.site())
                    }
                    CurrentScalarProducerV1::BranchNormal(source) => {
                        return source.corroborates_original()
                            && port.covered.contains(source.site())
                            && source.incoming().iter().all(|(_, _, producer)| {
                                producer_is_covered_in_query(producer, port, active, completed)
                            })
                    }
                };
                port.covered
                    .contains(evaluation.source().root().statement())
                    && evaluation
                        .calls()
                        .iter()
                        .all(|call| port.calls.contains(call.site()))
                    && evaluation
                        .references()
                        .values()
                        .all(|reference| match reference {
                            super::super::super::CheckedExpressionReferenceV1::Scalar(
                                reference,
                            ) => reference.original_read().is_some_and(|read| {
                                producer_is_covered_in_query(
                                    read.producer(),
                                    port,
                                    active,
                                    completed,
                                )
                            }),
                            _ => true,
                        })
            })())
        },
    )
    .unwrap_or(false)
}

fn text_producer_is_covered(
    producer: &SourceLoopTextProducerV1,
    port: &SourceLoopPortSnapshotV1,
    source: &Rc<RetainedCallableLoopSourceV1>,
) -> bool {
    match producer {
        SourceLoopTextProducerV1::Static { .. } => true,
        SourceLoopTextProducerV1::Residence(acquisition) => port
            .covered
            .contains(acquisition.source().root().statement()),
        SourceLoopTextProducerV1::Header(basis) => Rc::ptr_eq(basis.source(), source),
        SourceLoopTextProducerV1::After { product, .. } => {
            port.covered.contains(product.source.source.site())
        }
        SourceLoopTextProducerV1::BranchNormal(branch) => {
            branch.corroborates_original() && port.covered.contains(branch.site())
        }
    }
}

fn dynamic_producer_is_covered(
    producer: &SourceLoopDynamicProducerV1,
    port: &SourceLoopPortSnapshotV1,
    source: &Rc<RetainedCallableLoopSourceV1>,
    flow: &Arc<VerifiedSourceValueFlowV1>,
) -> bool {
    let home = match producer {
        SourceLoopDynamicProducerV1::BindingRebind(frame)
            if frame.owned_dynamic_loop_carrier_v2().is_some() || frame.owns_lexical_dynamic_v2() =>
                Some(LiveHomeV1::DynamicRebind(Rc::clone(frame))),
        SourceLoopDynamicProducerV1::BranchNormal(join) => {
            if !join.supports_dynamic_inputs_v1(&port.homes) {
                return false;
            }
            join.incoming().iter().any(|(_, _, input)| input.owns())
                .then(|| LiveHomeV1::DynamicBranch(Rc::clone(join)))
        }
        SourceLoopDynamicProducerV1::Header(basis) => Some(LiveHomeV1::LoopCarrier {
            binding: basis.binding(), producer: SourceLoopValueProducerV1::Dynamic(producer.clone()),
        }),
        SourceLoopDynamicProducerV1::After { product, binding }
            if product.source.rebinds_dynamic_carrier_v2(*binding) => Some(LiveHomeV1::LoopCarrier {
                binding: *binding, producer: SourceLoopValueProducerV1::Dynamic(producer.clone()),
            }),
        _ => None,
    };
    if home.is_some_and(|home| !port.homes.contains(&home) || port.normal_ends.contains(&home)) {
        return false;
    }
    match producer {
        SourceLoopDynamicProducerV1::Initializer(frame) => {
            frame.is_dynamic_value() && frame.source().owner() == source.owner()
                && port.covered.contains(frame.source().root().statement())
                && frame.dynamic_home_binding_v1().is_some_and(|owner| port.homes.contains(&LiveHomeV1::Stable(owner)))
        }
        SourceLoopDynamicProducerV1::BindingRebind(frame) => {
            frame.is_dynamic_loop_carrier_v1() && frame.source().owner() == source.owner()
                && port.covered.contains(frame.source().root().statement())
                && frame.evaluation().calls().iter().all(|call| port.calls.contains(call.site()))
        }
        SourceLoopDynamicProducerV1::Source(point) => {
            if !point.proves(flow, point.binding(), point.value()) {
                return false;
            }
            match flow.origin(point.value()) {
                Some(SourceValueOriginV1::Entry(binding)) => *binding == point.binding(),
                Some(SourceValueOriginV1::Expression(site)) => port.covered.iter().any(|statement| {
                    site.node()
                        .segments()
                        .starts_with(statement.node().segments())
                }),
                // A Loop join requires its source-owned Header/After producer;
                // a Dynamic class alone cannot choose an incoming edge.
                Some(SourceValueOriginV1::Join { .. }) | Some(SourceValueOriginV1::Unknown) | None => false,
            }
        }
        SourceLoopDynamicProducerV1::Header(basis) => {
            basis.binding().owner() == source.owner()
                && Rc::ptr_eq(basis.source(), source)
                && basis.flow.owner() == flow.owner()
                && Arc::ptr_eq(&basis.flow, flow)
                && basis.entry_producer().class()
                    == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic
        }
        SourceLoopDynamicProducerV1::After { product, binding } => {
            let Some(basis) = product.source.headers.get(binding) else {
                return false;
            };
            basis.binding() == *binding
                && basis.flow.owner() == flow.owner()
                && Arc::ptr_eq(&basis.flow, flow)
                && basis.entry_producer().class()
                    == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic
                && flow
                    .loop_join(product.source.source.site(), *binding, Join::LoopAfter)
                    .is_some_and(|(after, _)| {
                        product.source.incoming.as_ref().ok().is_some_and(|rows| {
                            rows.iter().filter(|row| {
                                row.after == Some(after)
                                    && row.basis.binding() == *binding
                                    && Rc::ptr_eq(&row.basis, basis)
                            }).count() == 1
                        })
                    })
                && port.covered.contains(product.source.source.site())
        }
        SourceLoopDynamicProducerV1::BranchNormal(join) =>
            join.binding().owner() == source.owner()
                && join.corroborates_original() && port.covered.contains(join.site()),
    }
}

pub(crate) fn verify_incoming(
    locals: &PrefixLocalFlow<'_>,
    source: &Rc<RetainedCallableLoopSourceV1>,
    headers: &BTreeMap<BindingRefV1, Rc<LoopHeaderValueBasisV1>>,
    ports: &[SourceLoopPortSnapshotV1],
    first: Option<&SourceLoopRefusalV1>,
    calls: &[super::super::super::LocalCallObservationV1],
) -> Result<Box<[CheckedSourceLoopBindingIncomingV1]>, SourceLoopRefusalV1> {
    if let Some(issue) = first_path_issue(ports, first) {
        return Err(issue);
    }
    let carriers: BTreeSet<_> = source
        .bindings()
        .bindings()
        .filter_map(|(binding, role)| (role == Role::Carrier).then_some(binding))
        .collect();
    if carriers.is_empty() || headers.keys().copied().collect::<BTreeSet<_>>() != carriers {
        return Err("source Loop carrier census mismatch".into());
    }
    let flow = locals
        .input
        .core()
        .expression_source()
        .value_flow()
        .ok_or("source Loop value flow missing")?;
    let mut header_edges = vec![Edge::LoopEntry];
    let condition = source.condition_source_v1(locals.input)
        .and_then(|condition| condition.root().expression_site())
        .ok_or("source Loop condition identity")?;
    let mut after_edges: Vec<_> = locals.input.core().expression_source()
        .loop_condition_has_false_edge_v1(condition).then_some(Edge::ConditionFalse)
        .into_iter().collect();
    for port in ports {
        let edge = port.kind.edge_v1();
        let edges = if matches!(edge, Edge::Break(_)) {
            &mut after_edges
        } else {
            &mut header_edges
        };
        if edges.contains(&edge) {
            return Err("duplicate source Loop port".into());
        }
        edges.push(edge);
    }
    let mut checked = Vec::new();
    for (&binding, basis) in headers {
        if basis.binding != binding
            || !Rc::ptr_eq(&basis.source, source)
            || !Arc::ptr_eq(&basis.flow, flow)
        {
            return Err("source Loop Header basis identity".into());
        }
        let (header, header_incoming) = flow
            .loop_join(source.site(), binding, Join::LoopHeader)
            .ok_or("source Loop Header missing")?;
        let (after, after_incoming) = match flow.loop_join(source.site(), binding, Join::LoopAfter) {
            Some((after, incoming)) if !after_edges.is_empty() => (Some(after), incoming),
            None if after_edges.is_empty() => (None, &[][..]),
            _ => return Err("source Loop After census mismatch".into()),
        };
        if header != basis.header
            || !exact_edges(header_incoming, &header_edges)
            || !exact_edges(after_incoming, &after_edges)
        {
            return Err("source Loop predecessor census mismatch".into());
        }
        let qualify = |incoming: &[(Edge, SourceValueRefV1)]| -> Result<Box<[_]>, &'static str> {
            incoming
                .iter()
                .map(|(edge, value)| {
                    let (origin, producer) = match edge {
                        Edge::LoopEntry if *value == basis.entry => {
                            (basis.entry_origin, basis.entry_producer.clone())
                        }
                        Edge::ConditionFalse if *value == basis.header => (
                            basis.header,
                            match basis.entry_producer() {
                                SourceLoopValueProducerV1::Scalar(_) => {
                                    CurrentScalarProducerV1::LoopHeader(Rc::clone(basis)).into()
                                }
                                SourceLoopValueProducerV1::Text(_) => {
                                    SourceLoopValueProducerV1::Text(
                                        SourceLoopTextProducerV1::Header(Rc::clone(basis)),
                                    )
                                }
                                SourceLoopValueProducerV1::Dynamic(_) => {
                                    SourceLoopValueProducerV1::Dynamic(
                                        SourceLoopDynamicProducerV1::Header(Rc::clone(basis)),
                                    )
                                }
                            },
                        ),
                        Edge::Backedge | Edge::Break(_) | Edge::Continue(_) => {
                            let port = ports
                                .iter()
                                .find(|port| port.kind.edge_v1() == *edge)
                                .ok_or("source Loop port snapshot missing")?;
                            // A transient path loan shares the inventory; it never
                            // escapes into a snapshot or the immutable result.
                            let mut path = locals.clone();
                            path.locals = port.locals.clone();
                            let available_calls: Vec<_> = calls
                                .iter()
                                .filter(|call| port.calls.contains(call.site()))
                                .cloned()
                                .collect();
                            if basis.entry_producer().scalar().is_some() {
                                if !path.can_rebind_integer_v1(binding, &port.homes) {
                                    return Err("source Loop incoming scalar class");
                                }
                                let (origin, producer) = path
                                    .scalar_producer_for_value_v1(binding, *value, &available_calls)
                                    .ok_or("source Loop incoming original producer missing")?;
                                if !producer_is_covered(&producer, port) {
                                    return Err("source Loop incoming producer outside path");
                                }
                                (origin, producer.into())
                            } else if basis.entry_producer().class()
                                == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String
                            {
                                let (origin, producer) = path
                                    .text_producer_for_value_v1(binding, *value, flow, &port.homes)
                                    .ok_or("source Loop incoming original producer missing")?;
                                if !text_producer_is_covered(&producer, port, source) {
                                    return Err("source Loop incoming producer outside path");
                                }
                                (origin, SourceLoopValueProducerV1::Text(producer))
                            } else if basis.entry_producer().class()
                                == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic
                            {
                                let (origin, producer) = path
                                    .dynamic_producer_for_value_v1(binding, *value, flow)
                                    .ok_or("source Loop incoming original producer missing")?;
                                if !dynamic_producer_is_covered(&producer, port, source, flow) {
                                    return Err("source Loop incoming producer outside path");
                                }
                                (origin, SourceLoopValueProducerV1::Dynamic(producer))
                            } else {
                                return Err("source Loop incoming unsupported producer class");
                            }
                        }
                        _ => return Err("source Loop entry/condition value drift"),
                    };
                    Ok(CheckedSourceLoopIncomingValueV1 {
                        edge: edge.clone(),
                        value: *value,
                        origin,
                        producer,
                    })
                })
                .collect()
        };
        checked.push(CheckedSourceLoopBindingIncomingV1 {
            basis: Rc::clone(basis),
            after,
            header_incoming: qualify(header_incoming)?,
            after_incoming: qualify(after_incoming)?,
        });
    }
    Ok(checked.into_boxed_slice())
}
impl SourceLoopScanSummaryV1 {
    /// The two independent sources of a continuation in the checked flow.
    pub(crate) fn normal_exit_ports_v1(&self) -> Result<(bool, bool), &'static str> {
        let condition_false = self.incoming_rows()?.iter().any(|row| {
            row.after_incoming().iter().any(|incoming| incoming.edge == Edge::ConditionFalse)
        });
        let reaches_break = self.ports.iter().any(|port| matches!(port.kind, SourceLoopPortKindV1::Break(_)));
        Ok((condition_false, reaches_break))
    }

    pub(crate) fn rebinds_dynamic_carrier_v2(&self, binding: BindingRefV1) -> bool {
        self.rebound_dynamic_carriers.contains(&binding)
    }

    pub(crate) fn incoming_rows(&self) -> Result<&[CheckedSourceLoopBindingIncomingV1], &'static str> {
        self.incoming.as_deref().map_err(SourceLoopRefusalV1::label)
    }

    #[cfg(test)]
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn all_ports_available(&self) -> bool {
        first_path_issue(&self.ports, None).is_none() && self.refused.is_none()
    }
}

fn crossed_scopes(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &RetainedCallableLoopSourceV1,
    start: ScopeId,
) -> Option<Box<[ScopeId]>> {
    let target = input
        .core()
        .loop_region_bundle(source.site())
        .ok()?
        .loop_pair()
        .scope();
    if input.core().scope(target)?.kind() != ScopeKindV1::LoopBody {
        return None;
    }
    let mut crossed = input.core().scopes_until(start, target)?;
    crossed.push(target);
    Some(crossed.into_boxed_slice())
}

impl PrefixLocalFlow<'_> {
    /// `None` is not a Loop transfer; `Some(false)` is a selected but invalid
    /// target/scope receipt. The scanner must terminate either selected path.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_source_loop_exit_v1(
        &self,
        site: &SourceStmtSiteV1,
        homes: &[LiveHomeV1],
        covered: &[SourceStmtSiteV1],
        calls: &BTreeSet<OwnedExprSiteV1>,
        unavailable: &Option<HomePrefixUnavailableV1>,
    ) -> Option<bool> {
        let context = self.source_loop.as_ref()?;
        let function = self.input.core();
        let record = function.resolved_exit(&ResolvedExitSiteV1::Statement(site.clone()))?;
        let (target, kind) = match (record.origin(), record.transfer()) {
            (Origin::ExplicitBreak, Transfer::Break { target_loop }) => {
                (target_loop, SourceLoopPortKindV1::Break(site.clone()))
            }
            (Origin::ExplicitContinue, Transfer::Continue { target_loop }) => {
                (target_loop, SourceLoopPortKindV1::Continue(site.clone()))
            }
            (_, Transfer::Return { .. }) => return None,
            _ => return Some(false),
        };
        let Some(bundle) = function.loop_region_bundle(context.source.site()).ok() else {
            return Some(false);
        };
        if target != bundle.loop_pair().region() {
            return Some(false);
        }
        let start = function
            .region(record.source_region())
            .and_then(|region| region.lexical_scope());
        let Some(start) =
            start.filter(|start| function.exact_scope_containing(site.node()) == Some(*start))
        else {
            return Some(false);
        };
        Some(self.record_source_loop_port(kind, start, homes, covered, calls, unavailable))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_source_loop_backedge_v1(
        &self,
        homes: &[LiveHomeV1],
        covered: &[SourceStmtSiteV1],
        calls: &BTreeSet<OwnedExprSiteV1>,
        unavailable: &Option<HomePrefixUnavailableV1>,
    ) -> bool {
        let Some(context) = &self.source_loop else {
            return false;
        };
        let Some(bundle) = self
            .input
            .core()
            .loop_region_bundle(context.source.site())
            .ok()
        else {
            return false;
        };
        self.record_source_loop_port(
            SourceLoopPortKindV1::Backedge,
            bundle.loop_pair().scope(),
            homes,
            covered,
            calls,
            unavailable,
        )
    }

    fn record_source_loop_port(
        &self,
        kind: SourceLoopPortKindV1,
        start: ScopeId,
        homes: &[LiveHomeV1],
        covered: &[SourceStmtSiteV1],
        calls: &BTreeSet<OwnedExprSiteV1>,
        unavailable: &Option<HomePrefixUnavailableV1>,
    ) -> bool {
        let Some(context) = &self.source_loop else {
            return false;
        };
        let Some(crossed) = crossed_scopes(self.input, &context.source, start) else {
            return false;
        };
        let mut seen = BTreeSet::new();
        let mut normal_ends = Vec::new();
        for home in homes.iter().rev() {
            let Some(binding) = self.input.core().binding(home.binding()) else {
                return false;
            };
            if home.owner() != self.input.owner() || !seen.insert(home.binding()) {
                return false;
            }
            if crossed.contains(&binding.owner_scope()) {
                normal_ends.push(home.clone());
            }
        }
        let function = self.input.core();
        let crosses_program = crossed.iter().any(|&scope| function.program_body_root(scope).is_some());
        let unavailable = if crosses_program
            && self.has_conditional_text_end_v1(&crossed, !normal_ends.is_empty(), homes)
        {
            unavailable.clone().or(Some(super::super::super::HomePrefixUnavailableV1::LexicalCarrierEndUnproved))
        } else {
            unavailable.clone()
        };
        if let Some(issue) = &unavailable {
            self.note_source_loop_refusal_v1(issue.clone());
        }
        context.ports.borrow_mut().push(SourceLoopPortSnapshotV1 {
            kind,
            locals: self.locals.clone(),
            nonnull: self.nonnull.clone(),
            null_exclusions: self.null_exclusions.clone(),
            homes: homes.to_vec().into_boxed_slice(),
            crossed,
            normal_ends: normal_ends.into_boxed_slice(),
            covered: covered.to_vec().into_boxed_slice(),
            calls: calls.clone(),
            unavailable,
        });
        true
    }
}

#[cfg(test)]
#[path = "home_prefix_source_loop_tests.rs"]
pub(crate) mod tests;
