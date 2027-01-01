//! Source-backed Dynamic Loop entries, reads and reaching definitions.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::{CheckedInitializerExpressionFrameV1, CheckedBindingRebindFrameV1};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SourceLoopDynamicProducerV1 {
    Source(TaggedDynamicValueV1),
    Initializer(Rc<CheckedInitializerExpressionFrameV1>),
    BindingRebind(Rc<CheckedBindingRebindFrameV1>),
    BranchNormal(Rc<BranchNormalDynamicSourceV1>),
    Header(Rc<LoopHeaderValueBasisV1>),
    After {
        product: Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        binding: BindingRefV1,
    },
}
impl SourceLoopDynamicProducerV1 {
    /// Original invocation Home supporting an opaque carrier read. Tagged SUM
    /// values retain their separate representation and grant no such view.
    pub(crate) fn invocation_home_v1(&self) -> Option<BindingRefV1> {
        match self {
            Self::Initializer(frame) => frame.dynamic_home_binding_v1(),
            Self::Header(basis) => match basis.entry_producer() {
                SourceLoopValueProducerV1::Dynamic(source) => source.invocation_home_v1(),
                _ => None,
            },
            Self::After { product, binding } => match product.source.headers.get(binding)?.entry_producer() {
                SourceLoopValueProducerV1::Dynamic(source) => source.invocation_home_v1(),
                _ => None,
            },
            Self::Source(_) | Self::BindingRebind(_) | Self::BranchNormal(_) => None,
        }
    }
    pub(crate) fn matches_value_v1(
        &self, flow: &Arc<VerifiedSourceValueFlowV1>,
        binding: BindingRefV1, value: SourceValueRefV1,
    ) -> bool {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        let expression = |source: &Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>| {
            source.owner() == flow.owner() && source.owner() == binding.owner()
                && source.nodes().first().is_some_and(|root|
                    matches!(flow.origin(value), Some(SourceValueOriginV1::Expression(site)) if site == root.site()))
        };
        match self {
            Self::Source(point) => point.proves(flow, binding, value),
            Self::Initializer(frame) => frame.binding() == binding
                && frame.is_dynamic_value() && expression(frame.source()),
            Self::BindingRebind(frame) => frame.target() == binding && frame.is_dynamic_rebind_v1()
                && matches_operation_result_v1(&frame.source().result_operation_site_v1(), flow, binding, value),
            Self::BranchNormal(source) => source.matches_identity(flow, binding, value),
            Self::Header(basis) => basis.binding() == binding && Arc::ptr_eq(&basis.flow, flow)
                && basis.header == value && basis.entry_producer().class() == Class::Dynamic,
            Self::After { product, binding: original } => {
                let Some(basis) = product.source.headers.get(&binding) else { return false; };
                *original == binding && product.source.source.owner() == flow.owner()
                    && Arc::ptr_eq(&basis.flow, flow) && basis.entry_producer().class() == Class::Dynamic
                    && flow.loop_join(product.source.source.site(), binding, Join::LoopAfter)
                        .is_some_and(|(after, _)| after == value)
                    && product.source.incoming.as_ref().is_ok_and(|incoming| incoming.iter().filter(|row|
                        row.after == Some(value) && row.basis.binding() == binding
                            && Rc::ptr_eq(&row.basis, basis)).count() == 1)
            }
        }
    }
}

pub(crate) type BranchNormalDynamicSourceV1 = super::text_branch::BranchNormalSourceV1<DynamicBranchInputV1>;

impl BranchNormalDynamicSourceV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquires_initializer_v1(&self, original: &SourceExprSiteV1) -> bool {
        self.incoming().iter().any(|(_, _, input)| {
            matches!(input, DynamicBranchInputV1::Acquire { definition, .. } if definition == original)
        })
    }
}

/// One original input and the responsibility that it contributes on Normal.
#[derive(Debug, Clone)]
pub(crate) enum DynamicBranchInputV1 {
    Borrowed {
        producer: SourceLoopDynamicProducerV1,
        support: LiveHomeV1,
    },
    Transfer {
        producer: SourceLoopDynamicProducerV1,
        home: LiveHomeV1,
    },
    Acquire {
        definition: SourceExprSiteV1,
        value: crate::mir::ConstValue,
        prior: HomesV1,
    },
}

impl DynamicBranchInputV1 {
    pub(crate) fn carrier(&self) -> Option<&SourceLoopDynamicProducerV1> {
        match self {
            Self::Borrowed { producer, .. } | Self::Transfer { producer, .. } => Some(producer),
            Self::Acquire { .. } => None,
        }
    }

    pub(crate) fn transferred_branch_v2(&self) -> Option<&Rc<BranchNormalDynamicSourceV1>> {
        match self {
            Self::Transfer { home: LiveHomeV1::DynamicBranch(branch), .. } => Some(branch),
            _ => None,
        }
    }

    pub(crate) fn owns(&self) -> bool {
        !matches!(self, Self::Borrowed { .. })
    }
}

impl BranchNormalDynamicSourceV1 {
    pub(crate) fn supports_dynamic_inputs_v1(&self, homes: &[LiveHomeV1]) -> bool {
        self.incoming().iter().all(|(_, _, input)| match input {
            DynamicBranchInputV1::Borrowed { support, .. } => support.supports_dynamic_read_v1(homes),
            input => input.transferred_branch_v2()
                .is_none_or(|source| source.supports_dynamic_inputs_v1(homes)),
        })
    }

    pub(crate) fn corroborates_original(&self) -> bool {
        self.original_edges_match()
            && self.incoming().iter().all(|(_, value, input)| {
                match input {
                    DynamicBranchInputV1::Borrowed { producer, .. }
                    | DynamicBranchInputV1::Transfer { producer, .. } =>
                        producer.matches_value_v1(&self.flow, self.binding, *value),
                    DynamicBranchInputV1::Acquire { definition, prior, .. } =>
                        matches!(self.flow.origin(*value), Some(SourceValueOriginV1::Expression(site))
                            if site == definition)
                        && !prior.iter().any(|home| home.binding() == self.binding),
                }
            })
    }
}

/// Exact source read and its reaching producer. Dynamic payload classification
/// comes from that producer; it never comes from a physical MIR type or tag.
#[derive(Debug, Clone)]
pub(crate) struct LoopDynamicReadV1 {
    flow: Arc<VerifiedSourceValueFlowV1>,
    read: SourceExprSiteV1,
    binding: BindingRefV1,
    value: SourceValueRefV1,
    producer: SourceLoopDynamicProducerV1,
}
impl PartialEq for LoopDynamicReadV1 {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.flow, &other.flow) && self.read == other.read
            && self.binding == other.binding && self.value == other.value && self.producer == other.producer
    }
}
impl Eq for LoopDynamicReadV1 {}
impl LoopDynamicReadV1 {
    pub(crate) fn same_lexical_read_v1(&self, other: &Self) -> bool {
        self == other && match (&self.producer, &other.producer) {
            (SourceLoopDynamicProducerV1::BranchNormal(expected),
             SourceLoopDynamicProducerV1::BranchNormal(actual)) => Rc::ptr_eq(expected, actual),
            _ => false,
        }
    }

    pub(crate) fn binding(&self) -> BindingRefV1 { self.binding }
    pub(crate) fn read(&self) -> &SourceExprSiteV1 { &self.read }
    pub(crate) fn value(&self) -> SourceValueRefV1 { self.value }
    pub(crate) fn producer(&self) -> &SourceLoopDynamicProducerV1 { &self.producer }
    pub(crate) fn matches_source_node(
        &self, source: &crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        node: usize,
    ) -> bool {
        source.owner() == self.flow.owner() && self.binding.owner() == source.owner()
            && source.nodes().get(node).is_some_and(|original| original.site() == &self.read
                && matches!(original.source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(
                    ResolvedLexicalRefV1::Local(binding)) if *binding == self.binding))
            && self.flow.read(&self.read, self.binding) == Some(self.value)
            && self.producer.matches_value_v1(&self.flow, self.binding, self.value)
    }
}
impl PrefixLocalFlow<'_> {
    fn loop_header_dynamic_read_at_v1(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
    ) -> Option<LoopDynamicReadV1> {
        let active = self.source_loop.as_ref()?;
        let prefix = active.source.site().node().segments();
        let segments = site.node().segments();
        if !segments.starts_with(prefix) || !matches!(segments.get(prefix.len()),
            Some(crate::mir::resolved_semantics::SourcePathSegmentV1::LoopCondition
                | crate::mir::resolved_semantics::SourcePathSegmentV1::LoopBody(_))) { return None; }
        let basis = active.header_for_value(flow, value)?;
        let producer = SourceLoopDynamicProducerV1::Header(Rc::clone(basis));
        producer.matches_value_v1(flow, binding, value).then(|| LoopDynamicReadV1 {
            flow: Arc::clone(flow), read: site.clone(), binding, value, producer,
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn loop_dynamic_reference_v1(
        &self, site: &SourceExprSiteV1,
    ) -> Option<LoopDynamicReadV1> {
        let (flow, binding, value) = self.dynamic_reaching_read_v1(site)?;
        self.loop_dynamic_read_at_v1(site, binding, value, flow)
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn dynamic_reaching_read_v1(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(&Arc<VerifiedSourceValueFlowV1>, BindingRefV1, SourceValueRefV1)> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        let flow = self.input.core().expression_source().value_flow()?;
        Some((flow, binding, flow.read(site, binding)?))
    }

    fn loop_dynamic_read_at_v1(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
    ) -> Option<LoopDynamicReadV1> {
        if let Some(read) = self.loop_header_dynamic_read_at_v1(site, binding, value, flow) {
            return Some(read);
        }
        let (_, producer) = self.dynamic_producer_for_value_v1(binding, value, flow)?;
        match &producer {
            SourceLoopDynamicProducerV1::Header(_) | SourceLoopDynamicProducerV1::After { .. }
            | SourceLoopDynamicProducerV1::BranchNormal(_) => {}
            SourceLoopDynamicProducerV1::BindingRebind(frame)
                if frame.retains_dynamic_root_v2() || frame.owns_lexical_dynamic_v2() => {}
            _ => return None,
        }
        producer.matches_value_v1(flow, binding, value).then(|| LoopDynamicReadV1 {
            flow: Arc::clone(flow), read: site.clone(), binding, value, producer,
        })
    }

    /// Both producer proofs below start at the same original lexical read.
    /// An argument may borrow its carrier only while the supporting Home is live.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn current_dynamic_argument_read_v1(
        &self,
        site: &SourceExprSiteV1,
        homes: &[LiveHomeV1],
    ) -> Option<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1> {
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        let (flow, binding, value) = self.dynamic_reaching_read_v1(site)?;
        let reference = self.loop_dynamic_read_at_v1(site, binding, value, flow)
            .map(Reference::LoopDynamic)
            .or_else(|| self.dynamic_initializer_at_reaching_value_v1(binding, value, flow)
                .map(Reference::DynamicInvocationResult))?;
        reference.has_live_dynamic_carrier_v2(homes).then_some(reference)
    }

    /// Preserve each original producer independently from its ownership state.
    /// An initializer alias lends the original Home; a rebind may acquire a
    /// fresh carrier. The Loop lifecycle owner closes that transition.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn dynamic_producer_for_value_v1(
        &self, binding: BindingRefV1, value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
    ) -> Option<(SourceValueRefV1, SourceLoopDynamicProducerV1)> {
        if binding.owner() != self.input.owner() || flow.owner() != binding.owner() { return None; }
        if let Some(basis) = self.source_loop.as_ref().and_then(|active| active.header_for_value(flow, value)) {
            let producer = SourceLoopDynamicProducerV1::Header(Rc::clone(basis));
            if producer.matches_value_v1(flow, binding, value) { return Some((value, producer)); }
        }
        if let Some(StoredLocal::LexicalDynamic(producer)) = self.locals.get(&binding) {
            return producer.matches_value_v1(flow, binding, value).then(|| (value, producer.clone()));
        }
        let plans = self.expression_plans.borrow();
        let mut candidates = plans.iter().filter_map(|plan| {
            if let Some(product) = plan.loop_product_v2() {
                let producer = SourceLoopDynamicProducerV1::After { product: Rc::clone(product), binding };
                if producer.matches_value_v1(flow, binding, value) { return Some(producer); }
            }
            let frame = plan.rebind_frame()?;
            let producer = SourceLoopDynamicProducerV1::BindingRebind(Rc::clone(frame));
            producer.matches_value_v1(flow, binding, value).then_some(producer)
        });
        if let Some(producer) = candidates.next() {
            return candidates.next().is_none().then_some((value, producer));
        }
        drop(candidates);
        drop(plans);
        if let Some(frame) = self.stored_dynamic_initializer_v1(binding) {
            let producer = SourceLoopDynamicProducerV1::Initializer(Rc::clone(frame));
            return producer.matches_value_v1(flow, binding, value).then_some((value, producer));
        }
        let source = self.tagged_dynamic_value_for_value_v1(binding, value, flow)?;
        Some((value, SourceLoopDynamicProducerV1::Source(source)))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn branch_dynamic_join_v1(
        &self,
        otherwise: &Self,
        binding: BindingRefV1,
        site: &SourceStmtSiteV1,
        homes: [&HomesV1; 2],
    ) -> Option<Rc<BranchNormalDynamicSourceV1>> {
        use DynamicBranchInputV1 as Input;
        let owner = self.input.owner();
        if otherwise.input.owner() != owner || self.source_loop_header_basis_v1(binding).is_some() {
            return None;
        }
        let function = self.input.core();
        let flow = function.expression_source().value_flow()?;
        let arm = |locals: &Self, prior: &HomesV1, value| {
            if let Some((_, producer)) = locals.dynamic_producer_for_value_v1(binding, value, flow) {
                match &producer {
                    SourceLoopDynamicProducerV1::Initializer(frame) => {
                        let support = frame.live_dynamic_support_v1(prior)?;
                        if support.binding() != binding {
                            return Some(Input::Borrowed { producer, support });
                        }
                        // Its own carrier moves into the join, as when the
                        // other arm rebinds the local.
                        return Some(Input::Transfer { producer, home: support });
                    }
                    SourceLoopDynamicProducerV1::BindingRebind(frame)
                        if frame.owns_lexical_dynamic_v2() =>
                    {
                        let home = LiveHomeV1::DynamicRebind(Rc::clone(frame));
                        return Some(Input::Transfer { producer, home });
                    }
                    SourceLoopDynamicProducerV1::BranchNormal(branch) => {
                        let home = LiveHomeV1::DynamicBranch(Rc::clone(branch));
                        if home.supports_dynamic_read_v1(prior) {
                            return Some(Input::Transfer { producer, home });
                        }
                    }
                    _ => {}
                }
            }
            if !locals.scalar_can_rebind_dynamic_v1(binding)
                || prior.iter().any(|home| home.binding() == binding)
            {
                return None;
            }
            let initializer = function.expression_source().sole_initializer(binding)?;
            let definition = initializer.initializer_site()?;
            let SourceValueOriginV1::Expression(original) = flow.origin(value)? else {
                return None;
            };
            if definition != original {
                return None;
            }
            let value = function.expression_source().literal(definition)?.home_neutral_constant()?;
            Some(Input::Acquire {
                definition: definition.clone(), value, prior: prior.clone(),
            })
        };
        let source = BranchNormalDynamicSourceV1::prepare_normal(flow, owner, binding, site,
            |value| arm(self, homes[0], value), |value| arm(otherwise, homes[1], value)).ok()?;
        (source.incoming().iter().any(|(_, _, arm)| matches!(arm, Input::Transfer { .. }))
            && source.corroborates_original()).then_some(source)
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn lexical_dynamic_joins_v1(
        &self, site: &SourceStmtSiteV1,
    ) -> Vec<Rc<BranchNormalDynamicSourceV1>> {
        self.locals.values().filter_map(|local| match local {
            StoredLocal::LexicalDynamic(SourceLoopDynamicProducerV1::BranchNormal(source))
                if source.site() == site => Some(Rc::clone(source)),
            _ => None,
        }).collect()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn rebind_dynamic_v1(
        &mut self, homes: &mut HomesV1, frame: &Rc<CheckedBindingRebindFrameV1>,
    ) -> bool {
        if !homes.commit_dynamic_rebind_v1(frame, self.dynamic_declaration_prefixes.get(&frame.target())) {
            return false;
        }
        self.store(frame.target(), StoredLocal::LexicalDynamic(
            SourceLoopDynamicProducerV1::BindingRebind(Rc::clone(frame)),
        ));
        true
    }
}
