//! One prepared transaction publishes the original prefix and installed initializer Home.
//! No source reclassification, second packet pool or fallible work after insertion.
use super::*;
pub(super) fn commit(prepared: PreparedLifecyclePrefixBindingGroupV1<'_>) -> Result<(), String> {
    let ledger = prepared.ledger;
    let expected = prepared.destination.expected(ledger, prepared.owner)?;
    if expected
        .get(prepared.preceding_sites.len())
        .is_none_or(|source| !prepared.group.matches_source(source))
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
    if let (Some(packet), Some(rows)) = (&home, &homes) {
        if !packet.has_text_home()
            || packet.owner() != prepared.owner
            || rows.contains_key(prepared.group.site())
            || rows.values().any(|row| {
                row.binding() == Some(packet.binding())
                    && !matches!(row, LocalCommitV1::TextResidence(_))
                    // A rebind to Text may follow the carrier it replaced.
                    && !(matches!(row, LocalCommitV1::DynamicCarrierResidence(_))
                        && matches!(packet, super::super::TextResidencePacketV1::Rebind(_)))
            })
        {
            return Err(freeze("initializer-expression/home-publication-conflict"));
        }
    }
    if let (Some(packet), Some(rows)) = (&dynamic_carrier, &homes) {
        if !packet.has_dynamic_carrier()
            || packet.owner() != prepared.owner
            || rows.contains_key(prepared.group.site())
            || rows
                .values()
                .any(|row| row.binding() == Some(packet.binding()))
        {
            return Err(freeze(
                "initializer-expression/dynamic-home-publication-conflict",
            ));
        }
    }
    if let (Some(packet), Some(rows)) = (&shared, &homes) {
        if packet.binding.owner() != prepared.owner
            || rows.contains_key(prepared.group.site())
            || rows
                .values()
                .any(|row| row.binding() == Some(packet.binding))
        {
            return Err(freeze("shared-initializer/home-publication-conflict"));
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
        || (repeated_site
            && !prepared.destination.allows_same_site_neighbor_v2(
                &expected,
                groups,
                &prepared.group,
            ))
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
        let producer = match frame.previous_text_home_v1() {
            Some(LiveHomeV1::Text(acquisition)) => Text::Residence(acquisition),
            Some(LiveHomeV1::TextBranch(source)) => Text::BranchNormal(source),
            Some(LiveHomeV1::LoopCarrier { producer: Producer::Text(text @ Text::After { .. }), .. }) => text,
            Some(_) => return Err(freeze(reason)),
            None => return Ok(None),
        };
        self.exact_text_residence_end_v1(&producer, None, reason).map(Some)
    }

    fn exact_text_residence_end_v1(
        &self,
        producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1,
        read: Option<&crate::mir::builder::BindingValueObservationV2>,
        missing: &str,
    ) -> Result<InvokeOperation, String> {
        use crate::mir::instruction::StringInvokeOperation as Op;
        use crate::mir::resolved_semantics::home_new_prefix::{
            LiveHomeV1, SourceLoopTextProducerV1 as Text, SourceLoopValueProducerV1 as Producer,
        };
        let home = match producer {
            Text::Residence(acquisition) => LiveHomeV1::Text(acquisition.clone()),
            Text::Header(_) => {
                let value = read.ok_or_else(|| freeze(missing))?.loan_text_join_v1(producer)?.value();
                return Ok(InvokeOperation::String(Op::EndIfOwned { value }));
            }
            Text::BranchNormal(source) => {
                if let Some(read) = read {
                    return Ok(read.loan_text_branch_v1(producer)?.end_operation_v1());
                }
                LiveHomeV1::TextBranch(Rc::clone(source))
            }
            Text::After { binding, .. } => LiveHomeV1::LoopCarrier {
                binding: *binding, producer: Producer::Text(producer.clone()),
            },
            Text::Static { .. } => return Err(freeze(missing)),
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
    /// The retained source transition, not the descriptor tag, grants the old
    /// residency's End. Ordinary Homes keep their existing unwind authority.
    pub(in crate::mir) fn prepare_loop_carrier_rebind_unwind_v2(
        &self,
        frame: &Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        read: &crate::mir::builder::BindingValueObservationV2,
        function: &MirFunction,
    ) -> Result<(HomeCleanupActionV1, Vec<HomeCleanupActionV1>), String> {
        self.loop_carrier_rebind_unwind_v2(
            frame,
            product,
            read,
            crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(self),
            function,
            None,
        )
    }

    pub(super) fn loop_carrier_rebind_unwind_v2(
        &self,
        frame: &Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        read: &crate::mir::builder::BindingValueObservationV2,
        context: crate::mir::normal_callable_semantic_package::CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<(HomeCleanupActionV1, Vec<HomeCleanupActionV1>), String> {
        let basis = frame
            .text_loop_carrier_v1()
            .or_else(|| frame.owned_dynamic_loop_carrier_v2())
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        let retained = self
            .retained_source_loop_recipe_v2(frame.source().owner(), basis.source().site())?
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        if !Rc::ptr_eq(&retained, product) {
            return Err(freeze("rebind-expression/old-text-end"));
        }
        let before = product
            .carrier_rebind_before_v2(frame)?
            .ok_or_else(|| freeze("rebind-expression/old-text-end"))?;
        context.require_ledger(self)?;
        let unwind = self.prior_home_unwind_for(frame.evaluation().prior_homes())?;
        let reason = "rebind-expression/old-text-end";
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
        use super::expression_projection::ExpressionReferenceReadV1;
        match before {
            Producer::Text(source) => ExpressionReferenceReadV1::validate_text_binding_with_finishing_v2(
                frame.target(), source, read, context, function, finishing,
            )?,
            Producer::Dynamic(source) => ExpressionReferenceReadV1::validate_dynamic_binding_v2(
                frame.target(), source, read, context, function, finishing,
            )?,
            Producer::Scalar(_) => return Err(freeze(reason)),
        };
        if matches!(before, Producer::Text(text) if !text.permits_rebind_end_v1(basis)) {
            return Err(freeze(reason));
        }
        let old = self.project_loop_carrier_end_v2(read, before, reason, reason)?
            .ok_or_else(|| freeze(reason))?;
        super::replacement_end_index_v2(&unwind, &old)?;
        Ok((old, unwind))
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn prepare_loop_expression_carrier_unwind_v2(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        reads: &[crate::mir::builder::BindingValueObservationV2],
        function: &MirFunction,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        self.loop_expression_carrier_unwind_v2(
            frame,
            product,
            reads,
            CallValidationContextV1::Lowering(self),
            function,
            None,
        )
    }

    /// Project the source carrier onto the already observed physical value.
    pub(in crate::mir) fn project_loop_text_end_v1(
        &self,
        read: &crate::mir::builder::BindingValueObservationV2,
        producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1,
        unsupported: &str,
        missing_residence: &str,
    ) -> Result<Option<crate::mir::instruction::InvokeOperation>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopTextProducerV1 as Producer;
        match producer {
            Producer::Static { .. } => Ok(None),
            Producer::After { .. } => Err(freeze(unsupported)),
            _ => self.exact_text_residence_end_v1(producer, Some(read), missing_residence).map(Some),
        }
    }

    pub(in crate::mir) fn project_loop_carrier_end_v2(
        &self,
        read: &crate::mir::builder::BindingValueObservationV2,
        producer: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1,
        unsupported: &str,
        missing_residence: &str,
    ) -> Result<Option<HomeCleanupActionV1>, String> {
        use crate::mir::resolved_semantics::home_new_prefix::{
            SourceLoopDynamicProducerV1 as Dynamic, SourceLoopValueProducerV1 as Producer,
        };
        let end = match producer {
            Producer::Text(text) => return self.project_loop_text_end_v1(
                read, text, unsupported, missing_residence,
            ).map(|operation| operation.map(Into::into)),
            Producer::Dynamic(source @ (Dynamic::Header(_) | Dynamic::After { .. })) => {
                let point = read.loan_dynamic_join_v1(source)?;
                HomeCleanupActionV1::GuardedInvoke {
                    condition: point.ownership().ok_or_else(|| freeze(missing_residence))?,
                    operation: InvokeOperation::DynamicCarrierEnd { carrier: point.value() },
                }
            }
            Producer::Dynamic(Dynamic::BindingRebind(frame)) if frame.retains_dynamic_root_v2() => {
                let (carrier, _) = read.loan_checked_rebind_v1(frame)?;
                InvokeOperation::DynamicCarrierEnd { carrier }.into()
            }
            _ => return Err(freeze(unsupported)),
        };
        Ok(Some(end))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn loop_expression_carrier_unwind_v2(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        reads: &[crate::mir::builder::BindingValueObservationV2],
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        context.require_ledger(self)?;
        context.require_original_source_loop_v2(product)?;
        if !product.owns_expression_v2(frame.source()) {
            return Err(freeze("source-loop/text-point-binding"));
        }
        self.project_loop_carrier_unwind_v2(
            product, product.expression_carrier_fault_producers_v2(frame.source())?,
            reads, self.prior_home_unwind_for(frame.prior_homes())?, context, function, finishing,
        )
    }

    pub(super) fn project_loop_carrier_unwind_v2(
        &self,
        product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        sources: Vec<(crate::mir::resolved_semantics::BindingRefV1,
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1)>,
        reads: &[crate::mir::builder::BindingValueObservationV2],
        unwind: Vec<HomeCleanupActionV1>,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&super::super::physical_boundary::FinishedBindings>,
    ) -> Result<Vec<HomeCleanupActionV1>, String> {
        context.require_ledger(self)?;
        context.require_original_source_loop_v2(product)?;
        if reads.len() != sources.len() {
            return Err(freeze("source-loop/text-point-binding"));
        }
        for ((binding, producer), read) in sources.iter().zip(reads) {
            use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as Producer;
            use super::expression_projection::ExpressionReferenceReadV1;
            match producer {
                Producer::Text(text) => ExpressionReferenceReadV1::validate_text_binding_with_finishing_v2(
                    *binding, text, read, context, function, finishing,
                )?,
                Producer::Dynamic(dynamic) => ExpressionReferenceReadV1::validate_dynamic_binding_v2(
                    *binding, dynamic, read, context, function, finishing,
                )?,
                Producer::Scalar(_) => return Err(freeze("source-loop/carrier-point-binding")),
            };
        }
        Ok(unwind)
    }
}
