//! Complete incoming validation for the existing borrowed entry owner.
//! The default requires execution globally; only qualified Static scopes execution.
use super::*;

impl OrdinaryNewClaimLedgerV1 {
    /// The original incoming lookup can also return Static rows. Keep the
    /// namespace on the same canonical source when accounting for argument uses.
    pub(super) fn original_input_use_call_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        catalog: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        site: &OwnedExprSiteV1,
    ) -> Result<Option<super::super::borrowed_formal_uses::BorrowedIncomingSourceV1>, String> {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;

        if let Some(row) = Self::original_instance_input_call_v1(source, catalog, site)? {
            if let BorrowedIncomingSourceV1::Static(original) = &row.source {
                self.verify_original_static_source_v1(original)?;
            }
            return Ok(Some(row.source));
        }
        Ok(self.original_static_input_use_source_v1(site)?.map(BorrowedIncomingSourceV1::Static))
    }

    /// Cover the original receiver on a separately verified Dynamic call, or
    /// retain the existing scalar call proof. Other reads still owe a frame.
    pub(super) fn cover_nonstatic_input_call_reads_v1(
        &self,
        owner: FunctionOwnerIdV1,
        observation: &crate::mir::resolved_semantics::home_new_prefix::LocalCallObservationV1,
        uses: &super::super::borrowed_formal_uses::OriginalFormalUseSourceV1,
        origins: &BTreeMap<BindingRefV1, BindingRefV1>,
        checked_join_reads: &BTreeSet<(SourceExprSiteV1, BindingRefV1)>,
        covered: &mut BTreeSet<(SourceExprSiteV1, BindingRefV1)>,
    ) -> Result<bool, String> {
        use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
        if let Some(loan) = observation.dynamic_invocation_source_v1() {
            let target = loan.target();
            let site = observation.site();
            let receiver = target.receiver_binding();
            let receiver_site = target.receiver_site();
            let original_receiver = uses.reads().any(|(read, reference)| {
                read == receiver_site && *reference == ResolvedLexicalRefV1::Local(receiver)
            });
            let retains_receiver = if let Some(formal) = target.dynamic_origin() {
                self.source_dynamic_member_call_v1(owner, site.site()).map_err(freeze)?
                    .as_ref() == Some(target)
                    && origins.get(&receiver) == Some(&formal)
                    && original_receiver
            } else {
                self.borrowed_formal_actuals.get(site)
                    .and_then(|row| row.as_ref().ok())
                    .and_then(|row| row.dynamic_invocation_source_v1())
                    == Some(loan)
                    && target.carrier_receiver_v1().is_some_and(|producer| {
                        producer.binding() == receiver
                            && producer.has_live_dynamic_carrier_v2(observation.prior_homes())
                    })
                    && !origins.contains_key(&receiver)
            };
            if self.local_call_for_owner(owner, site.site()) != Some(observation)
                || !retains_receiver
                || observation.dynamic_invocation_result_lifecycle_v1().is_none()
                || observation.arguments().len() != loan.argument_sites().len()
                || !uses.reads().filter(|(read, _)| read.node().segments().starts_with(site.site().node().segments()))
                    .all(|(read, reference)| matches!(reference, ResolvedLexicalRefV1::Local(binding)
                        if (read == receiver_site && *binding == receiver)
                            || covered.contains(&(read.clone(), *binding))))
            {
                return Ok(false);
            }
            if original_receiver {
                covered.insert((receiver_site.clone(), receiver));
            }
            return Ok(true);
        }

        // An exact scalar call can have no borrowed-input row. Its
        // original evaluation has already covered the checked join
        // operand and must account for every read under this call.
        let path = observation.site().site().node().segments();
        if self.local_call_for_owner(owner, observation.site().site())
            == Some(observation)
            && observation.result_source().is_some_and(|result| {
                result.call_site() == observation.site()
                    && result.argument_sites().len() == observation.arguments().len()
                    && result.argument_sites().iter().zip(observation.arguments()).enumerate()
                        .any(|(ordinal, (site, argument))| {
                            use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1 as Argument;
                            checked_join_reads.iter().any(|(read, binding)| {
                                read == site && match argument {
                                    Argument::Scalar(original) => original == binding,
                                    Argument::Expression { ordinal: original_ordinal, site: original } =>
                                        *original_ordinal as usize == ordinal && original == site,
                                    _ => false,
                                }
                            })
                        })
            })
            && uses
                .reads()
                .filter(|(site, _)| site.node().segments().starts_with(path))
                .all(|(site, reference)| {
                    matches!(reference, ResolvedLexicalRefV1::Local(binding)
                    if covered.contains(&(site.clone(), *binding)))
                })
        {
            return Ok(true);
        }
        Ok(false)
    }

    /// These uses already have their own checked source owners. Binding
    /// lineage is rechecked against the exact entry, not a scalar domain.
    pub(super) fn checked_entry_source_reads_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
        formals: &[(u32, BindingRefV1)],
        uses: &super::super::borrowed_formal_uses::OriginalFormalUseSourceV1,
        tagged_static: bool,
    ) -> Result<BTreeSet<(SourceExprSiteV1, BindingRefV1)>, String> {
        let mut reads = if tagged_static {
            self.tagged_static_argument_reads_v1(source, owner)?
        } else {
            BTreeSet::new()
        };
        let flow = self.completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow());
        if let Some(flow) = flow {
            for row in flow.comparison_prefixes_v1() {
                let comparison = &row.source;
                if comparison.site().owner() != owner
                    || !formals.contains(&(comparison.ordinal(), comparison.formal()))
                {
                    return Err(freeze("static-input/entry-read-source"));
                }
                let (binding, formal) = uses.tagged_entry_at_v1(comparison.read())
                    .ok_or_else(|| freeze("static-input/entry-read-source"))?;
                if formal != comparison.formal() {
                    return Err(freeze("static-input/entry-read-source"));
                }
                reads.insert((comparison.read().clone(), binding));
            }
        }
        Ok(reads)
    }

    /// The one answer to "is this read a forwarded argument?": the call is
    /// found from the read's own site, so statement, initializer, argument and
    /// return positions share it. Static and Instance keep their own proofs.
    /// Physical entry/read/Copy and completed actuals remain independent duties.
    pub(super) fn original_forwarded_read_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        uses: &Rc<super::super::borrowed_formal_uses::OriginalFormalUseSourceV1>,
        owner: FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
    ) -> Result<Option<(BindingRefV1, BindingRefV1)>, String> {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;
        use crate::mir::resolved_semantics::{SourceNodeSiteV1, SourcePathSegmentV1};
        let Some((SourcePathSegmentV1::Argument(ordinal), parent)) = site.node().segments().split_last()
            else { return Ok(None) };
        let call = OwnedExprSiteV1::new(owner,
            SourceExprSiteV1::from_node(SourceNodeSiteV1::from_segments(parent.to_vec())));
        let catalog = self.original_parameter_contracts.as_ref();
        let Some(original) = self.original_input_use_call_v1(source, catalog, &call)? else { return Ok(None) };
        // A Stored call that has no selected target yet proves nothing here.
        if matches!(original, BorrowedIncomingSourceV1::PendingStored(_))
            || original.as_loan()?.argument_sites().get(*ordinal as usize) != Some(site) {
            return Ok(None);
        }
        match &original {
            // Join the use to the SAME original Static argument fact.
            BorrowedIncomingSourceV1::Static(original) => {
                let ordinal = *ordinal;
                let Some(fact) = source.static_arguments.get(&(original.call_site().clone(), ordinal)) else {
                    return Ok(super::super::borrowed_formal_actuals::original_tagged_forward_at_v1(
                        source, original, ordinal, site,
                    ));
                };
                if !Rc::ptr_eq(fact.retained_call_source(), original)
                    || fact.call() != original.call_site() || fact.ordinal() != ordinal
                    || fact.use_site().owner() != original.call_site().owner() || fact.use_site().site() != site
                    || original.argument_sites().get(ordinal as usize) != Some(site)
                    || original.parameters().get(ordinal as usize).is_none_or(|formal|
                        formal.ordinal != ordinal || formal.binding != fact.target_formal()
                            || !(formal.kind.is_ordinary_borrowed_handle() || formal.kind.is_exact_text_v1()))
                    || uses.lend_read(site, fact.binding(), fact.formal()).is_none() {
                    return Err(freeze("static-input/qualified-use-identity"));
                }
                Ok(Some((fact.binding(), fact.formal())))
            }
            _ => {
                let Some(draft) = source.source_definition_for(owner) else { return Ok(None) };
                let Some((_, row)) = draft.unresolved_argument_uses_v1(&call)
                    .find(|(index, row)| index == ordinal && row.site.site() == site)
                    else { return Ok(None) };
                if uses.lend_read(site, row.binding, row.formal).is_none() { return Ok(None); }
                Ok(source.original_instance_caller_forward_v1(
                    catalog, draft, &call, *ordinal, site, row.binding, row.formal,
                )?.map(|_| (row.binding, row.formal)))
            }
        }
    }

    /// Lend completed finite inputs through the same entry-use and incoming
    /// closure. This is an actual loan, never an artificial legacy Uses draft.
    pub(super) fn completed_finite_entry_call_actuals_v1(
        &self, row: &crate::mir::normal_callable_semantic_package::LexicalInstanceCallDispositionRowV1,
    ) -> Result<Option<&[PreparedBorrowedFormalActualV1]>, String> {
        let source = self.require_borrowed_formal_ingress_v1(|| freeze("borrowed-call/source-missing"))?;
        let catalog = self.original_parameter_contracts.as_ref();
        if !Self::original_finite_instance_input_request_v1(source, catalog, row.callee_owner())? { return Ok(None); }
        let contract = catalog.for_owner(row.callee_owner()).next()
            .ok_or_else(|| freeze("borrowed-entry/entry-owner"))?;
        let parameters: Vec<_> = contract.parameters.iter().map(|formal|
            (formal.ordinal, formal.binding, formal.kind.clone())).collect();
        let entry = self.borrowed_entry_source_for_contract(row.callee_owner(), &parameters)?
            .ok_or_else(|| freeze("borrowed-call/incoming-missing"))?;
        let mut incoming = entry.incoming_rows.iter().copied().filter(|call| &call.call == row.call_site());
        let call = incoming.next().ok_or_else(|| freeze("borrowed-call/incoming-missing"))?;
        if incoming.next().is_some() || call.callee != row.callee_owner()
            || call.source.require_instance()? != row.source_target()
            || row.argument_sites().len() != row.target().arity() as usize
            || call.arguments.iter().any(|(ordinal, site, _)| row.argument_sites().get(*ordinal as usize) != Some(site)) {
            return Err(freeze("borrowed-call/disposition-identity"));
        }
        let actuals = self.borrowed_formal_actuals.get(row.call_site())
            .ok_or_else(|| freeze("borrowed-call/incoming-missing"))?.as_ref().map_err(Clone::clone)?;
        actuals.ordered_arguments_for_v1(call)?;
        Ok(Some(&actuals.opaque_actuals))
    }


    pub(super) fn checked_borrowed_entry_incoming_core_v1<'a>(
        &'a self,
        source: &'a PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
        scoped_static: bool,
    ) -> Result<Box<[(&'a OwnedExprSiteV1, &'a [PreparedBorrowedFormalActualV1])]>, String> {
        let mut seen = BTreeSet::new();
        let mut incoming = Vec::new();
        let owner_view = self.checked_entry_owner_view_v1(source, owner)?;
        let mut calls: Vec<_> = source.incoming.iter().collect();
        if let Some(cohort) = source.target_static.get(&owner) {
            calls.extend(cohort.incoming.iter());
        } else if source.source_only_definitions.contains_key(&owner) {
            if let Some(view) = &owner_view {
                calls.retain(|call| call.callee != owner);
                calls.extend(view.incoming.iter().copied());
            }
        }
        if scoped_static {
            calls = self.original_static_execution_calls_v1(source, owner, calls)?;
        }
        let execution = scoped_static
            .then(|| self.checked_static_execution_owners_v1(source, owner, &calls))
            .transpose()?;
        for call in calls {
            let definition = if let Some(definition) = source.definitions.get(&call.callee) {
                Some(definition)
            } else if call.callee == owner {
                owner_view.as_ref().map(|view| view.definition)
            } else if scoped_static {
                self.checked_mixed_instance_entry_v1(source, call.callee)?
                    .map(|view| view.definition)
            } else {
                None
            };
            let Some(definition) = definition else {
                return Err(freeze("borrowed-entry/incoming-identity"));
            };
            if !seen.insert(&call.call) {
                return Err(freeze("borrowed-entry/incoming-identity"));
            }
            let target_roots: BTreeSet<_> = definition.origins.values().copied().collect();
            let argument_roots: BTreeSet<_> = call
                .arguments
                .iter()
                .map(|(_, _, formal)| *formal)
                .collect();
            if target_roots != argument_roots
                || argument_roots.len() != call.arguments.len()
                || call.arguments.windows(2).any(|rows| rows[0].0 >= rows[1].0)
            {
                return Err(freeze("borrowed-entry/incoming-cardinality"));
            }
            let actuals = self
                .borrowed_formal_actuals
                .get(&call.call)
                .ok_or_else(|| freeze("borrowed-entry/actuals-missing"))?
                .as_ref()
                .map_err(Clone::clone)?;
            if let super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) = &call.source {
                self.checked_completed_static_expression_input_v1(original)?;
            }
            if actuals.is_entry_only_static_bool_v1() {
                self.checked_completed_static_bool_entry_v1(source, owner)?
                    .ok_or_else(|| freeze("borrowed-entry/bool-entry-proof-missing"))?;
            }
            if execution
                .as_ref()
                .is_some_and(|owners| !owners.contains(&call.callee))
            {
                let contracts = self
                    .original_parameter_contracts.as_ref();
                if super::super::borrowed_formal_actuals::revalidate_passive_object_incoming_v1(
                    source, contracts, call, actuals,
                    Some(self),
                )? || super::super::borrowed_formal_actuals::revalidate_passive_instance_incoming_with_array_context_v1(
                    source, contracts, call, actuals, &self.callable_result_classes, Some(self),
                )? {
                    continue;
                }
            }
            if call.source.instance().is_some_and(|target| {
                super::super::borrowed_formal_actuals::selected_source_only_object_forward_v1(
                    source, target,
                )
            }) {
                let catalog = self
                    .original_parameter_contracts.as_ref();
                super::super::borrowed_formal_actuals::revalidate_passive_object_incoming_v1(
                    source, catalog, call, actuals,
                    Some(self),
                )?;
            }
            actuals
                .ordered_arguments_for_entry_v1(call)
                .map_err(|issue| {
                    if actuals.is_source_only_object_v1() {
                        let detail = self
                            .typed_object_input_completion_diagnostic_v1(call.callee)
                            .unwrap_or_else(|issue| issue);
                        format!("{issue}; object-input: {detail}")
                    } else {
                        issue
                    }
                })?;
            let actuals = &actuals.opaque_actuals;
            self.check_entry_actual_domains_v1(source, definition, actuals)?;
            if call.callee == owner {
                incoming.push((&call.call, actuals.as_ref()));
            }
        }
        if incoming.is_empty() {
            return Err(freeze("borrowed-entry/incoming-missing"));
        }
        Ok(incoming.into_boxed_slice())
    }

    pub(super) fn check_entry_actual_domains_v1(
        &self,
        source: &PreparedBorrowedFormalIngressV1,
        definition: &super::super::borrowed_formal_uses::BorrowedFormalUsesDraftV1,
        actuals: &[PreparedBorrowedFormalActualV1],
    ) -> Result<(), String> {
        for actual in actuals.iter() {
            if definition.origins.get(&actual.formal) != Some(&actual.formal) {
                return Err(freeze("borrowed-entry/actuals-identity"));
            }
            // A minted object view binds every incoming actual to one
            // agreed class — a sealed actual naming a different class
            // (or no class at all) is drift, never a second authority.
            if let Some(view) = source.source_object_view_v1(actual.formal)? {
                if !actual_object_class_agrees_v1(source, actual, view)? {
                    return Err(freeze("borrowed-entry/object-view-drift"));
                }
            }
        }
        Ok(())
    }
}

/// Compare an already issued actual to the source-selected object, without
/// making a passive source view into an entry or physical value.
pub(super) fn actual_object_class_agrees_v1(
    source: &PreparedBorrowedFormalIngressV1,
    actual: &PreparedBorrowedFormalActualV1,
    view: &super::super::borrowed_formal_source::BorrowedFormalObjectViewV1,
) -> Result<bool, String> {
    use super::super::borrowed_formal_actuals::BorrowedFormalActualSourceV1 as Actual;
    Ok(match &actual.source {
        Actual::Read(loan) => loan.class() == view.class(),
        Actual::ReceivedNullable { class, .. } | Actual::ReceivedMixed { class, .. }
        | Actual::TypedHome { class, .. } | Actual::EntryReceiver { class, .. }
        | Actual::LocalObjectBinding { class, .. } | Actual::DeclaredFormal { class, .. } =>
            class.as_ref() == view.class(),
        Actual::Null => true,
        Actual::Forwarded { formal, .. } => source.field_source_object_view_v1(*formal)?
            .is_some_and(|origin| origin.class() == view.class() && origin.object() == view.object()),
        _ => false,
    })
}


impl OrdinaryNewClaimLedgerV1 {
    /// Observe the SAME source-checked substitution while the immediate callee
    /// ordinal is still available. A composed outer ordinal cannot replace it.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal) fn compose_object_return_field_supports_with_v1(
        &self,
        acquisition: &super::super::super::completion_index::VerifiedObjectReturnSourceAcquisitionV1,
        required: &[super::super::super::completion_index::ObjectReturnFieldSupportV1],
        mut visit: impl FnMut(&super::super::super::completion_index::ObjectReturnFieldSupportV1,
            &super::super::super::completion_index::ObjectReturnFieldSupportV1) -> Result<(), String>,
    ) -> Result<Option<Box<[super::super::super::completion_index::ObjectReturnFieldSupportV1]>>, String> {
        use super::super::borrowed_formal_actuals::BorrowedFormalActualSourceV1 as Source;
        use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1;
        if required.is_empty() { return Ok(Some(Box::new([]))); }
        let loan = acquisition.original().qualification();
        let source = self.require_borrowed_formal_ingress_v1(|| freeze("object-return/support-source"))?;
        let target = source.object_source_target_at_v1(loan.call())?
            .ok_or_else(|| freeze("object-return/support-target"))?;
        let mut calls = source.source_incoming.exact_rows_for_site_v1(loan.call());
        let call = calls.next().ok_or_else(|| freeze("object-return/support-incoming"))?;
        if calls.next().is_some() || call.source.require_instance()? != target
            || call.callee != target.callee_owner() || target.target() != loan.key()
        { return Err(freeze("object-return/support-target")); }
        let Some(actuals) = self.borrowed_formal_actuals.get(loan.call()) else { return Ok(None); };
        let actuals = actuals.as_ref().map_err(Clone::clone)?;
        if actuals.ordered_arguments_for_v1(call)? != acquisition.arguments() {
            return Err(freeze("object-return/support-argument-snapshot"));
        }
        let catalog = self.original_parameter_contracts.as_ref();
        let mut callers = catalog.for_owner(loan.call().owner());
        let caller = callers.next().ok_or_else(|| freeze("object-return/support-caller"))?;
        if callers.next().is_some() { return Err(freeze("object-return/support-caller")); }
        let reject_contract = || freeze("object-return/support-callee");
        let callee = catalog.unique_for_owner(target.callee_owner(), reject_contract, reject_contract)?;
        if callee.batch_slot != target.target_batch_slot() {
            return Err(freeze("object-return/support-callee"));
        }
        let mut composed = Vec::new();
        let mut missing = false;
        for support in required {
            let mut parameters = callee.parameters.iter().filter(|row| row.ordinal == support.ordinal);
            let parameter = parameters.next().ok_or_else(|| freeze("object-return/support-callee-formal"))?;
            if parameters.next().is_some() || parameter.binding != support.formal
                || support.formal.owner() != target.callee_owner()
            { return Err(freeze("object-return/support-callee-formal")); }
            let mut matching = actuals.opaque_actuals.iter().filter(|row| row.ordinal == support.ordinal);
            let actual = matching.next().ok_or_else(|| freeze("object-return/support-actual"))?;
            if matching.next().is_some() || actual.formal != support.formal
                || target.argument_sites().get(support.ordinal as usize) != Some(&actual.site)
                || !matches!(acquisition.arguments().get(support.ordinal as usize),
                    Some(LocalCallArgumentV1::BorrowedActual { ordinal, site })
                    if *ordinal == support.ordinal && site == &actual.site)
            { return Err(freeze("object-return/support-actual-identity")); }
            let (binding, root, declared) = match &actual.source {
                Source::Null => continue,
                Source::Forwarded { binding, formal } => (*binding, *formal, None),
                Source::DeclaredFormal { binding, root, class } => (*binding, *root, Some(class)),
                // Local acquisitions, receiver and Array reads require an
                // explicit outgoing support role. BorrowForCall is insufficient.
                // In particular, a dying local Home cannot support an escape.
                _ => { missing = true; continue; },
            };
            if root.owner() != caller.owner || binding.owner() != caller.owner {
                return Err(freeze("object-return/support-caller-root"));
            }
            if binding != root && !source.definitions.get(&caller.owner)
                .or_else(|| source.source_only_definitions.get(&caller.owner))
                .is_some_and(|definition| definition.origins.get(&binding) == Some(&root))
            { return Err(freeze("object-return/support-caller-origin")); }
            let mut parameters = caller.parameters.iter().filter(|row| row.binding == root);
            let parameter = parameters.next().ok_or_else(|| freeze("object-return/support-caller-formal"))?;
            if parameters.next().is_some() || caller.parameters.iter()
                .filter(|row| row.ordinal == parameter.ordinal).count() != 1
                || !matches!(parameter.kind, CallableParameterContractKindV1::OpaqueHandle
                    | CallableParameterContractKindV1::DeclaredObject(_))
            { return Err(freeze("object-return/support-caller-formal")); }
            if let Some(class) = declared {
                if !matches!(&parameter.kind, CallableParameterContractKindV1::DeclaredObject(name) if name == class) {
                    return Err(freeze("object-return/support-declared-class"));
                }
            }
            // An admitted/declared view is a constraint only. An untyped
            // caller formal remains class-free; this never mints its view.
            let view = source.formal_object_view(root).or(source.source_object_view_v1(root)?
                .filter(|view| view.is_declared()));
            if view.is_some_and(|view| view.object() != support.relation.child()) {
                return Err(freeze("object-return/support-object"));
            }
            let mut output = support.clone();
            output.formal = root;
            output.ordinal = parameter.ordinal;
            visit(support, &output)?;
            composed.push(output);
        }
        Ok(if missing { None } else { Some(composed.into_boxed_slice()) })
    }
}

impl OrdinaryNewClaimLedgerV1 {
    /// Terminal and storage purposes contribute their original entry reads to
    /// the same whole-use closure, without granting physical entry/slot ABI.
    /// Borrow the SAME completed New actuals for the common input-use census.
    /// Exact local argument rows account only their lexical read; expression
    /// rows contribute their checked node references. Neither grants value
    /// type or execution authority.
    pub(super) fn cover_new_input_uses_v1(
        &self,
        owner: FunctionOwnerIdV1,
        uses: &super::super::borrowed_formal_uses::OriginalFormalUseSourceV1,
        covered: &mut BTreeSet<(crate::mir::resolved_semantics::SourceExprSiteV1, BindingRefV1)>,
    ) -> Result<(), String> {
        use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1 as ArgumentKind;
        use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
        self.visit_new_input_arguments_v1(owner, &mut |argument| {
            match argument.kind() {
                ArgumentKind::Local { binding }
                | ArgumentKind::Handle { binding }
                | ArgumentKind::BoundValue { binding } => {
                    if !uses.reads().any(|(at, reference)| at == argument.site()
                        && *reference == ResolvedLexicalRefV1::Local(*binding))
                        || !covered.insert((argument.site().clone(), *binding)) {
                        return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                    }
                }
                _ => {}
            }
            Ok(true)
        })?;
        Ok(())
    }

    /// Original field roots belong to the same qualified Return field batch,
    /// not to scalar/reference operand authority.
    pub(super) fn cover_expression_field_roots_v1(
        &self,
        flow: Option<&crate::mir::resolved_semantics::home_new_prefix::RootHomeFlow>,
        evaluation: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
        uses: &super::super::borrowed_formal_uses::OriginalFormalUseSourceV1,
        origins: &BTreeMap<BindingRefV1, BindingRefV1>,
        covered: &mut BTreeSet<(crate::mir::resolved_semantics::SourceExprSiteV1, BindingRefV1)>,
    ) -> Result<(), String> {
        use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
        use crate::mir::resolved_semantics::home_new_prefix::MapHomeObservation;
                        // Original field roots belong to the same qualified Return
                        // field batch, not to scalar/reference operand authority.
                        for required in flow.into_iter().flat_map(|flow| flow.source_expression_fields())
                            .filter(|required| Rc::ptr_eq(required.plan(), evaluation.source())) {
                            let request = required.request();
                            let Some(crate::mir::resolved_semantics::home_new_prefix::ReceivedFieldReadRequestV1::StoredMapGet { frame, .. }) = &request.received
                                else { return Err(freeze("static-input/qualified-use-identity")) };
                            frame.source().recheck_v1(self)?;
                            if request.node_in_plan(evaluation.source()).is_none()
                                || !flow.is_some_and(|flow| flow.maps().iter().any(|row|
                                    matches!(row, MapHomeObservation::FieldGet(original) if Rc::ptr_eq(original, frame)))) {
                                return Err(freeze("static-input/qualified-use-identity"));
                            }
                            self.check_original_expression_field_source_v1(required)?;
                            // An intermediate hop already owns this root read.
                            if request.path.as_ref().is_some_and(|path| path.parent().is_some()) { continue; }
                            if origins.contains_key(&request.receiver) || request.receiver != frame.binding()
                                || !uses.reads().any(|(at, original)| at == &request.receiver_site
                                    && *original == ResolvedLexicalRefV1::Local(request.receiver))
                                || !covered.insert((request.receiver_site.clone(), request.receiver)) {
                                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                            }
                        }
        Ok(())
    }
    pub(super) fn cover_terminal_input_uses_v1(
        &self, owner: FunctionOwnerIdV1,
        uses: &super::super::borrowed_formal_uses::OriginalFormalUseSourceV1,
        origins: &BTreeMap<BindingRefV1, BindingRefV1>,
        covered: &mut BTreeSet<(crate::mir::resolved_semantics::SourceExprSiteV1, BindingRefV1)>,
    ) -> Result<(), String> {
        use crate::mir::resolved_semantics::ResolvedLexicalRefV1;
        use crate::mir::resolved_semantics::home_new_prefix::MapHomeObservation;
        let flow = self.completion_for_owner(owner).and_then(|completion| completion.cleanup().root_flow());
        for install in flow.into_iter().flat_map(|flow| flow.maps()).filter_map(|row| match row {
            MapHomeObservation::FieldInstall(install) => Some(install), _ => None,
        }) {
            let field = install.source().receiver_v1();
            field.require_entry_source_v1(self)?;
            let installed = install.source().installed_local_v1(install.site());
            let call = match installed {
                Some((_, _, set)) => set,
                None => install.source().deleted_v1(install.site())
                    .ok_or_else(|| freeze("static-input/qualified-use-identity"))?,
            };
            if install.site().owner() != owner || call.site() != install.site().site()
                || installed.map(|(binding, construction, _)| (binding, construction.site()))
                    != install.binding().zip(install.acquisition().map(|site| site.site()))
                || origins.contains_key(&field.receiver())
                || !uses.reads().any(|(at, original)| at == install.receiver_read()
                    && *original == ResolvedLexicalRefV1::Local(field.receiver()))
                || !covered.insert((install.receiver_read().clone(), field.receiver())) {
                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
            }
            // The same installed candidate owns this source read. The Map
            // receiver/key do not cover its original value argument.
            if let Some((binding, _, set)) = installed {
                let value = set.arguments().get(1)
                    .ok_or_else(|| freeze("static-input/qualified-use-identity"))?;
                if origins.contains_key(&binding)
                    || !uses.reads().any(|(at, original)| at == value.site()
                        && *original == ResolvedLexicalRefV1::Local(binding))
                    || !covered.insert((value.site().clone(), binding)) {
                    return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                }
            }
        }
        for get in flow.into_iter().flat_map(|flow| flow.maps()).filter_map(|row| match row {
            MapHomeObservation::FieldGet(frame) => Some(frame), _ => None,
        }) {
            get.source().recheck_v1(self)?;
            let field = get.source().receiver();
            if origins.contains_key(&field.receiver()) || !uses.reads().any(|(at, original)|
                at == field.receiver_site() && *original == ResolvedLexicalRefV1::Local(field.receiver()))
                || !covered.insert((field.receiver_site().clone(), field.receiver())) {
                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
            }
        }
        for append in flow.into_iter().flat_map(|flow| flow.named_arrays()).filter_map(|row| match row {
            crate::mir::resolved_semantics::home_new_prefix::NamedArrayHomeObservationV1::FieldTextAppend(frame) => Some(frame), _ => None,
        }) {
            if append.source().call().owner() != owner || origins.contains_key(&append.receiver())
                || !uses.reads().any(|(site, original)| site == append.receiver_read()
                    && *original == ResolvedLexicalRefV1::Local(append.receiver()))
                || !covered.insert((append.receiver_read().clone(), append.receiver())) {
                return Err(freeze("static-input/read-use-duplicate-or-foreign"));
            }
            let source = self.field_array_text_append_source_v1(append.source().call())?;
            if !source.matches_text_frame(append) { return Err(freeze("static-input/qualified-use-identity")); }
        }
        for terminal in self.terminal_relations_for_owner(owner) {
            use crate::mir::resolved_semantics::home_new_prefix::{TerminalRelationV1, TerminalReturnedSourceV1};
            if let Some(evaluation) = terminal.evaluation_v1() {
                self.cover_expression_field_roots_v1(flow, evaluation, uses, origins, covered)?;
            }
            if let TerminalRelationV1::Value(value) = terminal {
                match value.returned() {
                    TerminalReturnedSourceV1::StoredMapGet { source, receiver_read, .. } => {
                        let field = source.receiver();
                        field.require_entry_source_v1(self)?;
                        if origins.contains_key(&field.receiver())
                            || source.result_source_v1().and_then(|result| result.present_get_v1(&OwnedExprSiteV1::new(owner, value.value_site().clone()))).is_none()
                            || !uses.reads().any(|(at, original)| at == receiver_read
                                && *original == ResolvedLexicalRefV1::Local(field.receiver()))
                            || !covered.insert((receiver_read.clone(), field.receiver())) {
                            return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                        }
                    }
                    TerminalReturnedSourceV1::StoredMapInstalled(install) => {
                        if !flow.is_some_and(|flow| flow.maps().iter().any(|row|
                            matches!(row, MapHomeObservation::FieldInstall(same) if Rc::ptr_eq(same, install)))) {
                            return Err(freeze("static-input/qualified-use-identity"));
                        }
                        let at = OwnedExprSiteV1::new(owner, value.value_site().clone());
                        let (binding, construction, set) = install.source().installed_local_v1(&at)
                            .ok_or_else(|| freeze("static-input/qualified-use-identity"))?;
                        if Some(binding) != install.binding() || Some(construction.site()) != install.acquisition().map(|site| site.site())
                            || set.owner() != install.site().owner() || set.site() != install.site().site()
                            || origins.contains_key(&binding)
                            || !uses.reads().any(|(site, original)| site == value.value_site()
                                && *original == ResolvedLexicalRefV1::Local(binding))
                            || !covered.insert((value.value_site().clone(), binding)) {
                            return Err(freeze("static-input/read-use-duplicate-or-foreign"));
                        }
                    }
                    _ => {},
                };
            }
        }
        Ok(())
    }
}

impl BorrowedOrdinaryEntrySourceRefV1<'_> {
    /// Lend the same signed domain for an exact original New-argument read.
    /// Neither Handle syntax nor a SUM alone grants an Integer view.
    pub(in crate::mir::normal_callable_semantic_package) fn finite_new_argument_domain_v1(
        &self, argument: &crate::mir::normal_callable_semantic_package::OrdinaryNewTrivialArgumentV1,
    ) -> Result<Option<(BindingRefV1, BorrowedFormalDomainV1)>, String> {
        use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1 as Kind;
        let binding = match argument.kind() {
            Kind::Local { binding } | Kind::Handle { binding } | Kind::BoundValue { binding } => *binding,
            _ => return Ok(None),
        };
        if argument.owner() != self.owner || argument.new_site().owner() != self.owner || binding.owner() != self.owner {
            return Err(freeze("static-input/qualified-use-identity"));
        }
        let domain = match &self.evidence {
            EntryStructureEvidenceV1::Uses(view) => {
                let Some(formal) = view.definition.origins.get(&binding) else { return Ok(None); };
                let mut uses = view.definition.uses.iter().filter(|row|
                    row.site.owner() == self.owner && row.site.site() == argument.site()
                        && row.binding == binding && row.formal == *formal
                        && matches!(&row.kind,
                            super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1::NewArgument { site, ordinal }
                                if site == argument.new_site() && *ordinal == argument.ordinal()));
                if uses.next().is_none() { return Ok(None); }
                if uses.next().is_some() { return Err(freeze("static-input/qualified-use-identity")); }
                let (ordinal, _) = self.formals.iter().find(|(_, root)| root == formal)
                    .ok_or_else(|| freeze("static-input/qualified-use-identity"))?;
                self.formal_domain_v1(*ordinal, *formal)?.cloned()
            }
            _ => self.finite_read_domain_v1(argument.site(), binding)?,
        };
        Ok(domain.filter(|domain| domain.signed_only()).map(|domain| (binding, domain)))
    }
    /// Completed Uses keeps its original receiver purpose. A singleton class
    /// supplies nonnull input agreement, not a new generic use permission.
    pub(in crate::mir::normal_callable_semantic_package) fn completed_receiver_domain_v1(
        &self, target: &LexicalInstanceCallSourceTargetV1,
    ) -> Result<Option<BorrowedFormalDomainV1>, String> {
        let call = target.call_site();
        let site = target.receiver_site();
        let binding = target.receiver_binding()?;
        let class = target.target().owner();
        let EntryStructureEvidenceV1::Uses(view) = &self.evidence else {
            let Some(formal) = self.evidence.original_object_receiver_v1(self.source, self.owner, target)?
                else { return Ok(None); };
            let (ordinal, _) = self.formals.iter().find(|(_, root)| *root == formal)
                .ok_or_else(|| freeze("static-input/qualified-use-identity"))?;
            return Ok(self.formal_domain_v1(*ordinal, formal)?
                .filter(|domain| domain.single_object_class_v1() == Some(class)).cloned());
        };
        if call.owner() != self.owner || binding.owner() != self.owner { return Err(freeze("static-input/qualified-use-identity")); }
        let Some(formal) = view.definition.origins.get(&binding) else { return Ok(None); };
        let mut uses = view.definition.uses.iter().filter(|row|
            row.site.owner() == self.owner && row.site.site() == site && row.binding == binding && row.formal == *formal
                && matches!(&row.kind, super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1::InstanceMethodReceiver { call: original } if original == call));
        if uses.next().is_none() { return Ok(None); }
        if uses.next().is_some() { return Err(freeze("static-input/qualified-use-identity")); }
        let Some((ordinal, _)) = self.formals.iter().find(|(_, root)| root == formal) else {
            return Err(freeze("static-input/qualified-use-identity"));
        };
        Ok(self.formal_domain_v1(*ordinal, *formal)?
            .filter(|domain| domain.single_object_class_v1() == Some(class)).cloned())
    }
    /// Original Uses purpose plus the SAME completed signed input domain.
    /// A condition annotation alone cannot admit an opaque formal operand.
    pub(in crate::mir::normal_callable_semantic_package) fn completed_loop_condition_uses_v1(
        &self,
    ) -> Result<Vec<(crate::mir::resolved_semantics::SourceStmtSiteV1, OwnedExprSiteV1, OwnedExprSiteV1, BindingRefV1, BorrowedFormalDomainV1)>, String> {
        let EntryStructureEvidenceV1::Uses(view) = &self.evidence else { return Ok(Vec::new()); };
        let mut result = Vec::new();
        for row in &view.definition.uses {
            let super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1::LoopConditionOperand { loop_site, binary } = &row.kind
                else { continue; };
            if row.site.owner() != self.owner || binary.owner() != self.owner
                || view.definition.origins.get(&row.binding) != Some(&row.formal) {
                return Err(freeze("static-input/loop-condition-use-source"));
            }
            let (ordinal, _) = self.formals.iter().find(|(_, formal)| *formal == row.formal)
                .ok_or_else(|| freeze("static-input/loop-condition-use-source"))?;
            let domain = self.formal_domain_v1(*ordinal, row.formal)?
                .filter(|domain| domain.signed_only())
                .ok_or_else(|| freeze("static-input/loop-condition-use-source"))?;
            result.push((loop_site.clone(), binary.clone(), row.site.clone(), row.binding, domain.clone()));
        }
        Ok(result)
    }
    fn finite_read_domain_v1(
        &self, site: &SourceExprSiteV1, binding: BindingRefV1,
    ) -> Result<Option<BorrowedFormalDomainV1>, String> {
        let EntryStructureEvidenceV1::OriginalInputs { uses, .. } = &self.evidence else { return Ok(None); };
        if binding.owner() != self.owner { return Err(freeze("static-input/qualified-use-identity")); }
        let Some(formal) = self.origins().get(&binding) else { return Ok(None); };
        let Some((ordinal, _)) = self.formals.iter().find(|(_, root)| root == formal) else {
            return Err(freeze("static-input/qualified-use-identity"));
        };
        let Some(domain) = self.formal_domain_v1(*ordinal, *formal)? else { return Ok(None); };
        let read = uses.lend_read(site, binding, *formal)
            .ok_or_else(|| freeze("static-input/qualified-use-identity"))?;
        if !read.matches(site, binding, *formal) {
            return Err(freeze("static-input/qualified-use-identity"));
        }
        Ok(Some(domain.clone()))
    }
}
