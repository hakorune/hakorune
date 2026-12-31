//! One query-local fold of the original Text branch witness DAG.
use super::*;
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
use crate::mir::resolved_semantics::source_value_flow::{
    with_completed_source_node_v1, SourceBranchIdentityV1,
};
#[derive(Clone, Copy)]
struct TextBranchSummaryV1 {
    owned: bool,
    header_owned: bool,
    contains_header: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SourceLoopTextProducerV1 {
    Static {
        binding: BindingRefV1,
        definition: SourceExprSiteV1,
        utf8: Box<str>,
    },
    Residence(TextResidenceAcquisitionV1),
    Header(Rc<LoopHeaderValueBasisV1>),
    After {
        product: Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        binding: BindingRefV1,
    },
    BranchNormal(Rc<BranchNormalTextSourceV1>),
}

impl SourceLoopTextProducerV1 {
    pub(super) fn matches_after_v1(
        product: &crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        flow: &Arc<VerifiedSourceValueFlowV1>,
    ) -> bool {
        let source = &product.source;
        let Some(basis) = source.headers.get(&binding) else { return false; };
        if flow.owner() != binding.owner()
            || !Arc::ptr_eq(flow, &basis.flow)
            || !Rc::ptr_eq(&basis.source, &source.source)
            || !matches!(basis.entry_producer(), SourceLoopValueProducerV1::Text(_))
            || flow.loop_join(source.source.site(), binding, Join::LoopAfter)
                .is_none_or(|(after, _)| after != value)
        {
            return false;
        }
        source.incoming.as_ref().is_ok_and(|incoming| incoming.iter().filter(|row|
            row.after == Some(value) && row.basis.binding() == binding && Rc::ptr_eq(&row.basis, basis)).count() == 1)
    }

    pub(crate) fn permits_rebind_end_v1(&self, basis: &Rc<LoopHeaderValueBasisV1>) -> bool {
        match self {
            Self::Header(original) => Rc::ptr_eq(original, basis),
            // An inner loop's result is this iteration's current value.
            Self::After { binding, .. } => *binding == basis.binding(),
            Self::Residence(_) => true,
            Self::BranchNormal(source) => source.is_owned_residence_tree_v1()
                || source.is_loop_header_or_owned_residence_tree_v1(basis),
            _ => false,
        }
    }
}

/// Exact, ordered normal inputs of one source Text branch join. This carries
/// source ownership only; it does not choose an arm or issue a physical value.
#[derive(Debug, Clone)]
pub(crate) struct BranchNormalSourceV1<Producer> {
    pub(super) flow: Arc<VerifiedSourceValueFlowV1>,
    pub(super) value: SourceValueRefV1,
    pub(super) binding: BindingRefV1,
    pub(super) site: SourceStmtSiteV1,
    pub(super) incoming: Box<[(Edge, SourceValueRefV1, Producer); 2]>,
}
pub(crate) type BranchNormalTextSourceV1 = BranchNormalSourceV1<SourceLoopTextProducerV1>;

impl<Producer> PartialEq for BranchNormalSourceV1<Producer> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.flow, &other.flow)
            && self.value == other.value
            && self.binding == other.binding
            && self.site == other.site
    }
}
impl<Producer> Eq for BranchNormalSourceV1<Producer> {}
pub(crate) enum TextBranchJoinFailureV1<'flow> {
    Owner,
    Missing,
    Arms(&'flow [(Edge, SourceValueRefV1)]),
    Order(&'flow Edge, &'flow Edge),
    ThenProducer,
    ElseProducer,
    Witness,
}

impl<Producer> BranchNormalSourceV1<Producer> {
    pub(super) fn prepare_normal<'flow>(
        flow: &'flow Arc<VerifiedSourceValueFlowV1>,
        owner: FunctionOwnerIdV1,
        binding: BindingRefV1,
        site: &SourceStmtSiteV1,
        then_producer: impl FnOnce(SourceValueRefV1) -> Option<Producer>,
        else_producer: impl FnOnce(SourceValueRefV1) -> Option<Producer>,
    ) -> Result<Rc<Self>, TextBranchJoinFailureV1<'flow>> {
        use TextBranchJoinFailureV1 as Failure;
        if flow.owner() != owner || binding.owner() != owner {
            return Err(Failure::Owner);
        }
        let (value, incoming) = flow.branch_join(site, binding).ok_or(Failure::Missing)?;
        let pair: &[(Edge, SourceValueRefV1); 2] =
            incoming.try_into().map_err(|_| Failure::Arms(incoming))?;
        let (then_edge, then_value) = &pair[0];
        let (else_edge, else_value) = &pair[1];
        if !matches!((then_edge, else_edge), (Edge::ThenNormal, Edge::ElseNormal)) {
            return Err(Failure::Order(then_edge, else_edge));
        }
        let incoming = Box::new([
            (then_edge.clone(), *then_value, then_producer(*then_value).ok_or(Failure::ThenProducer)?),
            (else_edge.clone(), *else_value, else_producer(*else_value).ok_or(Failure::ElseProducer)?),
        ]);
        let flow = Arc::clone(flow);
        let site = site.clone();
        Ok(Rc::new(Self {
            flow,
            value,
            binding,
            site,
            incoming,
        }))
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn value(&self) -> SourceValueRefV1 {
        self.value
    }
    pub(crate) fn site(&self) -> &SourceStmtSiteV1 {
        &self.site
    }
    pub(super) fn matches_identity(
        &self,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        binding: BindingRefV1,
        value: SourceValueRefV1,
    ) -> bool {
        Arc::ptr_eq(&self.flow, flow)
            && self.binding == binding
            && self.value == value
    }
    pub(crate) fn incoming(&self) -> &[(Edge, SourceValueRefV1, Producer)] {
        self.incoming.as_slice()
    }
    pub(super) fn original_edges_match(&self) -> bool {
        self.flow.branch_join_inputs_at(self.value, self.binding, &self.site)
            .is_some_and(|original| original.iter().map(|(edge, value)| (edge, value))
                .eq(self.incoming.iter().map(|(edge, value, _)| (edge, value))))
    }
    pub(crate) fn normal_producers(&self) -> (&Producer, &Producer) {
        (&self.incoming[0].2, &self.incoming[1].2)
    }
    pub(crate) fn identity_v1(&self) -> SourceBranchIdentityV1 {
        (
            Arc::as_ptr(&self.flow) as usize,
            self.value,
            self.binding,
            self.site.clone(),
        )
    }
}
impl BranchNormalTextSourceV1 {
    pub(crate) fn prepare<'flow>(
        flow: &'flow Arc<VerifiedSourceValueFlowV1>,
        owner: FunctionOwnerIdV1,
        binding: BindingRefV1,
        site: &SourceStmtSiteV1,
        then_producer: impl FnOnce(SourceValueRefV1) -> Option<SourceLoopTextProducerV1>,
        else_producer: impl FnOnce(SourceValueRefV1) -> Option<SourceLoopTextProducerV1>,
    ) -> Result<Rc<Self>, TextBranchJoinFailureV1<'flow>> {
        let source = Self::prepare_normal(flow, owner, binding, site, then_producer, else_producer)?;
        source.corroborates_original().then_some(source).ok_or(TextBranchJoinFailureV1::Witness)
    }

    pub(crate) fn matches_source(
        &self, flow: &Arc<VerifiedSourceValueFlowV1>, binding: BindingRefV1, value: SourceValueRefV1,
    ) -> bool {
        self.matches_identity(flow, binding, value) && self.corroborates_original()
    }

    pub(crate) fn includes_branch_v1(&self, original: &Self) -> bool {
        let mut pending = vec![self];
        let mut seen = BTreeSet::new();
        while let Some(source) = pending.pop() {
            if source == original {
                return true;
            }
            if seen.insert(source.identity_v1()) {
                pending.extend(source.incoming.iter().filter_map(|(_, _, producer)| match producer {
                    SourceLoopTextProducerV1::BranchNormal(child) => Some(child.as_ref()),
                    _ => None,
                }));
            }
        }
        false
    }
    pub(crate) fn is_owned_residence_tree_v1(&self) -> bool {
        self.summary(None).is_ok_and(|summary| summary.owned)
    }
    pub(crate) fn is_loop_header_or_owned_residence_tree_v1(
        &self,
        basis: &Rc<LoopHeaderValueBasisV1>,
    ) -> bool {
        self.summary(Some(basis))
            .is_ok_and(|summary| summary.header_owned)
    }
    pub(crate) fn corroborates_original(&self) -> bool {
        self.summary(None).is_ok()
    }
    fn summary(
        &self,
        basis: Option<&Rc<LoopHeaderValueBasisV1>>,
    ) -> Result<TextBranchSummaryV1, ()> {
        self.summarize(basis, &mut BTreeSet::new(), &mut BTreeMap::new())
    }
    fn summarize(
        &self,
        basis: Option<&Rc<LoopHeaderValueBasisV1>>,
        active: &mut BTreeSet<(SourceBranchIdentityV1, usize)>,
        completed: &mut BTreeMap<(SourceBranchIdentityV1, usize), TextBranchSummaryV1>,
    ) -> Result<TextBranchSummaryV1, ()> {
        with_completed_source_node_v1(
            (self.identity_v1(), self as *const _ as usize),
            active,
            completed,
            || (),
            |active, completed| {
                if !self.original_edges_match() {
                    return Err(());
                }
                let mut summary = TextBranchSummaryV1 {
                    owned: true,
                    header_owned: basis.is_some_and(|basis| self.binding == basis.binding),
                    contains_header: false,
                };
                for (_, value, producer) in self.incoming.iter() {
                    if !Self::producer_matches(&self.flow, self.binding, *value, producer) {
                        return Err(());
                    }
                    let child = match producer {
                        SourceLoopTextProducerV1::BranchNormal(source) => {
                            source.summarize(basis, active, completed)?
                        }
                        SourceLoopTextProducerV1::Residence(acquisition) => {
                            let owned = acquisition.is_text_residence() && acquisition.owns_root();
                            TextBranchSummaryV1 {
                                owned,
                                header_owned: owned
                                    && basis.is_some_and(|basis| {
                                        acquisition.binding() == basis.binding
                                    }),
                                contains_header: false,
                            }
                        }
                        SourceLoopTextProducerV1::Header(actual) => {
                            let matches = basis.is_some_and(|basis| Rc::ptr_eq(actual, basis));
                            TextBranchSummaryV1 {
                                owned: false,
                                header_owned: matches,
                                contains_header: matches,
                            }
                        }
                        _ => TextBranchSummaryV1 {
                            owned: false,
                            header_owned: false,
                            contains_header: false,
                        },
                    };
                    summary.owned &= child.owned;
                    summary.header_owned &= child.header_owned;
                    summary.contains_header |= child.contains_header;
                }
                // Every child independently owes Header presence, as before.
                summary.header_owned &= summary.contains_header;
                Ok(summary)
            },
        )
    }
    fn producer_matches(
        flow: &Arc<VerifiedSourceValueFlowV1>,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        producer: &SourceLoopTextProducerV1,
    ) -> bool {
        match producer {
            SourceLoopTextProducerV1::Header(basis) => {
                Arc::ptr_eq(&basis.flow, flow) && basis.binding == binding
                    && basis.header == value
                    && basis.entry_producer().class()
                        == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String
                    && flow.loop_join(basis.source.site(), binding, Join::LoopHeader)
                        .is_some_and(|(header, _)| header == value)
            }
            SourceLoopTextProducerV1::Static { binding: source_binding, definition, .. } => {
                *source_binding == binding
                    && matches!(flow.origin(value), Some(SourceValueOriginV1::Expression(site)) if site == definition)
            }
            SourceLoopTextProducerV1::Residence(acquisition) => {
                if acquisition.binding() != binding || !acquisition.is_text_residence()
                    || acquisition.source().owner() != flow.owner() { return false; }
                let Some(definition) = acquisition.source().nodes().first().map(|node| node.site()) else { return false; };
                matches!(flow.origin(value), Some(SourceValueOriginV1::Expression(site)) if site == definition)
            }
            SourceLoopTextProducerV1::BranchNormal(source) => {
                Arc::ptr_eq(&source.flow, flow) && source.binding == binding
                    && source.value == value
            }
            SourceLoopTextProducerV1::After { product, binding: source } =>
                *source == binding && SourceLoopTextProducerV1::matches_after_v1(product, binding, value, flow),
        }
    }
}
