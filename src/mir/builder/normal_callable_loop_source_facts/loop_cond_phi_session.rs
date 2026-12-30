//! Source associations retain early Header/After identities through completion.
//! Definitions, patch and rollback borrow the function owner's single PhiTxn.
use crate::mir::builder::emission::phi_lifecycle::PhiTxn;
use crate::mir::builder::MirBuilder;
use crate::mir::{BasicBlockId, ValueId};
use std::cell::RefCell;
use std::collections::{BTreeSet, BTreeMap};
use std::rc::Rc;
use crate::mir::builder::{BindingValueObservationV2, LocalSsaPhysicalRelationV1};
use crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2 as Product;
use crate::mir::resolved_semantics::BindingRefV1;
use crate::mir::resolved_semantics::home_new_prefix::{CurrentScalarProducerV1 as Producer,
    SourceLoopDynamicProducerV1 as DynamicProducer, SourceLoopTextProducerV1 as TextProducer,
    SourceLoopValueProducerV1 as ValueProducer};

/// Issued only from this session's canonical source-to-destination association.
/// Publication cannot substitute another binding, role or indexed Phi.
#[derive(Debug, Clone)]
pub(in crate::mir::builder) struct SourceLoopPointCapabilityV2<'session> {
    source: ValueProducer,
    relation: Rc<LocalSsaPhysicalRelationV1>,
    owner: PointOwnerV2<'session>,
    ownership: Option<ValueId>,
}
#[derive(Debug, Clone, Copy)]
enum PointOwnerV2<'a> { Session(&'a SourceLoopPhiSessionV1), Completed(&'a CompletedSourceLoopPhiPointsV2) }
impl SourceLoopPointCapabilityV2<'_> {
    pub(in crate::mir::builder) fn source(&self) -> &ValueProducer { &self.source }
    pub(in crate::mir::builder) fn relation(&self) -> &Rc<LocalSsaPhysicalRelationV1> { &self.relation }
    pub(in crate::mir::builder) fn ownership(&self) -> Option<ValueId> { self.ownership }
    pub(in crate::mir::builder) fn require_live_v2(&self) -> Result<(), String> {
        let session = match self.owner {
            PointOwnerV2::Session(session) => session,
            PointOwnerV2::Completed(completed) => return completed.require_after_association_v2(&self.source, &self.relation, self.ownership),
        };
        let state = session.state.borrow();
        if state.finished || !state.is_active() {
            return Err(freeze("checked-session-inactive"));
        }
        let binding = match &self.source {
            ValueProducer::Scalar(Producer::LoopHeader(basis)) => basis.binding(),
            ValueProducer::Text(TextProducer::Header(basis)) => basis.binding(),
            ValueProducer::Dynamic(DynamicProducer::Header(basis)) => basis.binding(),
            _ => return Err(freeze("checked-point-role")),
        };
        let row = state.checked.as_ref().and_then(|checked| checked.carriers.get(&binding))
            .ok_or_else(|| freeze("checked-point-binding"))?;
        if row.source != self.source || !Rc::ptr_eq(&row.header, &self.relation)
            || row.header_ownership != self.ownership {
            return Err(freeze("checked-point-association"));
        }
        Ok(())
    }
}
#[derive(Debug)]
struct CheckedCarrierV2 {
    entry: BindingValueObservationV2,
    entry_dependencies: Vec<(BasicBlockId, crate::mir::MirInstruction)>,
    source: ValueProducer,
    header: Rc<LocalSsaPhysicalRelationV1>,
    header_ownership: Option<ValueId>,
    after: Option<CheckedCarrierAfterV2>,
}
#[derive(Debug)]
struct CheckedCarrierAfterV2 {
    relation: Rc<LocalSsaPhysicalRelationV1>,
    ownership: Option<ValueId>,
}
#[derive(Debug)]
struct CheckedPointsV2 {
    product: Rc<Product>,
    carriers: BTreeMap<BindingRefV1, CheckedCarrierV2>,
}

/// Stack-local patch evidence borrows the SAME session. It owns no copy of the
/// source associations and must wait for whole-graph verification before commit.
#[derive(Debug)]
pub(in crate::mir) struct PreparedSourceLoopPhiCompletionV2<'session> {
    session: &'session SourceLoopPhiSessionV1,
    scope: (BasicBlockId, Option<BasicBlockId>),
    rows: crate::mir::builder::control_flow::plan::lowerer::LoopPhiInputRowsV2,
    phis: BTreeMap<BasicBlockId, Box<[crate::mir::MirInstruction]>>,
}
impl PreparedSourceLoopPhiCompletionV2<'_> {
    pub(in crate::mir) fn require_source_v2(&self, product: &Rc<Product>, header: BasicBlockId, after: Option<BasicBlockId>) -> Result<(), String> {
        if self.scope != (header, after) || self.session.state.borrow().checked.as_ref().is_none_or(|row| !Rc::ptr_eq(&row.product, product)) {
            return Err(freeze("prepared-source-association"));
        }
        Ok(())
    }
    pub(in crate::mir) fn phis(&self) -> &BTreeMap<BasicBlockId, Box<[crate::mir::MirInstruction]>> { &self.phis }
    pub(in crate::mir) fn commit(self, builder: &mut MirBuilder) -> Result<CompletedSourceLoopPhiPointsV2, String> {
        let result = (|| {
            let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("function-missing"))?;
            let blocks: Vec<_> = std::iter::once(self.scope.0).chain(self.scope.1).collect();
            if crate::mir::builder::control_flow::plan::lowerer::capture_exact_loop_phis_v2(
                function, &blocks, &self.rows,
            )? != self.phis {
                return Err(freeze("checked-finish-phi-drift"));
            }
            self.session.finish_scope()?;
            let points = self.session.state.borrow_mut().checked.take().ok_or_else(|| freeze("checked-points-missing"))?;
            Ok(CompletedSourceLoopPhiPointsV2 { points, scope: self.scope, phis: self.phis })
        })();
        result.map_err(|error| self.session.abort_error(builder, error))
    }
}

/// Moved out of the SAME session after exact incoming patch and Phi closure.
/// This is Phi completion only; parent Loop/cleanup acceptance remains required.
#[derive(Debug)]
pub(in crate::mir) struct CompletedSourceLoopPhiPointsV2 {
    points: CheckedPointsV2,
    scope: (BasicBlockId, Option<BasicBlockId>),
    phis: BTreeMap<BasicBlockId, Box<[crate::mir::MirInstruction]>>,
}
impl CompletedSourceLoopPhiPointsV2 {
    pub(in crate::mir) fn phis(&self) -> &BTreeMap<BasicBlockId, Box<[crate::mir::MirInstruction]>> { &self.phis }
    pub(in crate::mir) fn text_phi_v2(&self, binding: BindingRefV1, block: BasicBlockId)
        -> Result<&(BasicBlockId, crate::mir::MirInstruction), String> {
        let row = self.points.carriers.get(&binding).ok_or_else(|| freeze("completed-binding"))?;
        if !matches!(row.source, ValueProducer::Text(_)) { return Err(freeze("completed-role")); }
        let relation = if block == self.scope.0 { &row.header }
            else if Some(block) == self.scope.1 {
                &row.after.as_ref().ok_or_else(|| freeze("completed-role"))?.relation
            } else { return Err(freeze("completed-role")); };
        relation.require_completed_v1()?;
        let phi = relation.identity_phi_binding_v1()?;
        if phi.0 != block || self.phis.get(&block).is_none_or(|rows| !rows.contains(&phi.1)) {
            return Err(freeze("completed-association"));
        }
        Ok(phi)
    }
    pub(in crate::mir) fn completed_header_value_v2(
        &self, binding: BindingRefV1,
    ) -> Result<(ValueId, Option<ValueId>), String> {
        let row = self.points.carriers.get(&binding).ok_or_else(|| freeze("completed-binding"))?;
        row.header.require_completed_v1()?;
        let phi = row.header.identity_phi_binding_v1()?;
        if phi.0 != self.scope.0 || self.phis.get(&self.scope.0).is_none_or(|rows| !rows.contains(&phi.1)) {
            return Err(freeze("completed-association"));
        }
        Ok((row.header.values().0, row.header_ownership))
    }

    pub(in crate::mir::builder) fn after_point_v2(&self, binding: BindingRefV1)
        -> Result<SourceLoopPointCapabilityV2<'_>, String> {
        let row = self.points.carriers.get(&binding).ok_or_else(|| freeze("completed-binding"))?;
        let source = match &row.source {
            ValueProducer::Scalar(_) => ValueProducer::Scalar(Producer::LoopAfter { product: Rc::clone(&self.points.product), binding }),
            ValueProducer::Text(_) => ValueProducer::Text(TextProducer::After { product: Rc::clone(&self.points.product), binding }),
            ValueProducer::Dynamic(_) => ValueProducer::Dynamic(DynamicProducer::After { product: Rc::clone(&self.points.product), binding }),
        };
        let after = row.after.as_ref().ok_or_else(|| freeze("completed-after-missing"))?;
        let issued = SourceLoopPointCapabilityV2 { source,
            relation: Rc::clone(&after.relation), owner: PointOwnerV2::Completed(self),
            ownership: after.ownership };
        issued.require_live_v2()?;
        Ok(issued)
    }
    pub(in crate::mir) fn dynamic_carrier_after_v2(
        &self, binding: BindingRefV1,
    ) -> Result<(ValueId, ValueId), String> {
        let point = self.after_point_v2(binding)?;
        let flag = point.ownership.ok_or_else(|| freeze("completed-ownership"))?;
        if !matches!(point.source, ValueProducer::Dynamic(_))
            || self.scope.1.and_then(|block| self.phis.get(&block)).is_none_or(|rows|
                !rows.iter().any(|row| row.dst_value() == Some(flag)))
        {
            return Err(freeze("completed-ownership"));
        }
        Ok((point.relation.values().0, flag))
    }
    fn require_after_association_v2(&self, source: &ValueProducer, relation: &Rc<LocalSsaPhysicalRelationV1>,
        ownership: Option<ValueId>,
    ) -> Result<(), String> {
        let (product, binding) = match source {
            ValueProducer::Scalar(Producer::LoopAfter { product, binding })
            | ValueProducer::Text(TextProducer::After { product, binding })
            | ValueProducer::Dynamic(DynamicProducer::After { product, binding }) => {
                (product, *binding)
            }
            _ => return Err(freeze("completed-role")),
        };
        let row = self.points.carriers.get(&binding).ok_or_else(|| freeze("completed-binding"))?;
        let after = row.after.as_ref().ok_or_else(|| freeze("completed-after-missing"))?;
        relation.require_completed_v1()?;
        if !Rc::ptr_eq(product, &self.points.product) || !Rc::ptr_eq(relation, &after.relation)
            || after.ownership != ownership
            || std::mem::discriminant(source) != std::mem::discriminant(&row.source)
            || Some(relation.identity_phi_binding_v1()?.0) != self.scope.1 { return Err(freeze("completed-association")); }
        Ok(())
    }
}

#[derive(Debug, Default)]
struct State {
    scope: Option<(BasicBlockId, Option<BasicBlockId>)>,
    adopted: bool,
    finished: bool,
    shared: Option<crate::mir::builder::resolved_lowering::canonical_ssa::SharedFunctionControlV1>,
    checked: Option<CheckedPointsV2>,
    ownership_flags: Option<OwnershipConstantsV2>,
}

#[derive(Debug)]
struct OwnershipConstantsV2 {
    borrowed: Option<crate::mir::builder::CompletedConstV1>,
    owned: crate::mir::builder::CompletedConstV1,
}
impl State {
    fn is_active(&self) -> bool {
        self.shared.as_ref().is_some_and(|control| control.borrow().is_active())
    }

}
#[derive(Debug, Default)]
pub(in crate::mir::builder) struct SourceLoopPhiSessionV1 {
    state: RefCell<State>,
}
impl SourceLoopPhiSessionV1 {
    /// Verify every original Entry before allocation; this same physical owner
    /// then allocates and defines all Header/After points. No caller-supplied
    /// source/value pairing or destination list can enter the checked path.
    pub(in crate::mir::builder) fn prepare_checked(&self, builder: &mut MirBuilder, product: Rc<Product>,
        ledger: &crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState,
        header: BasicBlockId, after: Option<BasicBlockId>,
    ) -> Result<(), String> {
        if Some(header) == after || self.state.borrow().scope.is_some() { return Err(freeze("checked-scope-or-repeat")); }
        let claims = ledger.ordinary_new_claim_ledger().ok_or_else(|| freeze("checked-claims-missing"))?;
        let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
        let expected: BTreeSet<_> = product.source.source.bindings().bindings().filter_map(|(binding, role)|
            (role == crate::mir::builder::CallableLoopSourceBindingClassV1::Carrier).then_some(binding)).collect();
        if ledger.owner() != product.source.source.owner()
            || expected != product.source.headers.keys().copied().collect() {
            return Err(freeze("checked-source-carrier-census"));
        }
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("function-missing"))?;
        let mut entries = Vec::new();
        for (&binding, basis) in &product.source.headers {
            let (source, checked_product) = context.source_loop_header_point_v2(basis)?;
            if !Rc::ptr_eq(&checked_product, &product) {
                return Err(freeze("checked-source-product"));
            }
            let entry = ledger
                .observe_binding_value_v2(binding)
                .map_err(|error| error.to_string())?;
            ledger.source_loop_binding_name(
                binding,
                &builder.function_state.variable_ctx.variable_map,
            )?;
            let dependencies = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::validate_loop_binding_v2(
                binding, basis.entry_producer(), &entry, context, function)?;
            entries.push((binding, source, entry, dependencies));
        }
        let destinations: Vec<_> = entries.iter().map(|(_, source, _, _)| {
            let ty = match source {
                ValueProducer::Scalar(_) => crate::mir::MirType::Integer,
                ValueProducer::Text(_) => crate::mir::MirType::TextOperand,
                ValueProducer::Dynamic(_) => crate::mir::MirType::Unknown,
            };
            (builder.alloc_typed(ty.clone()), after.map(|_| builder.alloc_typed(ty)))
        }).collect();
        let ownership_destinations: Vec<_> = entries.iter().map(|(binding, _, _, _)| {
            product.source.rebinds_dynamic_carrier_v2(*binding).then(||
                (builder.alloc_typed(crate::mir::MirType::Bool),
                 after.map(|_| builder.alloc_typed(crate::mir::MirType::Bool))))
        }).collect();
        let ownership_flags = if ownership_destinations.iter().any(Option::is_some) {
            let has_borrowed_entry = entries.iter().zip(&ownership_destinations)
                .any(|((binding, _, _, _), flags)| flags.is_some()
                    && product.source.headers[binding].owned_dynamic_entry_home_v2().is_none())
                || product.source.incoming_rows().map_err(freeze)?.iter().any(|row| {
                    row.header_incoming().iter().chain(row.after_incoming()).any(|incoming| {
                        matches!(&incoming.producer, ValueProducer::Dynamic(DynamicProducer::After { product, binding })
                            if !product.source.rebinds_dynamic_carrier_v2(*binding))
                    })
                });
            let borrowed = has_borrowed_entry
                .then(|| crate::mir::builder::emission::constant::emit_bool_recorded(builder, false))
                .transpose()?;
            let owned = crate::mir::builder::emission::constant::emit_bool_recorded(builder, true)?;
            Some(OwnershipConstantsV2 { borrowed, owned })
        } else {
            None
        };
        let shared = builder.function_control_for_owner_v1(ledger.owner())?;
        {
            let mut state = self.state.borrow_mut();
            state.scope = Some((header, after));
            state.shared = Some(Rc::clone(&shared));
            state.ownership_flags = ownership_flags;
        }
        builder.ensure_block_exists(header)?;
        if let Some(after) = after {
            builder.ensure_block_exists(after)?;
        }
        for (block, tail) in std::iter::once((header, false)).chain(after.map(|block| (block, true))) {
            for (((binding, _, _, _), destinations), owned) in entries.iter().zip(&destinations).zip(&ownership_destinations) {
                shared.borrow_mut().reserve(
                    builder,
                    *binding,
                    block,
                    if tail { destinations.1.ok_or_else(|| freeze("checked-after-missing"))? } else { destinations.0 },
                )?;
                if let Some((head, after)) = owned {
                    shared.borrow_mut().reserve_planned_phi(
                        builder, block, if tail { after.ok_or_else(|| freeze("checked-after-missing"))? } else { *head },
                    )?;
                }
            }
        }
        let function = builder.function_state.current_function.as_ref().ok_or_else(|| freeze("function-missing"))?;
        let mut carriers = BTreeMap::new();
        for (((binding, source, entry, entry_dependencies), (head, tail)), ownership) in
            entries.into_iter().zip(destinations).zip(ownership_destinations) {
            let mut loan = |block, value| -> Result<_, String> {
                let relation = builder.function_state.local_ssa_correspondence.loan(function, value, value)
                    .ok_or_else(|| freeze("checked-phi-index"))?;
                let row = relation.identity_phi_binding_v1()?;
                if row.0 != block || row.1.dst_value() != Some(value) { return Err(freeze("checked-phi-destination")); }
                Ok(relation)
            };
            let after = after.zip(tail).map(|(block, dst)| Ok::<_, String>(CheckedCarrierAfterV2 {
                relation: loan(block, dst)?,
                ownership: ownership.and_then(|(_, flag)| flag),
            })).transpose()?;
            carriers.insert(binding, CheckedCarrierV2 { entry, entry_dependencies,
                source, header: loan(header, head)?, header_ownership: ownership.map(|(flag, _)| flag), after });

        }
        let mut state = self.state.borrow_mut();
        state.checked = Some(CheckedPointsV2 { product, carriers });
        // All checked destinations were defined above. This path has no legacy
        // CoreLoopPlan adoption or Step destinations to reconstruct.
        state.adopted = true;
        Ok(())
    }
    pub(super) fn header_point(&self, product: &Rc<Product>, binding: BindingRefV1)
        -> Result<SourceLoopPointCapabilityV2<'_>, String> {
        let state = self.state.borrow();
        if state.finished || !state.is_active() {
            return Err(freeze("checked-session-inactive"));
        }
        let checked = state
            .checked
            .as_ref()
            .ok_or_else(|| freeze("checked-points-missing"))?;
        if !Rc::ptr_eq(&checked.product, product) {
            return Err(freeze("checked-point-product"));
        }
        let row = checked
            .carriers
            .get(&binding)
            .ok_or_else(|| freeze("checked-point-binding"))?;
        Ok(SourceLoopPointCapabilityV2 {
            source: row.source.clone(),
            relation: Rc::clone(&row.header),
            owner: PointOwnerV2::Session(self),
            ownership: row.header_ownership,
        })
    }
    pub(in crate::mir::builder) fn ownership_constants_v2(&self) -> Vec<(BasicBlockId, crate::mir::MirInstruction)> {
        self.state.borrow().ownership_flags.iter()
            .flat_map(|flags| flags.borrowed.iter().chain(std::iter::once(&flags.owned)))
            .map(|flag| flag.original().clone())
            .collect()
    }

    pub(in crate::mir::builder) fn verify_ownership_constants_v2(
        &self, function: &crate::mir::MirFunction,
    ) -> Result<(), String> {
        let state = self.state.borrow();
        let Some(flags) = &state.ownership_flags else { return Ok(()); };
        let geometry = crate::mir::verification::geometry::FunctionVerificationGeometry::new(function);
        for (constant, polarity) in [(Some(&flags.owned), true), (flags.borrowed.as_ref(), false)] {
            if let Some(constant) = constant {
                let expected = crate::mir::MirInstruction::Const {
                    dst: constant.value(), value: crate::mir::ConstValue::Bool(polarity),
                };
                if !geometry.matches_exact_definition(constant.original().0, &expected, true) {
                    return Err(freeze("checked-ownership-constant"));
                }
            }
        }
        Ok(())
    }

    pub(in crate::mir::builder) fn checked_phi_edge_v2(
        &self, binding: BindingRefV1, block: BasicBlockId, predecessor: BasicBlockId,
        edge: &crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1,
        producer: &ValueProducer,
        observation: &BindingValueObservationV2,
    ) -> Result<(ValueId, Option<(ValueId, ValueId)>), String> {
        let state = self.state.borrow();
        let checked = state.checked.as_ref().ok_or_else(|| freeze("checked-point-binding"))?;
        let row = checked.carriers.get(&binding).ok_or_else(|| freeze("checked-point-binding"))?;
        let (header_block, after_block) = state.scope.ok_or_else(|| freeze("checked-finish-scope"))?;
        let (payload, ownership) = if block == header_block {
            (row.header.values().0, row.header_ownership)
        } else if Some(block) == after_block {
            let after = row.after.as_ref().ok_or_else(|| freeze("checked-after-missing"))?;
            (after.relation.values().0, after.ownership)
        } else {
            return Err(freeze("checked-finish-scope"));
        };
        let Some(destination) = ownership else { return Ok((payload, None)); };
        let head = row.header_ownership.ok_or_else(|| freeze("checked-point-association"))?;
        let flags = state.ownership_flags.as_ref().ok_or_else(|| freeze("checked-finish-entry"))?;
        use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1::LoopEntry;
        let current_basis = checked.product.source.headers.get(&binding)
            .ok_or_else(|| freeze("checked-point-binding"))?;
        let borrowed = || flags.borrowed.as_ref().map(|flag| flag.value())
            .ok_or_else(|| freeze("checked-finish-entry"));
        let value = match (edge, producer) {
            (_, ValueProducer::Dynamic(DynamicProducer::Header(basis)))
                if Rc::ptr_eq(basis, current_basis) => head,
            (_, ValueProducer::Dynamic(producer @ (DynamicProducer::Header(_)
                | DynamicProducer::After { .. } | DynamicProducer::BranchNormal(_)))) => {
                match observation.loan_dynamic_join_v1(producer)?.ownership() {
                    Some(value) => value,
                    None if matches!(edge, LoopEntry) && current_basis.owned_dynamic_entry_home_v2().is_some() =>
                        flags.owned.value(),
                    None => borrowed()?,
                }
            }
            (LoopEntry, _) if current_basis.owned_dynamic_entry_home_v2().is_some() =>
                flags.owned.value(),
            (LoopEntry, _) => borrowed()?,
            (_, ValueProducer::Dynamic(DynamicProducer::BindingRebind(frame)))
                if frame.target() == binding && frame.retains_dynamic_root_v2() => flags.owned.value(),
            _ => return Err(freeze("checked-point-association")),
        };
        let shared = state.shared.as_ref().ok_or_else(|| freeze("checked-control-missing"))?;
        shared.borrow_mut().define_planned_phi_edge(block, destination, predecessor, value)?;
        Ok((payload, Some((destination, value))))
    }

    /// Patch the SAME txn from exact source-edge verification, retaining its
    /// ownership until the whole-graph caller completes all fallible checks.
    pub(in crate::mir::builder) fn prepare_checked_completion_v2(&self, builder: &mut MirBuilder,
        inputs: crate::mir::builder::control_flow::plan::lowerer::VerifiedSourceLoopEdgesV2,
    ) -> Result<PreparedSourceLoopPhiCompletionV2<'_>, String> {
        let result = (|| {
            let state = self.state.borrow();
            if state.finished || !state.adopted || state.scope != Some(inputs.scope()) {
                return Err(freeze("checked-finish-scope"));
            }
            let points = state
                .checked
                .as_ref()
                .ok_or_else(|| freeze("checked-points-missing"))?;
            if !Rc::ptr_eq(&points.product, inputs.product()) {
                return Err(freeze("checked-finish-product"));
            }
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| freeze("function-missing"))?;
            let mut destinations = Vec::new();
            for (&binding, row) in &points.carriers {
                if inputs.entry(binding) != Some(&row.entry) {
                    return Err(freeze("checked-finish-entry"));
                }
                for relation in std::iter::once(&row.header)
                    .chain(row.after.as_ref().map(|after| &after.relation))
                {
                    relation.verify(function)?;
                    let (block, instruction) = relation.identity_phi_binding_v1()?;
                    let crate::mir::MirInstruction::Phi {
                        dst,
                        inputs: pending,
                        ..
                    } = instruction
                    else {
                        return Err(freeze("checked-finish-definition"));
                    };
                    if !pending.is_empty() {
                        return Err(freeze("checked-finish-already-patched"));
                    }
                    destinations.push((*block, *dst));
                }
                destinations.extend(row.header_ownership.map(|flag| (inputs.scope().0, flag)));
                destinations.extend(inputs.scope().1.zip(row.after.as_ref().and_then(|after| after.ownership)));
            }
            let shared = state
                .shared
                .clone()
                .ok_or_else(|| freeze("checked-control-missing"))?;
            drop(state);
            self.with_transaction(|txn| {
                let tokens: Vec<_> = txn
                    .pending_tokens_v1()
                    .filter(|(block, _)| *block == inputs.scope().0 || Some(*block) == inputs.scope().1)
                    .collect();
                if tokens.len() != destinations.len()
                    || destinations.iter().any(|(block, value)| {
                        tokens
                            .iter()
                            .filter(|(id, token)| id == block && token.dst() == *value)
                            .count()
                            != 1
                    })
                {
                    return Err(freeze("checked-finish-token-census"));
                }
                Ok(())
            })?;
            let blocks: Vec<_> = std::iter::once(inputs.scope().0).chain(inputs.scope().1).collect();
            shared.borrow_mut().complete_blocks(builder, &blocks, inputs.entry_block())?;
            let function = builder
                .function_state
                .current_function
                .as_ref()
                .ok_or_else(|| freeze("function-missing"))?;
            let scope = inputs.scope();
            let rows = inputs.into_phi_inputs(destinations)?;
            let phis =
                crate::mir::builder::control_flow::plan::lowerer::capture_exact_loop_phis_v2(
                    function, &blocks, &rows,
                )?;
            Ok(PreparedSourceLoopPhiCompletionV2 {
                session: self,
                scope,
                rows,
                phis,
            })
        })();
        result.map_err(|error| self.abort_error(builder, error))
    }

    /// Only linear patch operations borrow the txn; recursive source lowering
    /// never carries this RefMut across an expression or child callback.
    pub(in crate::mir::builder) fn with_transaction<R>(
        &self, action: impl FnOnce(&mut PhiTxn) -> Result<R, String>,
    ) -> Result<R, String> {
        let state = self.state.borrow();
        if !state.adopted || state.finished { return Err(freeze("transaction-not-adopted")); }
        let shared = state.shared.clone().ok_or_else(|| freeze("transaction-missing"))?;
        drop(state);
        let result = shared.borrow_mut().with_transaction(action);
        result
    }
    pub(in crate::mir::builder) fn require_patched(&self) -> Result<(), String> {
        let state = self.state.borrow();
        let (header, after) = state.scope.ok_or_else(|| freeze("transaction-missing"))?;
        drop(state);
        self.with_transaction(|txn| {
            if txn.pending_tokens_v1().any(|(block, _)| block == header || Some(block) == after) {
                return Err(freeze("pending-after-patch"));
            }
            Ok(())
        })
    }
    pub(in crate::mir::builder) fn finish_scope(&self) -> Result<(), String> {
        self.require_patched()?;
        self.state.borrow_mut().finished = true;
        Ok(())
    }
    /// All enclosing error boundaries call the same owner. Once a txn has
    /// aborted, preserve the returned primary+cleanup error without wrapping it.
    pub(in crate::mir::builder) fn abort_error(&self, builder: &mut MirBuilder, error: String) -> String {
        let shared = self.state.borrow().shared.clone();
        match shared {
            Some(shared) => shared.borrow_mut().abort(builder, error),
            None => error,
        }
    }
}
fn freeze(reason: &str) -> String { format!("[freeze:contract][source-loop-phi/{reason}]") }

#[cfg(test)]
impl SourceLoopPhiSessionV1 {
    pub(in crate::mir::builder) fn assert_checked_points_for_test(builder: &mut MirBuilder,
        ledger: &mut crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState,
        product: &Rc<Product>,
    ) {
        use crate::mir::resolved_semantics::home_new_prefix::SourceLoopValueProducerV1 as ValueProducer;
        let header = builder.next_block_id();
        let after = builder.next_block_id();
        let binding = *product.source.headers.keys().next().unwrap();
        let entry = ledger.value_for_exact_binding(ledger.owner(), binding).unwrap();
        let entry_block = builder.function_state.current_block.unwrap();
        let original = builder.function_state.current_function.as_ref().unwrap().blocks[&entry_block].instructions.clone();
        let rows = &mut builder.function_state.current_function.as_mut().unwrap().blocks.get_mut(&entry_block).unwrap().instructions;
        let row = rows.iter_mut().find(|row| row.dst_value() == Some(entry)).unwrap();
        let crate::mir::MirInstruction::Const { value: crate::mir::ConstValue::Integer(value), .. } = row else { panic!("literal Entry"); };
        *value += 1;
        let rejected = Self::default();
        assert!(rejected.prepare_checked(builder, Rc::clone(product), ledger, header, Some(after)).unwrap_err().contains("scalar-literal-producer"));
        assert!(rejected.state.borrow().scope.is_none(), "all Entry checks precede Phi allocation/definition");
        builder.function_state.current_function.as_mut().unwrap().blocks.get_mut(&entry_block).unwrap().instructions = original;
        let session = Self::default();
        session.prepare_checked(builder, Rc::clone(product), ledger, header, Some(after)).unwrap();
        assert!(session.prepare_checked(builder, Rc::clone(product), ledger, header, Some(after)).is_err());
        let issued = session.header_point(product, binding).unwrap();
        issued.require_live_v2().unwrap();
        assert_eq!(issued.relation().identity_phi_binding_v1().unwrap().0, header);
        let state = session.state.borrow();
        let checked = state.checked.as_ref().unwrap();
        let row = &checked.carriers[&binding];
        assert_eq!(row.entry.binding_value().1, entry);
        assert!(!row.entry_dependencies.is_empty());
        assert_eq!(row.after.as_ref().unwrap().relation.identity_phi_binding_v1().unwrap().0, after);
        let mut swapped = issued.clone();
        swapped.relation = Rc::clone(&row.after.as_ref().unwrap().relation);
        assert!(swapped.require_live_v2().is_err(), "Header cannot borrow After's real Phi");
        swapped = issued.clone();
        swapped.source = ValueProducer::Scalar(Producer::LoopAfter { product: Rc::clone(product), binding });
        assert!(swapped.require_live_v2().is_err(), "a pending session cannot issue After");
        drop(state);
        for (other, role) in product.source.source.bindings().bindings() {
            if role != crate::mir::builder::CallableLoopSourceBindingClassV1::Carrier {
                assert!(session.header_point(product, other).is_err(), "readonly/iteration locals cannot become carriers");
            }
        }
        ledger.publish_source_loop_point_v2(builder, &issued).unwrap();
        let observed = ledger.observe_binding_value_v2(binding).unwrap();
        let ValueProducer::Scalar(source) = issued.source() else { panic!("integer fixture has scalar point"); };
        assert!(Rc::ptr_eq(observed.loan_scalar_join_v1(source).unwrap().relation(), issued.relation()));
        let error = session.abort_error(builder, "expected source session abort".into());
        assert!(error.contains("expected source session abort"));
        assert!(issued.require_live_v2().is_err());
        assert!(issued.relation().identity_phi_binding_v1().is_err());
        assert!(ledger.publish_source_loop_point_v2(builder, &issued).is_err(), "aborted capability cannot publish");

        let owned = crate::mir::builder::emission::constant::emit_bool_recorded(builder, true).unwrap();
        let (block, original) = owned.original().clone();
        let session = Self::default();
        session.state.borrow_mut().ownership_flags = Some(OwnershipConstantsV2 { owned, borrowed: None });
        let function = builder.function_state.current_function.as_mut().unwrap();
        session.verify_ownership_constants_v2(function).unwrap();
        let row = function.blocks.get_mut(&block).unwrap().instructions.iter_mut()
            .find(|row| **row == original).unwrap();
        let crate::mir::MirInstruction::Const { value, .. } = row else { unreachable!() };
        *value = crate::mir::ConstValue::Bool(false);
        let error = session.verify_ownership_constants_v2(function).unwrap_err();
        assert!(error.contains("checked-ownership-constant"), "{error}");
    }
}
