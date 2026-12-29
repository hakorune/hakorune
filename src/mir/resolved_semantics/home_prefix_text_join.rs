//! Text carriers that disagree across an `if` join keep both ordered producers.
use super::*;

impl<'source> PrefixLocalFlow<'source> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn branch_text_join_v1(
        &self, other: &Self, binding: BindingRefV1, site: &SourceStmtSiteV1, homes: [&HomesV1; 2],
    ) -> Option<std::rc::Rc<BranchNormalTextSourceV1>> {
        let debug = crate::config::env::builder_debug_enabled();
        let flow = self.input.core().expression_source().value_flow()?;
        if other.input.owner() != self.input.owner() {
            return None;
        }
        use super::source_loop::TextBranchJoinFailureV1 as Failure;
        let current = |locals: &Self, value, homes: &HomesV1| {
            let (_, producer) = locals.text_producer_for_value_v1(binding, value, flow, homes)?;
            (!matches!(&producer, SourceLoopTextProducerV1::Residence(home) if !home.owns_root()))
                .then_some(producer)
        };
        let joined = BranchNormalTextSourceV1::prepare(
            flow, self.input.owner(), binding, site,
            |value| current(self, value, homes[0]),
            |value| current(other, value, homes[1]),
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

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn lexical_text_joins_v1(
        &self, site: &SourceStmtSiteV1,
    ) -> Vec<std::rc::Rc<BranchNormalTextSourceV1>> {
        self.locals.values().filter_map(|local| match local {
            StoredLocal::TextBranch { source } if source.site() == site => Some(source.clone()),
            _ => None,
        }).collect()
    }
}
