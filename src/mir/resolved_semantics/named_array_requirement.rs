//! Conditional source contract for a named Array receiver, never provider proof.
//! The package co-seals the declaration inventories with the resolver ledger.
use super::{
    BindingRefV1, OwnerSourceReadsV1, FunctionOwnerIdV1,
    NamedArrayAppendOnlySourceV1, NamedArrayEmptyTransferSourceV1, OwnedExprSiteV1,
    ResolvedAssignmentSourceV1, ResolvedAssignmentTargetV1, ResolvedLexicalRefV1,
    ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1, SourceStmtSiteV1,
    VerifiedResolvedMethodCallSourceV1, VerifiedResolverCoreMethodCallableContractV1,
};
use crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1;
use crate::parser::ParserOrdinaryBoxSourceCoverageV1;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NamedArrayRequirementIssueV1 {
    ForeignCall,
    UnsupportedReceiver,
    InitializerMissing,
    AmbiguousInitializer,
    ConstructionMissing,
    NotNamedArray,
    DeclarationCollision,
    DuplicateDeclaration,
    ConstructorShape,
    ReassignedReceiver,
    ValueDemand,
    ArgumentShape,
    TextSourceMissing { push: OwnedExprSiteV1 },
}

/// Exact original named construction identity, not a provider capability.
/// Both write and read source consumers borrow this same issuer; operation,
/// element ownership and physical representation remain separate requirements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedArrayConstructionSourceV1 {
    owner: FunctionOwnerIdV1,
    construction: SourceExprSiteV1,
    binding: BindingRefV1,
    /// An Array literal's ordered element expressions; `None` for `new ArrayBox()`.
    literal_elements: Option<Box<[SourceExprSiteV1]>>,
}

impl NamedArrayConstructionSourceV1 {
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }
    pub(crate) fn construction(&self) -> &SourceExprSiteV1 {
        &self.construction
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn literal_elements(&self) -> Option<&[SourceExprSiteV1]> {
        self.literal_elements.as_deref()
    }

    pub(crate) fn issue(
        ledger: &OwnerSourceReadsV1<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        use NamedArrayRequirementIssueV1 as E;
        if call.owner() != ledger.owner()
            || !ledger
                .method_calls()
                .any(|(site, row)| site == call.site() && std::ptr::eq(row, call))
        {
            return Err(E::ForeignCall);
        }
        let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
            call.receiver()
        else {
            return Err(E::UnsupportedReceiver);
        };
        if ledger.variable_ref(call.receiver_site())
            != Some(ResolvedLexicalRefV1::Local(binding))
        {
            return Err(E::UnsupportedReceiver);
        }
        Self::issue_for_binding(ledger, binding, ordinary, brands)
    }

    /// The same original construction identity, independent of a get/push call.
    /// This supplies no provider, element, ownership-transfer or End capability.
    pub(crate) fn issue_for_binding(
        ledger: &OwnerSourceReadsV1<'_>,
        binding: BindingRefV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        let source = Self::issue_allocation_v1(ledger, binding, ordinary, brands)?;
        // Only a counted local holder owns an Array literal's acquisition.
        if source.literal_elements.is_some() {
            return Err(NamedArrayRequirementIssueV1::ConstructionMissing);
        }
        if ledger.assignment_targets().any(|(_, target)| matches!(target,
            ResolvedAssignmentTargetV1::BindingRebind(actual) if *actual == binding)) {
            return Err(NamedArrayRequirementIssueV1::ReassignedReceiver);
        }
        Ok(source)
    }

    /// Does this exact borrowed actual reach an original lexical Array allocation?
    pub(crate) fn reaches_allocation_v1(
        ledger: &OwnerSourceReadsV1<'_>,
        read: &SourceExprSiteV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> bool {
        use super::source_value_flow::SourceValueOriginV1;
        let Some(ResolvedLexicalRefV1::Local(binding)) = ledger.variable_ref(read) else {
            return false;
        };
        let Some(origins) = ledger.lexical_read_origins_v1(read, binding) else {
            return false;
        };
        let Some(origin) = SourceValueOriginV1::single_expression_v1(&origins) else {
            return false;
        };
        ledger.initializer_relations()
            .filter(|local| local.initializer_site() == Some(origin))
            .any(|local| Self::issue_allocation_v1(ledger, local.binding(), ordinary, brands)
                .is_ok_and(|source| source.literal_elements.is_none()))
    }

    pub(crate) fn issue_allocation_v1(
        ledger: &OwnerSourceReadsV1<'_>,
        binding: BindingRefV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        use NamedArrayRequirementIssueV1 as E;
        if binding.owner() != ledger.owner() { return Err(E::UnsupportedReceiver); }
        let mut initializers = ledger
            .initializer_relations()
            .filter(|row| row.binding() == binding);
        let initializer = initializers.next().ok_or(E::InitializerMissing)?;
        if initializers.next().is_some() {
            return Err(E::AmbiguousInitializer);
        }
        let construction_site = initializer.initializer_site().ok_or(E::ConstructionMissing)?;
        Self::issue_original_allocation_v1(ledger, binding, construction_site,
            initializer.declared_type_name(), ordinary, brands)
    }

    pub(super) fn issue_write_allocation_v1(
        ledger: &OwnerSourceReadsV1<'_>,
        write: super::ResolvedLocalWriteV1<'_>,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        use NamedArrayRequirementIssueV1 as E;
        if (write.replacement.is_some() && !write.is_direct_root())
            || ledger.declaration_binding(write.declaration) != Some(write.binding)
        {
            return Err(E::ConstructionMissing);
        }
        let initializer = ledger.initializer_relations().find(|row| row.binding() == write.binding)
            .ok_or(E::InitializerMissing)?;
        if write.replacement.is_some() && initializer.declared_type_name().is_some() {
            return Err(E::ConstructionMissing);
        }
        Self::issue_original_allocation_v1(ledger, write.binding, write.value,
            initializer.declared_type_name(), ordinary, brands)
    }

    fn issue_original_allocation_v1(
        ledger: &OwnerSourceReadsV1<'_>,
        binding: BindingRefV1,
        construction_site: &SourceExprSiteV1,
        declared_type: Option<&str>,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        use NamedArrayRequirementIssueV1 as E;
        // An Array literal is the same original acquisition, read from its
        // own source row; its elements are its LiteralAppend sources.
        if let Some(elements) = ledger.array_literal_source(construction_site) {
            // An annotated local keeps its typed Array route.
            if declared_type.is_some() {
                return Err(E::ConstructionMissing);
            }
            return Ok(Self {
                owner: ledger.owner(),
                construction: construction_site.clone(),
                binding,
                literal_elements: Some(elements.into()),
            });
        }
        let construction = ledger
            .construction_source(construction_site)
            .ok_or(E::ConstructionMissing)?;
        if hakorune_runtime::runtime::CoreBoxId::from_name(construction.class())
            != Some(hakorune_runtime::runtime::CoreBoxId::Array)
        {
            return Err(E::NotNamedArray);
        }
        if ordinary
            .row_for(construction.class())
            .map_err(|_| E::DuplicateDeclaration)?
            .is_some()
            || brands.contains_name(construction.class())
        {
            return Err(E::DeclarationCollision);
        }
        if !construction.arguments().is_empty() || !construction.field_initializers().is_empty() {
            return Err(E::ConstructorShape);
        }
        Ok(Self {
            owner: ledger.owner(),
            construction: construction_site.clone(),
            binding,
            literal_elements: None,
        })
    }
}

/// Must survive lowering until the actual backend discharges this requirement.
/// Owning this row alone does not authorize a physical Array representation.
#[derive(Debug)]
pub(crate) struct NamedArrayConstructionRequirementV1 {
    source: NamedArrayConstructionSourceV1,
    call: SourceExprSiteV1,
    argument: SourceExprSiteV1,
}

impl NamedArrayConstructionRequirementV1 {
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.source.owner()
    }
    pub(crate) fn construction(&self) -> &SourceExprSiteV1 {
        self.source.construction()
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.source.binding()
    }
    pub(crate) fn call(&self) -> &SourceExprSiteV1 {
        &self.call
    }
    pub(crate) fn argument(&self) -> &SourceExprSiteV1 {
        &self.argument
    }

    pub(crate) fn issue<'row>(
        ledger: &OwnerSourceReadsV1<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        core_method: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: super::CallableValueResultSourcesV1<'_, '_>,
    ) -> Result<Self, NamedArrayRequirementIssueV1> {
        use NamedArrayRequirementIssueV1 as E;
        let source = NamedArrayConstructionSourceV1::issue(ledger, call, ordinary, brands)?;
        if !ledger
            .source_site_inventory()
            .contains_statement(&SourceStmtSiteV1::from_node(call.site().node().clone()))
        {
            return Err(E::ValueDemand);
        }
        let [argument] = call.arguments() else {
            return Err(E::ArgumentShape);
        };
        if call.arity() != 1 || argument.ordinal() != 0 {
            return Err(E::ArgumentShape);
        }
        if !ledger
            .value_source_at(argument.site(), core_method, result_sources)
            .is_some_and(|proof| proof.is_text())
        {
            return Err(E::TextSourceMissing {
                push: OwnedExprSiteV1::new(ledger.owner(), call.site().clone()),
            });
        }
        Ok(Self {
            source,
            call: call.site().clone(),
            argument: argument.site().clone(),
        })
    }
}

/// Original LOCAL holder identity for the source Home walk. Element support,
/// when selected, stays anchored to the same structural source.
#[derive(Debug, Clone)]
pub(crate) struct NamedArrayHolderSourceLoanV1 {
    construction: NamedArrayConstructionSourceV1,
    share: Option<(BindingRefV1, OwnedExprSiteV1)>,
    element_contract: Option<Rc<NamedArrayAppendOnlySourceV1>>,
    append_only: Option<Rc<NamedArrayAppendOnlySourceV1>>,
    empty_transfer: Option<NamedArrayEmptyTransferSourceV1>,
}
impl PartialEq for NamedArrayHolderSourceLoanV1 {
    fn eq(&self, other: &Self) -> bool {
        self.construction == other.construction
            && self.share == other.share
            && self.empty_transfer == other.empty_transfer
            && match (&self.element_contract, &other.element_contract) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && match (&self.append_only, &other.append_only) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}
impl Eq for NamedArrayHolderSourceLoanV1 {}
impl NamedArrayHolderSourceLoanV1 {
    /// Is the append statement at `site` one this holder of `binding` issued?
    pub(crate) fn issued_append_v1(&self, binding: BindingRefV1, site: &OwnedExprSiteV1) -> bool {
        binding.owner() == site.owner()
            && self.binding() == binding
            && self.append_candidate(site).is_some()
    }

    pub(in crate::mir) fn from_element_contract(holder: Rc<NamedArrayAppendOnlySourceV1>) -> Self {
        Self {
            construction: holder.construction().clone(),
            share: None,
            element_contract: Some(holder),
            append_only: None,
            empty_transfer: None,
        }
    }
    pub(in crate::mir) fn from_construction(
        construction: NamedArrayConstructionSourceV1,
        empty_transfer: Option<NamedArrayEmptyTransferSourceV1>,
    ) -> Self {
        Self { construction, share: None, element_contract: None, append_only: None, empty_transfer }
    }
    pub(in crate::mir) fn from_append_only(
        construction: NamedArrayConstructionSourceV1,
        append_only: Rc<NamedArrayAppendOnlySourceV1>,
    ) -> Self {
        Self { construction, share: None, element_contract: None, append_only: Some(append_only), empty_transfer: None }
    }
    pub(crate) fn proves_empty_transfer(
        &self, assignment: &ResolvedAssignmentSourceV1,
        destination: BindingRefV1, field: &str,
    ) -> bool {
        self.element_contract.is_none() && self.append_only.is_none() && self.empty_transfer.as_ref().is_some_and(|source|
            source.matches_transfer(&self.construction, assignment, destination, field))
    }
    pub(crate) fn has_element_contract(&self) -> bool { self.element_contract.is_some() }
    pub(crate) fn owns_plain_values_v1(&self) -> bool {
        self.element_contract.is_none()
            && self.append_only.as_ref().is_some_and(|source| source.is_value_append() || source.is_counted_local_v1())
    }

    pub(crate) fn is_counted_local_v1(&self) -> bool {
        self.append_only.as_ref().is_some_and(|source| source.is_counted_local_v1())
    }

    /// A counted local whose slots own child Arrays.
    pub(crate) fn owns_counted_arrays_v1(&self) -> bool {
        self.owns_plain_values_v1()
            && self.append_only.as_ref().is_some_and(|source| source.holds_arrays_v1())
    }

    /// The fresh literal the write at `site` moves into its slot.
    pub(crate) fn child_literal_v1(&self, site: &SourceExprSiteV1) -> Option<&Rc<super::ArrayLiteralV1>> {
        self.append_only.as_ref()?.write_row_v1(site)?.child()
    }

    /// An Array literal acquisition whose elements are all child literals.
    pub(crate) fn literal_child_elements_v1(&self) -> Option<Vec<super::ArrayLiteralElementV1>> {
        self.construction.literal_elements()?.iter()
            .map(|element| Some(super::ArrayLiteralElementV1::Array(Rc::clone(self.child_literal_v1(element)?))))
            .collect::<Option<Vec<_>>>()
            .filter(|elements| !elements.is_empty())
    }

    /// The original parent and leaf sites in depth-first source order.
    pub(crate) fn literal_value_elements_v1(&self) -> Vec<(SourceExprSiteV1, SourceExprSiteV1)> {
        let mut sites = Vec::new();
        if let Some(children) = self.literal_child_elements_v1() {
            for child in &children {
                child.expression_sites_v1(&mut sites);
            }
        } else {
            sites.extend(self.construction.literal_elements().unwrap_or_default().iter()
                .map(|element| (self.construction.construction().clone(), element.clone())));
        }
        sites
    }

    /// The Array literal's element count when this holder's acquisition is a literal.
    pub(crate) fn literal_element_count_v1(&self) -> Option<usize> {
        self.construction.literal_elements().map(<[_]>::len)
    }

    pub(super) fn with_share_v1(&self, binding: BindingRefV1, site: OwnedExprSiteV1) -> Option<Self> {
        self.is_counted_local_v1().then(|| Self { share: Some((binding, site)), ..self.clone() })
    }

    pub(crate) fn share_v1(&self) -> Option<&(BindingRefV1, OwnedExprSiteV1)> { self.share.as_ref() }

    pub(crate) fn original_allocation_v1(&self) -> Self { Self { share: None, ..self.clone() } }

    pub(crate) fn owns_counted_maps_v1(&self) -> bool {
        self.append_only.as_ref().is_some_and(|source| source.is_counted_map_append_v1())
    }

    pub(crate) fn counted_map_read_index_v1(&self, call: &VerifiedResolvedMethodCallSourceV1) -> Option<i64> {
        if !self.owns_counted_maps_v1() || call.owner() != self.binding().owner() {
            return None;
        }
        self.append_only.as_ref()?.reads().iter().find(|read|
            std::ptr::eq(read.source().as_ref(), call))?.integer()
    }

    pub(crate) fn append_map_binding_v1(&self, call: &OwnedExprSiteV1) -> Option<BindingRefV1> {
        (call.owner() == self.binding().owner()).then_some(())?;
        self.append_only.as_ref()?.append_map_binding_v1(call.site())
    }

    pub(crate) fn has_complete_use_inventory_v1(&self) -> bool {
        self.has_element_contract() || self.owns_plain_values_v1() || self.owns_counted_maps_v1()
    }

    pub(crate) fn has_text_marker_v1(&self, call: &OwnedExprSiteV1) -> bool {
        call.owner() == self.binding().owner()
            && self.append_only.as_ref().is_some_and(|source| source.has_text_marker_v1(call.site()))
    }

    /// The original write row of `call`: its surface (Push, Set, Insert) and index.
    pub(crate) fn write_row_v1(
        &self,
        call: &OwnedExprSiteV1,
    ) -> Option<&super::named_array_append_only_source::NamedArrayAppendSourceV1> {
        (call.owner() == self.binding().owner()).then_some(())?;
        self.append_only.as_ref()?.write_row_v1(call.site())
    }

    pub(crate) fn append_carrier_producer_v1(&self, call: &OwnedExprSiteV1) -> Option<&SourceExprSiteV1> {
        (call.owner() == self.binding().owner()).then_some(())?;
        self.append_only.as_ref()?.carrier_producer_v1(call.site())
    }

    pub(crate) fn accepts_plain_read_v1(&self, call: &VerifiedResolvedMethodCallSourceV1) -> bool {
        if !self.owns_plain_values_v1() || call.owner() != self.binding().owner()
            || call.receiver() != ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(self.binding()))
        {
            return false;
        }
        self.append_only.as_ref().is_some_and(|source| {
            source.has_count_v1(call.site()) || source.reads().iter().any(|read| std::ptr::eq(read.source().as_ref(), call))
        })
    }

    pub(crate) fn is_text_copy_v1(&self) -> bool {
        self.element_contract.is_none()
            && self
                .append_only
                .as_ref()
                .is_some_and(|source| source.is_text_copy())
    }
    pub(crate) fn is_exact_empty_transfer_v1(&self) -> bool {
        self.element_contract.is_none() && self.append_only.is_none() && self.empty_transfer.is_some()
    }
    pub(crate) fn original_append_sites_v1(&self) -> Vec<OwnedExprSiteV1> {
        let rows = self.append_only.as_ref().map(|source| source.appends())
            .or_else(|| self.element_contract.as_ref().map(|row| row.appends()));
        rows.into_iter().flatten().map(|row|
            OwnedExprSiteV1::new(self.binding().owner(), row.call().clone())).collect()
    }
    pub(crate) fn append_candidate_is_null_v1(&self, call: &OwnedExprSiteV1) -> Option<bool> {
        if call.owner() != self.binding().owner() { return None; }
        self.element_contract.as_ref()
            .and_then(|row| row.appends().iter().find(|append| append.call() == call.site())
                .map(|append| append.null_candidate()))
            .or_else(|| self.append_only.as_ref()?.append_candidate_is_null_v1(call.site()))
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.share.as_ref().map_or(self.construction.binding(), |(binding, _)| *binding)
    }
    pub(in crate::mir) fn construction_site(&self) -> &SourceExprSiteV1 {
        self.construction.construction()
    }
    pub(crate) fn construction(&self) -> OwnedExprSiteV1 {
        OwnedExprSiteV1::new(self.construction.owner(), self.construction_site().clone())
    }
    pub(crate) fn append_candidate(&self, call: &OwnedExprSiteV1) -> Option<OwnedExprSiteV1> {
        if call.owner() != self.binding().owner() {
            return None;
        }
        let candidate = self.element_contract.as_ref()
            .and_then(|row| row.appends().iter().find(|append| append.call() == call.site())
                .map(|append| append.candidate()))
            .or_else(|| self.append_only.as_ref()?.append_candidate_v1(call.site()))?;
        Some(OwnedExprSiteV1::new(call.owner(), candidate.clone()))
    }
    pub(crate) fn append_receiver_v1(
        &self,
        call: &OwnedExprSiteV1,
    ) -> Option<SourceExprSiteV1> {
        if call.owner() != self.binding().owner() {
            return None;
        }
        self.element_contract
            .as_ref()
            .and_then(|row| {
                row.appends()
                    .iter()
                    .find(|append| append.call() == call.site())
                    .map(|append| append.receiver().clone())
            })
            .or_else(|| {
                self.append_only
                    .as_ref()?
                    .appends()
                    .iter()
                    .find(|append| append.call() == call.site())
                    .map(|append| append.receiver().clone())
            })
    }
}
