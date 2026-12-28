//! Text carriers that disagree across an `if` join keep both ordered producers.
use super::*;

impl<'source> PrefixLocalFlow<'source> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn branch_text_join_v1(
        &self, other: &Self, binding: BindingRefV1, site: &SourceStmtSiteV1,
    ) -> Option<std::rc::Rc<BranchNormalTextSourceV1>> {
        let debug = crate::config::env::builder_debug_enabled();
        let flow = self.input.core().expression_source().value_flow()?;
        if other.input.owner() != self.input.owner() {
            return None;
        }
        use super::source_loop::TextBranchJoinFailureV1 as Failure;
        let joined = BranchNormalTextSourceV1::prepare(
            flow, self.input.owner(), binding, site,
            |value| self.branch_text_producer_v1(binding, value, flow),
            |value| other.branch_text_producer_v1(binding, value, flow),
        );
        if debug {
            let stop = match &joined {
                Ok(_) | Err(Failure::Owner) => return joined.ok(),
                Err(Failure::Missing) => "source-join-missing".into(),
                Err(Failure::Arms(arms)) => format!("two-normal-arms-missing arms={arms:?}"),
                Err(Failure::Order(then_edge, else_edge)) => format!("arm-order-mismatch arms={then_edge:?}/{else_edge:?}"),
                Err(Failure::ThenProducer) => format!("then-producer-missing local={}", stored_local_kind(self.locals.get(&binding))),
                Err(Failure::ElseProducer) => format!("else-producer-missing local={}", stored_local_kind(other.locals.get(&binding))),
                Err(Failure::Witness) => "source-witness-mismatch".into(),
            };
            eprintln!("[home-prefix-branch-text] owner={:?} binding={binding:?} site={site:?} stop={stop}", self.input.owner());
        }
        joined.ok()
    }

    pub(super) fn loop_owns_text_join_v1(&self, site: &SourceStmtSiteV1) -> bool {
        self.current_source_loop_site_v1().is_some_and(|active| {
            let root = active.node().segments();
            let join = site.node().segments();
            join.starts_with(root)
                && matches!(
                    join.get(root.len()),
                    Some(crate::mir::resolved_semantics::SourcePathSegmentV1::LoopBody(_))
                )
        })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn lexical_text_joins_v1(
        &self, site: &SourceStmtSiteV1,
    ) -> Vec<std::rc::Rc<BranchNormalTextSourceV1>> {
        if self.loop_owns_text_join_v1(site) { return Vec::new(); }
        self.locals.values().filter_map(|local| match local {
            StoredLocal::TextBranch { source } if source.site() == site => Some(source.clone()),
            _ => None,
        }).collect()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn branch_text_producer_v1(
        &self, binding: BindingRefV1, value: crate::mir::resolved_semantics::source_value_flow::SourceValueRefV1,
        flow: &std::sync::Arc<crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1>,
    ) -> Option<SourceLoopTextProducerV1> {
        match self.locals.get(&binding)? {
            StoredLocal::StaticText { definition } => {
                let producer = self.text_producer_for_value_v1(binding, value, flow, &[])
                    .map(|(_, producer)| producer);
                if producer.is_none() && crate::config::env::builder_debug_enabled() {
                    let basis = self.source_loop_header_basis_v1(binding);
                    let header = basis.and_then(|basis| flow.loop_join(
                        basis.source().site(), binding,
                        crate::mir::resolved_semantics::source_value_flow::SourceValueJoinKindV1::LoopHeader,
                    ));
                    eprintln!("[home-prefix-branch-text] owner={:?} binding={binding:?} value={value:?} local=StaticText definition={definition:?} origin={:?} active_header={} header_value_matches={} source_header_matches={}",
                        self.input.owner(), flow.origin(value), basis.is_some(),
                        basis.is_some_and(|basis| basis.header() == value),
                        header.is_some_and(|(header, _)| header == value));
                }
                producer
            }
            StoredLocal::Text { root, acquisition }
                if *root == binding && acquisition.binding() == binding
                    && acquisition.is_text_residence() && acquisition.owns_root()
                    && acquisition.source().owner() == flow.owner() => {
                let definition = acquisition.source().nodes().first()?.site();
                let origin = flow.alias_origin_with_expression_boundary(
                    value,
                    |site| self.input.core().variable_ref(site),
                    |site| site == definition,
                )?;
                matches!(flow.origin(origin), Some(crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1::Expression(site)) if site == definition)
                    .then(|| SourceLoopTextProducerV1::Residence(acquisition.clone()))
            }
            StoredLocal::TextBranch { source }
                if source.matches_source(flow, binding, value) =>
            {
                Some(SourceLoopTextProducerV1::BranchNormal(std::rc::Rc::clone(source)))
            }
            _ => None,
        }
    }
}
