use super::SelectedSourceCoreMethodCallV1;
use crate::mir::builder::{
    CanonicalSameModuleCallableKeyV1, CatalogedBoxMethodPhysicalHeaderProjectionV1,
    SameModuleCallableNamespaceV1, VerifiedSourceBackedDynamicCallableV1,
    VerifiedSourceBackedSameModuleCallableCatalogV1,
};
use crate::mir::callable_parameter_contract::{
    CallableParameterContractKindV1, CallableParameterDeclarationModeV1,
};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1;
use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1,
};
use crate::parser::{ParserNormalProgramSourceLoanRejectV1, ParserNormalProgramSourceLoanV1};
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::mir::source_call_target::VerifiedStaticImportAliasViewV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QualifiedReceiverCatalogAdmissionV1 {
    ImportedAlias,
    DirectCanonicalOwner,
}

/// Owned relation-only handoff for qualified Main method calls.
///
/// This is deliberately not a target, loan, Recipe, ABI, or physical symbol.
/// The lifecycle-owned import view is borrowed while these rows are issued;
/// only the exact relation survives in the package.
#[derive(Debug)]
pub(crate) struct VerifiedQualifiedReceiverCatalogRowV1 {
    caller: CanonicalSameModuleCallableKeyV1,
    site: SourceExprSiteV1,
    receiver: Box<str>,
    canonical_owner: Box<str>,
    declaration_key: CanonicalSameModuleCallableKeyV1,
    selector: Box<str>,
    arity: u32,
    argument_sites: Box<[SourceExprSiteV1]>,
    admission: QualifiedReceiverCatalogAdmissionV1,
}

impl VerifiedQualifiedReceiverCatalogRowV1 {
    pub(crate) fn caller(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.caller
    }

    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }

    pub(crate) fn receiver(&self) -> &str {
        &self.receiver
    }

    pub(crate) fn canonical_owner(&self) -> &str {
        &self.canonical_owner
    }

    pub(crate) fn declaration_key(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.declaration_key
    }

    pub(crate) fn selector(&self) -> &str {
        &self.selector
    }

    pub(crate) const fn arity(&self) -> u32 {
        self.arity
    }

    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        &self.argument_sites
    }

    pub(crate) const fn admission(&self) -> QualifiedReceiverCatalogAdmissionV1 {
        self.admission
    }
}

#[derive(Debug)]
pub(crate) struct VerifiedQualifiedReceiverCatalogRelationV1 {
    rows: Box<[VerifiedQualifiedReceiverCatalogRowV1]>,
    consumed: std::collections::BTreeSet<SourceExprSiteV1>,
}

#[derive(Debug)]
pub(crate) struct QualifiedReceiverCatalogTakeV1 {
    declaration_key: CanonicalSameModuleCallableKeyV1,
    argument_sites: Box<[SourceExprSiteV1]>,
}

impl VerifiedQualifiedReceiverCatalogRelationV1 {
    pub(crate) fn rows(&self) -> &[VerifiedQualifiedReceiverCatalogRowV1] {
        &self.rows
    }

    pub(crate) fn take_for_source(
        &mut self,
        caller: &CanonicalSameModuleCallableKeyV1,
        site: &SourceExprSiteV1,
        receiver: &str,
        selector: &str,
        arity: u32,
    ) -> Result<Option<QualifiedReceiverCatalogTakeV1>, Box<str>> {
        let Some(row) = self.rows.iter().find(|row| row.site() == site) else {
            return Ok(None);
        };
        if row.caller() != caller {
            return Err("[freeze:contract][mir/main-qualified-relation/caller-mismatch]".into());
        }
        if row.receiver() != receiver {
            return Err("[freeze:contract][mir/main-qualified-relation/receiver-mismatch]".into());
        }
        if row.selector() != selector || row.arity() != arity {
            return Err(
                "[freeze:contract][mir/main-qualified-relation/declaration-mismatch]".into(),
            );
        }
        if !self.consumed.insert(site.clone()) {
            return Err("[freeze:contract][mir/main-qualified-relation/already-taken]".into());
        }
        Ok(Some(QualifiedReceiverCatalogTakeV1 {
            declaration_key: row.declaration_key().clone(),
            argument_sites: row.argument_sites().to_vec().into_boxed_slice(),
        }))
    }

    pub(crate) fn finish_empty(&self) -> Result<(), Box<str>> {
        if self.consumed.len() != self.rows.len() {
            return Err(format!(
                "[freeze:contract][mir/main-qualified-relation/residual-rows] consumed={} total={}",
                self.consumed.len(),
                self.rows.len()
            )
            .into());
        }
        Ok(())
    }
}

impl QualifiedReceiverCatalogTakeV1 {
    pub(crate) fn declaration_key(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.declaration_key
    }

    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        &self.argument_sites
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct OwnedCallableParameterContractV1 {
    pub(super) ordinal: u32,
    pub(super) binding: BindingRefV1,
    pub(super) kind: CallableParameterContractKindV1,
    pub(super) nullable_object: bool,
    pub(super) demand: crate::mir::resolved_semantics::HomeDemandV1,
}

impl OwnedCallableParameterContractV1 {
    /// Existing V4 Dynamic dispatch formal codes. Both source admission
    /// and final publication query the same declaration contract.
    pub(super) fn dynamic_dispatch_wire_kind_v1(&self) -> Option<u32> {
        use crate::mir::callable_parameter_contract::CallableParameterContractKindV1 as Kind;
        use crate::mir::resolved_semantics::HomeDemandV1 as Demand;
        match (&self.kind, self.demand) {
            (Kind::OpaqueHandle, Demand::Handle) => Some(0),
            (kind, Demand::Trivial) if kind.is_i64_actual_v1() => Some(1),
            _ => None,
        }
    }

    /// The full source-input domain, not executable argument or entry authority.
    /// Scalar-only calls retain their existing exact-I64 owner.
    pub(super) fn ordinary_source_input_cohort_v1(parameters: &[Self]) -> bool {
        (matches!(parameters, [parameter] if parameter.kind == CallableParameterContractKindV1::OpaqueHandle)
            || parameters.iter().any(Self::takes_declared_object_v1)
            || parameters.iter().any(|parameter| parameter.kind.is_exact_text_v1()))
            && parameters.iter().all(|parameter| parameter.kind.is_ordinary_borrowed_handle()
                || parameter.kind.is_i64_actual_v1() || parameter.kind.is_exact_text_v1())
    }
    pub(super) fn owning_ordinary_source_input_cohort_v1(parameters: &[Self]) -> bool {
        Self::ordinary_source_input_cohort_v1(parameters)
            && parameters.iter().any(Self::takes_declared_object_v1)
    }
    /// An exact construction of the declared class may satisfy take without a move.
    pub(super) fn takes_fresh_construction_v1(
        &self,
        construction: &crate::mir::resolved_semantics::ResolvedNewExpressionSourceV1,
    ) -> bool {
        self.takes_declared_object_v1()
            && construction.field_initializers().is_empty()
            && matches!(&self.kind, CallableParameterContractKindV1::DeclaredObject(class)
                if class.as_ref() == construction.class())
    }
    pub(super) fn takes_declared_object_v1(&self) -> bool {
        self.demand == crate::mir::resolved_semantics::HomeDemandV1::Home
            && matches!(self.kind, CallableParameterContractKindV1::DeclaredObject(_))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct OwnedCallableParameterContractDeclarationV1 {
    pub(super) batch_slot: u32,
    pub(super) owner: FunctionOwnerIdV1,
    pub(super) mode: CallableParameterDeclarationModeV1,
    pub(super) parameters: Box<[OwnedCallableParameterContractV1]>,
}
impl OwnedCallableParameterContractDeclarationV1 {
    pub(super) fn matches_call_signature_v1(
        &self,
        owner: FunctionOwnerIdV1,
        slot: u32,
        mode: CallableParameterDeclarationModeV1,
        arity: usize,
    ) -> bool {
        self.owner == owner && self.batch_slot == slot && self.mode == mode
            && self.parameters.len() == arity
            && self.parameters.iter().enumerate().all(|(index, formal)| {
                formal.ordinal as usize == index && formal.binding.owner() == owner
            })
    }

    pub(super) fn borrows_ordinary_input_v1(&self, formal: &OwnedCallableParameterContractV1) -> bool {
        formal.kind.is_ordinary_borrowed_handle()
            || self.mode == CallableParameterDeclarationModeV1::StaticBoxMethod
                && formal.kind.is_exact_text_v1()
    }
}

/// A declaration row lent by the original parameter catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CallableParameterDeclarationLoanV1 {
    rows: Rc<[OwnedCallableParameterContractDeclarationV1]>,
    index: usize,
}

impl CallableParameterDeclarationLoanV1 {
    pub(super) fn declaration(&self) -> &OwnedCallableParameterContractDeclarationV1 {
        &self.rows[self.index]
    }

    pub(super) fn belongs_to(&self, catalog: &OwnedCallableParameterContractsV1) -> bool {
        Rc::ptr_eq(&self.rows, &catalog.rows)
    }

    pub(super) fn require_from_v1<E>(
        &self,
        catalog: &OwnedCallableParameterContractsV1,
        missing: impl FnOnce() -> E,
        mismatch: impl Fn() -> E,
        formal_drift: impl FnOnce() -> E,
    ) -> Result<&OwnedCallableParameterContractDeclarationV1, E> {
        let declaration = self.declaration();
        if !self.belongs_to(catalog) {
            let supplied = catalog.unique_for_owner(declaration.owner, missing, &mismatch)?;
            if supplied.batch_slot != declaration.batch_slot || supplied.mode != declaration.mode
                || supplied.parameters.len() != declaration.parameters.len()
            {
                return Err(mismatch());
            }
            if supplied.parameters != declaration.parameters {
                return Err(formal_drift());
            }
        }
        Ok(declaration)
    }
}

/// The package's original parameter declarations, in batch traversal order.
#[derive(Debug, Default)]
pub(super) struct OwnedCallableParameterContractsV1 {
    rows: Rc<[OwnedCallableParameterContractDeclarationV1]>,
    by_owner: BTreeMap<FunctionOwnerIdV1, Vec<usize>>,
    by_slot: BTreeMap<u32, Vec<usize>>,
}

impl FromIterator<OwnedCallableParameterContractDeclarationV1> for OwnedCallableParameterContractsV1 {
    fn from_iter<I: IntoIterator<Item = OwnedCallableParameterContractDeclarationV1>>(iter: I) -> Self {
        let rows: Box<[_]> = iter.into_iter().collect();
        let mut by_owner: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut by_slot: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, row) in rows.iter().enumerate() {
            by_owner.entry(row.owner).or_default().push(index);
            by_slot.entry(row.batch_slot).or_default().push(index);
        }
        Self { rows: rows.into(), by_owner, by_slot }
    }
}

impl std::ops::Deref for OwnedCallableParameterContractsV1 {
    type Target = [OwnedCallableParameterContractDeclarationV1];

    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

impl<'a> IntoIterator for &'a OwnedCallableParameterContractsV1 {
    type Item = &'a OwnedCallableParameterContractDeclarationV1;
    type IntoIter = std::slice::Iter<'a, OwnedCallableParameterContractDeclarationV1>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.iter()
    }
}

impl OwnedCallableParameterContractsV1 {
    pub(super) fn retain_declaration_v1(
        &self,
        declaration: &OwnedCallableParameterContractDeclarationV1,
    ) -> Option<CallableParameterDeclarationLoanV1> {
        let index = *self.by_owner.get(&declaration.owner)?.iter()
            .find(|&&index| std::ptr::eq(&self.rows[index], declaration))?;
        Some(CallableParameterDeclarationLoanV1 { rows: Rc::clone(&self.rows), index })
    }

    pub(super) fn declarations(&self) -> &Rc<[OwnedCallableParameterContractDeclarationV1]> {
        &self.rows
    }

    pub(super) fn for_owner(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> impl Iterator<Item = &OwnedCallableParameterContractDeclarationV1> {
        self.by_owner.get(&owner).into_iter().flatten().map(|&index| &self.rows[index])
    }

    pub(super) fn for_batch_slot(&self, slot: u32) -> impl Iterator<Item = &OwnedCallableParameterContractDeclarationV1> {
        self.by_slot.get(&slot).into_iter().flatten().map(|&index| &self.rows[index])
    }

    pub(super) fn unique_for_owner<E>(
        &self,
        owner: FunctionOwnerIdV1,
        missing: impl FnOnce() -> E,
        duplicate: impl FnOnce() -> E,
    ) -> Result<&OwnedCallableParameterContractDeclarationV1, E> {
        let mut rows = self.for_owner(owner);
        let row = rows.next().ok_or_else(missing)?;
        if rows.next().is_some() {
            return Err(duplicate());
        }
        Ok(row)
    }
}

impl OwnedCallableParameterContractDeclarationV1 {
    /// Existing strict scalar input family. This selects no actuals, entry,
    /// result, or execution permission; those still require their own proofs.
    pub(in crate::mir::normal_callable_semantic_package) fn has_exact_i64_parameters_v1(&self) -> bool {
        self.parameters.iter().all(|formal| matches!(formal.kind,
            crate::mir::callable_parameter_contract::CallableParameterContractKindV1::ExactTrivial(
                crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1::I64)))
    }
}


/// The sole owned pre-Builder semantic package for one complete callable batch.
///
/// This product is deliberately non-`Clone` and has no consuming parts API.
/// Later stages must transform it whole instead of pairing a foreign batch,
/// parameter catalog, Dynamic candidate, or private batch slot.
#[derive(Debug)]
pub(crate) struct VerifiedNormalCallableSemanticPackageV1 {
    pub(super) original_static_call_results:
        Rc<super::qualified_static_call_claim::OriginalStaticCallResultRowsV1>,
    #[cfg(test)]
    pub(super) source_static_claims_for_test:
        super::qualified_static_call_claim::QualifiedStaticCallClaimIndexV1,
    pub(super) root_execution: NormalRootExecutionPackageStateV1,
    pub(super) catalog: VerifiedSourceBackedSameModuleCallableCatalogV1,
    pub(super) app_main_root: Option<super::app_main_relation::VerifiedAppMainRootRelationV1>,
    pub(super) batch: VerifiedResolvedCallableSemanticBatchV1,
    pub(super) direct_call_loans: Option<super::direct_call_loan::DirectCallDispositionLoansV1>,
    pub(super) map_read_facts: super::map_read_fact::MapReadFactsV1,
    pub(super) ordinary_new_claim_ledger:
        std::rc::Rc<super::ordinary_new_coseal::OrdinaryNewClaimLedgerV1>,
    pub(super) instance_constructors:
        super::instance_constructor_semantic::VerifiedInstanceConstructorSemanticBatchV1,
    pub(super) selected: Rc<super::selected_mapping::VerifiedSelectedCallableBatchMapV1>,
    pub(super) parameter_contracts: Rc<OwnedCallableParameterContractsV1>,
    pub(super) result_contracts: super::result_contract::VerifiedCallableResultContractCohortV1,
    pub(super) physical_signature:
        Rc<super::physical_signature::VerifiedCallablePhysicalSignatureCohortV1>,
    pub(super) declared_instance_call_locators:
        super::declared_instance_locator::DeclaredInstanceCallPackageLocatorDispositionV1,
    pub(super) physical_header: super::physical_header::VerifiedCallablePhysicalHeaderCohortV1,
    pub(super) dynamic: NormalCallableDynamicProjectionV1,
    pub(super) dynamic_physical_header: Option<CatalogedBoxMethodPhysicalHeaderProjectionV1>,
    pub(super) source_core_method_calls: BTreeMap<
        crate::mir::builder::SelectedNormalCallableKeyV1,
        BTreeMap<crate::mir::resolved_semantics::SourceExprSiteV1, SelectedSourceCoreMethodCallV1>,
    >,
    /// Birth-side `me.<field> = new ArrayBox()` provider bindings issued with
    /// field-resident named-array requirements. Keyed by the owning `birth`
    /// source identity; the lowering state consumes each site exactly once.
    pub(super) named_array_field_providers:
        super::core_method_source::NamedArrayFieldProviderTableV1,
    pub(super) app_main_qualified_receiver_catalog:
        Option<VerifiedQualifiedReceiverCatalogRelationV1>,
}

#[derive(Debug)]
pub(super) enum NormalRootExecutionPackageStateV1 {
    Prepared(crate::mir::builder::PreparedAdmittedNormalRootExpansionV1),
    MovedToLowering,
}

#[derive(Debug)]
pub(super) enum NormalCallableDynamicProjectionV1 {
    ValidUnselected,
    Selected {
        batch_slot: u32,
        _owner: FunctionOwnerIdV1,
        source: Rc<VerifiedSourceBackedDynamicCallableV1>,
        completion: VerifiedFunctionCompletionV1,
        result: Option<crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1>,
    },
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub(in crate::mir) enum NormalCallableDynamicProjectionRefV1<'package> {
    ValidUnselected,
    Selected {
        completion: &'package VerifiedFunctionCompletionV1,
    },
}

impl VerifiedNormalCallableSemanticPackageV1 {
    pub(crate) fn issue_app_main_qualified_receiver_catalog_relation(
        &self,
        imports: &VerifiedStaticImportAliasViewV1<'_>,
    ) -> Result<Option<VerifiedQualifiedReceiverCatalogRelationV1>, Box<str>> {
        let Some(app_main) = self.catalog.catalog().source_backed_app_main() else {
            return Ok(None);
        };
        if !imports.is_branded_by(self.catalog.catalog()) {
            return Err("[freeze:contract][mir/main-import-view/catalog-brand]".into());
        }
        if !self.batch.has_app_main_free_static_candidate() {
            return Ok(None);
        }
        let Some(main_root) = self.app_main_root.as_ref() else {
            return Ok(None);
        };
        let main_slot = main_root.batch_slot();
        let caller = app_main.catalog_key().clone();
        // An arity-bearing app main never takes a relation row here;
        // qualified static calls in it belong to the static result
        // publication owner instead.
        if caller.arity() != 0 {
            return Ok(None);
        }
        // Match the actual Main consumer: co-sealed Static packets already
        // select the ordinary root owner, so no unused exact-scalar recipe is
        // issued for that same source. The packet and final collector remain
        // responsible for every call; missing proof never selects this route.
        let static_local_route = self
            .batch
            .with_lowering_input(main_slot, |input| {
                self.ordinary_new_claim_ledger
                    .has_routed_static_local_for_owner_v1(input.owner())
            })
            .map_err(|error| format!("[mir/main-import-view/static-route-input] {error:?}"))?
            .map_err(|error| error.into_boxed_str())?;
        let typed_static_route = self.batch.with_lowering_input(main_slot, |input|
            self.direct_call_loans.as_ref().is_some_and(|loans| loans.has_static_execution_for_owner_v1(input.owner())))
            .map_err(|error| format!("[mir/main-import-view/static-execution-input] {error:?}"))?;
        if static_local_route || typed_static_route {
            return Ok(None);
        }
        let mut rows = Vec::new();
        self.batch
            .with_lowering_input(main_slot, |input| {
                let ledger = input
                    .forest()
                    .callable_source_ledger(input.owner())
                    .map_err(|error| format!("[mir/main-import-view/ledger] {error:?}"))?;
                for (site, call) in ledger.method_calls() {
                    if call.receiver() != ResolvedMethodCallReceiverSourceV1::QualifiedUnbound {
                        continue;
                    }
                    let Some(identity) = call.qualified_receiver_identity() else {
                        return Err(
                            "[freeze:contract][mir/main-import-view/missing-receiver-identity]"
                                .to_owned(),
                        );
                    };
                    let receiver = identity.source_name();
                    if receiver.is_empty() || matches!(receiver, "__mir__" | "__repl" | "mem") {
                        return Err(
                            "[freeze:contract][mir/main-import-view/reserved-receiver]".to_owned()
                        );
                    }
                    let (admission, canonical_owner) = match imports.canonical_owner(receiver) {
                        Some(owner) => (QualifiedReceiverCatalogAdmissionV1::ImportedAlias, owner),
                        None => (
                            QualifiedReceiverCatalogAdmissionV1::DirectCanonicalOwner,
                            receiver,
                        ),
                    };
                    let Some(declaration) = self.catalog.catalog().declaration_for(
                        SameModuleCallableNamespaceV1::StaticBoxMethod,
                        canonical_owner,
                        call.selector(),
                        usize::try_from(call.arity()).map_err(|_| {
                            "[freeze:contract][mir/main-import-view/arity-overflow]".to_owned()
                        })?,
                    ) else {
                        return Err(
                            "[freeze:contract][mir/main-import-view/declaration-mismatch]"
                                .to_owned(),
                        );
                    };
                    if declaration.key().namespace()
                        != SameModuleCallableNamespaceV1::StaticBoxMethod
                        || declaration.key().owner() != canonical_owner
                        || declaration.key().name() != call.selector()
                        || declaration.key().arity() != call.arity()
                    {
                        return Err(
                            "[freeze:contract][mir/main-import-view/declaration-shape]".to_owned()
                        );
                    }
                    let selected_key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
                        declaration.key().clone(),
                    );
                    let Some(batch_slot) = self.selected.batch_slot(&selected_key) else {
                        return Err(
                            "[freeze:contract][mir/main-import-view/selected-header-missing]"
                                .to_owned(),
                        );
                    };
                    if self
                        .physical_header
                        .row(batch_slot, &self.result_contracts)
                        .is_none()
                    {
                        return Err(
                            "[freeze:contract][mir/main-import-view/selected-header-missing]"
                                .to_owned(),
                        );
                    }
                    let exact_i64_params = self
                        .parameter_contracts
                        .iter()
                        .find(|row| row.batch_slot == batch_slot)
                        .is_some_and(|row| {
                            row.parameters.iter().all(|parameter| {
                                parameter.kind
                                    == CallableParameterContractKindV1::ExactTrivial(
                                        ExactTrivialParameterAbiV1::I64,
                                    )
                            })
                        });
                    // R17: the header row names the result kind (I64 or Bool); only the
                    // exact-i64 inputs are required here.
                    if !exact_i64_params {
                        return Err(
                            "[freeze:contract][mir/main-import-view/selected-header-not-exact-i64]"
                                .to_owned(),
                        );
                    }
                    let argument_sites = call
                        .arguments()
                        .iter()
                        .enumerate()
                        .map(|(index, argument)| {
                            if argument.ordinal() != index as u32 {
                                return Err(
                                    "[freeze:contract][mir/main-import-view/argument-ordinal]"
                                        .to_owned(),
                                );
                            }
                            Ok(argument.site().clone())
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    if argument_sites.len() != call.arity() as usize {
                        return Err(
                            "[freeze:contract][mir/main-import-view/argument-cardinality]"
                                .to_owned(),
                        );
                    }
                    rows.push(VerifiedQualifiedReceiverCatalogRowV1 {
                        caller: caller.clone(),
                        site: site.clone(),
                        receiver: receiver.into(),
                        canonical_owner: canonical_owner.into(),
                        declaration_key: declaration.key().clone(),
                        selector: call.selector().into(),
                        arity: call.arity(),
                        argument_sites: argument_sites.into_boxed_slice(),
                        admission,
                    });
                }
                Ok::<_, String>(())
            })
            .map_err(|error| format!("[mir/main-import-view/batch] {error:?}"))??;
        Ok(Some(VerifiedQualifiedReceiverCatalogRelationV1 {
            rows: rows.into_boxed_slice(),
            consumed: std::collections::BTreeSet::new(),
        }))
    }

    pub(crate) fn retain_app_main_qualified_receiver_catalog(
        &mut self,
        relation: VerifiedQualifiedReceiverCatalogRelationV1,
    ) -> Result<(), Box<str>> {
        if self
            .app_main_qualified_receiver_catalog
            .replace(relation)
            .is_some()
        {
            return Err("[freeze:contract][mir/main-import-view/duplicate-relation]".into());
        }
        Ok(())
    }

    pub(crate) fn map_read_facts(&self) -> &super::map_read_fact::MapReadFactsV1 {
        &self.map_read_facts
    }

    pub(in crate::mir) fn take_root_execution(
        &mut self,
    ) -> Result<crate::mir::builder::PreparedAdmittedNormalRootExpansionV1, ()> {
        match std::mem::replace(
            &mut self.root_execution,
            NormalRootExecutionPackageStateV1::MovedToLowering,
        ) {
            NormalRootExecutionPackageStateV1::Prepared(root) => Ok(root),
            NormalRootExecutionPackageStateV1::MovedToLowering => Err(()),
        }
    }

    pub(crate) fn source_ast(&self) -> &crate::ast::ASTNode {
        self.batch.source_ast()
    }

    pub(crate) fn with_normal_program_source_loan<R>(
        &self,
        callback: impl for<'source> FnOnce(ParserNormalProgramSourceLoanV1<'source>) -> R,
    ) -> Result<R, ParserNormalProgramSourceLoanRejectV1> {
        self.batch.with_normal_program_source_loan(callback)
    }

    /// Borrow the declaration catalog that is owned by this same source
    /// package.  Lookup issuers use this accessor together with the package's
    /// HRTB source loan, so a foreign catalog cannot be supplied independently.
    pub(crate) fn declaration_catalog(
        &self,
    ) -> &crate::mir::builder::VerifiedSameModuleCallableDeclarationCatalogV1 {
        self.catalog.catalog()
    }

    /// The same catalog owns both complete declarations and the co-sealed
    /// physical omission cohort. Publication must borrow them together.
    pub(crate) fn source_backed_callable_catalog(
        &self,
    ) -> &crate::mir::builder::VerifiedSourceBackedSameModuleCallableCatalogV1 {
        &self.catalog
    }

    pub(crate) fn instance_constructors(
        &self,
    ) -> &super::instance_constructor_semantic::VerifiedInstanceConstructorSemanticBatchV1 {
        &self.instance_constructors
    }

    #[cfg(test)]
    pub(super) fn declared_instance_call_locators(
        &self,
    ) -> &super::declared_instance_locator::DeclaredInstanceCallPackageLocatorDispositionV1 {
        &self.declared_instance_call_locators
    }

    #[cfg(test)]
    pub(in crate::mir) fn ordinary_new_claim_ledger_for_test(&self) -> Rc<super::OrdinaryNewClaimLedgerV1> {
        Rc::clone(&self.ordinary_new_claim_ledger)
    }

    #[cfg(test)]
    pub(crate) fn batch(&self) -> &VerifiedResolvedCallableSemanticBatchV1 {
        &self.batch
    }

    #[cfg(test)]
    pub(crate) fn has_direct_call_loan(&self) -> bool {
        self.direct_call_loans.is_some()
    }

    pub(crate) fn selected_callable_sources(
        &self,
    ) -> &crate::mir::builder::VerifiedSelectedNormalCallableSourceInventoryV1 {
        self.catalog.catalog().selected_source_inventory()
    }

    pub(crate) fn omitted_closed_app_static_key(
        &self,
        key: &crate::mir::builder::CanonicalSameModuleCallableKeyV1,
    ) -> bool {
        self.catalog.omitted_closed_app_static_key(key)
    }

    #[cfg(test)]
    pub(crate) fn parameter_declaration_count(&self) -> usize {
        self.parameter_contracts.len()
    }

    #[cfg(test)]
    pub(crate) fn parameter_count(&self) -> usize {
        self.parameter_contracts
            .iter()
            .map(|row| row.parameters.len())
            .sum()
    }

    #[cfg(test)]
    pub(crate) fn physical_signature(
        &self,
    ) -> &super::physical_signature::VerifiedCallablePhysicalSignatureCohortV1 {
        &self.physical_signature
    }

    #[cfg(test)]
    pub(in crate::mir) fn dynamic_projection(&self) -> NormalCallableDynamicProjectionRefV1<'_> {
        match &self.dynamic {
            NormalCallableDynamicProjectionV1::ValidUnselected => {
                NormalCallableDynamicProjectionRefV1::ValidUnselected
            }
            NormalCallableDynamicProjectionV1::Selected { completion, .. } => {
                NormalCallableDynamicProjectionRefV1::Selected { completion }
            }
        }
    }
}

/// Deliberately unverified copies for malformed-catalog tests only.
#[cfg(test)]
pub(super) fn parameter_catalog_for_drift_test(
    source: &[OwnedCallableParameterContractDeclarationV1],
) -> Vec<OwnedCallableParameterContractDeclarationV1> {
    source
        .iter()
        .map(|row| OwnedCallableParameterContractDeclarationV1 {
            batch_slot: row.batch_slot,
            owner: row.owner,
            mode: row.mode,
            parameters: row
                .parameters
                .iter()
                .map(|formal| OwnedCallableParameterContractV1 {
                    ordinal: formal.ordinal,
                    binding: formal.binding,
                    kind: formal.kind.clone(),
                    nullable_object: formal.nullable_object,
                    demand: formal.demand,
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        })
        .collect()
}
