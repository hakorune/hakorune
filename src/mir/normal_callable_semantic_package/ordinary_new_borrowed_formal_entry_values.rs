//! Physical formal correspondence retained by the original ordinary ledger.
use super::*;

impl BorrowedOrdinaryEntrySourceRefV1<'_> {
    /// The already qualified entry lends global agreement or its original
    /// declared class. A source-only inferred view additionally requires the
    /// nonempty executable incoming already checked by the same entry owner.
    /// Passive/SelectedTagged declarations grant no inferred view.
    pub(crate) fn formal_object_view(
        &self,
        formal: BindingRefV1,
    ) -> Result<Option<&super::super::borrowed_formal_source::BorrowedFormalObjectViewV1>, String> {
        if !self.formals.iter().any(|(_, binding)| *binding == formal) {
            return Err(freeze("borrowed-entry/object-view-formal"));
        }
        if let Some(view) = self.source.formal_object_view(formal) {
            return Ok(Some(view));
        }
        let executable = matches!(&self.incoming,
            BorrowedEntryActualsV1::Executable(rows) if !rows.is_empty());
        if let Some(view) = self.source.source_object_view_v1(formal)?
            .filter(|view| view.is_declared() || executable) {
            return Ok(Some(view));
        }
        let Some(view) = self.source.field_source_object_view_v1(formal)? else {
            return Ok(None);
        };
        let BorrowedEntryActualsV1::Executable(rows) = &self.incoming else {
            return Ok(None);
        };
        if rows.is_empty() || rows.len() != self.incoming_rows.len() {
            return Ok(None);
        }
        let mut formals = self.formals.iter().filter(|(_, binding)| *binding == formal);
        let Some((ordinal, _)) = formals.next() else { return Ok(None); };
        if formals.next().is_some() { return Err(freeze("borrowed-entry/actuals-identity")); }
        let mut seen = BTreeSet::new();
        for original in self.incoming_rows.iter() {
            if original.callee != self.owner || !seen.insert(&original.call) {
                return Err(freeze("borrowed-entry/actuals-identity"));
            }
            let mut matches = rows.iter().filter(|(call, _)| **call == original.call);
            let Some((_, actuals)) = matches.next() else { return Ok(None); };
            if matches.next().is_some() || actuals.len() != original.arguments.len() {
                return Ok(None);
            }
            for ((expected_ordinal, site, expected_formal), actual) in
                original.arguments.iter().zip(actuals.iter()) {
                if *expected_ordinal != actual.ordinal || *site != actual.site
                    || *expected_formal != actual.formal {
                    return Err(freeze("borrowed-entry/actuals-identity"));
                }
            }
            let mut candidates = actuals.iter().filter(|actual| actual.ordinal == *ordinal && actual.formal == formal);
            let Some(actual) = candidates.next() else { return Ok(None); };
            if candidates.next().is_some() { return Err(freeze("borrowed-entry/actuals-identity")); }
            if !incoming::actual_object_class_agrees_v1(self.source, actual, view)? {
                return Err(freeze("borrowed-entry/object-view-drift"));
            }
        }
        Ok(Some(view))
    }
}
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::insert_free_v1;
use crate::mir::ValueId;
use std::rc::Rc;

type EntryValues = Box<[(u32, BindingRefV1, ValueId)]>;

#[path = "ordinary_new_borrowed_field_write_guards.rs"]
mod field_write_guards;
#[path = "ordinary_new_borrowed_array_set_physical.rs"]
mod array_set_physical;

/// Physical observations of this already-selected entry, not source products.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedOrdinaryEntryPhysicalV1 {
    pub(in crate::mir::normal_callable_semantic_package) values: Result<EntryValues, String>,
    array_sets: BTreeMap<OwnedExprSiteV1, array_set_physical::ArraySetObservationV1>,
    write_guards: BTreeMap<crate::mir::resolved_semantics::SourceNodeSiteV1, field_write_guards::GuardObservationV1>,
    aliases:
        BTreeMap<BindingRefV1, std::rc::Rc<alias_materialization::BorrowedAliasMaterializationV1>>,
    comparisons:
        BTreeMap<ValueId, std::rc::Rc<compare_materialization::BorrowedCompareMaterializationV1>>,
    integer_checks: BTreeMap<OwnedExprSiteV1, Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>>,
    multiplications:
        BTreeMap<ValueId, std::rc::Rc<mul_materialization::BorrowedMulMaterializationV1>>,
    multiplication_consumers: Option<
        BTreeMap<ValueId, [Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>; 2]>,
    >,
    carrier_consumers: Option<
        BTreeMap<
            (OwnedExprSiteV1, OwnedExprSiteV1),
            (
                std::rc::Rc<BorrowedCompareCarrierOperandLoanV1>,
                Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
            ),
        >,
    >,
    comparison_consumers: Option<
        BTreeMap<
            ValueId,
            (
                Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
                Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
            ),
        >,
    >,
    literal_consumers:
        Option<BTreeMap<ValueId, Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>>>,
    integer_literals: BTreeMap<
        ValueId,
        std::rc::Rc<integer_literal::BorrowedCompareIntegerLiteralMaterializationV1>,
    >,
}

impl OrdinaryNewClaimLedgerV1 {
    fn record_borrowed_materialization_v1<T>(
        &self,
        owner: FunctionOwnerIdV1,
        value: ValueId,
        record: T,
        slot: impl for<'a> FnOnce(&'a mut BorrowedOrdinaryEntryPhysicalV1, &T)
            -> Option<&'a mut BTreeMap<ValueId, Rc<T>>>,
        missing: &str,
        duplicate: &str,
    ) -> Result<Rc<T>, String> {
        let mut entries = self.borrowed_entry_values.borrow_mut();
        let entry = entries.get_mut(&owner).ok_or_else(|| freeze(missing))?;
        let records = slot(entry, &record).ok_or_else(|| freeze(duplicate))?;
        let std::collections::btree_map::Entry::Vacant(slot) = records.entry(value) else {
            return Err(freeze(duplicate));
        };
        let record = Rc::new(record);
        slot.insert(Rc::clone(&record));
        Ok(record)
    }

    fn record_validated_consumers_v1<T>(
        &self,
        owner: FunctionOwnerIdV1,
        consumers: T,
        slot: impl FnOnce(&mut BorrowedOrdinaryEntryPhysicalV1) -> &mut Option<T>,
        missing: &str,
        duplicate: &str,
    ) -> Result<(), String> {
        let mut entries = self.borrowed_entry_values.borrow_mut();
        let entry = entries.get_mut(&owner).ok_or_else(|| freeze(missing))?;
        let slot = slot(entry);
        if slot.is_some() {
            return Err(freeze(duplicate));
        }
        *slot = Some(consumers);
        Ok(())
    }
}

fn require_consumer_coverage_v1<'a, K: Ord, P, C>(
    producers: &BTreeMap<K, P>,
    consumers: Option<&'a BTreeMap<K, C>>,
    missing: &str,
    coverage: &str,
) -> Result<&'a BTreeMap<K, C>, String> {
    let consumers = consumers.ok_or_else(|| freeze(missing))?;
    if !consumers.keys().eq(producers.keys()) {
        return Err(freeze(coverage));
    }
    Ok(consumers)
}

#[path = "ordinary_new_borrowed_alias_materialization.rs"]
mod alias_materialization;
pub(in crate::mir) use alias_materialization::BorrowedCompareCarrierOperandLoanV1;

#[path = "ordinary_new_borrowed_compare_integer_literal.rs"]
mod integer_literal;
pub(crate) use integer_literal::BorrowedCompareIntegerLiteralLoanV1;
pub(in crate::mir) use integer_literal::BorrowedCompareIntegerLiteralMaterializationV1;

#[path = "ordinary_new_borrowed_compare_materialization.rs"]
mod compare_materialization;
pub(in crate::mir) use compare_materialization::BorrowedCompareMaterializationV1;
pub(crate) use compare_materialization::BorrowedCompareSourceLoanV1;

#[path = "ordinary_new_borrowed_mul_materialization.rs"]
mod mul_materialization;
pub(in crate::mir) use mul_materialization::{
    BorrowedMulMaterializationV1, BorrowedMulSourceLoanV1,
};

#[path = "ordinary_new_borrowed_compare_carrier_consumers.rs"]
mod carrier_consumers;
#[path = "ordinary_new_borrowed_compare_consumers.rs"]
mod compare_consumers;
#[path = "ordinary_new_borrowed_compare_literal_consumers.rs"]
mod literal_consumers;

impl OrdinaryNewClaimLedgerV1 {
    /// A borrowed formal may be used as an instance-call receiver without
    /// acquiring an owned Home. Return true only when the completed entry
    /// source proves this exact formal's original object class.
    pub(crate) fn borrowed_entry_receiver_matches_class_v1(
        &self,
        owner: FunctionOwnerIdV1,
        binding: BindingRefV1,
        expected_class: &str,
    ) -> Result<bool, String> {
        let catalog = self.original_parameter_contracts.as_ref();
        let mut contracts = catalog.for_owner(owner);
        let Some(contract) = contracts.next() else { return Ok(false) };
        if contracts.next().is_some() {
            return Err(freeze("borrowed-entry/original-contract-duplicate"));
        }
        let Some(formal) = contract.parameters.iter().find(|row| row.binding == binding) else {
            return Ok(false);
        };
        if !formal.kind.is_ordinary_borrowed_handle() {
            return Ok(false);
        }
        let parameters = contract.parameters.iter()
            .map(|row| (row.ordinal, row.binding, row.kind.clone()))
            .collect::<Vec<_>>();
        let Some(entry) = self.borrowed_entry_source_for_contract(owner, &parameters)? else {
            return Ok(false);
        };
        if !entry.formals().contains(&(formal.ordinal, binding)) {
            return Ok(false);
        }
        if let Some(view) = entry.formal_object_view(binding)? {
            return Ok(view.class() == expected_class);
        }
        // Completed incoming lends its original singleton domain, without
        // fabricating a legacy object view or inferring from a physical tag.
        Ok(entry.formal_domain_v1(formal.ordinal, binding)?
            .and_then(|domain| domain.single_object_class_v1())
            .is_some_and(|class| class == expected_class))
    }


    /// Original ownership demand, independent of a borrowed carrier projection.
    pub(crate) fn take_ordinary_entry_bindings_v1(&self, owner: FunctionOwnerIdV1)
        -> Result<std::collections::BTreeSet<BindingRefV1>, String> {
        let catalog = self.original_parameter_contracts.as_ref();
        let row = catalog.unique_for_owner(
            owner,
            || freeze("borrowed-entry/original-contract-missing"),
            || freeze("borrowed-entry/original-contract-duplicate"),
        )?;
        let mut result = std::collections::BTreeSet::new();
        for parameter in &row.parameters {
            if parameter.demand != crate::mir::resolved_semantics::HomeDemandV1::Home { continue; }
            if !matches!(parameter.kind, crate::mir::callable_parameter_contract::CallableParameterContractKindV1::DeclaredObject(_))
                || parameter.binding.owner() != owner || !result.insert(parameter.binding) {
                return Err(freeze("borrowed-entry/actuals-identity"));
            }
        }
        Ok(result)
    }

    /// Loan the original declared classes for exactly the validated pre-entry
    /// rows. Inferred opaque object views grant no declared-header authority.
    pub(crate) fn borrowed_ordinary_entry_declared_projections_v1(
        &self,
        owner: FunctionOwnerIdV1,
        values: &Result<EntryValues, String>,
    ) -> Result<(BTreeMap<BindingRefV1, (&str, bool)>, BTreeSet<BindingRefV1>), String> {
        self.validate_borrowed_ordinary_entry_values_v1(owner, values)?;
        let rows = values.as_ref().map_err(Clone::clone)?;
        let source = self
            .require_borrowed_formal_ingress_v1(|| freeze("borrowed-entry/source-missing"))?;
        let original_declared_source = self.checked_source_instance_input_entry_v1(source, owner)?.is_some();
        let takes = self.take_ordinary_entry_bindings_v1(owner)?;
        let reject = || freeze("borrowed-entry/declared-source-drift");
        let contract = self.original_parameter_contracts.unique_for_owner(owner, reject, reject)?;
        let mut classes = BTreeMap::new();
        let mut text = BTreeSet::new();
        for (ordinal, binding, _) in rows {
            let formal = contract.parameters.get(*ordinal as usize)
                .filter(|formal| formal.ordinal == *ordinal && formal.binding == *binding)
                .ok_or_else(reject)?;
            if formal.kind.is_exact_text_v1() && contract.borrows_ordinary_input_v1(formal) {
                if !source.lend_source_value_sum_v1(*binding).is_some_and(|sum| sum.text_only()) {
                    return Err(reject());
                }
                text.insert(*binding);
                continue;
            }
            let view = if original_declared_source || takes.contains(binding) {
                source.source_object_view_v1(*binding)?
            } else {
                source.formal_object_view(*binding)
            };
            if let Some(view) = view.filter(|view| view.is_declared()) {
                if !matches!(&formal.kind, CallableParameterContractKindV1::DeclaredObject(class)
                    if class.as_ref() == view.class()) {
                    return Err(reject());
                }
                classes.insert(*binding, (view.class(), formal.nullable_object));
            }
        }
        Ok((classes, text))
    }

    pub(crate) fn record_borrowed_ordinary_entry_values_v1(
        &self,
        owner: FunctionOwnerIdV1,
        values: Result<EntryValues, String>,
    ) -> Result<(), String> {
        self.validate_borrowed_ordinary_entry_values_v1(owner, &values)?;
        let mut recorded = self.borrowed_entry_values.borrow_mut();
        insert_free_v1(
            &mut recorded,
            owner,
            BorrowedOrdinaryEntryPhysicalV1 {
                values,
                write_guards: BTreeMap::new(),
                array_sets: BTreeMap::new(),
                aliases: BTreeMap::new(),
                comparisons: BTreeMap::new(),
                integer_checks: BTreeMap::new(),
                multiplications: BTreeMap::new(),
                multiplication_consumers: None,
                carrier_consumers: None,
                comparison_consumers: None,
                literal_consumers: None,
                integer_literals: BTreeMap::new(),
            },
            || freeze("borrowed-entry/duplicate-entry-values"),
        )
    }

    pub(crate) fn validate_borrowed_ordinary_entry_values_v1(
        &self,
        owner: FunctionOwnerIdV1,
        values: &Result<EntryValues, String>,
    ) -> Result<(), String> {
        if self.borrowed_entry_values.borrow().contains_key(&owner) {
            return Err(freeze("borrowed-entry/duplicate-entry-values"));
        }
        self.check_borrowed_ordinary_entry_values_v1(owner, values)
    }

    // The final source loan checks the same correspondence without repeating
    // the record-only duplicate-state guard.
    pub(super) fn check_borrowed_ordinary_entry_values_v1(
        &self,
        owner: FunctionOwnerIdV1,
        values: &Result<EntryValues, String>,
    ) -> Result<(), String> {
        if let Ok(rows) = values {
            if let Some(structure) = self.finite_entry_for_owner_v1(owner)? {
                return structure.check_finite_entry_values_v1(rows);
            }
            let source = self
                .require_borrowed_formal_ingress_v1(|| freeze("borrowed-entry/source-missing"))?;
            let view = self
                .checked_entry_owner_view_v1(source, owner)?
                .ok_or_else(|| freeze("borrowed-entry/entry-owner"))?;
            let definition = view.definition;
            if self
                .checked_guarded_instance_definition_v1(source, owner)?
                .is_some()
            {
                let parameters: Vec<_> = rows
                    .iter()
                    .map(|(ordinal, binding, _)| {
                        (
                            *ordinal,
                            *binding,
                            CallableParameterContractKindV1::OpaqueHandle,
                        )
                    })
                    .collect();
                self.check_original_entry_parameters_v1(owner, &parameters)?;
            }
            if view.mixed {
                let catalog = self
                    .original_parameter_contracts.as_ref();
                let contract = catalog.for_owner(owner).next()
                    .ok_or_else(|| freeze("mixed-entry/contract-missing"))?;
                let parameters: Vec<_> = rows
                    .iter()
                    .zip(&contract.parameters)
                    .map(|((ordinal, binding, _), formal)| {
                        (*ordinal, *binding, formal.kind.clone())
                    })
                    .collect();
                self.check_original_entry_parameters_v1(owner, &parameters)?;
            }
            let roots: BTreeSet<_> = definition.origins.values().copied().collect();
            if roots != rows.iter().map(|(_, binding, _)| *binding).collect()
                || rows.len() != roots.len()
                || rows.iter().any(|(_, binding, _)| binding.owner() != owner)
                || rows.windows(2).any(|pair| pair[0].0 >= pair[1].0)
                || rows
                    .iter()
                    .map(|(_, _, value)| *value)
                    .collect::<BTreeSet<_>>()
                    .len()
                    != rows.len()
            {
                return Err(freeze("borrowed-entry/entry-values-identity"));
            }
            self.entry_actual_loans_v1(source, owner, &view)?;
            for call in &view.incoming {
                if call.arguments.len() != rows.len()
                    || call.arguments.iter().zip(rows.iter()).any(
                        |((ordinal, _, binding), (observed, formal, _))| {
                            ordinal != observed || binding != formal
                        },
                    )
                {
                    return Err(freeze("borrowed-entry/entry-values-source-drift"));
                }
            }
        }
        Ok(())
    }

    /// An actual borrowed consumer must demand this Result. Absence and Err
    /// never mean an untagged ABI, and metadata does not prove correspondence.
    pub(crate) fn borrowed_ordinary_entry_values_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<EntryValues, String> {
        self.borrowed_entry_values
            .borrow()
            .get(&owner)
            .ok_or_else(|| {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[input-domain] physical entry missing owner={owner:?}");
                }
                freeze("borrowed-entry/entry-values-missing")
            })?
            .values
            .clone()
    }

    /// Membership probe for the closed transport profile. Consumers that
    /// enumerate every birth caller — including owners outside the
    /// profile — use this to skip non-borrowed owners instead of decoding
    /// the `entry-values-missing` freeze.
    pub(crate) fn has_borrowed_ordinary_entry_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.borrowed_entry_values.borrow().contains_key(&owner)
    }
}

#[cfg(test)]
impl OrdinaryNewClaimLedgerV1 {
    #[track_caller]
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn record_probe_entry_for_test(
        &self,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        values: &[ValueId],
    ) -> FunctionOwnerIdV1 {
        let contract = contracts.iter()
            .find(|row| row.parameters.len() == values.len())
            .expect("probe parameter contract");
        let rows = contract.parameters.iter().zip(values).enumerate()
            .map(|(ordinal, (formal, value))| (ordinal as u32, formal.binding, *value))
            .collect::<Vec<_>>();
        self.record_borrowed_ordinary_entry_values_v1(contract.owner, Ok(rows.into_boxed_slice()))
            .expect("original physical probe entry");
        contract.owner
    }

    #[track_caller]
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn original_operand_site_for_test(
        &self,
        owner: FunctionOwnerIdV1,
        mut find: impl FnMut(&super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1) -> Option<OwnedExprSiteV1>,
    ) -> OwnedExprSiteV1 {
        self.ingress_for_test().definitions[&owner].uses.iter()
            .find_map(|row| find(&row.kind))
            .expect("original probe operand site")
    }
}
