//! Finite source-domain selection and alias/entry correspondence.
//! Nominal object inputs keep the existing Uses owner and its actual checks.
use super::*;

/// Complete canonical alternatives for one original borrowed formal. Equality
/// includes source identity; equal reissued alternatives are not the same loan.
#[derive(Debug, Clone)]
pub(crate) struct BorrowedFormalDomainV1 {
    ordinal: u32,
    binding: BindingRefV1,
    evidence: BorrowedFormalDomainEvidenceV1,
}

#[derive(Debug, Clone)]
enum BorrowedFormalDomainEvidenceV1 {
    Source(Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>),
    CallerIntegerCheck,
}
impl BorrowedFormalDomainV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn from_source_v1(ordinal: u32, binding: BindingRefV1, sum: Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>) -> Self {
        Self { ordinal, binding, evidence: BorrowedFormalDomainEvidenceV1::Source(sum) }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn from_checked_carrier_entry_v1(ordinal: u32, binding: BindingRefV1) -> Self {
        Self { ordinal, binding, evidence: BorrowedFormalDomainEvidenceV1::CallerIntegerCheck }
    }
    fn original_sum(&self) -> Option<&Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1>> {
        match &self.evidence {
            BorrowedFormalDomainEvidenceV1::Source(sum) => Some(sum),
            BorrowedFormalDomainEvidenceV1::CallerIntegerCheck => None,
        }
    }
    pub(in crate::mir) fn ordinal(&self) -> u32 { self.ordinal }
    pub(in crate::mir) fn binding(&self) -> BindingRefV1 { self.binding }
    pub(in crate::mir) fn caller_integer_check(&self) -> bool {
        matches!(self.evidence, BorrowedFormalDomainEvidenceV1::CallerIntegerCheck)
    }
    pub(in crate::mir) fn text_only(&self) -> bool {
        self.original_sum().is_some_and(|sum| sum.text_only())
    }
    pub(in crate::mir) fn permits_text_actual_v1(&self) -> bool {
        self.original_sum().is_some_and(|sum| sum.alternatives().contains(&crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1::Text))
    }
    pub(in crate::mir) fn permits_integer_actual_v1(&self) -> bool {
        self.caller_integer_check()
            || self.original_sum().is_some_and(|sum| sum.alternatives().contains(&crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1::SignedI64))
    }
    pub(in crate::mir) fn signed_only(&self) -> bool {
        self.caller_integer_check() || self.original_sum().is_some_and(|sum| sum.signed_only())
    }
    pub(in crate::mir) fn bool_only(&self) -> bool {
        self.original_sum().is_some_and(|sum| sum.bool_only())
    }
    pub(in crate::mir) fn single_object_class_v1(&self) -> Option<&str> {
        let values = self.original_sum()?.alternatives();
        if values.len() != 1 { return None; }
        match values.first()? {
            crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1::Object(class) => Some(class),
            _ => None,
        }
    }
    pub(in crate::mir) fn finite_alternatives_v1(&self) -> Option<&BTreeSet<crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1>> {
        let sum = self.original_sum()?;
        sum.finite_input().then(|| sum.alternatives())
    }
    pub(in crate::mir) fn corroborates_finite_read_v1(&self, read: &crate::mir::normal_callable_semantic_package::FiniteEntryReadV1) -> bool {
        read.requirement().formal() == (self.ordinal, self.binding)
            && self.original_sum().is_some_and(|sum| read.corroborates_finite_domain_v1(sum))
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_sum_v1(&self) -> &Rc<crate::mir::resolved_semantics::source_value_class::SourceValueSumV1> {
        self.original_sum().expect("source input domain")
    }
}
impl PartialEq for BorrowedFormalDomainV1 {
    fn eq(&self, other: &Self) -> bool {
        self.ordinal == other.ordinal && self.binding == other.binding
            && match (self.original_sum(), other.original_sum()) {
                (Some(left), Some(right)) => Rc::ptr_eq(left, right),
                (None, None) => true,
                _ => false,
            }
    }
}
impl Eq for BorrowedFormalDomainV1 {}

impl OrdinaryNewClaimLedgerV1 {
    /// A complete original source-use cohort can select input preparation;
    /// only the existing finisher can promote its actuals to executable input.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn original_object_input_parameter_frame_v1(
        &self, source: &PreparedBorrowedFormalIngressV1, owner: FunctionOwnerIdV1,
    ) -> Result<bool, String> {
        if let Some(contract) = self.original_parameter_contracts.as_ref().for_owner(owner).next()
            .filter(|row| row.mode == crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod) {
            if let Some(structure) = self.finite_entry_for_owner_v1(owner)? {
                if !std::ptr::eq(source, structure.source) { return Err(freeze("borrowed-entry/foreign-source-loan")); }
                return Ok(self.checked_input_use_source_v1(contract)?.is_some());
            }
        }
        Ok(super::super::owner_view::checked_original_instance_parameter_frame_v1(
            source, self.original_parameter_contracts.as_ref(), owner)?.is_some())
    }

    /// Preparation borrows only original receiver identity and the installed
    /// entry correspondence. Finished Call validation still closes all actuals.
    pub(crate) fn prepared_entry_receiver_matches_source_v1(
        &self, target: &LexicalInstanceCallSourceTargetV1,
    ) -> Result<bool, String> {
        if target.stored_receiver().is_some() || target.is_self_receiver() { return Ok(false); }
        let owner = target.call_site().owner();
        let binding = target.receiver_binding()?;
        let Some(structure) = self.finite_entry_for_owner_v1(owner)? else {
            return self.borrowed_entry_receiver_matches_class_v1(owner, binding, target.target().owner());
        };
        let Some(formal) = structure.evidence.original_object_receiver_v1(structure.source, owner, target)?
            else { return Ok(false); };
        let entries = self.borrowed_ordinary_entry_values_v1(owner)?;
        structure.check_finite_entry_values_v1(&entries)?;
        Ok(entries.iter().filter(|(_, root, _)| *root == formal).count() == 1)
    }

    /// A source domain selects only structural entry work. Unsupported uses
    /// remain unfulfilled; this is never an executable incoming projection.
    pub(super) fn finite_input_entry_structure_v1<'a>(
        source: &'a PreparedBorrowedFormalIngressV1,
        catalog: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        owner: FunctionOwnerIdV1,
        parameters: &[(u32, BindingRefV1, CallableParameterContractKindV1)],
        nominal_sibling_structure: bool,
        allow_tagged: bool,
        carrier_input: bool,
        original_static_return: bool,
    ) -> Result<Option<BorrowedEntryStructureV1<'a>>, String> {
        use super::super::borrowed_formal_uses::BorrowedIncomingSourceV1;
        use crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1 as Mode;
        let mut matching = catalog.for_owner(owner);
        let Some(contract) = matching.next() else { return Ok(None) };
        if matching.next().is_some() { return Err(freeze("borrowed-entry/original-contract-duplicate")); }
        let namespace = match contract.mode {
            Mode::StaticBoxMethod => hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod,
            Mode::InstanceBoxMethod => hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod,
        };
        let borrowed: Vec<_> = contract.parameters.iter()
            .filter(|row| row.kind.is_ordinary_borrowed_handle()).collect();
        let dynamic_return = source.original_dynamic_return_request_v1(owner);
        let tagged = contract.mode == Mode::StaticBoxMethod
            && (carrier_input || allow_tagged && source.has_tagged_static_input_v1(owner, &contract.parameters));
        let mut domains = BTreeMap::new();
        if !tagged {
            // The source read lender uses this SAME full original membership.
            // One Text formal cannot select an ungrounded sibling or grant entry.
            let Some(sums) = source.lend_original_input_sums_v1(&contract.parameters) else { return Ok(None) };
            // Existing Uses/Object owners keep authority. A complete original
            // mixed cohort with no legacy draft can lend structural membership
            // for sibling reads; it never selects finite executable input work.
            let finite_return = (dynamic_return || original_static_return)
                && sums.iter().all(|sum| sum.finite_input());
            let nominal = sums.iter().any(|sum| sum.object_class_v1().is_some());
            // Ownership is declared, while the same closed source SUM still proves
            // each actual's class. This structural view grants no entry transfer.
            let owned_nominal = borrowed.iter().any(|formal| formal.takes_declared_object_v1())
                && borrowed.iter().zip(&sums).all(|(formal, sum)| {
                    if formal.takes_declared_object_v1() {
                        matches!(&formal.kind, CallableParameterContractKindV1::DeclaredObject(expected)
                            if sum.nullable_object_class_v1() == Some((expected.as_ref(), false)))
                    } else { sum.finite_input() }
                });
            if nominal && !owned_nominal && (!nominal_sibling_structure || contract.mode != Mode::InstanceBoxMethod
                || source.source_definition_for(owner).is_some()
                || !sums.iter().any(|sum| sum.alternatives().contains(
                    &super::super::borrowed_formal_source::SourceValueAlternativeV1::Text))
                || !sums.iter().all(|sum| sum.finite_input() || sum.object_class_v1().is_some())) {
                return Ok(None);
            }
            let text_requested = sums.iter().any(|sum| sum.alternatives().contains(
                &super::super::borrowed_formal_source::SourceValueAlternativeV1::Text));
            // Original Text domains select the same finite source structure even
            // when a legacy Uses definition exists. Full uses and incoming still
            // require their original proof; non-Text owners keep that selection.
            if !finite_return && !text_requested && !owned_nominal
                && (source.definitions.contains_key(&owner) || source.target_static.contains_key(&owner)) {
                return Ok(None);
            }
            // Preserve the existing Text refusal boundary. New scalar families
            // select only a complete original cohort, never one convenient formal.
            if !finite_return && !text_requested && !owned_nominal && ((contract.mode == Mode::StaticBoxMethod
                && source.is_scalar_only_static_input_v1(owner)) || sums.is_empty() || !sums.iter().all(|sum| sum.finite_input())) { return Ok(None); }
            let uses = source.original_formal_uses_v1(owner)?;
            if !finite_return && !text_requested && !owned_nominal && !source.original_finite_forward_input_request_v1(owner)
                && !uses.scalar_expression_use_requested_v1() { return Ok(None); }
            for (formal, sum) in borrowed.iter().zip(sums) {
                if !sum.finite_input()
                    && !((nominal_sibling_structure || owned_nominal && formal.takes_declared_object_v1())
                        && sum.object_class_v1().is_some()) {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[input-domain] finite owner={owner:?} formal={:?} alternatives={:?}", formal.binding, sum.alternatives());
                    }
                    return Err(freeze("borrowed-entry/finite-domain-unclosed"));
                }
                domains.insert(formal.binding, sum);
            }
        }
        if parameters.len() != contract.parameters.len()
            || parameters.iter().zip(&contract.parameters).enumerate().any(|(index, ((ordinal, binding, kind), original))|
                *ordinal as usize != index || *ordinal != original.ordinal || *binding != original.binding
                    || binding.owner() != owner || kind != &original.kind)
            || !source.source_incoming.source_registered_owners_v1().contains(&owner)
            || source.source_incoming.sum_vetoed_owners_v1().contains(&owner) {
            return Err(freeze("borrowed-entry/finite-source-contract"));
        }
        let uses = Rc::clone(source.original_formal_uses_v1(owner)?);
        if !uses.matches_contract(contract) { return Err(freeze("borrowed-entry/original-use-contract")); }
        let mut originals = source.source_incoming.source_rows_v1()
            .filter(|row| row.callee == owner).peekable();
        let Some(first) = originals.peek() else { return Err(freeze("borrowed-entry/finite-incoming-missing")) };
        let first_source = first.source.as_loan()?;
        let mut sites = BTreeSet::new();
        for row in originals {
            let original = row.source.as_loan()?;
            if original.call_site() != &row.call || original.callee_owner() != owner
                || original.target_batch_slot() != contract.batch_slot || original.target() != first_source.target()
                || original.namespace() != namespace || original.declaration_mode() != contract.mode
                || original.target().namespace() != namespace
                || original.target().arity() as usize != contract.parameters.len()
                || original.argument_sites().len() != contract.parameters.len()
                || row.arguments.len() != borrowed.len() || !sites.insert(row.call.clone())
                || row.arguments.iter().zip(&borrowed).any(|((ordinal, site, formal), expected)|
                    *ordinal != expected.ordinal || *formal != expected.binding
                        || original.argument_sites().get(*ordinal as usize) != Some(site)) {
                return Err(freeze("borrowed-entry/finite-incoming-identity"));
            }
            match &row.source {
                BorrowedIncomingSourceV1::Static(original) => {
                    if original.parameters() != contract.parameters.as_ref() {
                        return Err(freeze("borrowed-entry/finite-incoming-identity"));
                    }
                }
                // The original target was corroborated before affine lexical
                // issuance consumed its preparation. This retained incoming
                // loan, not the spent preparation slot, owns source identity.
                BorrowedIncomingSourceV1::Instance(_) => {}
                BorrowedIncomingSourceV1::SelectedStored { target, .. } => {
                    if !row.source.bind_selected_v1(target)?.same_source(&row.source) {
                        return Err(freeze("borrowed-entry/finite-incoming-source-drift"));
                    }
                }
                BorrowedIncomingSourceV1::PendingStored(_) => return Err(freeze("borrowed-entry/finite-incoming-kind")),
            }
            // Only the matching namespace can corroborate this source. A
            // failed Static lookup is not contradictory Instance evidence.
            if let Some(retained) = source.source_incoming.static_observations().get(&row.call) {
                match &row.source {
                    BorrowedIncomingSourceV1::Static(original) => {
                        if !Rc::ptr_eq(retained.as_ref().map_err(Clone::clone)?, original) {
                            return Err(freeze("borrowed-entry/finite-incoming-source-drift"));
                        }
                    }
                    _ if retained.is_ok() => return Err(freeze("borrowed-entry/finite-incoming-source-drift")),
                    _ => {},
                }
            }
        }
        let incoming = source.source_incoming.entry_rows_v1()
            .filter(|row| row.callee == owner).collect();
        Ok(Some(BorrowedEntryStructureV1 {
            owner, source,
            formals: borrowed.iter().map(|row| (row.ordinal, row.binding)).collect(),
            evidence: EntryStructureEvidenceV1::OriginalInputs { uses, incoming, domains, tagged },
        }))
    }

}

impl EntryStructureEvidenceV1<'_> {
    /// The same original read and resolved Instance target qualify both source
    /// use coverage and the completed receiver domain. No MIR class is a source.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_entry) fn original_object_receiver_v1(
        &self, source: &PreparedBorrowedFormalIngressV1, owner: FunctionOwnerIdV1,
        expected: &LexicalInstanceCallSourceTargetV1,
    ) -> Result<Option<BindingRefV1>, String> {
        let Self::OriginalInputs { uses, domains, .. } = self else { return Ok(None); };
        let call = expected.call_site();
        let site = expected.receiver_site();
        let binding = expected.receiver_binding()?;
        let class = expected.target().owner();
        if call.owner() != owner || binding.owner() != owner {
            return Err(freeze("static-input/qualified-use-identity"));
        }
        let Some(formal) = uses.roots().get(&binding) else { return Ok(None); };
        // Source-only calls have not joined the executable/legacy projection.
        // Lend their original target from the same retained source census.
        let mut incoming = source.source_incoming.source_rows_v1().filter(|row| &row.call == call);
        let Some(original) = incoming.next() else { return Ok(None); };
        let target = original.source.require_instance()?;
        if incoming.next().is_some() || target != expected || target.call_site() != call || target.callee_owner() != original.callee {
            return Err(freeze("static-input/qualified-use-identity"));
        }
        if target.stored_receiver().is_some() || target.is_self_receiver()
            || target.receiver_binding()? != binding || target.receiver_site() != site
            || target.target().owner() != class
            || !uses.reads().any(|(at, reference)| at == site
                && *reference == crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding))
            || domains.get(formal).is_none_or(|sum| sum.object_class_v1() != Some(class)) {
            return Ok(None);
        }
        Ok(Some(*formal))
    }
}

impl BorrowedEntryStructureV1<'_> {
    /// This is a canonical source-domain loan, never completed actual/use proof.
    pub(in super::super) fn finite_domain_for_formal_v1(&self, ordinal: u32, formal: BindingRefV1)
        -> Result<&Rc<super::super::borrowed_formal_source::SourceValueSumV1>, String> {
        let EntryStructureEvidenceV1::OriginalInputs { domains, .. } = &self.evidence else {
            return Err(freeze("borrowed-text-entry/finite-structure-required"));
        };
        if !self.formals.contains(&(ordinal, formal)) { return Err(freeze("borrowed-text-entry/structural-formal")); }
        domains.get(&formal).ok_or_else(|| freeze("borrowed-text-entry/domain-missing"))
    }

    /// Borrow the selected structure's original domain without completing its
    /// actuals. Existing Uses owners retain their full use/actual final proof.
    pub(in super::super) fn source_domain_for_formal_v1(&self, ordinal: u32, formal: BindingRefV1)
        -> Result<Rc<super::super::borrowed_formal_source::SourceValueSumV1>, String> {
        if matches!(self.evidence, EntryStructureEvidenceV1::OriginalInputs { tagged: false, .. }) {
            return self.finite_domain_for_formal_v1(ordinal, formal).map(Rc::clone);
        }
        // A source-only view of an individual operation is independent of
        // the installed parameter transport. Tagged parameters publish no
        // finite domain and do not check an integer tag on entry.
        if !self.formals.contains(&(ordinal, formal))
            || !self.source.source_incoming.source_registered_owners_v1().contains(&self.owner)
            || self.source.source_incoming.sum_vetoed_owners_v1().contains(&self.owner) {
            return Err(freeze("borrowed-text-entry/structural-formal"));
        }
        let sum = self.source.lend_source_value_sum_v1(formal)
            .ok_or_else(|| freeze("borrowed-text-entry/domain-missing"))?;
        if !sum.finite_input() {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[input-domain] uses owner={:?} formal={formal:?} alternatives={:?}", self.owner, sum.alternatives());
            }
            return Err(freeze("borrowed-entry/finite-domain-unclosed"));
        }
        Ok(sum)
    }

    pub(in super::super) fn finite_alias_formal_v1(&self,
        initializer: &crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
        source_binding: Option<BindingRefV1>,
    ) -> Result<Option<BindingRefV1>, String> {
        let EntryStructureEvidenceV1::OriginalInputs { uses, .. } = &self.evidence else { return Err(freeze("borrowed-alias/finite-structure-required")); };
        let formal = uses.initializer_entry_alias_v1(initializer, source_binding)
            .map_err(|_| freeze("borrowed-alias/source-identity"))?;
        if formal.is_some_and(|formal| !self.formals.iter().any(|(_, root)| *root == formal)) {
            return Err(freeze("borrowed-alias/entry-formal"));
        }
        Ok(formal)
    }
    pub(in super::super) fn check_finite_alias_source_v1(&self, site: &OwnedExprSiteV1,
        declaration: &crate::mir::resolved_semantics::SourceBindingSiteV1,
        binding: BindingRefV1, source_binding: BindingRefV1, formal: BindingRefV1,
    ) -> Result<(), String> {
        let EntryStructureEvidenceV1::OriginalInputs { uses, .. } = &self.evidence else { return Err(freeze("borrowed-alias/finite-structure-required")); };
        let mut originals = uses.initializers().filter(|row| row.binding() == binding && row.declaration_site() == declaration);
        let original = originals.next().ok_or_else(|| freeze("borrowed-alias/source-copy-missing"))?;
        if originals.next().is_some() || site.owner() != self.owner || original.initializer_site() != Some(site.site())
            || self.finite_alias_formal_v1(original, Some(source_binding))? != Some(formal) {
            return Err(freeze("borrowed-alias/source-identity"));
        }
        Ok(())
    }

    pub(in super::super) fn check_finite_entry_values_v1(
        &self, rows: &[(u32, BindingRefV1, crate::mir::ValueId)],
    ) -> Result<(), String> {
        if rows.len() != self.formals.len()
            || rows.iter().zip(self.formals.iter()).any(|((ordinal, binding, _), formal)| (*ordinal, *binding) != *formal)
            || rows.iter().map(|(_, _, value)| *value).collect::<BTreeSet<_>>().len() != rows.len() {
            return Err(freeze("borrowed-entry/finite-entry-values-identity"));
        }
        let roots = match &self.evidence {
            EntryStructureEvidenceV1::OriginalInputs { uses, incoming, domains, tagged } => {
                if incoming.is_empty()
                    || (*tagged && !domains.is_empty())
                    || (!*tagged && (domains.len() != rows.len()
                        || rows.iter().any(|(_, binding, _)| !domains.contains_key(binding)))) {
                    return Err(freeze("borrowed-entry/finite-entry-values-identity"));
                }
                uses.roots().keys().copied().collect::<BTreeSet<_>>()
            }
            EntryStructureEvidenceV1::Uses(view) => {
                if view.incoming.iter().any(|call| call.arguments.len() != rows.len()
                    || call.arguments.iter().zip(rows).any(|((ordinal, _, formal), (expected, binding, _))|
                        ordinal != expected || formal != binding)) {
                    return Err(freeze("borrowed-entry/finite-entry-values-identity"));
                }
                view.definition.origins.values().copied().collect()
            }
        };
        if roots != rows.iter().map(|(_, binding, _)| *binding).collect() {
            return Err(freeze("borrowed-entry/finite-entry-values-identity"));
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    /// Original finite Instance membership selects preparation only. Completion,
    /// all use purposes and executable incoming remain separate prerequisites.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn original_finite_instance_input_request_v1(
        source: &PreparedBorrowedFormalIngressV1,
        catalog: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        owner: FunctionOwnerIdV1,
    ) -> Result<bool, String> {
        let mut contracts = catalog.for_owner(owner);
        let Some(contract) = contracts.next() else { return Ok(false) };
        if contracts.next().is_some() { return Err(freeze("borrowed-entry/original-contract-duplicate")); }
        if contract.mode != crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod { return Ok(false); }
        Self::original_finite_input_use_request_v1(source, catalog, owner)
    }

    /// Select the existing finite input's full-use responsibility, independently
    /// of body/actual completion. Admitted Uses owners retain their original authority.
    pub(in crate::mir::normal_callable_semantic_package) fn original_finite_input_use_request_v1(
        source: &PreparedBorrowedFormalIngressV1,
        catalog: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        owner: FunctionOwnerIdV1,
    ) -> Result<bool, String> {
        let mut contracts = catalog.for_owner(owner);
        let Some(contract) = contracts.next() else { return Ok(false) };
        if contracts.next().is_some() { return Err(freeze("borrowed-entry/original-contract-duplicate")); }
        let parameters: Vec<_> = contract.parameters.iter().map(|row| (row.ordinal, row.binding, row.kind.clone())).collect();
        Ok(Self::finite_input_entry_structure_v1(source, catalog, owner, &parameters, false, true, false, false)?.is_some())
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_entry) fn finite_entry_for_owner_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> Result<Option<BorrowedEntryStructureV1<'_>>, String> {
        let source = self.borrowed_formal_source.as_ref()
            .ok_or_else(|| freeze("borrowed-entry/source-missing"))?.as_ref().map_err(Clone::clone)?;
        let Some(contract) = self.original_parameter_contracts.as_ref().iter().find(|row| row.owner == owner) else { return Ok(None) };
        let parameters: Vec<_> = contract.parameters.iter()
            .map(|row| (row.ordinal, row.binding, row.kind.clone())).collect();
        self.selected_finite_input_entry_structure_v1(source, owner, &parameters)
    }

    pub(super) fn selected_finite_input_entry_structure_v1<'a>(
        &'a self,
        source: &'a PreparedBorrowedFormalIngressV1,
        owner: FunctionOwnerIdV1,
        parameters: &[(u32, BindingRefV1, CallableParameterContractKindV1)],
    ) -> Result<Option<BorrowedEntryStructureV1<'a>>, String> {
        let allow_tagged = self.allows_general_tagged_static_input_v1(source, owner);
        let original_static_return = self.has_borrowed_static_return_inputs_v1(source, owner);
        Self::finite_input_entry_structure_v1(
            source, self.original_parameter_contracts.as_ref(), owner, parameters, true,
            allow_tagged, self.uses_carrier_static_inputs_v1(source, owner), original_static_return,
        )
    }

}
