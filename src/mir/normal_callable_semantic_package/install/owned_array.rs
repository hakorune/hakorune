//! A scoped borrow of the installed owner's existing Array recipe authority.
//! No result-cohort clone, source inventory or executable receipt is issued.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

#[derive(Clone, Copy)]
pub(crate) struct OwnedArrayLifecycleSourceLoanV1<'package> {
    ledger: &'package OrdinaryNewClaimLedgerV1,
    collector: &'package super::super::NamedArrayEmissionCollectorV1,
}
impl<'package> NormalCallableSemanticPackagePortV1<'package> {
    pub(crate) fn owned_array_lifecycle_source_v1(
        &self,
    ) -> OwnedArrayLifecycleSourceLoanV1<'package> {
        OwnedArrayLifecycleSourceLoanV1 {
            ledger: self.installed.ordinary_new_claim_ledger.as_ref(),
            collector: &self.installed.named_array_emissions,
        }
    }
}
impl OwnedArrayLifecycleSourceLoanV1<'_> {
    pub(crate) fn require_same_ledger_v1(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<(), String> {
        if !std::ptr::eq(self.ledger, ledger) {
            return Err("[freeze:contract][owned-array/foreign-source-scope]".into());
        }
        Ok(())
    }

}

/// The same retained holder recipe paired with its original initializer relation.
/// This prepares construction only; it does not certify Append/Get/publication.
#[derive(Debug)]
pub(crate) struct PreparedOwnedArrayConstructionV1 {
    authority: ArrayConstructionAuthorityV1,
    relation: crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
    /// A literal's element evaluations, in source order.
    elements: Box<[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>]>,
}
#[derive(Debug)]
enum ArrayConstructionAuthorityV1 {
    Typed(Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>),
    Named(super::super::NamedArrayHolderSourceLoanV1),
}
impl PreparedOwnedArrayConstructionV1 {
    pub(crate) fn literal_elements_v1(&self) -> &[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>] {
        &self.elements
    }
    pub(crate) fn with_literal_elements_v1(
        mut self,
        elements: Box<[Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>]>,
    ) -> Self {
        self.elements = elements;
        self
    }
    pub(crate) fn site(&self) -> crate::mir::resolved_semantics::OwnedExprSiteV1 {
        if let Some(source) = self.named_holder_source() {
            return source.construction();
        }
        crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            self.relation.binding().owner(),
            self.relation
                .initializer_site()
                .expect("prepared Array initializer")
                .clone(),
        )
    }
    pub(crate) fn descriptor(&self) -> crate::mir::instruction::OwnedArraySlotDescriptorV1 {
        match &self.authority {
            ArrayConstructionAuthorityV1::Typed(recipe) => recipe.slot_descriptor_v1(),
            ArrayConstructionAuthorityV1::Named(source) if source.owns_counted_maps_v1() => {
                crate::mir::instruction::OwnedArraySlotDescriptorV1::counted_map(false)
            }
            ArrayConstructionAuthorityV1::Named(source) if source.owns_counted_arrays_v1() => {
                crate::mir::instruction::OwnedArraySlotDescriptorV1::counted_array(false)
            }
            ArrayConstructionAuthorityV1::Named(_) => {
                unreachable!("dynamic-profile Array has no object descriptor")
            }
        }
    }
    pub(crate) fn relation(
        &self,
    ) -> &crate::mir::resolved_semantics::ResolvedInitializerRelationV1 {
        &self.relation
    }
    pub(crate) fn uses_owned_slots_v1(&self) -> bool {
        self.typed_recipe().is_some() || self.named_holder_source().is_some_and(|source|
            source.owns_counted_maps_v1() || source.owns_counted_arrays_v1())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn typed_recipe(
        &self,
    ) -> Option<&Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>> {
        match &self.authority {
            ArrayConstructionAuthorityV1::Typed(recipe) => Some(recipe),
            ArrayConstructionAuthorityV1::Named(_) => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn named_holder_source(&self) -> Option<&super::super::NamedArrayHolderSourceLoanV1> {
        match &self.authority {
            ArrayConstructionAuthorityV1::Named(source) => Some(source),
            ArrayConstructionAuthorityV1::Typed(_) => None,
        }
    }

    pub(crate) fn plain_value_source_v1(&self) -> Option<&super::super::NamedArrayHolderSourceLoanV1> {
        self.named_holder_source().filter(|source| source.owns_plain_values_v1())
    }

    pub(crate) fn allocation_operation_v1(&self) -> crate::mir::instruction::InvokeOperation {
        use crate::mir::instruction::{InvokeOperation, MapPlacementV1};
        if self.is_counted_local_v1() {
            InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted }
        } else {
            InvokeOperation::RAW_ARRAY_NEW
        }
    }

    pub(crate) fn is_counted_local_v1(&self) -> bool {
        self.named_holder_source().is_some_and(|holder| holder.is_counted_local_v1())
    }

    /// An Array literal acquisition's element count (its LiteralAppends).
    pub(crate) fn literal_element_count_v1(&self) -> Option<usize> {
        self.named_holder_source().and_then(|holder| holder.literal_element_count_v1())
    }

    /// The child literals of an Array literal acquisition which owns them.
    pub(crate) fn literal_child_elements_v1(&self) -> Option<Vec<crate::mir::resolved_semantics::ArrayLiteralElementV1>> {
        self.named_holder_source().and_then(|holder| holder.literal_child_elements_v1())
    }

    pub(crate) fn for_holder_v1(
        source: super::super::NamedArrayHolderSourceLoanV1,
        relation: crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
        replacement: bool,
    ) -> Result<Self, String> {
        let drift = if source.owns_plain_values_v1() {
            "text-array/construction-source-drift"
        } else if source.owns_counted_maps_v1() {
            "owned-array/counted-map-construction-source-drift"
        } else if source.is_exact_empty_transfer_v1() {
            "empty-array-transfer/construction-source-drift"
        } else {
            return Err("[freeze:contract][empty-array-transfer/construction-source-drift]".into());
        };
        if source.binding() != relation.binding()
            || !replacement && relation.initializer_site() != Some(source.construction_site())
            || !matches!(relation.declaration_site(), crate::mir::resolved_semantics::SourceBindingSiteV1::Local { .. })
        {
            return Err(format!("[freeze:contract][{drift}]"));
        }
        Ok(Self { authority: ArrayConstructionAuthorityV1::Named(source), relation, elements: Box::default() })
    }

    pub(crate) fn uses_dynamic_carrier_array_abi(&self) -> bool {
        self.named_holder_source().is_some_and(|source| source.is_exact_empty_transfer_v1())
    }
}
impl OwnedArrayLifecycleSourceLoanV1<'_> {
    pub(crate) fn prepare_construction_v1(
        &self,
        site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
        relation: crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
    ) -> Result<Option<PreparedOwnedArrayConstructionV1>, String> {
        let mut found = None;
        for recipe in self.collector.owned_holders()? {
            if recipe.owner() != site.owner() || recipe.construction() != site.site() {
                continue;
            }
            if found.is_some()
                || recipe.holder() != relation.binding()
                || relation.initializer_site() != Some(site.site())
                || !matches!(
                    relation.declaration_site(),
                    crate::mir::resolved_semantics::SourceBindingSiteV1::Local { .. }
                )
            {
                return Err("[freeze:contract][owned-array/construction-source-drift]".into());
            }
            recipe.initializer_prefix_v1()?;
            found = Some(Rc::clone(recipe));
        }
        Ok(found.map(|recipe| PreparedOwnedArrayConstructionV1 {
            authority: ArrayConstructionAuthorityV1::Typed(recipe),
            elements: Box::default(),
            relation,
        }))
    }
}

/// Exact original Get obligation over the SAME source-owned lifecycle recipe.
/// It grants no live slot, received Home or invented lexical binding.
#[derive(Debug, Clone)]
pub(crate) struct OwnedArrayReadSourceLoanV1 {
    pub(in crate::mir::normal_callable_semantic_package) recipe:
        Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>,
    site: crate::mir::resolved_semantics::OwnedExprSiteV1,
}
impl PartialEq for OwnedArrayReadSourceLoanV1 {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.recipe, &other.recipe) && self.site == other.site
    }
}
impl Eq for OwnedArrayReadSourceLoanV1 {}
impl OwnedArrayReadSourceLoanV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn from_original_recipe_v1(
        recipe: Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>,
        site: crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> Result<Self, String> {
        if recipe.original_read_v1(&site).is_none() {
            return Err("[freeze:contract][owned-array/original-read-missing]".into());
        }
        recipe.original_read_integer_v1(&site)?;
        Ok(Self { recipe, site })
    }
    pub(crate) fn site(&self) -> &crate::mir::resolved_semantics::OwnedExprSiteV1 {
        &self.site
    }
    pub(crate) fn holder(&self) -> crate::mir::resolved_semantics::BindingRefV1 {
        self.recipe.holder()
    }
    pub(crate) fn class(&self) -> &str {
        self.recipe.element_class_v1()
    }
    pub(crate) fn descriptor(&self) -> crate::mir::instruction::OwnedArraySlotDescriptorV1 {
        self.recipe.slot_descriptor_v1()
    }
    pub(crate) fn index(&self) -> Result<i64, String> {
        self.recipe.original_read_integer_v1(&self.site)
    }
    pub(crate) fn receiver(
        &self,
    ) -> Result<&crate::mir::resolved_semantics::SourceExprSiteV1, String> {
        self.recipe.original_read_receiver_v1(&self.site)
    }
}
impl OwnedArrayLifecycleSourceLoanV1<'_> {
    #[cfg(test)]
    pub(crate) fn prepare_read_v1(
        &self,
        site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> Result<Option<OwnedArrayReadSourceLoanV1>, String> {
        let mut found = None;
        for recipe in self.collector.owned_holders()? {
            if recipe.original_read_v1(site).is_none() {
                continue;
            }
            if found.is_some() || recipe.owner() != site.owner() {
                return Err("[freeze:contract][owned-array/read-source-drift]".into());
            }
            recipe.original_read_integer_v1(site)?;
            found = Some(OwnedArrayReadSourceLoanV1 {
                recipe: Rc::clone(recipe),
                site: site.clone(),
            });
        }
        Ok(found)
    }
}

use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionEvaluationV1, NamedArrayHomeObservationV1 as Observation,
};
use crate::mir::resolved_semantics::{OwnedExprSiteV1, SourceStmtSiteV1};

#[derive(Debug, Clone)]
enum OwnedArrayAppendAuthorityV1 {
    Typed(Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>),
    Observed {
        holder: super::super::NamedArrayHolderSourceLoanV1,
        receiver: crate::mir::resolved_semantics::SourceExprSiteV1,
        candidate: OwnedExprSiteV1,
        value_evaluation: Option<Rc<CheckedExpressionEvaluationV1>>,
        index_evaluation: Option<Rc<CheckedExpressionEvaluationV1>>,
        counted_support: Option<LiveHomeV1>,
        prior_homes: Box<[LiveHomeV1]>,
        covered_statements: Box<[SourceStmtSiteV1]>,
    },
}

/// One original discarded Append, owned by its typed recipe or exact RootHome observation.
#[derive(Debug, Clone)]
pub(crate) struct OwnedArrayAppendSourceLoanV1 {
    authority: OwnedArrayAppendAuthorityV1,
    site: crate::mir::resolved_semantics::OwnedExprSiteV1,
}
impl OwnedArrayAppendSourceLoanV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn typed_recipe(
        &self,
    ) -> Option<&Rc<super::super::ordinary_new_coseal::ArrayHolderLifecycleRecipeV1>> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => Some(recipe),
            OwnedArrayAppendAuthorityV1::Observed { .. } => None,
        }
    }
    pub(crate) fn observed_holder_v1(&self) -> Option<&super::super::NamedArrayHolderSourceLoanV1> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Observed { holder, .. } => Some(holder),
            OwnedArrayAppendAuthorityV1::Typed(_) => None,
        }
    }

    pub(crate) fn matches_append_observation_v1(&self, actual: &Observation) -> bool {
        matches!((&self.authority, actual),
            (OwnedArrayAppendAuthorityV1::Observed { holder, candidate, value_evaluation, index_evaluation, counted_support, prior_homes, covered_statements, .. },
             Observation::Append { source, call, candidate: actual_candidate, value_evaluation: actual_evaluation,
                 index_evaluation: actual_index, counted_support: actual_support, availability: Ok(()), prior_homes: actual_homes,
                 covered_statements: actual_statements })
                if source == holder && call == &self.site && actual_candidate == candidate
                && actual_evaluation == value_evaluation && actual_index == index_evaluation
                && actual_support == counted_support && actual_homes == prior_homes
                && actual_statements == covered_statements)
    }
    pub(crate) fn requires_text_marker_v1(&self) -> bool {
        self.observed_holder_v1().is_some_and(|holder| holder.has_text_marker_v1(&self.site))
    }

    pub(crate) fn borrows_value_carrier_v1(&self) -> bool {
        self.value_evaluation_v1().is_some_and(|evaluation| evaluation.owns_dynamic_root_v1())
            || self.observed_holder_v1()
                .is_some_and(|holder| holder.append_carrier_producer_v1(&self.site).is_some())
    }

    pub(crate) fn counted_support_v1(&self) -> Option<&LiveHomeV1> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Observed { counted_support, .. } => counted_support.as_ref(),
            OwnedArrayAppendAuthorityV1::Typed(_) => None,
        }
    }

    /// The write's surface from its original row: Push, or Set or Insert.
    pub(crate) fn write_surface_v1(&self) -> (crate::mir::ArrayElementWriteKind, crate::mir::ArrayWriteProducerKind) {
        self.observed_holder_v1().and_then(|holder| holder.write_row_v1(&self.site)).map_or(
            (crate::mir::ArrayElementWriteKind::Push, crate::mir::ArrayWriteProducerKind::MethodCall),
            |row| row.surface(),
        )
    }

    /// A Set or Insert's passive integer index, evaluated before the value.
    pub(crate) fn index_evaluation_v1(&self) -> Option<&Rc<CheckedExpressionEvaluationV1>> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Observed { holder, index_evaluation, .. }
                if holder.owns_plain_values_v1() => index_evaluation.as_ref(),
            _ => None,
        }
    }

    pub(crate) fn value_evaluation_v1(&self) -> Option<&Rc<CheckedExpressionEvaluationV1>> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Observed { holder, value_evaluation, .. }
                if holder.owns_plain_values_v1() => value_evaluation.as_ref(),
            _ => None,
        }
    }
    pub(crate) fn matches_original_v1(
        &self,
        holder: &super::super::NamedArrayHolderSourceLoanV1,
        candidate: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> bool {
        let holder_matches = match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => {
                *holder == recipe.holder_source_loan_v1()
            }
            OwnedArrayAppendAuthorityV1::Observed { holder: original, .. } => holder == original,
        };
        holder_matches && *candidate == self.candidate()
    }
    pub(crate) fn site(&self) -> &crate::mir::resolved_semantics::OwnedExprSiteV1 {
        &self.site
    }
    pub(crate) fn holder(&self) -> crate::mir::resolved_semantics::BindingRefV1 {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => recipe.holder(),
            OwnedArrayAppendAuthorityV1::Observed { holder, .. } => holder.binding(),
        }
    }
    /// The fresh child literal this Push moves into its slot.
    pub(crate) fn child_literal_v1(&self) -> Option<&std::rc::Rc<crate::mir::resolved_semantics::ArrayLiteralV1>> {
        self.observed_holder_v1()?.child_literal_v1(self.site.site())
    }

    pub(crate) fn descriptor(
        &self,
    ) -> Option<crate::mir::instruction::OwnedArraySlotDescriptorV1> {
        if self.child_literal_v1().is_some() {
            Some(crate::mir::instruction::OwnedArraySlotDescriptorV1::counted_array(false))
        } else if self.counted_support_v1().is_some() {
            Some(crate::mir::instruction::OwnedArraySlotDescriptorV1::counted_map(false))
        } else {
            self.typed_recipe().map(|recipe| recipe.slot_descriptor_v1())
        }
    }
    pub(crate) fn receiver(&self) -> &crate::mir::resolved_semantics::SourceExprSiteV1 {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => recipe
                .original_append_v1(&self.site)
                .expect("original Append loan")
                .0,
            OwnedArrayAppendAuthorityV1::Observed { receiver, .. } => receiver,
        }
    }
    pub(crate) fn candidate(&self) -> crate::mir::resolved_semantics::OwnedExprSiteV1 {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => {
                crate::mir::resolved_semantics::OwnedExprSiteV1::new(
                    self.site.owner(),
                    recipe
                        .original_append_v1(&self.site)
                        .expect("original Append loan")
                        .1
                        .clone(),
                )
            }
            OwnedArrayAppendAuthorityV1::Observed { candidate, .. } => candidate.clone(),
        }
    }
    pub(crate) fn null_candidate(&self) -> bool {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => recipe
                .original_append_v1(&self.site)
                .expect("original Append loan")
                .2,
            OwnedArrayAppendAuthorityV1::Observed { holder, .. } => holder.append_candidate_is_null_v1(&self.site) == Some(true),
        }
    }
    pub(crate) fn prior_homes(&self) -> Result<&[LiveHomeV1], String> {
        match &self.authority {
            OwnedArrayAppendAuthorityV1::Typed(recipe) => recipe.append_prior_homes_v1(&self.site),
            OwnedArrayAppendAuthorityV1::Observed { prior_homes, .. } => Ok(prior_homes),
        }
    }
    pub(crate) fn check_candidate_v1(
        &self,
        row: &super::super::LexicalInstanceCallDispositionRowV1,
    ) -> Result<(), String> {
        match self.typed_recipe() {
            Some(recipe) => recipe.check_append_candidate_v1(&self.site, row),
            None => Err("owned-array/dynamic-carrier-has-no-lexical-candidate".into()),
        }
    }
}
impl OwnedArrayLifecycleSourceLoanV1<'_> {
    pub(crate) fn prepare_append_v1(
        &self,
        site: &crate::mir::resolved_semantics::OwnedExprSiteV1,
    ) -> Result<Option<OwnedArrayAppendSourceLoanV1>, String> {
        let mut found = None;
        for recipe in self.collector.owned_holders()? {
            if recipe.original_append_v1(site).is_none() {
                continue;
            }
            if found.is_some() {
                return Err("[freeze:contract][owned-array/append-source-duplicate]".into());
            }
            recipe.append_prior_homes_v1(site)?;
            found = Some(OwnedArrayAppendSourceLoanV1 {
                authority: OwnedArrayAppendAuthorityV1::Typed(Rc::clone(recipe)),
                site: site.clone(),
            });
        }
        let observed = self.ledger.named_append_array_observation_v1(site)?;
        if found.is_some() && observed.is_some() {
            return Err("[freeze:contract][owned-array/append-source-duplicate]".into());
        }
        if let Some(observation) = observed {
            let Observation::Append {
                source, call, candidate, availability, value_evaluation, index_evaluation, counted_support, prior_homes,
                covered_statements,
            } = observation else {
                return Err("[freeze:contract][owned-array/carrier-append-purpose]".into());
            };
            let receiver = source
                .append_receiver_v1(&call)
                .ok_or("[freeze:contract][owned-array/carrier-append-receiver-missing]")?;
            if &call != site
                || source.binding().owner() != site.owner()
                || source.append_candidate(&call).as_ref() != Some(&candidate)
                || source.write_row_v1(&call).and_then(|row| row.index()).is_some() != index_evaluation.is_some()
                || !(source.owns_plain_values_v1() && value_evaluation.is_some()
                    || source.owns_counted_arrays_v1() && source.child_literal_v1(call.site()).is_some()
                    || source.owns_counted_maps_v1() && matches!(&counted_support, Some(support)
                        if source.append_map_binding_v1(&call) == Some(support.binding())
                            && prior_homes.contains(support)))
            {
                return Err("[freeze:contract][owned-array/carrier-append-source-drift]".into());
            }
            availability
                .as_ref()
                .map_err(|_| "[freeze:contract][owned-array/carrier-append-unavailable]")?;
            found = Some(OwnedArrayAppendSourceLoanV1 {
                authority: OwnedArrayAppendAuthorityV1::Observed {
                    holder: source, receiver, candidate, value_evaluation, index_evaluation, counted_support, prior_homes,
                    covered_statements,
                },
                site: site.clone(),
            });
        }
        Ok(found)
    }
}
