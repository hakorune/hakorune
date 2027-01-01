//! One prepared transaction publishes the original prefix and installed initializer Home.
//! No source reclassification, second packet pool or fallible work after insertion.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

fn check_home_destination(
    owner: FunctionOwnerIdV1,
    site: &OwnedExprSiteV1,
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    binding: BindingRefV1,
    prior: &[LiveHomeV1],
    previous: Option<&LiveHomeV1>,
    valid: bool,
    reason: &str,
) -> Result<(), String> {
    if !valid || binding.owner() != owner || rows.contains_key(site)
        || !prior.iter().filter(|home| home.binding() == binding).eq(previous)
    {
        return Err(freeze(reason));
    }
    Ok(())
}

pub(super) fn commit(prepared: PreparedLifecyclePrefixBindingGroupV1<'_>) -> Result<(), String> {
    let ledger = prepared.ledger;
    if prepared.destination.expected_at(ledger, prepared.owner, prepared.preceding_sites.len())?
        .is_none_or(|source| !prepared.group.matches_source(&source))
    {
        return Err(freeze("local-call-binding-preflight-stale"));
    }
    let home = prepared.group.text_residence_v1();
    let dynamic_carrier = prepared.group.dynamic_carrier_residence_v1();
    let shared = prepared.group.shared_initializer_v1();
    let rebound = prepared.group.rebind().filter(|packet|
        packet.frame().retains_dynamic_root_v2()
            && (packet.frame().owns_lexical_dynamic_v2() || packet.frame().owned_dynamic_loop_carrier_v2().is_some()))
        .map(|packet| packet.value());
    let mut homes = if home.is_some() || dynamic_carrier.is_some() || shared.is_some() || rebound.is_some() {
        Some(ledger.local_commits.borrow_mut())
    } else {
        None
    };
    if let Some(rows) = &homes {
        let site = prepared.group.site();
        let owner = prepared.owner;
        if let Some(packet) = &home {
            let (prior, previous) = match packet {
                TextResidencePacketV1::Initializer(packet) => (packet.frame().evaluation().prior_homes(), None),
                TextResidencePacketV1::Rebind(packet) => {
                    let frame = packet.frame();
                    let prior = frame.evaluation().prior_homes();
                    let previous = if frame.text_loop_carrier_v1().is_some() {
                        prior.iter().find(|home| home.binding() == frame.target()).cloned()
                    } else {
                        frame.previous_home_v1().filter(|home| home.binding() == frame.target()).cloned()
                            .or_else(|| frame.replaced_carrier_v1().map(|original| LiveHomeV1::Stable(original.binding())))
                    };
                    // The rebind emission and its final verifier both resolve the exact
                    // previous value and check its End. Only the live destination is checked here.
                    (prior, previous)
                }
            };
            check_home_destination(owner, site, rows, packet.binding(), prior, previous.as_ref(),
                packet.has_text_home(), "initializer-expression/home-publication-conflict")?;
        }
        if let Some(DynamicCarrierResidencePacketV1::Initializer(packet)) = &dynamic_carrier {
            check_home_destination(owner, site, rows, packet.frame().binding(),
                packet.frame().evaluation().prior_homes(), None, packet.has_dynamic_carrier(),
                "initializer-expression/dynamic-home-publication-conflict")?;
        }
        if let Some(packet) = &shared {
            check_home_destination(owner, site, rows, packet.binding, &packet.prior_homes,
                None, true, "shared-initializer/home-publication-conflict")?;
        }
    }
    let mut rows = ledger.root_local_call_bindings.borrow_mut();
    let mut children = match &prepared.destination {
        source_loop_projection::LifecyclePrefixDestinationV2::Root => None,
        source_loop_projection::LifecyclePrefixDestinationV2::Loop(packet) => {
            // The destination Loop is open exactly once in this owner's tree,
            // as a root group or as a child Loop group of its parent.
            fn occurrences(
                groups: &[RootLifecyclePrefixBindingGroupV1],
                packet: &std::rc::Rc<source_loop_projection::EmittedSourceLoopProjectionV2>,
            ) -> usize {
                groups
                    .iter()
                    .filter_map(|group| group.source_loop_rc())
                    .map(|original| {
                        usize::from(std::rc::Rc::ptr_eq(original, packet))
                            + occurrences(&original.snapshot(), packet)
                    })
                    .sum()
            }
            if rows
                .get(&prepared.owner)
                .map_or(0, |groups| occurrences(groups, packet))
                != 1
            {
                return Err(freeze("source-loop/publication-parent-stale"));
            }
            Some(packet.children.borrow_mut())
        }
    };
    let groups = match &children {
        Some(groups) => groups.as_slice(),
        None => rows.get(&prepared.owner).map(Vec::as_slice).unwrap_or(&[]),
    };
    let repeated_site = groups
        .iter()
        .any(|recorded| recorded.site() == prepared.group.site());
    if groups.len() != prepared.preceding_sites.len()
        || groups
            .iter()
            .map(|recorded| recorded.site())
            .ne(prepared.preceding_sites.iter())
        || repeated_site
    {
        return Err(freeze("local-call-binding-preflight-stale"));
    }
    if rebound.is_some() && homes.as_ref().is_some_and(|rows| rows.contains_key(prepared.group.site())) {
        return Err(freeze("initializer-expression/home-publication-conflict"));
    }
    // All checks precede both mutations, with both destination maps borrowed.
    if let (Some(value), Some(homes)) = (rebound, &mut homes) {
        homes.insert(prepared.group.site().clone(),
            LocalCommitV1::ReboundCarrier { owner: prepared.owner, value });
    }
    if let (Some(packet), Some(homes)) = (home, &mut homes) {
        homes.insert(
            prepared.group.site().clone(),
            LocalCommitV1::TextResidence(packet.published_home_v1()),
        );
    }
    if let (Some(packet), Some(homes)) = (dynamic_carrier, &mut homes) {
        homes.insert(
            prepared.group.site().clone(),
            LocalCommitV1::DynamicCarrierResidence(packet.published_home_v1()),
        );
    }
    if let (Some(packet), Some(homes)) = (shared, &mut homes) {
        homes.insert(prepared.group.site().clone(), LocalCommitV1::Shared(packet));
    }
    match &mut children {
        Some(groups) => groups.push(prepared.group),
        None => rows.entry(prepared.owner).or_default().push(prepared.group),
    }
    Ok(())
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn text_rebind_displaced_end_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
    ) -> Result<Option<InvokeOperation>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::{
            LiveHomeV1, SourceLoopTextProducerV1 as Text, SourceLoopValueProducerV1 as Producer,
        };
        let reason = "rebind-expression/old-text-end";
        let producer = match frame.previous_home_v1() {
            Some(LiveHomeV1::Text(acquisition)) => Text::Residence(acquisition.clone()),
            Some(LiveHomeV1::TextBranch(source)) => Text::BranchNormal(Rc::clone(source)),
            Some(LiveHomeV1::LoopCarrier { producer: Producer::Text(text @ Text::After { .. }), .. }) => text.clone(),
            Some(_) => return Err(freeze(reason)),
            None => return Ok(None),
        };
        self.exact_text_residence_end_v1(&producer, reason).map(Some)
    }

    fn exact_text_residence_end_v1(
        &self,
        producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1,
        missing: &str,
    ) -> Result<InvokeOperation, String> {
        use crate::mir::instruction::StringInvokeOperation as Op;
        use crate::mir::resolved_semantics::home_new_prefix::{
            LiveHomeV1, SourceLoopTextProducerV1 as Text, SourceLoopValueProducerV1 as Producer,
        };
        let home = match producer {
            Text::Residence(acquisition) => LiveHomeV1::Text(acquisition.clone()),
            Text::BranchNormal(source) => LiveHomeV1::TextBranch(Rc::clone(source)),
            Text::After { binding, .. } => LiveHomeV1::LoopCarrier {
                binding: *binding, producer: Producer::Text(producer.clone()),
            },
            Text::Static { .. } | Text::Header(_) => return Err(freeze(missing)),
        };
        let unwind = self.prior_home_unwind_for(std::slice::from_ref(&home))?;
        let [HomeCleanupActionV1::Invoke(end @ InvokeOperation::String(operation))] = unwind.as_slice()
        else { return Err(freeze(missing)); };
        match (&home, operation) {
            (LiveHomeV1::Text(_), Op::End { .. })
            | (LiveHomeV1::TextBranch(_), Op::EndIfOwned { .. })
            | (LiveHomeV1::LoopCarrier { producer: Producer::Text(Text::After { .. }), .. },
               Op::EndIfOwned { .. }) => Ok(end.clone()),
            _ => Err(freeze(missing)),
        }
    }

    fn published_expression_home_v1<T>(
        &self,
        site: &OwnedExprSiteV1,
        context: CallValidationContextV1<'_>,
        project: impl Fn(&RootLifecyclePrefixBindingGroupV1) -> Option<T>,
        matches_home: impl Fn(&LocalCommitV1, &T) -> bool,
        home_error: &str,
        prefix_error: &str,
    ) -> Result<T, String> {
        context.require_ledger(self)?;
        let rows = self.local_commits.borrow();
        let installed = rows.get(site).ok_or_else(|| freeze(home_error))?;
        context.with_local_call_group_tree_v2(site.owner(), |groups| {
            let mut matches = groups.iter().filter(|group| group.site() == site).filter_map(project);
            let packet = matches.next().ok_or_else(|| freeze(prefix_error))?;
            if matches.next().is_some() { return Err(freeze(prefix_error)); }
            if !matches_home(installed, &packet) { return Err(freeze(home_error)); }
            Ok(packet)
        })
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn published_text_residence_v1(
        &self, site: &OwnedExprSiteV1, context: CallValidationContextV1<'_>,
    ) -> Result<TextResidencePacketV1, String> {
        self.published_expression_home_v1(
            site, context, RootLifecyclePrefixBindingGroupV1::text_residence_v1,
            |row, packet| matches!(row, LocalCommitV1::TextResidence(home)
                if packet.has_text_home() && *home == packet.published_home_v1()),
            "text-residence/published-home-identity",
            "text-residence/published-prefix-identity",
        )
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn published_dynamic_residence_v1(
        &self, site: &OwnedExprSiteV1, context: CallValidationContextV1<'_>,
    ) -> Result<DynamicCarrierResidencePacketV1, String> {
        self.published_expression_home_v1(
            site, context, RootLifecyclePrefixBindingGroupV1::dynamic_carrier_residence_v1,
            |row, packet| matches!(row, LocalCommitV1::DynamicCarrierResidence(home)
                if packet.has_dynamic_carrier() && *home == packet.published_home_v1()),
            "dynamic-carrier-residence/published-home-identity",
            "dynamic-carrier-residence/published-prefix-identity",
        )
    }

    pub(in crate::mir::normal_callable_semantic_package) fn validate_text_residence_home_v1(
        &self, packet: &TextResidencePacketV1, context: CallValidationContextV1<'_>,
    ) -> Result<(), String> {
        if !self.published_text_residence_v1(&packet.site(), context)?.same_packet(packet) {
            return Err(freeze("text-residence/published-prefix-identity"));
        }
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn validate_dynamic_carrier_residence_home_v1(
        &self, packet: &DynamicCarrierResidencePacketV1, context: CallValidationContextV1<'_>,
    ) -> Result<(), String> {
        if !packet.has_dynamic_carrier() {
            return Err(freeze("dynamic-carrier-residence/source-unavailable"));
        }
        if !self.published_dynamic_residence_v1(&packet.site(), context)?.same_packet(packet) {
            return Err(freeze("dynamic-carrier-residence/published-prefix-identity"));
        }
        Ok(())
    }

}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn validate_loop_rebind_read_v2(
        &self,
        frame: &Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        read: &crate::mir::builder::BindingValueObservationV2,
        context: crate::mir::normal_callable_semantic_package::CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        let basis = frame
            .text_loop_carrier_v1()
            .or_else(|| frame.owned_dynamic_loop_carrier_v2())
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        let retained = self
            .retained_source_loop_product_v2(frame.source().owner(), basis.source().site())?
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        if !Rc::ptr_eq(&retained, product) {
            return Err(freeze("rebind-expression/old-text-end"));
        }
        let before = frame.evaluation().prior_homes().iter()
            .find(|home| home.binding() == frame.target())
            .and_then(|home| home.value_producer_v1())
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        context.require_ledger(self)?;
        let reason = "rebind-expression/old-text-end";
        use crate::mir::resolved_semantics::home_new_prefix::{
            SourceLoopValueProducerV1 as Producer,
        };
        use super::expression_projection::ExpressionReferenceReadV1;
        match &before {
            Producer::Text(source) => ExpressionReferenceReadV1::validate_text_binding_with_finishing_v2(
                frame.target(), source, read, context, function, finishing,
            )?,
            Producer::Dynamic(source) => ExpressionReferenceReadV1::validate_dynamic_binding_v2(
                frame.target(), source, read, context, function, finishing,
            )?,
            Producer::Scalar(_) => return Err(freeze(reason)),
        };
        if matches!(&before, Producer::Text(text) if !text.permits_rebind_end_v1(basis)) {
            return Err(freeze(reason));
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn validate_prior_value_reads_v1(
        &self,
        homes: &[crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1],
        reads: &[crate::mir::builder::BindingValueObservationV2],
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        context.require_ledger(self)?;
        let mut sources = homes.iter().filter_map(|home|
            home.value_producer_v1().map(|source| (home.binding(), source)));
        for read in reads {
            let (binding, producer) = sources.next().ok_or_else(|| freeze("home/prior-value-census"))?;
            use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
            use super::expression_projection::ExpressionReferenceReadV1;
            match producer {
                Producer::Text(text) => ExpressionReferenceReadV1::validate_text_binding_with_finishing_v2(
                    binding, &text, read, context, function, finishing,
                )?,
                Producer::Dynamic(dynamic) => ExpressionReferenceReadV1::validate_dynamic_binding_v2(
                    binding, &dynamic, read, context, function, finishing,
                )?,
                Producer::Scalar(_) => return Err(freeze("home/prior-value-class")),
            };
        }
        if sources.next().is_some() {
            return Err(freeze("home/prior-value-census"));
        }
        Ok(())
    }
}
