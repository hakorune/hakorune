//! Source value publication and branch/Loop projection transactions.
//!
//! Carrier header/final phis emit physical `ValueId`s that must reach the
//! binding-store `values` projection — the sole authority `read_variable`
//! resolves through.  These methods own that publication edge plus the
//! snapshot/restore pair speculative branch lanes use to keep the
//! projection transactional with name-map state.

use super::*;
use crate::mir::BasicBlockId;

impl CallableSemanticLoweringState {
    /// Publish the source point only after its actual indexed Phi definition.
    /// This adds provenance to the same value slot; ordinary publication still
    /// invalidates it and there is no second value/loop registry.
    pub(in crate::mir::builder) fn publish_source_loop_point_v2(
        &mut self, builder: &mut crate::mir::builder::MirBuilder,
        issued: &crate::mir::builder::normal_callable_loop_source_facts::SourceLoopPointCapabilityV2<'_>,
    ) -> Result<(), String> {
        issued.require_live_v2()?;
        let source = issued.source().clone();
        let relation = Rc::clone(issued.relation());
        let value = relation.values().0;
        let claims = self.ordinary_new_claim_ledger().ok_or_else(|| freeze("loop-point-claims-missing"))?;
        let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
        match &source {
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Scalar(source) => {
                context.source_loop_point_product_v2(source)?;
            }
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Text(source) => {
                context.source_loop_text_point_product_v2(source)?;
            }
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Dynamic(source) => {
                context.source_loop_dynamic_point_product_v2(source)?;
            }
        }
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("loop-point-function-missing"))?;
        match source {
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Scalar(source) => {
                let point = super::materialized_values::ScalarJoinPointValueV1::new(source, relation, function)?;
                self.publish_source_final_value(point.binding(), value)?;
                self.values.attach_scalar_join_v1(point)
            }
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Text(source) => {
                let point = super::materialized_values::TextJoinPointValueV1::new(source, relation, function)?;
                self.publish_source_final_value(point.binding(), value)?;
                self.values.attach_text_join_v1(point)
            }
            crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1::Dynamic(source) => {
                let ownership = issued.ownership().map(|flag| {
                    builder.function_state.local_ssa_correspondence.loan(function, flag, flag)
                        .ok_or_else(|| freeze("loop-point-ownership-phi"))
                }).transpose()?;
                let point = super::materialized_values::DynamicJoinPointValueV1::new(
                    source, relation, ownership.as_deref(), function,
                )?;
                self.publish_source_final_value(point.binding(), value)?;
                self.values.attach_dynamic_join_v1(point)
            }
        }
    }
    /// Names locate an already selected source binding in the emission cache.
    /// They never classify a binding as a carrier or recover its identity.
    pub(in crate::mir::builder) fn source_loop_binding_name<'a>(
        &'a self,
        binding: BindingRefV1,
        physical: &BTreeMap<String, ValueId>,
    ) -> Result<&'a str, String> {
        let value = self.value_for_exact_binding(self.owner, binding)
            .map_err(|error| error.to_string())?;
        let name = self.binding_names.get(&binding)
            .ok_or_else(|| freeze("loop-carrier-binding-name-missing"))?;
        if physical.get(name.as_ref()) != Some(&value) {
            return Err(freeze("loop-carrier-binding-value-drift"));
        }
        Ok(name)
    }

    pub(in crate::mir::builder) fn publish_source_final_value(
        &mut self,
        binding: BindingRefV1,
        value: ValueId,
    ) -> Result<(), String> {
        if binding.owner() != self.owner {
            return Err(freeze("loop-final-binding-owner-mismatch"));
        }
        let previous = self
            .values
            .get(&binding)
            .copied()
            .ok_or_else(|| freeze("loop-final-binding-before-materialization"))?;
        self.dynamic_origins
            .invalidate_rebind(binding, previous)
            .map_err(|error| error.to_string())?;
        self.values.insert(binding, value);
        Ok(())
    }


    /// Captures the `values` projection for a speculative branch lane.
    ///
    /// Source-bound `if` lowering produces branch bodies before the
    /// condition and rolls name-map state back between them; the ledger's
    /// `values` projection must follow the same transaction or the
    /// condition would read branch-produced rebinds.  The snapshot covers
    /// `values` only: consumption receipts and `active_origins` are facts
    /// about already-emitted values and stay monotone.
    pub(in crate::mir::builder) fn source_values_snapshot(
        &self,
    ) -> crate::mir::builder::normal_callable_semantic_lowering_state::MaterializedValuesV1 {
        self.values.clone()
    }

    /// Restores the `values` projection captured by `source_values_snapshot`.
    pub(in crate::mir::builder) fn restore_source_values(
        &mut self,
        snapshot: crate::mir::builder::normal_callable_semantic_lowering_state::MaterializedValuesV1,
    ) {
        self.values = snapshot;
    }
    pub(in crate::mir::builder) fn take_source_values(&mut self) -> MaterializedValuesV1 {
        std::mem::take(&mut self.values)
    }

    pub(in crate::mir::builder) fn project_if_normal_value_v1(
        &mut self,
        binding: BindingRefV1,
        expected: ValueId,
        value: ValueId,
    ) -> Result<(), String> {
        if binding.owner() != self.owner || self.values.get(&binding) != Some(&expected) {
            return Err("If source binding changed before Normal projection".into());
        }
        self.values.insert(binding, value);
        Ok(())
    }
    pub(in crate::mir::builder) fn attach_branch_scalar_phi_v1(&mut self,
        observed: Rc<crate::mir::normal_callable_semantic_package::BranchScalarPhiObservationV1>,
    ) -> Result<(), String> {
        self.values.attach_scalar_join_v1(super::materialized_values::ScalarJoinPointValueV1::from_branch_v1(observed))
    }
    pub(in crate::mir::builder) fn attach_branch_read_phi_v1(&mut self,
        observed: Rc<crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1>,
    ) -> Result<(), String> { self.values.attach_branch_read_v1(observed) }
    pub(in crate::mir::builder) fn attach_branch_text_phi_v1(&mut self,
        observed: Rc<crate::mir::normal_callable_semantic_package::BranchTextPhiObservationV1>,
    ) -> Result<(), String> {
        self.values.attach_branch_text_v1(observed)
    }
    pub(in crate::mir::builder) fn attach_branch_dynamic_phi_v1(&mut self,
        observed: Rc<crate::mir::normal_callable_semantic_package::BranchDynamicPhiObservationV1>,
    ) -> Result<(), String> {
        self.values.attach_dynamic_join_v1(super::materialized_values::DynamicJoinPointValueV1::from_branch_v1(observed))
    }

    /// Names locate only pre-If source slots whose exact cached value agrees.
    /// Historical unmatched bindings cannot be rediscovered from the merge map.
    pub(in crate::mir::builder) fn visible_branch_slots_v1(&self,
        physical: &BTreeMap<String, ValueId>,
        visibility: Option<&[(BindingRefV1, String)]>,
    ) -> Result<Vec<(BindingRefV1, String)>, String> {
        let mut names = BTreeSet::new();
        let mut rows = Vec::new();
        if let Some(declarations) = visibility {
            for (binding, name) in declarations {
                let Some(value) = self.values.get(binding) else { continue; };
                if !names.insert(name.as_str()) { continue; }
                if physical.get(name) != Some(value) {
                    return Err(freeze("loop-carrier-binding-value-drift"));
                }
                rows.push((*binding, name.clone()));
            }
        } else {
            for (binding, name) in &self.binding_names {
                let Some(value) = self.values.get(binding) else { continue; };
                if physical.get(name.as_ref()) != Some(value) { continue; }
                if !names.insert(name.as_ref()) { return Err("If source value slot is ambiguous".into()); }
                rows.push((*binding, name.to_string()));
            }
        }
        rows.sort_unstable_by_key(|(binding, _)| *binding);
        Ok(rows)
    }

    pub(in crate::mir::builder) fn end_if_scope_bindings_v1(&mut self, bindings: &[BindingRefV1]) {
        for binding in bindings {
            self.values.remove(binding);
        }
    }

    /// Restore the source slot projection at the same physical If merge.
    /// A physical join does not itself grant scalar/source provenance.
    pub(in crate::mir::builder) fn restore_branch_normal_values_v1<const ARMS: usize>(
        &mut self, baseline: MaterializedValuesV1,
        arms: [MaterializedValuesV1; ARMS], exits: [Option<BasicBlockId>; ARMS],
        slots: &[(BindingRefV1, String)],
        joined: &crate::mir::builder::ssa::binding::branch::BranchBindingProjectionV1,
    ) -> Result<(), String> {
        let normal = exits.iter().zip(arms.iter()).filter_map(|(exit, arm)| exit.map(|block| (block, arm)));
        let mut survivors = normal.clone();
        let Some((_, first)) = survivors.next() else {
            self.values = baseline;
            return Ok(());
        };
        for (binding, _) in slots {
            if !joined.source_values.contains_key(binding) {
                return Err("If merged physical slot missing".into());
            }
        }
        if survivors.next().is_none() {
            if joined.source_values.iter().any(|(binding, value)| first.get(binding) != Some(value)) {
                return Err("If surviving source value differs".into());
            }
            self.values = first.clone();
            return Ok(());
        }

        self.values = baseline;
        for (&binding, &value) in &joined.source_values {
            let phi = joined.emitted_phis.iter().find(|phi| phi.source_binding() == Some(binding));
            let provenance = MaterializedValuesV1::common_normal_provenance(&binding, normal.clone(), value, phi)?;
            if self.values.get(&binding) != Some(&value) {
                let unchanged = self.values.provenance(&binding).zip(provenance.as_ref())
                    .is_some_and(|(before, after)| before.same_producer_v1(after));
                if unchanged {
                    self.values.insert(binding, value);
                } else {
                    self.publish_source_final_value(binding, value)?;
                }
            }
            self.values.attach_provenance(binding, provenance);
        }
        Ok(())
    }
}
