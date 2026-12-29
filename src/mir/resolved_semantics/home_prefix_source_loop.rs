//! Scoped inductive Header basis. This is source analysis, never a completed
//! Loop, Home After or physical Phi permission. Body frames retain only the
//! immutable basis, never a mutable exit collector or expression inventory.
use super::*;
use crate::mir::builder::{CallableLoopSourceBindingClassV1 as Role, RetainedCallableLoopSourceV1};
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::source_value_flow::{
    SourceValueEdgeV1 as Edge, SourceValueJoinKindV1 as Join, SourceValueOriginV1,
    SourceValueRefV1, VerifiedSourceValueFlowV1,
};
use std::{rc::Rc, sync::Arc};
#[path = "home_prefix_source_loop_control.rs"]
mod control;
#[path = "home_prefix_source_loop_ports.rs"]
mod ports;
pub(crate) use control::{
    CheckedSourceLoopBodyV1, CheckedSourceLoopStatementV1, SourceLoopReturnV1,
};
pub(crate) use ports::{SourceLoopPortKindV1, SourceLoopRefusalV1, SourceLoopScanSummaryV1};
#[path = "home_prefix_source_loop_dynamic.rs"]
mod dynamic;
pub(crate) use dynamic::{BranchNormalDynamicSourceV1, DynamicBranchInputV1, LoopDynamicReadV1, SourceLoopDynamicProducerV1};
#[path = "home_prefix_source_loop_after.rs"]
mod after;

/// The original value producer is class-separated before any Recipe or Phi.
/// A Text branch can never lend an Integer read or ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SourceLoopValueProducerV1 {
    Scalar(CurrentScalarProducerV1),
    Text(SourceLoopTextProducerV1),
    Dynamic(SourceLoopDynamicProducerV1),
}
#[path = "home_prefix_source_loop_text_branch.rs"]
mod text_branch;
pub(crate) use text_branch::{BranchNormalTextSourceV1, SourceLoopTextProducerV1, TextBranchJoinFailureV1};

impl SourceLoopValueProducerV1 {
    pub(crate) fn scalar(&self) -> Option<&CurrentScalarProducerV1> {
        match self {
            Self::Scalar(value) => Some(value),
            Self::Text(_) | Self::Dynamic(_) => None,
        }
    }
    pub(crate) fn class(
        &self,
    ) -> crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        match self {
            Self::Scalar(_) => Class::I64,
            Self::Text(_) => Class::String,
            Self::Dynamic(_) => Class::Dynamic,
        }
    }
}
impl From<CurrentScalarProducerV1> for SourceLoopValueProducerV1 {
    fn from(value: CurrentScalarProducerV1) -> Self {
        Self::Scalar(value)
    }
}

#[derive(Debug)]
pub(crate) struct LoopHeaderValueBasisV1 {
    source: Rc<RetainedCallableLoopSourceV1>,
    flow: Arc<VerifiedSourceValueFlowV1>,
    binding: BindingRefV1,
    header: SourceValueRefV1,
    entry: SourceValueRefV1,
    entry_origin: SourceValueRefV1,
    entry_producer: SourceLoopValueProducerV1,
    owned_dynamic_entry: bool,
}
/// Exact lexical read of the current Text Header. This is a descriptor read,
/// not a Text residence acquisition: the Header may carry Static or Owned
/// Text depending on the predecessor selected by the same loop product.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LoopTextReadV1 {
    read: SourceExprSiteV1,
    value: SourceValueRefV1,
    producer: SourceLoopTextProducerV1,
}

impl LoopTextReadV1 {
    pub(crate) fn binding(&self) -> BindingRefV1 {
        match &self.producer {
            SourceLoopTextProducerV1::Header(basis) => basis.binding(),
            SourceLoopTextProducerV1::After { binding, .. } => *binding,
            SourceLoopTextProducerV1::Static { binding, .. } => *binding,
            SourceLoopTextProducerV1::Residence(acquisition) => acquisition.binding(),
            SourceLoopTextProducerV1::BranchNormal(source) => source.binding(),
        }
    }
    pub(crate) fn read(&self) -> &SourceExprSiteV1 {
        &self.read
    }
    pub(crate) fn producer(&self) -> &SourceLoopTextProducerV1 {
        &self.producer
    }
    pub(crate) fn matches_source_node(
        &self,
        source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        node: usize,
    ) -> bool {
        let Some(original) = source.nodes().get(node) else {
            return false;
        };
        let binding = self.binding();
        if source.owner() != binding.owner()
            || original.site() != &self.read
            || !matches!(original.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(
            ResolvedLexicalRefV1::Local(actual)) if *actual == binding)
        {
            return false;
        }
        match &self.producer {
            SourceLoopTextProducerV1::Header(basis) => {
                source.owner() == basis.binding().owner() && basis.binding() == binding
                    && basis.source.owner() == source.owner() && basis.flow.owner() == source.owner()
                    && basis.flow.read(&self.read, binding) == Some(self.value)
                    && basis.header == self.value
                    && basis.entry_producer().class()
                        == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String
            }
            SourceLoopTextProducerV1::After { product, binding: after_binding } => {
                *after_binding == binding
                    && product.source.headers.get(&binding).is_some_and(|basis|
                        basis.flow.read(&self.read, binding) == Some(self.value)
                            && SourceLoopTextProducerV1::matches_after_v1(product, binding, self.value, &basis.flow))
            }
            SourceLoopTextProducerV1::BranchNormal(source) => {
                source.binding() == binding && source.value() == self.value
                    && source.corroborates_original()
                    && source.flow.read(&self.read, binding) == Some(self.value)
            }
            SourceLoopTextProducerV1::Static { .. } | SourceLoopTextProducerV1::Residence(_) => false,
        }
    }
}
// The immutable, non-Clone basis is minted once per selected source scope.
impl PartialEq for LoopHeaderValueBasisV1 {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
impl Eq for LoopHeaderValueBasisV1 {}
impl LoopHeaderValueBasisV1 {
    pub(crate) fn source(&self) -> &Rc<RetainedCallableLoopSourceV1> {
        &self.source
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn header(&self) -> SourceValueRefV1 {
        self.header
    }
    pub(crate) fn entry(&self) -> SourceValueRefV1 {
        self.entry
    }
    pub(crate) fn entry_origin(&self) -> SourceValueRefV1 {
        self.entry_origin
    }
    pub(crate) fn entry_producer(&self) -> &SourceLoopValueProducerV1 {
        &self.entry_producer
    }
    pub(crate) fn owned_dynamic_entry_home_v2(&self) -> Option<LiveHomeV1> {
        self.owned_dynamic_entry.then_some(LiveHomeV1::Stable(self.binding))
    }
    pub(crate) fn admits_dynamic_carrier_home_v2(&self, homes: &[LiveHomeV1]) -> bool {
        homes.iter().filter(|home| home.binding() == self.binding)
            .eq(self.owned_dynamic_entry_home_v2().iter())
    }
    pub(crate) fn admits_dynamic_rebind_home_v2(self: &Rc<Self>, homes: &[LiveHomeV1]) -> bool {
        let mut rows = homes.iter().filter(|home| home.binding() == self.binding);
        match (rows.next(), rows.next()) {
            (Some(LiveHomeV1::LoopCarrier {
                producer: SourceLoopValueProducerV1::Dynamic(SourceLoopDynamicProducerV1::Header(basis)), ..
            }), None) => Rc::ptr_eq(self, basis),
            (Some(LiveHomeV1::DynamicRebind(frame)), None) =>
                frame.owned_dynamic_loop_carrier_v2().is_some_and(|basis| Rc::ptr_eq(self, basis)),
            _ => false,
        }
    }

}

pub(super) struct SourceLoopHeaderEnvironmentV1 {
    source: Rc<RetainedCallableLoopSourceV1>,
    headers: BTreeMap<BindingRefV1, Rc<LoopHeaderValueBasisV1>>,
    ports: std::cell::RefCell<Vec<ports::SourceLoopPortSnapshotV1>>,
    refused: std::cell::OnceCell<SourceLoopRefusalV1>,
    control: std::cell::RefCell<control::SourceLoopControlDraftV1>,
}
impl SourceLoopHeaderEnvironmentV1 {
    pub(super) fn header_for_value(
        &self,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        value: SourceValueRefV1,
    ) -> Option<&Rc<LoopHeaderValueBasisV1>> {
        let mut matching = self.headers.values().filter(|basis| {
            basis.header == value
                && Arc::ptr_eq(&basis.flow, flow)
                && Rc::ptr_eq(&basis.source, &self.source)
        });
        let basis = matching.next()?;
        matching.next().is_none().then_some(basis)
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) struct SourceLoopHeaderCheckpointV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) header_homes: HomesV1,
    entry_homes: Box<[LiveHomeV1]>,
    active: Rc<SourceLoopHeaderEnvironmentV1>,
    previous: Option<Rc<SourceLoopHeaderEnvironmentV1>>,
}

pub(super) fn same_context(
    a: &Option<Rc<SourceLoopHeaderEnvironmentV1>>,
    b: &Option<Rc<SourceLoopHeaderEnvironmentV1>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn current_source_loop_site_v1(&self) -> Option<&SourceStmtSiteV1> {
        Some(self.source_loop.as_ref()?.source.site())
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn source_loop_header_basis_v1(
        &self,
        binding: BindingRefV1,
    ) -> Option<&Rc<LoopHeaderValueBasisV1>> {
        self.source_loop.as_ref()?.headers.get(&binding)
    }

    /// Read a Text value at its exact source-loop point. Active loop-body
    /// reads use Header; source-continuation reads use the same product's After.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn loop_text_reference_v1(
        &self,
        site: &SourceExprSiteV1,
        homes: &[LiveHomeV1],
    ) -> Option<LoopTextReadV1> {
        let function = self.input.core();
        let ResolvedLexicalRefV1::Local(binding) = function.variable_ref(site)? else {
            return None;
        };
        let flow = function.expression_source().value_flow()?;
        let value = flow.read(site, binding)?;
        let (origin, producer) = self.text_producer_for_value_v1(binding, value, flow, homes)?;
        (origin == value && matches!(producer, SourceLoopTextProducerV1::Header(_)
            | SourceLoopTextProducerV1::After { .. } | SourceLoopTextProducerV1::BranchNormal(_)))
            .then_some(LoopTextReadV1 { read: site.clone(), value, producer })
    }

    /// Resolve one exact Text incoming from the current source path. Static
    /// bytes are admitted only through the original definition in this flow;
    /// an owned value retains its existing acquisition and Home.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn text_producer_for_value_v1(
        &self,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        homes: &[LiveHomeV1],
    ) -> Option<(SourceValueRefV1, SourceLoopTextProducerV1)> {
        if binding.owner() != self.input.owner() || flow.owner() != binding.owner() {
            return None;
        }
        if let Some(LiveHomeV1::LoopCarrier {
            producer: SourceLoopValueProducerV1::Text(SourceLoopTextProducerV1::Header(basis)), ..
        }) = homes.iter().find(|home| home.binding() == binding) {
            if Arc::ptr_eq(&basis.flow, flow) {
                let origin = flow.alias_terminal_with_expression_boundary(
                    value, |site| self.input.core().variable_ref(site), |_| false,
                );
                if origin == Some(basis.header()) {
                    return Some((basis.header(), SourceLoopTextProducerV1::Header(basis.clone())));
                }
                if value == basis.entry() {
                    let SourceLoopValueProducerV1::Text(entry) = basis.entry_producer() else { return None; };
                    return Some((basis.entry_origin(), entry.clone()));
                }
            }
        }
        let function = self.input.core();
        match self.locals.get(&binding)? {
            StoredLocal::StaticText { definition } => {
                if homes.iter().any(|home| home.binding() == binding) {
                    return None;
                }
                if let Some(basis) = self.source_loop_header_basis_v1(binding)
                    .filter(|basis| Arc::ptr_eq(&basis.flow, flow)
                        && basis.entry_producer().class()
                            == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String)
                {
                    let (header, _) = flow.loop_join(basis.source.site(), binding, Join::LoopHeader)?;
                    if basis.header == value && header == value {
                        return Some((value, SourceLoopTextProducerV1::Header(Rc::clone(basis))));
                    }
                }
                let origin = flow.alias_origin_with_expression_boundary(
                    value,
                    |site| function.variable_ref(site),
                    |site| site == definition,
                )?;
                if !matches!(flow.origin(origin)?, SourceValueOriginV1::Expression(site) if site == definition)
                {
                    return None;
                }
                let ResolvedLiteralSourceV1::String(utf8) =
                    function.expression_source().literal(definition)?
                else {
                    return None;
                };
                if self.static_definition_binding_v1(definition) != Some(binding) {
                    return None;
                }
                Some((
                    origin,
                    SourceLoopTextProducerV1::Static {
                        binding,
                        definition: definition.clone(),
                        utf8: utf8.clone(),
                    },
                ))
            }
            StoredLocal::Text { root, acquisition } => {
                let acquisition_home = homes
                    .iter()
                    .filter(|home| **home == LiveHomeV1::Text(acquisition.clone()))
                    .count()
                    == 1;
                let transferred_carrier = self.source_loop.as_ref().and_then(|active| active.headers.get(&binding))
                    .is_some_and(|basis| basis.entry_producer().class()
                        == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String)
                    && !homes.iter().any(|home| home.binding() == binding);
                if *root != binding
                    || acquisition.binding() != binding
                    || !acquisition.is_text_residence()
                    || (!acquisition_home && !transferred_carrier)
                {
                    return None;
                }
                let definition = acquisition.source().nodes().first()?.site();
                if acquisition.source().owner() != flow.owner() {
                    return None;
                }
                let origin = flow.alias_origin_with_expression_boundary(
                    value,
                    |site| function.variable_ref(site),
                    |site| site == definition,
                )?;
                if !matches!(flow.origin(origin)?, SourceValueOriginV1::Expression(site) if site == definition)
                {
                    return None;
                }
                Some((
                    origin,
                    SourceLoopTextProducerV1::Residence(acquisition.clone()),
                ))
            }
            StoredLocal::LoopText { product } => {
                let (origin, producer) =
                    self.source_loop_after_text_for_value_v1(binding, value, flow, product)?;
                homes.contains(&LiveHomeV1::LoopCarrier {
                    binding,
                    producer: SourceLoopValueProducerV1::Text(producer.clone()),
                }).then_some((origin, producer))
            }
            StoredLocal::TextBranch { source } =>
                self.current_branch_text_producer_v1(source, binding, value, flow, homes)
                    .map(|producer| (value, producer)),
            _ => None,
        }
    }

    fn current_branch_text_producer_v1(
        &self,
        source: &Rc<BranchNormalTextSourceV1>,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        homes: &[LiveHomeV1],
    ) -> Option<SourceLoopTextProducerV1> {
        let mut current = homes.iter().filter(|home| home.binding() == binding);
        let matches = match (current.next(), current.next()) {
            (Some(LiveHomeV1::TextBranch(actual)), None) => actual == source,
            (None, None) => source.incoming().iter().all(|(_, _, producer)| {
                matches!(producer, SourceLoopTextProducerV1::Static { .. })
            }),
            _ => false,
        };
        (matches && source.matches_source(flow, binding, value))
            .then(|| SourceLoopTextProducerV1::BranchNormal(Rc::clone(source)))
    }

    fn source_loop_after_text_for_value_v1(
        &self,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
    ) -> Option<(SourceValueRefV1, SourceLoopTextProducerV1)> {
        (binding.owner() == self.input.owner()
            && SourceLoopTextProducerV1::matches_after_v1(product, binding, value, flow))
            .then(|| (value, SourceLoopTextProducerV1::After { product: product.clone(), binding }))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn stage_source_loop_headers_v1(
        &mut self,
        source: Rc<RetainedCallableLoopSourceV1>,
        homes: &[LiveHomeV1],
        calls: &[super::super::LocalCallObservationV1],
    ) -> Option<SourceLoopHeaderCheckpointV1> {
        source.condition_source_v1(self.input)?;
        if source.bindings().owner() != self.input.owner()
            || source.bindings().loop_site() != source.site().node()
        {
            return None;
        }
        let flow = self.input.core().expression_source().value_flow()?;
        let mut headers = BTreeMap::new();
        for (binding, role) in source.bindings().bindings() {
            if role != Role::Carrier {
                continue;
            }
            let (header, incoming) = flow.loop_join(source.site(), binding, Join::LoopHeader)?;
            let mut entries = incoming
                .iter()
                .filter_map(|(edge, value)| (*edge == Edge::LoopEntry).then_some(*value));
            let entry = entries.next()?;
            if entries.next().is_some()
                || incoming.iter().any(|(edge, _)| {
                    !matches!(edge, Edge::LoopEntry | Edge::Backedge | Edge::Continue(_))
                })
            {
                return None;
            }
            let (entry_origin, entry_producer) = match self.locals.get(&binding)? {
                StoredLocal::Trivial(Some(SourceScalarKind::Integer))
                    if self.can_rebind_integer_v1(binding, homes) =>
                {
                    let (origin, producer) =
                        self.scalar_producer_for_value_v1(binding, entry, calls)?;
                    (origin, SourceLoopValueProducerV1::Scalar(producer))
                }
                StoredLocal::StaticText { .. }
                | StoredLocal::Text { .. }
                | StoredLocal::TextBranch { .. }
                | StoredLocal::LoopText { .. } => {
                    let (origin, producer) =
                        self.text_producer_for_value_v1(binding, entry, flow, homes)?;
                    (origin, SourceLoopValueProducerV1::Text(producer))
                }
                StoredLocal::TaggedDynamic | StoredLocal::DynamicInvocationResult { .. } => {
                    let (origin, producer) =
                        self.dynamic_producer_for_value_v1(binding, entry, flow)?;
                    (origin, SourceLoopValueProducerV1::Dynamic(producer))
                }
                _ => return None,
            };
            // The existing lexical Home is the Entry obligation exactly when
            // the reaching acquisition owns this carrier's binding.
            let owned_dynamic_entry = match &entry_producer {
                SourceLoopValueProducerV1::Dynamic(SourceLoopDynamicProducerV1::Initializer(frame)) => {
                    frame.binding() == binding && frame.owns_dynamic_result_v1()
                        && homes.contains(&LiveHomeV1::Stable(binding))
                }
                _ => false,
            };
            let basis = Rc::new(LoopHeaderValueBasisV1 {
                source: Rc::clone(&source),
                flow: Arc::clone(flow),
                binding,
                header,
                entry,
                entry_origin,
                entry_producer,
                owned_dynamic_entry,
            });
            if headers.insert(binding, basis).is_some() {
                return None;
            }
        }
        if headers.is_empty() {
            return None;
        }
        let header_homes = HomesV1::loop_header_v1(homes, &headers, &self.dynamic_declaration_prefixes);
        let active = Rc::new(SourceLoopHeaderEnvironmentV1 {
            source,
            headers,
            ports: Default::default(),
            refused: Default::default(),
            control: Default::default(),
        });
        let previous = self.source_loop.replace(Rc::clone(&active));
        self.forget_loop_mutable_narrowing(active.source.site());
        Some(SourceLoopHeaderCheckpointV1 { active, previous, header_homes, entry_homes: homes.to_vec().into_boxed_slice() })
    }

    fn forget_loop_mutable_narrowing(&mut self, site: &SourceStmtSiteV1) {
        use crate::mir::resolved_semantics::{ResolvedAssignmentTargetV1, SourcePathSegmentV1};
        if self.nonnull.is_empty() && self.null_exclusions.is_empty() {
            return;
        }
        let prefix = site.node().segments();
        let rebound: BTreeSet<_> = self.input.core().assignment_targets().filter_map(|(site, target)| {
            let relative = site.node().segments().strip_prefix(prefix)?;
            match (relative.first(), target) {
                (Some(SourcePathSegmentV1::LoopBody(_)), ResolvedAssignmentTargetV1::BindingRebind(binding)) =>
                    Some(*binding),
                _ => None,
            }
        }).collect();
        let unchanged = |binding: &BindingRefV1| {
            !rebound.contains(binding) && match self.locals.get(binding) {
                Some(StoredLocal::Handle(root) | StoredLocal::FieldAlias { root, .. }
                    | StoredLocal::BorrowedArray { root, .. }) => !rebound.contains(root),
                Some(StoredLocal::BorrowedNullable(state)) => state.loans().all(|loan| {
                    !rebound.contains(&loan.destination())
                        && !rebound.contains(&loan.support_root())
                }),
                Some(StoredLocal::StoredMapGet(frame)) =>
                    !rebound.contains(&frame.source().receiver().receiver()),
                _ => true,
            }
        };
        self.nonnull.retain(unchanged);
        self.null_exclusions.retain(|binding, proof| unchanged(binding) && unchanged(&proof.root_binding()));
    }

    /// Restore outer assumptions. The summary retains no expression inventory
    /// and grants no After; every source port still needs whole Recipe sealing.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn finish_source_loop_headers_v1(
        &mut self,
        checkpoint: SourceLoopHeaderCheckpointV1,
        header: &Self,
        condition: Rc<super::super::CheckedBoolConditionFrameV1>,
        calls: &[super::super::LocalCallObservationV1],
    ) -> Option<SourceLoopScanSummaryV1> {
        if !self
            .source_loop
            .as_ref()
            .is_some_and(|active| Rc::ptr_eq(active, &checkpoint.active))
        {
            return None;
        }
        if !Rc::ptr_eq(
            condition.source(),
            checkpoint.active.source.condition_source_v1(self.input)?,
        ) {
            return None;
        }
        let mut snapshots = std::mem::take(&mut *checkpoint.active.ports.borrow_mut());
        for port in &mut snapshots {
            port.next_iteration = port.verify_next_iteration(header, &checkpoint.header_homes);
        }
        let refused = checkpoint.active.refused.get();
        let incoming = ports::verify_incoming(
            self,
            &checkpoint.active.source,
            &checkpoint.active.headers,
            &snapshots,
            refused,
            calls,
        );
        let prefix = checkpoint.active.source.site().node().segments();
        let body_expressions: Box<[_]> = self
            .expression_plans()
            .into_iter()
            .filter(|plan| {
                let segments = plan.source().root().statement().node().segments();
                // A child Loop's condition and body plans belong to that
                // child's own product, never to this Loop's execution roots.
                let body_expression = segments.starts_with(prefix)
                    && matches!(
                        segments.get(prefix.len()),
                        Some(crate::mir::resolved_semantics::SourcePathSegmentV1::LoopBody(_))
                    )
                    && !segments.iter().skip(prefix.len() + 1).any(|segment| matches!(segment,
                        crate::mir::resolved_semantics::SourcePathSegmentV1::LoopCondition
                            | crate::mir::resolved_semantics::SourcePathSegmentV1::LoopBodyRoot
                            | crate::mir::resolved_semantics::SourcePathSegmentV1::LoopBody(_)))
                    && !self.input.source().exact_stmt(plan.source().root().statement())
                        .is_ok_and(|statement| matches!(statement.node(), crate::ast::ASTNode::Loop { .. }));
                let loop_condition_argument = plan.argument_frame().is_some_and(|frame| {
                    let crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument {
                        call, ..
                    } = frame.source().root() else { return false; };
                    frame.source().root().statement() == condition.source().root().statement()
                        && condition.source().nodes().iter().any(|node| {
                            node.site() == call.site()
                                && matches!(node.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::MethodCall)
                        })
                });
                body_expression || loop_condition_argument
            })
            .collect();
        let bool_expressions = std::iter::once(&condition)
            .chain(
                body_expressions
                    .iter()
                    .filter_map(|plan| plan.condition_frame()),
            )
            .map(|frame| {
                crate::mir::loop_recipe_contract::project_source_loop_bool_v1(Rc::clone(frame))
                    .map_err(|reason| ports::SourceLoopRefusalV1::Bool(
                        frame.source().root().statement().clone(), reason,
                    ))
            })
            .collect();
        let statement = self
            .input
            .source()
            .exact_stmt(checkpoint.active.source.site())
            .ok()?;
        let body = self
            .input
            .source()
            .child_body_from_stmt(
                &statement,
                crate::mir::resolved_semantics::BodyChildRoleV1::LoopBody,
            )
            .ok()?;
        let control =
            std::mem::take(&mut *checkpoint.active.control.borrow_mut()).finish(body.site());
        self.source_loop = checkpoint.previous;
        let mut literal_entries: BTreeSet<_> = checkpoint.active.headers.values().filter(|basis|
            matches!(basis.entry_producer(), SourceLoopValueProducerV1::Text(SourceLoopTextProducerV1::Static { .. })))
            .map(|basis| basis.binding()).collect();
        let split_static_entries = if literal_entries.len() < 2 { Vec::new() } else {
            let ordered = self.input.core().expression_source().initializers()
                .map(|row| row.binding()).filter(|binding| literal_entries.remove(binding)).collect();
            if !literal_entries.is_empty() { return None; }
            ordered
        };
        Some(SourceLoopScanSummaryV1 {
            entry_homes: checkpoint.entry_homes,
            split_static_entries,
            condition,
            refused: refused.cloned(),
            source: Rc::clone(&checkpoint.active.source),
            headers: checkpoint.active.headers.clone(),
            ports: snapshots,
            incoming,
            rebound_dynamic_carriers: body_expressions.iter().filter_map(|plan| {
                let frame = plan.rebind_frame()?;
                (frame.retains_dynamic_root_v2() && checkpoint.active.headers.get(&frame.target())
                    .is_some_and(|basis| matches!(basis.entry_producer(), SourceLoopValueProducerV1::Dynamic(_))))
                    .then_some(frame.target())
            }).collect(),
            body_expressions,
            bool_expressions,
            control,
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn note_source_loop_refusal_v1(
        &self,
        issue: impl Into<SourceLoopRefusalV1>,
    ) {
        if let Some(context) = &self.source_loop {
            context.refused.get_or_init(|| issue.into());
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn in_source_loop_v1(&self) -> bool {
        self.source_loop.is_some()
    }
}

#[cfg(test)]
pub(crate) use ports::tests::assert_original_loop_source_walk_for_test;
