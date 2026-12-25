//! One retained source incoming inventory and its checked selected projection.
//! Pending source rows count as real incoming, never as executable receivers.
use super::*;

/// Participation is retained on the original observation, never in a second scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IncomingObservationScopeV1 {
    Both,
    SourceOnly,
    LegacyOnly,
    OmittedCaller,
}
impl IncomingObservationScopeV1 {
    fn legacy(self) -> bool {
        matches!(self, Self::Both | Self::LegacyOnly)
    }
    fn source(self) -> bool {
        self != Self::LegacyOnly
    }
    fn entry(self) -> bool {
        matches!(self, Self::Both | Self::SourceOnly)
    }
}
type IncomingObservationResultV1 = (
    Option<FunctionOwnerIdV1>,
    Result<BorrowedIncomingCallDraftV1, BorrowedIncomingDraftErrorV1>,
);
#[derive(Debug, Clone)]
pub(super) struct IncomingObservationV1 {
    pub(super) scope: IncomingObservationScopeV1,
    pub(super) original: IncomingObservationResultV1,
    pub(super) method_source: Option<std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>>,
}
impl IncomingObservationV1 {
    pub(super) fn new(
        scope: IncomingObservationScopeV1,
        owner: Option<FunctionOwnerIdV1>,
        result: Result<BorrowedIncomingCallDraftV1, BorrowedIncomingDraftErrorV1>,
    ) -> Self {
        Self {
            scope,
            original: (owner, result),
            method_source: None,
        }
    }
}
impl From<IncomingObservationResultV1> for IncomingObservationV1 {
    fn from(original: IncomingObservationResultV1) -> Self {
        Self {
            scope: IncomingObservationScopeV1::Both,
            original,
            method_source: None,
        }
    }
}

/// Immutable receipt of scoped unresolved source obligations, not a second census.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct SourceIncomingRefusalsV1(Box<[IncomingObservationV1]>);

/// Process-unique identity of one inventory state. Every literal and every
/// mutation draws a new one, so a verdict cached for one state is never read
/// for an edited or a replaced inventory.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct IncomingInventoryRevisionV1(u64);
impl Default for IncomingInventoryRevisionV1 {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package)
struct BorrowedIncomingInventoryV1
{
    pub(super) owners: std::collections::BTreeSet<FunctionOwnerIdV1>,
    pub(super) unsupported_static_spelling: std::collections::BTreeSet<FunctionOwnerIdV1>,
    pub(super) unsupported_static_context: std::collections::BTreeSet<FunctionOwnerIdV1>,
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) static_observations:
        BTreeMap<OwnedExprSiteV1, static_inventory::StaticIncomingObservationV1>,
    pub(super) observations: Vec<IncomingObservationV1>,
    pub(super) revision: IncomingInventoryRevisionV1,
    pub(super) source_owners: std::collections::BTreeSet<FunctionOwnerIdV1>,
}
impl BorrowedIncomingInventoryV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn revision_v1(&self) -> u64 {
        self.revision.0
    }
    pub(super) fn legacy_observations(&self) -> impl Iterator<Item = &IncomingObservationResultV1> {
        self.observations
            .iter()
            .filter(|row| row.scope.legacy())
            .map(|row| &row.original)
    }
    fn source_observations(&self) -> impl Iterator<Item = &IncomingObservationResultV1> {
        self.observations
            .iter()
            .filter(|row| row.scope.source())
            .map(|row| &row.original)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn argument_type_refusal_v1(&self) -> Option<String> {
        self.observations.iter().find_map(|row| {
            let Err(BorrowedIncomingDraftErrorV1::ArgumentTypeMismatch {
                call, ordinal, target, expected, location: [line, column],
            }) = &row.original.1 else { return None; };
            Some(format!(
                "[type/argument-mismatch] line={line} column={column} call={call:?} target={target:?} argument={ordinal} actual=null formal={expected}",
            ))
        })
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_refusals_v1(
        &self,
    ) -> SourceIncomingRefusalsV1 {
        SourceIncomingRefusalsV1(self.observations.iter().filter(|row| row.scope.source() && row.original.1.is_err()).cloned().collect())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_refusals_v1(
        &self, retained: &SourceIncomingRefusalsV1,
    ) -> bool {
        let mut current = self.observations.iter().filter(|row| row.scope.source() && row.original.1.is_err());
        retained.0.iter().all(|old| current.next().is_some_and(|row|
            old.scope == row.scope && old.original.0 == row.original.0
                && old.original.1.as_ref().err() == row.original.1.as_ref().err()
                && match (&old.method_source, &row.method_source) {
                    (Some(old), Some(row)) => std::sync::Arc::ptr_eq(old, row),
                    (None, None) => true,
                    _ => false,
                })) && current.next().is_none()
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_registered_owners_v1(
        &self,
    ) -> &std::collections::BTreeSet<FunctionOwnerIdV1> {
        &self.source_owners
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_rows_v1(
        &self,
    ) -> impl Iterator<Item = &BorrowedIncomingCallDraftV1> {
        self.source_rows_with_method_v1().map(|(row, _)| row)
    }
    /// Lend only the call rows issued for entry actuals.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn entry_rows_v1(
        &self,
    ) -> impl Iterator<Item = &BorrowedIncomingCallDraftV1> {
        self.observations
            .iter()
            .filter(|row| row.scope.entry())
            .filter_map(|row| row.original.1.as_ref().ok())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn entry_source_only_rows_v1(
        &self,
    ) -> impl Iterator<Item = &BorrowedIncomingCallDraftV1> {
        self.observations.iter()
            .filter(|row| row.scope == IncomingObservationScopeV1::SourceOnly)
            .filter_map(|row| row.original.1.as_ref().ok())
    }
    /// Lend the retained original method together with its successful source.
    /// A missing method remains visible to the consumer as an obligation.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_rows_with_method_v1(
        &self,
    ) -> impl Iterator<Item = (&BorrowedIncomingCallDraftV1, Option<&std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>>)> {
        self.observations.iter().filter(|row| row.scope.source())
            .filter_map(|row| row.original.1.as_ref().ok().map(|source| (source, row.method_source.as_ref())))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_rows_with_legacy_v1(
        &self,
    ) -> impl Iterator<Item = (&BorrowedIncomingCallDraftV1, bool)> {
        self.observations
            .iter()
            .filter(|row| row.scope.source())
            .filter_map(|row| {
                row.original
                    .1
                    .as_ref()
                    .ok()
                    .map(|source| (source, row.scope.legacy()))
            })
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn sum_vetoed_owners_v1(
        &self,
    ) -> std::collections::BTreeSet<FunctionOwnerIdV1> {
        let mut vetoes = std::collections::BTreeSet::new();
        for (owner, row) in self.source_observations() {
            // Complete-empty source remains an unresolved SUM, not a failed scan.
            if row.is_err() && !matches!(row, Err(BorrowedIncomingDraftErrorV1::NoIncoming(_))) {
                match owner {
                    Some(owner) => {
                        vetoes.insert(*owner);
                    }
                    None => return self.source_owners.clone(),
                }
            }
        }
        vetoes
    }

    /// A registered owner with neither a call, a zero-call answer nor a global
    /// refusal lost its census row.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn lost_source_census_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        self.source_owners.contains(&owner)
            && !self.source_observations()
                .any(|(label, row)| *label == Some(owner) || label.is_none() && row.is_err())
    }

    /// Only the completed original scan may certify a declaration-only input.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
    fn has_completed_empty_source_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        if !self.source_owners.contains(&owner) {
            return false;
        }
        let mut observations = self.source_observations()
            .filter(|(label, row)| *label == Some(owner) || label.is_none() && row.is_err());
        matches!(observations.next(),
            Some((Some(label), Err(BorrowedIncomingDraftErrorV1::NoIncoming(observed))))
                if *label == owner && *observed == owner)
            && observations.next().is_none()
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn replace_stored_origin_for_test(
        &mut self,
        site: &OwnedExprSiteV1,
    ) {
        self.revision = Default::default();
        let (_, row) = &mut self
            .observations
            .iter_mut()
            .find(|row| row.original.1.as_ref().is_ok_and(|row| &row.call == site))
            .unwrap()
            .original;
        row.as_mut()
            .unwrap()
            .source
            .reissue_stored_origin_for_test();
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn duplicate_object_row_for_test(
        &mut self,
        site: &OwnedExprSiteV1,
    ) {
        self.revision = Default::default();
        let observation = self
            .observations
            .iter()
            .find(|row| row.original.1.as_ref().is_ok_and(|row| &row.call == site))
            .unwrap()
            .clone();
        self.observations.push(observation);
    }

    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn remove_exact_row_for_test(
        &mut self,
        site: &OwnedExprSiteV1,
    ) {
        self.revision = Default::default();
        self.observations
            .retain(|row| !row.original.1.as_ref().is_ok_and(|row| &row.call == site));
    }

    /// Original callers sharing a qualified callee retain input evidence only.
    /// The immutable inventory already corroborates its seed's sealed contract.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_object_input_callee_v1(
        &self,
        target: &super::super::super::LexicalInstanceCallSourceTargetV1,
    ) -> bool {
        self.exact_rows().any(|seed| {
            seed.source.instance().is_some_and(|original| {
                original.has_object_source_requirement()
                    && seed.callee == target.callee_owner()
                    && original.callee_owner() == seed.callee
                    && original.call_site() == &seed.call
                    && original.target() == target.target()
                    && original.target_batch_slot() == target.target_batch_slot()
            })
        })
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_unsupported_static_spelling(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        self.unsupported_static_spelling.contains(&owner)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_unsupported_static_context(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> bool {
        self.unsupported_static_context.contains(&owner)
    }

    /// Orphan proof requires a complete scan. A global loan failure remains
    /// retained and fails every final projection, including the empty set.
    pub(super) fn corroborate_scan_completeness(
        &self,
        seen: &std::collections::BTreeSet<OwnedExprSiteV1>,
        context: Option<&StaticIncomingContextV1<'_>>,
        stored_complete: bool,
    ) -> Result<(), BorrowedIncomingDraftErrorV1> {
        if self.legacy_observations().any(|(owner, row)| {
            owner.is_none() && matches!(row, Err(BorrowedIncomingDraftErrorV1::BatchLoan))
        }) {
            return Ok(());
        }
        if !stored_complete
            || context.is_some_and(|context| {
                context
                    .arguments
                    .keys()
                    .any(|(site, _)| !seen.contains(site))
            })
        {
            return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
        }
        Ok(())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn static_observations(
        &self,
    ) -> &BTreeMap<OwnedExprSiteV1, static_inventory::StaticIncomingObservationV1> {
        &self.static_observations
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn exact_rows(
        &self,
    ) -> impl Iterator<Item = &BorrowedIncomingCallDraftV1> {
        self.legacy_observations()
            .filter_map(|(_, row)| row.as_ref().ok())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn exact_rows_for_site_v1<'inventory, 'site>(
        &'inventory self,
        site: &'site OwnedExprSiteV1,
    ) -> impl Iterator<Item = &'inventory BorrowedIncomingCallDraftV1> + use<'inventory, 'site> {
        self.exact_rows().filter(move |row| &row.call == site)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_original_call_to_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> bool {
        self.source_rows_v1().chain(self.exact_rows()).any(|call| call.callee == owner)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn callers_of_v1(
        &self, owner: FunctionOwnerIdV1,
    ) -> std::collections::BTreeSet<FunctionOwnerIdV1> {
        self.source_rows_v1().chain(self.exact_rows()).filter(|call| call.callee == owner)
            .map(|call| call.call.owner()).collect()
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn registered_owners_v1(
        &self,
    ) -> &std::collections::BTreeSet<FunctionOwnerIdV1> {
        &self.owners
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn collect_vetoes_v1(
        &self,
        pending_execution_veto: bool,
    ) -> std::collections::BTreeSet<FunctionOwnerIdV1> {
        let mut vetoes = std::collections::BTreeSet::new();
        for (owner, row) in self.legacy_observations() {
            if row.is_err()
                || (pending_execution_veto && row.as_ref().is_ok_and(|row| row.source.is_pending()))
            {
                match owner {
                    Some(owner) => {
                        vetoes.insert(*owner);
                    }
                    None => return self.owners.clone(),
                }
            }
        }
        vetoes
    }

    /// Bind original Stored source observations after the existing eligibility
    /// and receiver issuer. This visits retained rows only, never source again.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn finish_selected_calls_v1(
        &mut self,
        calls: &BTreeMap<OwnedExprSiteV1, &super::super::super::LexicalInstanceCallSourceTargetV1>,
        mut select: impl FnMut(&BorrowedIncomingSourceV1,
            &super::super::super::LexicalInstanceCallSourceTargetV1, &Self)
            -> Result<BorrowedIncomingSourceV1, String>,
    ) -> Result<(), BorrowedIncomingDraftErrorV1> {
        let mut seen = std::collections::BTreeSet::new();
        let mut prepared = Vec::new();
        for (index, observation) in self.observations.iter().enumerate().filter(|(_, row)| row.scope.legacy()) {
            let Ok(row) = &observation.original.1 else { continue; };
            if !seen.insert(row.call.clone()) {
                return Err(BorrowedIncomingDraftErrorV1::CallIdentity(row.call.clone()));
            }
            if matches!(row.source, BorrowedIncomingSourceV1::Static(_)) { continue; }
            let Some(target) = calls.get(&row.call) else {
                // Keep the original Pending row and all ordered source args.
                // Selected projection rejects it; absence is never NoIncoming.
                if !row.source.is_pending() {
                    return Err(BorrowedIncomingDraftErrorV1::CallIdentity(row.call.clone()));
                }
                continue;
            };
            let selected = select(&row.source, target, self)
                .map_err(|_| BorrowedIncomingDraftErrorV1::CallIdentity(row.call.clone()))?;
            if selected.instance() != Some(*target) || !selected.same_original_source_v1(&row.source) {
                return Err(BorrowedIncomingDraftErrorV1::CallIdentity(row.call.clone()));
            }
            prepared.push((index, selected));
        }
        // Nothing changes until every retained legacy row has passed preflight.
        for (index, selected) in prepared {
            if let Ok(row) = &mut self.observations[index].original.1 { row.source = selected; }
        }
        self.revision = Default::default();
        Ok(())
    }

    /// Declaration-only view of the SAME registered completed scan. A clean
    /// NoIncoming sentinel binds a declaration, never executable incoming.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn project_declaration_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
        if !self.owners.contains(&owner) {
            return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
        }
        // Preserve every global scan failure before considering an empty owner.
        if !self.project(&Default::default())?.is_empty() {
            return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
        }
        let rows: Vec<_> = self
            .legacy_observations()
            .filter(|(label, _)| *label == Some(owner))
            .collect();
        let empty = rows
            .iter()
            .any(|(_, row)| matches!(row, Err(BorrowedIncomingDraftErrorV1::NoIncoming(_))));
        if empty {
            for (_, row) in &rows {
                if let Err(error) = row {
                    if !matches!(error, BorrowedIncomingDraftErrorV1::NoIncoming(_)) {
                        return Err(error.clone());
                    }
                }
            }
            if rows.len() != 1
                || !matches!(&rows[0].1,
                Err(BorrowedIncomingDraftErrorV1::NoIncoming(observed)) if *observed == owner)
            {
                return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
            }
            return Ok(Box::new([]));
        }
        // Lost observations cannot be reconstructed into a clean empty scan.
        if rows.is_empty() {
            return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
        }
        self.project(&std::collections::BTreeSet::from([owner]))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn project(
        &self,
        owners: &std::collections::BTreeSet<FunctionOwnerIdV1>,
    ) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
        self.project_scope_v1(owners, false, IncomingObservationScopeV1::legacy)
    }

    /// Checked projection of the original source census, including SourceOnly
    /// obligations. Global errors and unresolved rows remain refusals.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn project_source_v1(
        &self, owners: &std::collections::BTreeSet<FunctionOwnerIdV1>,
    ) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
        self.project_scope_v1(owners, true, IncomingObservationScopeV1::source)
    }

    /// The original census keeps refusals from the complete source walk.
    /// Successful calls from omitted static bodies owe no entry actuals.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn project_entry_v1(
        &self, owners: &std::collections::BTreeSet<FunctionOwnerIdV1>,
    ) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
        self.project_scope_v1(owners, true, IncomingObservationScopeV1::entry)
    }

    fn project_scope_v1(
        &self,
        owners: &std::collections::BTreeSet<FunctionOwnerIdV1>,
        source: bool,
        participates: fn(IncomingObservationScopeV1) -> bool,
    ) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
        let registered = if source { &self.source_owners } else { &self.owners };
        if !owners.is_subset(registered) {
            return Err(BorrowedIncomingDraftErrorV1::SourceIdentity);
        }
        let mut seen = std::collections::BTreeSet::new();
        self.observations.iter()
            .filter(|row| participates(row.scope))
            .map(|row| &row.original)
            .filter(|(owner, _)| owner.is_none_or(|owner| owners.contains(&owner)))
            .map(|(_, row)| {
                let row = row.as_ref().map_err(Clone::clone)?;
                if source && !seen.insert(row.call.clone()) {
                    return Err(BorrowedIncomingDraftErrorV1::CallIdentity(row.call.clone()));
                }
                if row.source.is_pending() {
                    return Err(BorrowedIncomingDraftErrorV1::UnresolvedCaller(
                        row.call.clone(),
                    ));
                }
                Ok(row.clone())
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Vec::into_boxed_slice)
    }
}

#[cfg(test)]
#[path = "ordinary_new_borrowed_declaration_only_tests.rs"]
mod declaration_only_tests;
