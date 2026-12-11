//! Named Array source state stays distinct from ordinary object New and aliases.
use super::super::named_array::NamedArrayHomeObservationV1;
use super::*;
use crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1;

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_field_array_access_source_v1(
        &self, source: &crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
    ) -> bool {
        let Some(root) = source.receiver_root_binding_v1(self.input) else { return false; };
        self.field_root_is_live(root) && source.receiver_alias_v1().is_none_or(|alias|
            matches!(self.locals.get(&alias.binding()), Some(StoredLocal::BorrowedArray { source: current, root: parent })
                if *parent == root && (current == alias || current.integer_requirement_v1().is_some_and(|operation|
                    alias.fixed_source_v1().is_some_and(|(field, initializer)| operation.owner() == self.input.owner()
                        && operation.binding() == initializer.binding() && operation.field_site() == field.site().site()
                        && operation.field() == source.field() && operation.field_name() == source.field_name()
                        && operation.provider_caller() == source.provider() && operation.provider_site() == source.provider_site())))))
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_array_field_residence_v1(
        &self,
        requirement: &crate::mir::resolved_semantics::NamedArrayFieldResidenceRequirementV1,
    ) -> bool {
        matches!(self.locals.get(&requirement.binding()), Some(StoredLocal::BorrowedArray { source, root })
            if self.field_root_is_live(*root) && source.integer_requirement_v1().is_some_and(|original|
                original.same_residence_v1(requirement)))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn install_borrowed_array_field(
        &mut self,
        binding: BindingRefV1,
        source: super::super::field_read::BorrowedArrayFieldSourceV1,
        root: BindingRefV1,
    ) -> bool {
        if source.binding() != binding
            || binding.owner() != root.owner()
            || !self.field_root_is_live(root)
        {
            return false;
        }
        self.store(binding, StoredLocal::BorrowedArray { source, root });
        true
    }

    pub(in crate::mir::resolved_semantics) fn local_aggregate_read_source_v1(
        &self,
        plan: &std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
        site: &OwnedExprSiteV1,
        homes: &[super::super::LiveHomeV1],
    ) -> Option<crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1> {
        use crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1;
        let call = self.input.function().method_call_source_v1(site.site())?;
        let ResolvedLexicalRefV1::Local(binding) = self.input.function().variable_ref(call.receiver_site())? else {
            return None;
        };
        if !homes.iter().any(|home| home.is_stable_binding(binding)) {
            return None;
        }
        if self.is_counted_slot_map_v1(binding) {
            return ExpressionCoreSourceLoanV1::for_counted_map_read_v1(self.input, plan, site, call, binding);
        }
        let holder = self.available_named_array_holder(call.receiver_site())?;
        if holder.binding() != binding {
            return None;
        }
        let dynamic_index = call.arguments().first().is_some_and(|index|
            self.dynamic_invocation_result_reference_v1(index.site()).is_some());
        crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1::for_named_array_read_v1(
            self.input, plan, site, call, holder, dynamic_index,
        )
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_counted_map_share_v1(
        &self,
        binding: BindingRefV1,
        homes: &HomesV1,
        maps: &mut [MapHomeObservation],
    ) -> Option<LiveHomeV1> {
        let origin = self.map_origin(binding)?;
        let flow = maps.iter_mut().find_map(|row| match row {
            MapHomeObservation::Complete(flow) if flow.site() == origin => Some(flow),
            _ => None,
        })?;
        let home = homes.iter().find(|home| home.binding() == binding)?.clone();
        if !flow.supports_counted_shares() {
            return None;
        }
        flow.require_counted_placement();
        Some(home)
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_map_store_share_v1(
        &self,
        binding: BindingRefV1,
        homes: &HomesV1,
        maps: &mut [MapHomeObservation],
    ) -> Option<LiveHomeV1> {
        if matches!(self.locals.get(&binding), Some(StoredLocal::CountedSlotMap { nullable: false, .. })) {
            return homes.iter().find(|home| home.is_stable_binding(binding)).cloned();
        }
        self.prepare_counted_map_share_v1(binding, homes, maps)
    }

    pub(super) fn counted_array_map_read_v1(&self, site: &OwnedExprSiteV1) -> Option<super::super::CountedArrayMapReadV1> {
        let call = self.input.function().method_call_source_v1(site.site())?;
        let holder = self.available_named_array_holder(call.receiver_site())?;
        let index = holder.counted_map_read_index_v1(call)?;
        Some(super::super::CountedArrayMapReadV1 { holder, receiver: call.receiver_site().clone(), index })
    }

    /// Direct live owner only. A Handle/alias never lends the root's transfer.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn available_named_array_holder(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<NamedArrayHolderSourceLoanV1> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.function().variable_ref(site)? else {
            return None;
        };
        let StoredLocal::NamedArrayHolder(source) = self.locals.get(&binding)? else {
            return None;
        };
        (source.binding() == binding).then(|| source.clone())
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_named_array_holder(
        &self,
        binding: BindingRefV1,
    ) -> bool {
        matches!(
            self.locals.get(&binding),
            Some(StoredLocal::NamedArrayHolder(_))
        )
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn install_named_array_holder(
        &mut self,
        source: NamedArrayHolderSourceLoanV1,
    ) {
        self.store(source.binding(), StoredLocal::NamedArrayHolder(source));
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_named_array_holder(
        &self,
        source: &NamedArrayHolderSourceLoanV1,
    ) -> bool {
        matches!(self.locals.get(&source.binding()), Some(StoredLocal::NamedArrayHolder(current)) if current == source)
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn retain_named_array_observation(
        &mut self,
        observation: NamedArrayHomeObservationV1,
    ) {
        self.named_arrays.borrow_mut().push(observation);
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn named_array_observations(
        &self,
    ) -> Vec<NamedArrayHomeObservationV1> {
        self.named_arrays.borrow().clone()
    }
}
