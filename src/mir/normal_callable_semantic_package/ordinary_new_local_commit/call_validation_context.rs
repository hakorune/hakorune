//! Borrow the current sole owner of original Call packets after affine moves.
//! This context owns no source facts, packet registry or completion seal.
use super::*;
use crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2;
use crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    CurrentScalarProducerV1, LoopHeaderValueBasisV1, SourceLoopDynamicProducerV1,
    SourceLoopTextProducerV1, SourceLoopValueProducerV1,
};

#[derive(Clone, Copy)]
pub(crate) enum CallValidationContextV1<'a> {
    Lowering(&'a OrdinaryNewClaimLedgerV1),
    Finalized(&'a FinalizedRootSourceHandoffV1),
}
impl<'a> CallValidationContextV1<'a> {
    pub(in crate::mir) fn finalized_source(self) -> Option<&'a FinalizedRootSourceHandoffV1> {
        match self {
            Self::Finalized(source) => Some(source),
            _ => None,
        }
    }
    pub(in crate::mir) fn is_finalized(self) -> bool {
        self.finalized_source().is_some()
    }

    /// Source preflight only: no physical execution or completion permission.
    pub(in crate::mir) fn validate_source_loop_bool_frame_v2(
        self,
        product: &std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        statement: &SourceStmtSiteV1,
        frame: &std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1,
        >,
    ) -> Result<(), String> {
        use crate::mir::resolved_semantics::SourcePathSegmentV1;
        use crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1 as Root;
        let source = frame.source();
        let loop_site = product.source.source.site();
        let owner = product.source.source.owner();
        let purpose_matches = if statement == loop_site {
            matches!(source.root(), Root::LoopCondition { .. }) && Rc::ptr_eq(frame, &product.source.condition)
        } else {
            matches!(source.root(), Root::IfCondition { .. })
                && SourcePathSegmentV1::nearest_enclosing_loop(statement.node().segments())
                    == Some(loop_site.node().segments())
                && self.ledger().bool_condition_frame_v1(owner, statement)?
                    .is_some_and(|original| Rc::ptr_eq(&original, frame))
        };
        if source.owner() != owner || source.root().statement() != statement || !purpose_matches {
            return Err(freeze("bool-condition/loop-source-purpose"));
        }
        self.require_original_source_loop_v2(product)
    }
    /// The same Loop remains in its existing affine group tree. A child may
    /// retain the immutable product, never an Rc back to its physical parent.
    pub(super) fn require_original_source_loop_v2(
        self,
        product: &std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
    ) -> Result<(), String> {
        self.require_source_loop_parent_v2(product, false)
    }
    // Header publication can precede completion. The original affine parent
    // must already be complete for After reads and for finalized users.
    fn source_loop_header_product(
        self,
        basis: &Rc<LoopHeaderValueBasisV1>,
        accepts: impl Fn(&SourceLoopValueProducerV1) -> bool,
        drift: &str,
    ) -> Result<Rc<VerifiedSourceLoopRecipeProductV2>, String> {
        let product = self.ledger()
            .retained_source_loop_recipe_v2(basis.binding().owner(), basis.source().site())?
            .ok_or_else(|| freeze("source-loop/header-product-missing"))?;
        if !Rc::ptr_eq(&product.source.source, basis.source())
            || product.source.headers.get(&basis.binding()).is_none_or(|original|
                !Rc::ptr_eq(original, basis))
            || !accepts(basis.entry_producer())
        {
            return Err(freeze(drift));
        }
        self.require_source_loop_parent_v2(product, self.is_finalized())?;
        Ok(Rc::clone(product))
    }

    fn source_loop_after_product(
        self,
        product: &Rc<VerifiedSourceLoopRecipeProductV2>,
        binding: BindingRefV1,
        accepts: Option<fn(&SourceLoopValueProducerV1) -> bool>,
        drift: &str,
        late_kind_drift: Option<&str>,
    ) -> Result<Rc<VerifiedSourceLoopRecipeProductV2>, String> {
        let original = self.ledger()
            .retained_source_loop_recipe_v2(binding.owner(), product.source.source.site())?
            .ok_or_else(|| freeze("source-loop/after-product-missing"))?;
        let kind_drift = || accepts.is_some_and(|accepts| product.source.headers.get(&binding)
            .is_none_or(|basis| !accepts(basis.entry_producer())));
        if !Rc::ptr_eq(original, product)
            || late_kind_drift.is_none() && kind_drift()
            || product.source.incoming.as_ref()
                .map_err(|_| freeze("source-loop/after-incoming"))?
                .iter().filter(|row| row.basis.binding() == binding).count() != 1
        {
            return Err(freeze(drift));
        }
        if let Some(tag) = late_kind_drift {
            if kind_drift() {
                return Err(freeze(tag));
            }
        }
        self.require_source_loop_parent_v2(product, true)?;
        if self.ledger().loop_cond_after_roles.borrow()
            .get(&(binding.owner(), product.source.source.site().clone()))
            .and_then(|role| role.after()).is_none()
        {
            return Err(freeze("source-loop/after-missing"));
        }
        Ok(Rc::clone(product))
    }

    pub(in crate::mir) fn source_loop_point_product_v2(
        self,
        source: &CurrentScalarProducerV1,
    ) -> Result<Rc<VerifiedSourceLoopRecipeProductV2>, String> {
        match source {
            CurrentScalarProducerV1::LoopHeader(basis) =>
                self.source_loop_header_product(basis, |_| true, "source-loop/header-basis-drift"),
            CurrentScalarProducerV1::LoopAfter { product, binding } =>
                self.source_loop_after_product(product, *binding, None, "source-loop/after-source-drift", None),
            _ => Err(freeze("source-loop/point-purpose")),
        }
    }

    pub(in crate::mir) fn source_loop_text_point_product_v2(
        self,
        source: &SourceLoopTextProducerV1,
    ) -> Result<Rc<VerifiedSourceLoopRecipeProductV2>, String> {
        let text = |producer: &SourceLoopValueProducerV1| matches!(producer, SourceLoopValueProducerV1::Text(_));
        match source {
            SourceLoopTextProducerV1::Header(basis) =>
                self.source_loop_header_product(basis, text, "source-loop/header-basis-drift"),
            SourceLoopTextProducerV1::After { product, binding } =>
                self.source_loop_after_product(product, *binding, Some(text), "source-loop/after-source-drift",
                    Some("source-loop/text-point-binding")),
            _ => Err(freeze("source-loop/point-purpose")),
        }
    }

    pub(in crate::mir) fn source_loop_dynamic_point_product_v2(
        self,
        source: &SourceLoopDynamicProducerV1,
    ) -> Result<Rc<VerifiedSourceLoopRecipeProductV2>, String> {
        let dynamic = |producer: &SourceLoopValueProducerV1| matches!(producer, SourceLoopValueProducerV1::Dynamic(_));
        match source {
            SourceLoopDynamicProducerV1::Header(basis) =>
                self.source_loop_header_product(basis, dynamic, "source-loop/dynamic-header-basis-drift"),
            SourceLoopDynamicProducerV1::After { product, binding } =>
                self.source_loop_after_product(product, *binding, Some(dynamic), "source-loop/dynamic-after-source-drift", None),
            _ => Err(freeze("source-loop/dynamic-point-purpose")),
        }
    }

    fn with_original_prefix_packet<T, R>(
        self,
        owner: FunctionOwnerIdV1,
        pick: impl Fn(&RootLifecyclePrefixBindingGroupV1) -> Option<&T>,
        validate: impl Fn(&RootLifecyclePrefixBindingGroupV1, &T) -> Result<(), String>,
        duplicate: &str,
        missing: &str,
        check: impl FnOnce(&T) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_local_call_group_tree_v2(owner, |groups| {
            let mut found = None;
            for (group, packet) in groups.iter().filter_map(|group| pick(group).map(|packet| (group, packet))) {
                if found.replace(packet).is_some() {
                    return Err(freeze(duplicate));
                }
                validate(group, packet)?;
            }
            check(found.ok_or_else(|| freeze(missing))?)
        })
    }

    /// Borrow the same source-owned write after the packet pool's affine move.
    /// Membership is safe during read take; full RHS validation is a later phase.
    pub(in crate::mir::normal_callable_semantic_package) fn with_original_field_write_v1<R>(
        self,
        frame: &std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedFieldWriteFrameV1,
        >,
        check: impl FnOnce(&EmittedBorrowedFieldWriteV1) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_original_prefix_packet(
            frame.source().owner(),
            |group| group.borrowed_field_write().filter(|packet| Rc::ptr_eq(packet.source().frame(), frame)),
            |group, packet| {
                if group.site() != &packet.source().value_site() {
                    return Err(freeze("field-write/packet-membership"));
                }
                if self.is_finalized() {
                    group.require_sealed_condition_v1()?;
                }
                Ok(())
            },
            "field-write/packet-membership",
            "field-write/original-packet-missing",
            check,
        )
    }
    pub(in crate::mir) fn with_original_rebind_v1<R>(
        self,
        frame: &std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1,
        >,
        check: impl FnOnce(
            &ExpressionEmissionV1<BindingRebindExpressionContractV1>,
        ) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_original_prefix_packet(
            frame.source().owner(),
            |group| group.rebind().filter(|packet| Rc::ptr_eq(packet.frame(), frame)),
            |_, _| Ok(()),
            "rebind-expression/packet-duplicate",
            "rebind-expression/packet-missing",
            check,
        )
    }
    pub(in crate::mir) fn with_original_initializer_v1<R>(
        self,
        frame: &std::rc::Rc<
            crate::mir::resolved_semantics::home_new_prefix::CheckedInitializerExpressionFrameV1,
        >,
        check: impl FnOnce(&ExpressionEmissionV1<InitializerExpressionContractV1>) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_original_prefix_packet(
            frame.source().owner(),
            |group| group.initializer().filter(|packet| Rc::ptr_eq(packet.frame(), frame)),
            |_, _| Ok(()),
            "initializer-expression/packet-duplicate",
            "initializer-expression/packet-missing",
            check,
        )
    }
    /// Resolve a Text acquisition through its original source purpose. This
    /// borrows the existing packet and lexical loan; it issues no new Home.
    pub(in crate::mir) fn with_text_residence_v1<R>(
        self,
        acquisition: &crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1,
        read: &crate::mir::builder::ExactLexicalReadV1,
        check: impl FnOnce(ValueId, &(BasicBlockId, MirInstruction)) -> Result<R, String>,
    ) -> Result<R, String> {
        if let Some(frame) = acquisition.initializer_origin_v1() {
            return self.with_original_initializer_v1(frame, |packet| {
                let home = self.text_home_for_acquisition_v1(acquisition)?;
                let value = read
                    .binding_observation_v2()
                    .loan_root_initializer_v1(acquisition.binding())?;
                if value != packet.value() || home.local_value() != value {
                    return Err(freeze("expression/residence-original-pair"));
                }
                check(value, packet.root_acquisition_binding_v1()?)
            });
        }
        let frame = acquisition
            .rebind_origin_v1()
            .ok_or_else(|| freeze("expression/residence-origin"))?;
        self.with_original_rebind_v1(frame, |packet| {
            let home = self.text_home_for_acquisition_v1(acquisition)?;
            let value = read.loan_checked_rebind_v1(frame)?.0;
            if value != packet.value() || home.local_value() != value {
                return Err(freeze("expression/residence-original-pair"));
            }
            check(value, packet.root_acquisition_binding_v1()?)
        })
    }
    /// Resolve an existing Text residence from the current immutable binding
    /// observation. This is used by Loop Entry verification where there is no
    /// additional lexical read site to consume.
    pub(in crate::mir) fn with_text_residence_binding_v1<R>(
        self,
        acquisition: &crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1,
        read: &crate::mir::builder::BindingValueObservationV2,
        check: impl FnOnce(ValueId, &(BasicBlockId, MirInstruction)) -> Result<R, String>,
    ) -> Result<R, String> {
        let binding = acquisition.binding();
        if read.binding_value().0 != binding || !acquisition.is_text_residence() {
            return Err(freeze("expression/residence-binding"));
        }
        let home = self.text_home_for_acquisition_v1(acquisition)?;
        let value = if acquisition.initializer_origin_v1().is_some() {
            read.loan_local_initializer_v1(binding)?.0
        } else if let Some(frame) = acquisition.rebind_origin_v1() {
            read.loan_checked_rebind_v1(frame)?.0
        } else {
            return Err(freeze("expression/residence-origin"));
        };
        if value != read.binding_value().1 || home.local_value() != value {
            return Err(freeze("expression/residence-original-pair"));
        }
        check(value, home.root_acquisition_binding_v1()?)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn text_home_for_acquisition_v1(
        self,
        acquisition: &crate::mir::resolved_semantics::home_new_prefix::TextResidenceAcquisitionV1,
    ) -> Result<TextResidencePacketV1, String> {
        let rows = self.ledger().local_commits.borrow();
        let home =
            crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Text(acquisition.clone());
        installed_source_home(&rows, &home)
            .map_err(|_| freeze("expression/residence-published-home"))?;
        let source = acquisition.source();
        let site = OwnedExprSiteV1::new(source.owner(), source.nodes()[0].site().clone());
        self.ledger().published_text_residence_v1(&site, self)
    }

    /// The parent ledger stays inside the package: the publish side may build a
    /// `Finalized` context, but only asks its questions and `require_ledger`.
    pub(in crate::mir::normal_callable_semantic_package) fn ledger(self) -> &'a OrdinaryNewClaimLedgerV1 {
        match self {
            Self::Lowering(ledger) => ledger,
            Self::Finalized(source) => &source.ledger,
        }
    }
    pub(in crate::mir) fn require_ledger(
        self,
        ledger: &OrdinaryNewClaimLedgerV1,
    ) -> Result<(), String> {
        if !std::ptr::eq(self.ledger(), ledger) {
            return Err(freeze("call-validation/foreign-ledger"));
        }
        Ok(())
    }
    /// Source membership follows the exact affine slot state, without retrying pools.
    pub(in crate::mir::normal_callable_semantic_package) fn with_current_instance_source_v1<R>(
        self,
        site: &OwnedExprSiteV1,
        check: impl FnOnce(
            &crate::mir::normal_callable_semantic_package::LexicalInstanceCallSourceTargetV1,
        ) -> Result<R, String>,
    ) -> Result<R, String> {
        use super::super::lexical_instance_call::LexicalInstanceCallDispositionSlotV1 as Slot;
        let rows = self.ledger().lexical_instance_calls.slots();
        match rows.get(site) {
            Some(Slot::SourcePending(source)) => check(source),
            Some(Slot::Ready(row)) => check(row.source_target()),
            Some(Slot::Taken) => {
                drop(rows);
                self.with_taken_original_row_v1(site, |row| check(row.source_target()))
            }
            None => Err(freeze("call-validation/original-instance-source-missing")),
        }
    }
    /// Borrow groups from their current affine owner; never retry another pool.
    pub(super) fn with_local_call_groups_v1<R>(
        self,
        owner: FunctionOwnerIdV1,
        read: impl FnOnce(&[RootLifecyclePrefixBindingGroupV1]) -> Result<R, String>,
    ) -> Result<R, String> {
        let roots = match self {
            Self::Lowering(ledger) => ledger
                .root_local_call_bindings
                .borrow()
                .get(&owner)
                .cloned()
                .unwrap_or_default(),
            Self::Finalized(source) => source.local_calls.get(&owner).cloned().unwrap_or_default(),
        };
        read(&roots)
    }

    /// Borrow each source group once, including nested Loop groups.
    pub(super) fn with_local_call_group_tree_v2<R>(
        self,
        owner: FunctionOwnerIdV1,
        read: impl FnOnce(&[RootLifecyclePrefixBindingGroupV1]) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_local_call_groups_v1(owner, |roots| {
            let groups = RootLifecyclePrefixBindingGroupV1::snapshot_tree_v2(roots);
            if self.is_finalized() {
                for group in &groups {
                    if group.source_loop_rc().is_some() {
                        group.require_sealed_condition_v1()?;
                    }
                }
            }
            read(&groups)
        })
    }

    pub(super) fn validate_local_call_group_tree_v2(
        self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: &physical_boundary::FinishedBindings,
    ) -> Result<(), String> {
        self.with_local_call_group_tree_v2(owner, |groups| {
            groups.iter().try_for_each(|group| group.validate_group_v2(self, function, Some(projection), false))
        })
    }

    /// Exit bindings move to the finalized root handoff exactly once.
    pub(super) fn visit_exit_bindings_v1(
        self,
        owner: FunctionOwnerIdV1,
        mut visit: impl FnMut(&[(BasicBlockId, MirInstruction)]),
    ) -> Result<(), String> {
        for ((exit_owner, site), progress) in self.ledger().root_exits.borrow().iter() {
            if *exit_owner != owner {
                continue;
            }
            match progress {
                RootHomeExitProgress::Emitted {
                    bindings, order, ..
                } => {
                    visit(bindings);
                    if let Some(frame) = &order.original_frame {
                        visit(std::slice::from_ref(frame));
                    }
                    // The return expression's own Fault chain also discharges live Homes.
                    visit(&order.return_value_bindings_v1(self)?);
                }
                RootHomeExitProgress::Finalized(_) => {
                    if let Some(source) = self.finalized_source() {
                        let exit = site
                            .explicit_site()
                            .ok_or_else(|| freeze("call-validation/finalized-exit-site"))?;
                        if source.owner != owner {
                            return Err(freeze("call-validation/finalized-exit-owner"));
                        }
                        let (_, bindings) = source
                            .call_entries
                            .get(exit)
                            .ok_or_else(|| freeze("call-validation/finalized-exit-missing"))?;
                        visit(bindings);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(in crate::mir) fn with_taken_original_row_v1<R>(
        self,
        site: &OwnedExprSiteV1,
        check: impl FnOnce(&LexicalInstanceCallDispositionRowV1) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_taken_packet_v1(site, |packet| check(packet.original_row()?))
    }

    pub(in crate::mir) fn declared_receiver_read_v1(
        self,
        row: &LexicalInstanceCallDispositionRowV1,
    ) -> Result<
        Option<&'a crate::mir::resolved_semantics::home_new_prefix::DeclaredReadReceiverV1>,
        String,
    > {
        let Some(source) = row.source_target().declared_read_receiver_v1() else {
            return Ok(None);
        };
        let read = self
            .ledger()
            .borrowed_formal_actuals
            .get(row.call_site())
            .and_then(|actuals| actuals.as_ref().ok())
            .and_then(|actuals| actuals.declared_receiver_read_v1())
            .ok_or_else(|| freeze("borrowed-return/original-contract"))?;
        if !source.matches_value_v1(read.read())
            || (!read.read().payload_nonnull() && read.exclusion().is_none())
        {
            return Err(freeze("borrowed-return/original-contract"));
        }
        Ok(Some(read))
    }

    /// Borrow the payload's SAME producer Normal and original LocalSSA chain.
    /// The lifetime holder never supplies the payload value; no Home is issued.
    pub(in crate::mir) fn require_borrowed_receiver_v1(
        self,
        row: &LexicalInstanceCallDispositionRowV1,
        read: &crate::mir::builder::ExactLexicalReadV1,
    ) -> Result<(), String> {
        if let Some(receiver) = self.declared_receiver_read_v1(row)? {
            let view = receiver.read();
            if view.read().site() != row.receiver_site()
                || view.read().owner() != row.call_site().owner()
                || view.declared_type() != row.source_target().target().owner()
            {
                return Err(freeze("borrowed-return/original-contract"));
            }
            self.declared_value_read_v1(view, read)?;
            return Ok(());
        }
        if let Some(direct) = row.source_target().direct_map_receiver_source_v1() {
            // The alias is the SAME original Map get Local: the receiver read must
            // be that packet's own LocalSSA copy, never another value.
            let owner = row.call_site().owner();
            let receiver = read
                .value_for(owner, row.receiver_site().node(), direct.binding())
                .map_err(|_| freeze("borrowed-return/original-contract"))?;
            let locals = self.with_local_call_group_tree_v2(owner, |groups| {
                Ok(groups
                    .iter()
                    .filter_map(|group| group.stored_map_get())
                    .filter(|packet| packet.frame().binding() == direct.binding())
                    .map(|packet| packet.copy_receipt().0)
                    .collect::<Vec<_>>())
            })?;
            return if locals.as_slice() == [receiver] {
                Ok(())
            } else {
                Err(freeze("borrowed-return/original-contract"))
            };
        }
        let Some(loan) = row.source_target().borrowed_call_receiver_source_v1() else {
            return if row.source_target().has_borrowed_receiver_source_v1() {
                Err(freeze("borrowed-return/original-loan"))
            } else {
                Ok(())
            };
        };
        self.ledger().corroborate_unit_discard_v1(row)?;
        let source = self
            .ledger()
            .borrowed_nullable_call_source_v1(loan.call())
            .ok_or_else(|| freeze("borrowed-return/original-loan"))?;
        if source.borrowed_nullable() != Some(loan)
            || source.local_binding().map(|(_, binding)| binding) != Some(loan.destination())
        {
            return Err(freeze("borrowed-return/original-contract"));
        }
        read.value_for(
            row.call_site().owner(),
            row.receiver_site().node(),
            loan.destination(),
        )
        .map_err(|_| freeze("borrowed-return/original-contract"))?;
        let (initializer, _) = read.loan_local_initializer_v1(loan.destination())?;
        self.with_taken_packet_v1(loan.call(), |packet| {
            let original = packet.original_row()?;
            let result = loan.result_kind_v1();
            if original.source_target().borrowed_nullable_local_source() != Some(loan)
                || self
                    .ledger()
                    .corroborate_borrowed_nullable_call_v1(original)?
                    != result
                || packet.value_in_context_v1(source.owner(), source.arguments(), self)?
                    != initializer
            {
                return Err(freeze("borrowed-return/original-contract"));
            }
            Ok(())
        })
    }

    pub(in crate::mir) fn original_scalar_call_result_v1(
        self,
        source: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
    ) -> Result<ValueId, String> {
        if self.ledger().lexical_i64_call_source(source.site()) != Some(source) {
            return Err(freeze("scalar-call/original-source"));
        }
        self.with_local_call_group_tree_v2(source.owner(), |groups| {
            let mut matching = groups.iter().filter(|group| group.matches_lexical_site_v1(source.site()));
            let group = matching
                .next()
                .ok_or_else(|| freeze("scalar-call/group-missing"))?;
            if matching.next().is_some() {
                return Err(freeze("scalar-call/group-duplicate"));
            }
            group.scalar_call_value_v1(source, self)
        })
    }

    pub(in crate::mir) fn with_taken_packet_v1<R>(
        self,
        site: &OwnedExprSiteV1,
        check: impl FnOnce(&EmittedLexicalCallProjectionV1) -> Result<R, String>,
    ) -> Result<R, String> {
        // Select the original source container before consulting any physical
        // state. A missing New packet must never retry the local-group pool.
        let rows = self.ledger().local_commits.borrow();
        let mut selected = None;
        for (new_site, row) in rows
            .iter()
            .filter(|(new_site, _)| new_site.owner() == site.owner())
        {
            let Some(Ok(arguments)) = row.new_argument_rows() else {
                continue;
            };
            for argument in arguments.iter() {
                let super::super::SelectedNewArgumentKindV1::Expression { evaluation } =
                    argument.kind()
                else {
                    continue;
                };
                if evaluation.source().contains_call_site_v1(site)
                    && selected.replace((new_site, row, argument)).is_some()
                {
                    return Err(freeze("call-validation/duplicate-source-node"));
                }
            }
        }
        if let Some((new_site, row, source)) = selected {
            if source.new_site() != new_site || source.owner() != site.owner() {
                return Err(freeze("argument-source-drift"));
            }
            let argument = match row.new_emission() {
                Some(NewEmissionProgress::Emitted { arguments, .. }) => arguments
                    .get(source.ordinal() as usize)
                    .filter(|argument| argument.source() == source),
                _ => None,
            }
            .ok_or_else(|| freeze("argument-source-unavailable"))?;
            let expression = argument
                .expression_v1()
                .ok_or_else(|| freeze("argument-source-drift"))?;
            expression.require_source_v1(source, argument.payload())?;
            return expression.with_call_node_v1(site, check);
        }
        drop(rows);
        self.with_local_call_group_tree_v2(site.owner(), |groups| {
            let mut found = None;
            for group in groups {
                for packet in group.lexical_packets() {
                    if let Some(packet) = packet.retained_node_at_v1(site)? {
                        if found.replace(packet).is_some() {
                            return Err(freeze("mixed-result/borrowed-consumed-packet-duplicate"));
                        }
                    }
                }
            }
            check(found.ok_or_else(|| freeze("mixed-result/borrowed-consumed-packet-missing"))?)
        })
    }
}
