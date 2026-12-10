//! Original declaration and full incoming correspondence, before actual readiness.
//! This structure grants no executable actual, object view or compiled marker.
use super::*;
use super::owner_view::BorrowedEntryOwnerViewV1;

pub(super) struct BorrowedEntryStructureV1<'a> {
    owner: FunctionOwnerIdV1,
    source: &'a PreparedBorrowedFormalIngressV1,
    evidence: EntryStructureEvidenceV1<'a>,
    formals: Box<[(u32, BindingRefV1)]>,
}

#[derive(Debug)]
pub(super) enum EntryStructureEvidenceV1<'a> {
    Uses(BorrowedEntryOwnerViewV1<'a>),
    OriginalInputs {
        tagged: bool,
        uses: Rc<super::super::borrowed_formal_uses::OriginalFormalUseSourceV1>,
        incoming: Box<[&'a super::super::borrowed_formal_uses::BorrowedIncomingCallDraftV1]>,
        domains: BTreeMap<BindingRefV1, Rc<super::super::borrowed_formal_source::SourceValueSumV1>>,
    },
}

#[path = "ordinary_new_borrowed_formal_entry_input_uses.rs"]
mod input_uses;

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn borrowed_entry_structure_for_contract(
        &self,
        owner: FunctionOwnerIdV1,
        parameters: &[(u32, BindingRefV1, CallableParameterContractKindV1)],
    ) -> Result<Option<BorrowedEntryStructureV1<'_>>, String> {
        if !parameters
            .iter()
            .any(|(_, _, kind)| kind.is_ordinary_borrowed_handle()
                || kind.is_exact_text_v1() && self.original_parameter_contracts.for_owner(owner).any(|contract|
                    contract.mode == crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::StaticBoxMethod))
        {
            return Ok(None);
        }
        let source = self
            .borrowed_formal_source
            .as_ref()
            .ok_or_else(|| freeze("borrowed-entry/source-missing"))?
            .as_ref()
            .map_err(Clone::clone)?;
        if let Some(structure) = self.selected_finite_input_entry_structure_v1(source, owner, parameters)? {
            return Ok(Some(structure));
        }
        let Some(view) = self.checked_entry_owner_view_v1(source, owner)? else {
            // A source use outside the closed transport profile was excluded
            // before selection. This is not retry after a selected failure.
            return Ok(None);
        };
        if view.mixed
            || self.selected_instance_input_protocol_v1(source, owner)?.is_some()
            || self
                .checked_guarded_instance_definition_v1(source, owner)?
                .is_some()
        {
            self.check_original_entry_parameters_v1(owner, parameters)?;
        }
        let definition = view.definition;
        let mut formals = Vec::new();
        for (index, (ordinal, binding, kind)) in parameters.iter().enumerate() {
            if *ordinal as usize != index || binding.owner() != owner {
                return Err(freeze("borrowed-entry/formal-identity"));
            }
            if kind.is_ordinary_borrowed_handle() {
                if definition.origins.get(binding) != Some(binding) {
                    return Err(freeze("borrowed-entry/formal-origin"));
                }
                formals.push((*ordinal, *binding));
            }
        }
        let roots: BTreeSet<_> = definition.origins.values().copied().collect();
        if roots != formals.iter().map(|(_, binding)| *binding).collect() {
            return Err(freeze("borrowed-entry/formal-cardinality"));
        }
        for call in &view.incoming {
            if call.arguments.len() != formals.len()
                || call.arguments.iter().zip(formals.iter()).any(
                    |((ordinal, _, formal), (expected, binding))| {
                        ordinal != expected || formal != binding
                    },
                )
            {
                return Err(freeze("borrowed-entry/incoming-formals"));
            }
        }
        Ok(Some(BorrowedEntryStructureV1 {
            owner, source, evidence: EntryStructureEvidenceV1::Uses(view), formals: formals.into_boxed_slice(),
        }))
    }

    /// Final domain loan only after the SAME Uses owner completed its actuals.
    /// Passive structures/SelectedTagged declarations grant no Text marker.
    pub(super) fn checked_entry_domains_v1(&self, source: &PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1, view: &BorrowedEntryOwnerViewV1<'_>, incoming: &BorrowedEntryActualsV1<'_>,
    ) -> Result<Box<[BorrowedFormalDomainV1]>, String> {
        use crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1 as Mode;
        let catalog = self.original_parameter_contracts.as_ref();
        let mut contracts = catalog.for_owner(owner);
        let contract = contracts.next().ok_or_else(|| freeze("borrowed-entry/entry-owner"))?;
        if contracts.next().is_some() { return Err(freeze("borrowed-entry/original-contract-duplicate")); }
        if contract.mode == Mode::StaticBoxMethod { return self.checked_static_input_domains_for_owner_v1(owner); }
        let sums: Vec<_> = contract.parameters.iter().filter(|row| row.kind.is_ordinary_borrowed_handle())
            .map(|row| (row, source.lend_source_value_sum_v1(row.binding))).collect();
        if !sums.iter().any(|(_, sum)| sum.as_ref().is_some_and(|sum| sum.text_only() || sum.signed_only() || sum.bool_only())) {
            // Object-only entry: a single-class receiver formal keeps its own domain, with
            // no scalar prerequisite; every other formal stays without one.
            return Ok(sums.into_iter().filter_map(|(formal, sum)| sum
                .filter(|sum| sum.nullable_object_class_v1().is_some() && sum.alternatives().len() == 1
                    && view.definition.uses.iter().any(|row| row.formal == formal.binding && matches!(&row.kind,
                        super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1::InstanceMethodReceiver { .. })))
                .map(|sum| BorrowedFormalDomainV1::from_source_v1(formal.ordinal, formal.binding, sum)))
                .collect::<Vec<_>>().into_boxed_slice());
        }
        if !matches!(incoming, BorrowedEntryActualsV1::Executable(rows) if !rows.is_empty())
            || !source.source_incoming.source_registered_owners_v1().contains(&owner)
            || source.source_incoming.sum_vetoed_owners_v1().contains(&owner) {
            return Err(freeze("borrowed-entry/text-domain-unfinished"));
        }
        let originals: Vec<_> = source.source_incoming.entry_rows_v1().filter(|row| row.callee == owner).collect();
        if originals.len() != view.incoming.len() || originals.iter().any(|original|
            !view.incoming.iter().any(|row| row.call == original.call && row.callee == original.callee
                && row.arguments == original.arguments && row.source.same_original_source_v1(&original.source))) {
            return Err(freeze("borrowed-entry/text-domain-incoming"));
        }
        // Enrich the existing Uses domain column only where the original
        // source supplies a sum. Unrelated Object formals keep their own
        // authority and never acquire a new scalar-domain prerequisite.
        Ok(sums.into_iter().filter_map(|(formal, sum)| sum.filter(|sum| !sum.alternatives().is_empty())
            .map(|sum| BorrowedFormalDomainV1::from_source_v1(formal.ordinal, formal.binding, sum)))
            .collect::<Vec<_>>().into_boxed_slice())
    }

    pub(super) fn finish_borrowed_entry_source_v1<'a>(
        &'a self, structure: BorrowedEntryStructureV1<'a>,
    ) -> Result<BorrowedOrdinaryEntrySourceRefV1<'a>, String> {
        let (domains, incoming_rows, incoming) = match &structure.evidence {
            EntryStructureEvidenceV1::Uses(view) => {
                let incoming = self.entry_actual_loans_v1(structure.source, structure.owner, view)?;
                (self.checked_entry_domains_v1(structure.source, structure.owner, view, &incoming)?,
                    view.incoming.clone(), incoming)
            }
            EntryStructureEvidenceV1::OriginalInputs { uses, domains, tagged, .. } => {
                let catalog = self.original_parameter_contracts.as_ref();
                let contract = catalog.for_owner(structure.owner).next()
                    .ok_or_else(|| freeze("borrowed-entry/entry-owner"))?;
                let complete = self.checked_input_use_source_v1(contract)?
                    .ok_or_else(|| format!("{}: owner={:?}",
                        freeze("borrowed-entry/source-use-completion-pending"), structure.owner))?;
                if !Rc::ptr_eq(uses, &complete) { return Err(freeze("static-input/original-use-identity")); }
                let mut actuals = Vec::new();
                let incoming: Box<[_]> = structure.source.source_incoming.entry_rows_v1()
                    .filter(|row| row.callee == structure.owner).collect();
                if incoming.is_empty() {
                    return Err(freeze("borrowed-entry/original-input-not-ready"));
                }
                for call in &incoming {
                    match &call.source {
                        super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Instance(target) => {
                            let (selected, signatures) = self.original_instance_input_issuance.get()
                                .ok_or_else(|| freeze("borrowed-entry/original-issuance-missing"))?;
                            if self.checked_completed_original_instance_target_arguments_v1(target, selected, catalog, signatures)?.is_none() {
                                if crate::config::env::builder_debug_enabled() {
                                    eprintln!("[entry-input] owner={:?} call={:?} pending={:?}", structure.owner, call.call,
                                        self.typed_object_input_completion_diagnostic_v1(structure.owner));
                                }
                                return Err(freeze("borrowed-entry/original-input-not-ready"));
                            }
                        }
                        super::super::borrowed_formal_uses::BorrowedIncomingSourceV1::Static(original) => {
                            self.checked_completed_static_expression_input_or_else_v1(
                                original,
                                |missing| {
                                    if crate::config::env::builder_debug_enabled() {
                                        eprintln!("[entry-input] owner={:?} static-call={:?}", structure.owner, call.call);
                                    }
                                    let refusal = freeze("borrowed-entry/original-input-not-ready");
                                    let arguments: Vec<_> = original.argument_sites().iter().enumerate().collect();
                                    Err(format!(
                                        "{refusal}: call={:?}, arguments={arguments:?}, missing={missing}",
                                        original.call_site()
                                    ))
                                },
                            )?;
                        }
                        _ => return Err(freeze("borrowed-entry/incoming-source-identity")),
                    }
                    let row = self.borrowed_formal_actuals.get(&call.call)
                        .ok_or_else(|| freeze("borrowed-entry/actuals-missing"))?.as_ref().map_err(Clone::clone)?;
                    row.ordered_arguments_for_v1(call)?;
                    let mut represented = BTreeSet::new();
                    if row.opaque_actuals.iter().any(|actual| {
                        let identity = (actual.ordinal, actual.formal);
                        !structure.formals.contains(&identity) || !represented.insert(identity)
                    }) || structure.formals.iter().any(|identity| {
                        domains.get(&identity.1).is_none_or(|sum| sum.object_class_v1().is_some()) && !represented.contains(identity)
                    }) {
                        // Finite scalar input is represented by its checked
                        // ordered argument source and retained domain. It need
                        // not masquerade as an opaque object actual; object
                        // formals still require their exact actual row.
                        return Err(freeze("borrowed-entry/incoming-formals"));
                    }
                    actuals.push((&call.call, row.opaque_actuals.as_ref()));
                }
                let domains = if *tagged {
                    structure.formals.iter()
                        .filter(|(_, formal)| self.has_checked_carrier_integer_entry_v1(structure.source, *formal))
                        .map(|(ordinal, formal)| BorrowedFormalDomainV1::from_checked_carrier_entry_v1(*ordinal, *formal))
                        .collect()
                } else {
                    structure.formals.iter().map(|(ordinal, binding)| {
                        let domain = domains.get(binding).ok_or_else(|| freeze("borrowed-entry/domain-formal"))?;
                        Ok(BorrowedFormalDomainV1::from_source_v1(*ordinal, *binding, Rc::clone(domain)))
                    }).collect::<Result<Vec<_>, String>>()?.into_boxed_slice()
                };
                (domains, incoming, BorrowedEntryActualsV1::Executable(actuals.into_boxed_slice()))
            }
        };
        Ok(BorrowedOrdinaryEntrySourceRefV1 {
            owner: structure.owner, formals: structure.formals, source: structure.source,
            domains, evidence: structure.evidence, incoming_rows, incoming,
        })
    }

    pub(super) fn borrowed_ordinary_entry_structure_v1(
        &self,
        input: &SelectedCallableLoweringInputRefV1<'_>,
    ) -> Result<Option<BorrowedEntryStructureV1<'_>>, String> {
        if !matches!(input.semantic(), SelectedCallableSemanticRefV1::Ordinary) {
            return Ok(None);
        }
        let crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key) = input.selected_key()
        else {
            return Ok(None);
        };
        let receiver_required = match key.namespace() {
            hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod => true,
            hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod => false,
            _ => return Ok(None),
        };
        let has_receiver = input.source().function().declaration_sites().any(|site| {
            matches!(
                site,
                crate::mir::resolved_semantics::SourceBindingSiteV1::Receiver
            )
        });
        if has_receiver != receiver_required {
            return Err(freeze("borrowed-entry/source-mode-shape"));
        }
        let parameters = input.parameter_contracts().collect::<Vec<_>>();
        if !parameters
            .iter()
            .any(|(_, _, kind)| kind.is_ordinary_borrowed_handle()
                || kind.is_exact_text_v1() && matches!(key.namespace(),
                    hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod))
        {
            return Ok(None);
        }
        if !self
            .completion_index
            .get(&input.source().owner())
            .is_some_and(|row| {
                row.as_ref()
                    .is_ok_and(|completion| completion.owner() == input.source().owner())
            })
        {
            return Err(freeze("borrowed-entry/foreign-source-loan"));
        }
        self.borrowed_entry_structure_for_contract(input.source().owner(), &parameters)
    }


}

impl OrdinaryNewClaimLedgerV1 {
    /// Only source-scope staging consumes the structure. Object/field consumers
    /// continue to require their original completed use/actual products.
    pub(crate) fn stage_borrowed_ordinary_entry_structure_v1(
        &self, input: &SelectedCallableLoweringInputRefV1<'_>,
    ) -> Result<Option<Box<[(u32, BindingRefV1)]>>, String> {
        let Some(structure) = self.borrowed_ordinary_entry_structure_v1(input)? else { return Ok(None) };
        let formals = structure.formals.clone();
        if matches!(structure.evidence, EntryStructureEvidenceV1::Uses(_)) {
            let entry = self.finish_borrowed_entry_source_v1(structure)?;
            self.stage_borrowed_entry_field_reads_v1(&entry, input)?;
        }
        Ok(Some(formals))
    }
}

#[path = "ordinary_new_borrowed_formal_entry_finite.rs"]
mod finite;
pub(crate) use finite::BorrowedFormalDomainV1;
