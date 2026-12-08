//! Physical completion of source-issued ordinary-New destinations.
//!
//! Target take, whole-expression completion and local installation are distinct.
//! This retains their exact relation; it does not issue Home availability or
//! claim that Fault cleanup is implemented.

use super::{birth_abi_handoff::BirthAbiHandoffV1, object_end};
use super::OrdinaryNewClaimLedgerV1;
use super::{CallerNewHomePrefixV1, HomePrefixUnavailableV1, ResultNewHomePrefixV1};
use crate::mir::finalized_root_handoff::FinalizedRootHandoffV1;
use crate::mir::function::{RootOrdinaryNewObservation, RootOrdinaryNewUnavailable};
use crate::mir::instruction::InvokeOperation;
use crate::mir::resolved_semantics::home_new_prefix::{
    LocalCallObservationV1, LocalCallResultClassV1, TerminalRelationV1, TerminalReturnedSourceV1,
    TerminalUnitReturnV1,
};
#[cfg(test)]
use crate::mir::resolved_semantics::home_new_prefix::TerminalIntegerLiteralReturnV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, SourceBindingSiteV1, SourceNodeSiteV1,
    SourceStmtSiteV1,
};
use crate::mir::ValueId;
use crate::mir::{BasicBlockId, MirFunction, MirInstruction};
use crate::parser::CallableDeclarationIdentityV1;
use hakorune_mir_defs::CanonicalObjectIdV1;
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;
use std::rc::Rc;

#[path = "ordinary_new_local_commit/physical_validation_scope.rs"]
mod physical_validation_scope;

pub(crate) use self::root_home::PreparedRootLexicalCallBindingGroupV1;
pub(crate) use self::root_home::PreparedStaticTerminalPacketV1;
use self::root_home::RootHomeExitEntry;
pub(crate) use self::root_home::TerminalNullReturnSourceLoanV1;
pub(crate) use self::root_home::{
    HomeCleanupActionV1, RootHomeFaultSequencesV1, RootHomeReleaseOriginV1,
};
pub(super) use physical_validation_scope::PhysicalValidationState;

pub(super) use physical_validation_scope::{ChildPhysicalValidation, RootNewValidation};

#[path = "ordinary_new_local_commit/progress.rs"]
mod progress;
use progress::{EmittedLocalProgress, NewEmissionProgress, UnavailableLocalProgress};

/// Physical consumption of one already-issued selected-New argument row.
///
/// This is a finalizer-owned snapshot of an emitted MIR value.  It neither
/// issues source meaning nor selects an ABI lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EmittedNewArgumentV1 {
    source: super::OrdinaryNewTrivialArgumentV1,
    payload: crate::mir::instruction::BirthArgumentV1,
    expression: Option<Rc<EmittedNewExpressionV1>>,
    field_array_read:
        Option<crate::mir::normal_callable_semantic_package::EmittedFieldArrayReadArgumentV1>,
}

#[path = "ordinary_new_local_commit/argument_projection.rs"]
mod new_argument_projection;
pub(in crate::mir) use new_argument_projection::{EmittedNewExpressionV1, NewArgumentCleanupV1};

impl EmittedNewArgumentV1 {
    pub(crate) fn source(&self) -> &super::OrdinaryNewTrivialArgumentV1 {
        &self.source
    }
    pub(crate) fn payload(&self) -> &crate::mir::instruction::BirthArgumentV1 {
        &self.payload
    }
    /// Scalar/object consumers must not reinterpret a Text descriptor's SSA
    /// dependency as an I64 or handle actual.
    pub(crate) fn value_only_v1(&self) -> Result<ValueId, String> {
        match self.payload {
            crate::mir::instruction::BirthArgumentV1::Value(value) => Ok(value),
            crate::mir::instruction::BirthArgumentV1::Text(_) => {
                Err(freeze("argument-source-unavailable"))
            }
        }
    }
}

/// Existing checked emission retained per New, not deduplicated per definition.
/// A return-position `new` installs no binding, so `destination` is `None`
/// there; the site owner remains the only owner authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FinalizedBirthActualsV1 {
    site: OwnedExprSiteV1,
    destination: Option<BindingRefV1>,
    target: CanonicalSameModuleCallableKeyV1,
    receiver: ValueId,
    arguments: Box<[EmittedNewArgumentV1]>,
}

impl FinalizedBirthActualsV1 {
    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        &self.site
    }
    pub(crate) fn destination(&self) -> Option<BindingRefV1> {
        self.destination
    }
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.destination
            .map_or_else(|| self.site.owner(), |binding| binding.owner())
    }
    pub(crate) fn target(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.target
    }
    pub(crate) fn receiver(&self) -> ValueId {
        self.receiver
    }
    pub(crate) fn arguments(&self) -> &[EmittedNewArgumentV1] {
        &self.arguments
    }
}

/// A provider `new Child(args)` inside a Birth unit: the emitted checked
/// `new_box` + `birth_call` + `object_field_set` chain is recorded at
/// emission time because the store itself is the commit — there is no
/// claim row to finalize separately.
#[derive(Debug)]
pub(super) struct ProviderBirthRecordV1 {
    pub(super) site: OwnedExprSiteV1,
    pub(super) object: hakorune_mir_defs::CanonicalObjectIdV1,
    pub(super) handoff: BirthAbiHandoffV1,
    pub(super) receiver: ValueId,
    pub(super) arguments: Box<[EmittedNewArgumentV1]>,
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct NewLocalCommitV1 {
    box_source: crate::parser::ParserOrdinaryBoxSourceRowV1,
    construction: super::ConstructionEligibilityV1,
    construction_source: super::ConstructionSourceEligibilityV1,
    allocation_execution: Option<super::AllocationOnlyNewExecutionV1>,
    object: hakorune_mir_defs::CanonicalObjectIdV1,
    destruction: super::ObjectDestructionDispositionV1,
    birth_target: Option<CanonicalSameModuleCallableKeyV1>,
    birth_abi: Option<BirthAbiHandoffV1>,
    binding: BindingRefV1,
    declaration: SourceBindingSiteV1,
    home_prefix: Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>,
    replacement_placement: Option<(BasicBlockId, MirInstruction)>,
    argument_rows: Result<
        Box<[super::OrdinaryNewTrivialArgumentV1]>,
        crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
    >,
    /// Sealed owned field children in declaration order for
    /// owned-field-disposition objects; `None` means the disposition does
    /// not apply or the proof failed — `end_available` rejects the latter.
    children: Option<Box<[super::OwnedFieldChildV1]>>,
    emission: NewEmissionProgress,
}

/// Destination-less commit row for a return-position `new` claim. The
/// emitted object transfers to the caller through `Return { value }` —
/// there is no binding, declaration, or local installation. The shared
/// `NewEmissionProgress` state machine applies; `Checked` marks the emitted
/// result value itself.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct NewResultCommitV1 {
    site: OwnedExprSiteV1,
    arity: usize,
    box_source: crate::parser::ParserOrdinaryBoxSourceRowV1,
    construction: super::ConstructionEligibilityV1,
    object: hakorune_mir_defs::CanonicalObjectIdV1,
    destruction: super::ObjectDestructionDispositionV1,
    birth_target: Option<CanonicalSameModuleCallableKeyV1>,
    birth_abi: Option<BirthAbiHandoffV1>,
    home_prefix: Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>,
    argument_rows: Result<
        Box<[super::OrdinaryNewTrivialArgumentV1]>,
        crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
    >,
    /// Same sealed residence plan as `NewLocalCommitV1` — the
    /// construction-fault reclaim releases these children before storage.
    children: Option<Box<[super::OwnedFieldChildV1]>>,
    emission: NewEmissionProgress,
}

#[path = "ordinary_new_local_commit/result_new_source.rs"]
mod result_new_source;

#[path = "ordinary_new_local_commit/map.rs"]
mod map;
#[path = "ordinary_new_local_commit/map_local_store.rs"]
mod map_local_store;
use map::MapLocalProgress;

#[path = "ordinary_new_local_commit/owned_array_read.rs"]
mod owned_array_read;
pub(crate) use owned_array_read::EmittedOwnedArrayReadV1;
#[path = "ordinary_new_local_commit/read_argument.rs"]
mod read_argument;
#[path = "ordinary_new_local_commit/readonly_call_interval.rs"]
mod readonly_call_interval;
pub(crate) use read_argument::{EmittedReadArgumentV1, ReadActualSourceLoanV1};

#[path = "ordinary_new_local_commit/owned_array.rs"]
mod owned_array;
pub(crate) use owned_array::EmittedOwnedArrayHolderV1;
use owned_array::OwnedArrayLocalProgress;

#[path = "ordinary_new_local_commit/local_entry.rs"]
mod local_entry;
pub(super) use local_entry::LocalCommitV1;
use local_entry::{DynamicCarrierResidencePacketV1, SharedLocalCommitV1, TextResidencePacketV1};

/// Exact source relation retained after its matching physical root passed
/// final validation. This is transport only: it cannot select an entry ABI or
/// recreate source membership from a physical key.
#[derive(Debug)]
pub(crate) struct FinalizedRootSourceHandoffV1 {
    // The original issuer's source/actual/entry products and finishing proof.
    // Lenders expose read-only projections, never this mutable ledger handle.
    ledger: Rc<OrdinaryNewClaimLedgerV1>,
    app_main_identity: CallableDeclarationIdentityV1,
    /// The verified main owner, carried explicitly so the handoff stays
    /// sound when the relation map is empty: checked births and retained
    /// local-call inventories are real source evidence without a terminal.
    owner: FunctionOwnerIdV1,
    /// The root owner's retained terminal relations keyed by their exact
    /// source exit site. Multi-exit roots keep every row; no single relation
    /// is privileged and none may stand in for a sibling exit.
    terminals: std::collections::BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
    // Existing physical Call payloads, moved from the owner/site-indexed
    // ledger at the finalization boundary. This is retention only; it does
    // not select an ABI or infer a target from emitted MIR.
    call_entries: std::collections::BTreeMap<
        SourceStmtSiteV1,
        (RootHomeExitEntry, Vec<(BasicBlockId, MirInstruction)>),
    >,
    // Original local prefix groups from every selected owner. The same
    // packet can be shared with sibling exit entries; its Taken rows are not copied.
    local_calls:
        std::collections::BTreeMap<FunctionOwnerIdV1, Vec<RootLifecyclePrefixBindingGroupV1>>,
    // The selected LoopBody source packet has no Home local-call observation.
    construction: crate::mir::builder::RetainedConstructionDrafts,
}

/// Acquisition-specific premise of the shared finished FieldSet projection.
/// Entry receivers carry their actual parameter lane, never a fabricated New.
#[derive(Debug, Clone)]
pub(crate) enum QualifiedFieldWriteReceiverV1 {
    LocalNew {
        invoke: ((BasicBlockId, MirInstruction), (BasicBlockId, usize)),
    },
    Entry {
        parameter: usize,
        value: crate::mir::ValueId,
    },
}

#[path = "ordinary_new_local_commit/finalized_source_projection.rs"]
mod finalized_source_projection;
pub(in crate::mir) use finalized_source_projection::{
    FinalizedObjectReturnOriginV1, FinalizedObjectReturnOutcomeV1,
};

#[path = "ordinary_new_local_commit/finalized_callable_participants.rs"]
mod finalized_callable_participants;

#[path = "ordinary_new_local_commit/finalized_root_result.rs"]
mod finalized_root_result;
pub(crate) use finalized_root_result::FinalizedRootResultAbiV1;

#[path = "ordinary_new_local_commit/finalized_root_cleanup.rs"]
mod finalized_root_cleanup;

#[path = "ordinary_new_local_commit/finalized_lexical_call_visit.rs"]
mod finalized_lexical_call_visit;
pub(in crate::mir) use finalized_lexical_call_visit::FinalizedLexicalCallContextV1;

#[path = "ordinary_new_local_commit/finalized_borrowed_call_visit.rs"]
mod finalized_borrowed_call_visit;
#[path = "ordinary_new_local_commit/finalized_object_return_field_support.rs"]
mod finalized_object_return_field_support;
use finalized_object_return_field_support::FinalizedObjectReturnFieldSupportV1;

#[path = "ordinary_new_local_commit/finalized_received_birth_actual.rs"]
mod finalized_received_birth_actual;
pub(in crate::mir) use finalized_borrowed_call_visit::{BorrowedCallArgumentOriginV1, FinalizedBorrowedCallPacketV1};

impl FinalizedRootSourceHandoffV1 {
    #[cfg(test)]
    pub(in crate::mir) fn local_call_binding_groups(
        &self,
    ) -> impl Iterator<Item = (FunctionOwnerIdV1, &RootLifecyclePrefixBindingGroupV1)> {
        self.local_calls
            .iter()
            .flat_map(|(owner, groups)| groups.iter().map(move |group| (*owner, group)))
    }

    #[cfg(test)]
    fn sole_terminal(&self) -> Option<&TerminalRelationV1> {
        (self.terminals.len() == 1)
            .then(|| self.terminals.values().next())
            .flatten()
    }

    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    #[cfg(test)]
    /// The sole Call payload — `None` when zero or several exits carry Call
    /// entries. Callers that need a specific exit must index
    /// `call_entries()` by its site instead.
    pub(crate) fn call_entry(&self) -> Option<&RootHomeExitEntry> {
        (self.call_entries.len() == 1)
            .then(|| self.call_entries.values().next().map(|(entry, _)| entry))
            .flatten()
    }

    #[cfg(test)]
    /// Cleanup bindings of the sole Call payload. `None` for zero or
    /// several Call exits — never a silently picked row.
    pub(crate) fn call_cleanup(&self) -> Option<&[(BasicBlockId, MirInstruction)]> {
        (self.call_entries.len() == 1)
            .then(|| {
                self.call_entries
                    .values()
                    .next()
                    .map(|(_, cleanup)| cleanup.as_slice())
            })
            .flatten()
    }

    #[cfg(test)]
    pub(crate) fn terminal_unit_return(&self) -> Option<&TerminalUnitReturnV1> {
        match self.sole_terminal() {
            Some(TerminalRelationV1::Unit(row)) => Some(row),
            _ => None,
        }
    }
    #[cfg(test)]
    pub(crate) fn terminal_integer_literal(&self) -> Option<&TerminalIntegerLiteralReturnV1> {
        match self.sole_terminal() {
            Some(TerminalRelationV1::IntegerLiteral(row)) => Some(row),
            _ => None,
        }
    }
}

impl NewLocalCommitV1 {
    pub(super) const fn object(&self) -> CanonicalObjectIdV1 {
        self.object
    }

    pub(super) fn pending(
        binding: BindingRefV1,
        declaration: SourceBindingSiteV1,
        home_prefix: Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>,
        box_source: crate::parser::ParserOrdinaryBoxSourceRowV1,
        construction: super::ConstructionEligibilityV1,
        construction_source: super::ConstructionSourceEligibilityV1,
        allocation_execution: Option<super::AllocationOnlyNewExecutionV1>,
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        destruction: super::ObjectDestructionDispositionV1,
        birth_target: Option<CanonicalSameModuleCallableKeyV1>,
        birth_abi: Option<BirthAbiHandoffV1>,
        argument_rows: Result<
            Box<[super::OrdinaryNewTrivialArgumentV1]>,
            crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
        >,
        children: Option<Box<[super::OwnedFieldChildV1]>>,
    ) -> Self {
        Self {
            box_source,
            construction,
            construction_source,
            allocation_execution,
            object,
            destruction,
            birth_target,
            birth_abi,
            binding,
            declaration,
            home_prefix,
            replacement_placement: None,
            argument_rows,
            children,
            emission: NewEmissionProgress::Unprepared,
        }
    }

    pub(super) fn is_complete(&self) -> bool {
        self.emission.is_complete()
    }

    pub(super) fn installs(&self, binding: BindingRefV1) -> bool {
        self.binding == binding
            && self.emission.local().is_some()
            && matches!(&self.home_prefix, Ok(prefix) if prefix.destination() == binding)
    }
}

impl NewResultCommitV1 {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pending(
        site: OwnedExprSiteV1,
        arity: usize,
        home_prefix: Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>,
        box_source: crate::parser::ParserOrdinaryBoxSourceRowV1,
        construction: super::ConstructionEligibilityV1,
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        destruction: super::ObjectDestructionDispositionV1,
        birth_target: Option<CanonicalSameModuleCallableKeyV1>,
        birth_abi: Option<BirthAbiHandoffV1>,
        argument_rows: Result<
            Box<[super::OrdinaryNewTrivialArgumentV1]>,
            crate::mir::resolved_semantics::home_new_prefix::SelectedNewArgumentUnavailableV1,
        >,
        children: Option<Box<[super::OwnedFieldChildV1]>>,
    ) -> Self {
        Self {
            site,
            arity,
            box_source,
            construction,
            object,
            destruction,
            birth_target,
            birth_abi,
            home_prefix,
            argument_rows,
            children,
            emission: NewEmissionProgress::Unprepared,
        }
    }

    pub(super) const fn object(&self) -> hakorune_mir_defs::CanonicalObjectIdV1 {
        self.object
    }

    #[cfg(test)]
    pub(super) fn construction(&self) -> &super::ConstructionEligibilityV1 {
        &self.construction
    }

    pub(super) fn is_complete(&self) -> bool {
        match &self.emission {
            // A retained result-position row installs no local: once the raw
            // lane records the emitted expression value, the row has reached
            // its terminal state and downstream coverage still owns the
            // unowned-lifecycle rejection.
            NewEmissionProgress::RetainedUnavailable {
                progress: UnavailableLocalProgress::ExpressionCompleted { .. },
            } => true,
            _ => self.emission.is_complete(),
        }
    }
}

// One lookup over installed physical bindings; source order remains caller-owned.
#[derive(Debug)]
pub(super) enum HomeLookupError {
    Missing,
    Duplicate,
}

pub(super) fn installed_home(
    rows: &std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    binding: BindingRefV1,
) -> Result<&LocalCommitV1, HomeLookupError> {
    let mut candidates = rows.values().filter(|row| row.installs(binding));
    let row = candidates.next().ok_or(HomeLookupError::Missing)?;
    if candidates.next().is_some() {
        return Err(HomeLookupError::Duplicate);
    }
    Ok(row)
}

/// Resolve the original published acquisition, never a newer same-name Home.
pub(super) fn installed_source_home<'a>(
    rows: &'a std::collections::BTreeMap<OwnedExprSiteV1, LocalCommitV1>,
    home: &crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1,
) -> Result<&'a LocalCommitV1, HomeLookupError> {
    use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
    match home {
        LiveHomeV1::Stable(binding) => {
            let row = installed_home(rows, *binding)?;
            if matches!(row, LocalCommitV1::TextResidence(_)) {
                return Err(HomeLookupError::Missing);
            }
            Ok(row)
        }
        LiveHomeV1::Acquired { binding, site } => {
            let row = rows.get(site).ok_or(HomeLookupError::Missing)?;
            if !matches!(row, LocalCommitV1::Ordinary(_)) || row.binding() != Some(*binding) || row.local().is_none() {
                return Err(HomeLookupError::Missing);
            }
            Ok(row)
        }
        LiveHomeV1::Moved { origin, .. } => {
            let row = installed_home(rows, *origin)?;
            if !matches!(row, LocalCommitV1::Ordinary(_) | LocalCommitV1::Shared(_)) {
                return Err(HomeLookupError::Missing);
            }
            Ok(row)
        }
        LiveHomeV1::Text(acquisition) => {
            let source = acquisition.source();
            let site = OwnedExprSiteV1::new(source.owner(), source.nodes()[0].site().clone());
            let row = rows.get(&site).ok_or(HomeLookupError::Missing)?;
            if !matches!(row, LocalCommitV1::TextResidence(packet)
                if packet.matches_text_v1(acquisition))
            {
                return Err(HomeLookupError::Missing);
            }
            Ok(row)
        }
    }
}

impl NewLocalCommitV1 {
    /// Teardown plan for this home in execution order: owned field
    /// children release in reverse declaration order — zero-initialized
    /// slots make the `if-live` check discharge only born children — then
    /// the object's own Home. `end_available` already gated the sealed
    /// residence proof, so `children` is always `Some` on an owned-field
    /// disposition.
    fn end_plan(&self) -> Box<[(root_home::RootHomeReleaseSubjectV1, HomeCleanupActionV1)]> {
        let base = self.emission.local().expect("installed Home");
        assert!(
            self.destruction
                .supports_complete_execution(self.children.is_some()),
            "teardown requires a supported profile and sealed field residences"
        );
        let children = self.children.as_deref().unwrap_or(&[]);
        object_end::operations_v1(self.object, false, children, base)
            .map(|(field, operation)| {
                (
                    match field {
                        Some(field) => root_home::RootHomeReleaseSubjectV1::FieldResidence {
                            binding: self.binding,
                            field,
                        },
                        None => root_home::RootHomeReleaseSubjectV1::Binding(self.binding),
                    },
                    operation.into(),
                )
            })
            .collect()
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn register_new_root(&self, owner: FunctionOwnerIdV1) -> Result<(), String> {
        let mut state = self.root_validation.borrow_mut();
        if !matches!(*state, RootNewValidation::Unregistered) {
            return Err(freeze("duplicate-root-registration"));
        }
        if self
            .root_completion
            .as_ref()
            .and_then(|row| row.as_ref().ok())
            .is_some_and(|completion| completion.owner() != owner)
        {
            return Err(freeze("root-completion-owner-mismatch"));
        }
        *state = RootNewValidation::Pending(owner);
        Ok(())
    }

    fn finalized_root_observation(&self, owner: FunctionOwnerIdV1) -> RootOrdinaryNewObservation {
        use RootOrdinaryNewObservation::{
            NoSelectedLocalNew, SourceCompleteAtFinalization, Unavailable,
        };
        use RootOrdinaryNewUnavailable::*;
        let rows = self.local_commits.borrow();
        let mut selected = rows.values().filter(|row| row.owner() == owner).peekable();
        if selected.peek().is_none() {
            return NoSelectedLocalNew;
        }
        let completion = match &self.root_completion {
            None => return Unavailable(CompletionMissing),
            Some(Err(_)) => return Unavailable(CompletionRejected),
            Some(Ok(completion)) => completion,
        };
        if self.has_pending_object_return_v1(owner) {
            return Unavailable(TerminalHomesUnavailable);
        }
        if !completion
            .cleanup()
            .root_flow()
            .is_some_and(|flow| flow.all_exits_ready())
        {
            return Unavailable(TerminalHomesUnavailable);
        }
        if selected.any(|row| {
            let emission = match row {
                LocalCommitV1::Ordinary(row) => Some(&row.emission),
                LocalCommitV1::Result(row) => Some(&row.emission),
                LocalCommitV1::Map(_)
                | LocalCommitV1::CallReceived(_)
                | LocalCommitV1::OwnedArray(_)
                | LocalCommitV1::TextResidence(_)
                | LocalCommitV1::DynamicCarrierResidence(_)
                | LocalCommitV1::Shared(_) => None,
            };
            emission.is_some_and(|emission| {
                matches!(emission, NewEmissionProgress::RetainedUnavailable { .. })
            })
        }) {
            return Unavailable(NewEmissionUnavailable);
        }
        // Every explicit exit keeps its own progress row; a single
        // `Unavailable` or missing row means the physical root is not
        // lifecycle-complete no matter how cleanly sibling exits emitted.
        let mut complete = false;
        for ((row_owner, _), progress) in self.root_exits.borrow().iter() {
            if *row_owner != owner {
                continue;
            }
            match progress {
                RootHomeExitProgress::Emitted { .. } => complete = true,
                RootHomeExitProgress::Unavailable => {
                    return Unavailable(RootExitUnavailable);
                }
                _ => unreachable!("final root validation rejects unconsumed exit"),
            }
        }
        match complete {
            true => SourceCompleteAtFinalization,
            false => unreachable!("final root validation rejects unconsumed exit"),
        }
    }

    pub(crate) fn complete_binding_replacement_v1(
        &self, site: &OwnedExprSiteV1, binding: BindingRefV1, initializer: ValueId,
        local: ValueId, placement: Option<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let mut rows = self.local_commits.borrow_mut();
        let Some(row) = rows.get_mut(site) else {
            return self.external_write_result_v1(site, binding, initializer)
                .then_some(()).ok_or_else(|| freeze("replacement-commit-missing"));
        };
        let Some(placement) = placement else {
            return Err(freeze("replacement-commit-placement"));
        };
        let MirInstruction::Copy { dst, src } = placement.1 else {
            return Err(freeze("replacement-commit-placement"));
        };
        if src != initializer || dst != local {
            return Err(freeze("replacement-commit-placement"));
        }
        if row.ordinary().and_then(|row| row.home_prefix.as_ref().ok())
            .and_then(CallerNewHomePrefixV1::replacement).is_none()
            || row.binding() != Some(binding) || row.local().is_some()
            || row.initializer() != Some(initializer) || initializer == local
        {
            return Err(freeze("local-initializer-mismatch"));
        }
        row.install(local);
        row.ordinary_mut().expect("checked ordinary replacement").replacement_placement = Some(placement);
        Ok(())
    }

    /// The caller supplies exact BindingRefs from the existing callable state
    /// and values from the sole completed-local terminal. Validate the entire
    /// statement before committing any row, including ordinal and RHS identity.
    pub(crate) fn complete_local_installation(
        &self,
        owner: FunctionOwnerIdV1,
        statement: &SourceNodeSiteV1,
        completed: &[(BindingRefV1, u32, ValueId, ValueId)],
    ) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for (binding, ordinal, _, _) in completed {
            if binding.owner() != owner || !seen.insert(*ordinal) {
                return Err(freeze("foreign-or-duplicate-local"));
            }
        }
        if self.claims.borrow().values().any(|claim| {
            super::coseal_helpers::is_direct_local_initializer(claim.core().site().site().node().segments())
                && claim.destination.owner() == owner
                && matches!(&claim.declaration,
                SourceBindingSiteV1::Local { statement: expected, .. }
                    if expected.node() == statement)
        }) {
            return Err(freeze("local-before-target-take"));
        }
        let mut rows = self.local_commits.borrow_mut();
        let mut commits = Vec::new();
        for (site, row) in rows
            .iter()
            .filter(|(site, row)| row.at_statement(owner, statement)
                && (row.ordinary().is_none()
                    || super::coseal_helpers::is_direct_local_initializer(site.site().node().segments())))
        {
            let Some(SourceBindingSiteV1::Local { ordinal, .. }) = row.declaration() else {
                unreachable!("at_statement requires Local");
            };
            let (_, _, initializer, local) = completed
                .iter()
                .find(|(binding, index, _, _)| Some(*binding) == row.binding() && index == ordinal)
                .ok_or_else(|| freeze("local-binding-or-ordinal-mismatch"))?;
            if row.local().is_some() {
                return Err(freeze("duplicate-local-installation"));
            }
            if row.initializer() != Some(*initializer)
                || (matches!(row, LocalCommitV1::Ordinary(_)) && initializer == local)
                || (matches!(
                    row,
                    LocalCommitV1::Map(_)
                        | LocalCommitV1::CallReceived(_)
                        | LocalCommitV1::OwnedArray(_)
                ) && initializer != local)
            {
                return Err(freeze("local-initializer-mismatch"));
            }
            commits.push((site.clone(), *local));
        }
        for (site, local) in commits {
            rows.get_mut(&site)
                .expect("validated row remains present")
                .install(local);
        }
        Ok(())
    }
}

fn freeze(reason: &str) -> String {
    format!("[freeze:contract][ordinary-new/local-commit/{reason}]")
}

#[path = "ordinary_new_local_commit/call_received.rs"]
mod call_received;
use call_received::{
    CallReceivedCommitV1, CallReceivedPhase, CallReceivedProgress, CallReceivedReleaseV1,
};
#[path = "ordinary_new_local_commit/emission_prepare.rs"]
mod emission_prepare;
pub(crate) use emission_prepare::{
    NewEmissionSelectionV1, NewEmissionUnavailableV1, PendingChildPhysicalValidationV1,
};
#[path = "ordinary_new_local_commit/call_validation_context.rs"]
mod call_validation_context;
#[path = "ordinary_new_local_commit/emission_validation.rs"]
mod emission_validation;
#[path = "ordinary_new_local_commit/handle_call.rs"]
mod handle_call;
#[path = "ordinary_new_local_commit/mixed_call.rs"]
mod mixed_call;
#[path = "ordinary_new_local_commit/reclaim.rs"]
mod reclaim;
#[path = "ordinary_new_local_commit/root_cleanup_graph.rs"]
mod root_cleanup_graph;
pub(in crate::mir) use call_validation_context::CallValidationContextV1;
#[path = "ordinary_new_local_commit/root_home.rs"]
mod root_home;
#[path = "ordinary_new_local_commit/root_validation.rs"]
mod root_validation;
#[path = "ordinary_new_local_commit/root_i64_origin_validation.rs"]
mod root_i64_origin_validation;

use reclaim::ReclaimUnpublishedEmissionV1;
pub(crate) use reclaim::ReclaimUnpublishedOriginV1;
pub(super) use root_home::{RootHomeExitProgress, RootHomeReleaseSubjectV1};

#[path = "ordinary_new_local_commit/finalized_root_handoff.rs"]
mod finalized_root_handoff;

#[path = "ordinary_new_local_commit/loop_cond_after_role.rs"]
mod loop_cond_after_role;
#[path = "ordinary_new_local_commit/physical_boundary.rs"]
pub(super) mod physical_boundary;

pub(in crate::mir) use root_home::EmittedDynamicInvocationCallProjectionV1;
pub(in crate::mir) use root_home::{
    CallPacketSourceLoanV1, CallPacketSourceV1, EmittedLexicalCallProjectionV1,
    LexicalCallArgumentProjectionV1, PreparedLexicalCallProjectionV1,
StoredReceiverFaultV1, StoredReceiverReadV1,
    TakenObjectArgumentOriginV1,
};

#[cfg(test)]
pub(in crate::mir) use root_home::ExpressionPhysicalProjectionRefV1;
pub(crate) use root_home::{
    checked_expression_core_with_index_v1, checked_scalar_invoke_operation_v1,
    FrameFreeExpressionReadV1,
};
pub(in crate::mir) use root_home::{
    validate_expression_acquisition_prefix_v1, validate_expression_acquisition_scope_v1,
    BranchReadPhiObservationV1, BranchScalarPhiObservationV1, BranchTextPhiObservationV1,
    EvaluatedExpressionValueV1, ExpressionCallArgumentSourceV1, ExpressionCallTransientPrefixV1,
    ExpressionReferenceReadV1,
};
pub(crate) use root_home::{
    BindingRebindExpressionContractV1, EmittedFieldArrayAppendV1, EmittedOwnedArrayAppendV1,
    ExpressionEmissionV1, FieldAppendTextProjectionV1, InitializerExpressionContractV1,
    OwnedArrayAppendCandidateV1,
};
pub(crate) use root_home::{
    MapFieldInstallEmissionV1, PreparedMapFieldInstallV1, RootLifecyclePrefixBindingGroupV1,
    StoredMapGetLocalEmissionV1, StoredMapGetReadEmissionV1, StoredMapGetReturnEmissionV1,
};

#[cfg(test)]
#[path = "ordinary_new_local_commit/root_return_construction_tests.rs"]
mod root_return_construction_tests;

pub(in crate::mir) use root_home::{
    borrowed_source_loop_phi_relations_v2, BoolConditionCursorV1, BoolConditionNodeProjectionV1,
    BoolConditionSealV1, BoolConditionValueProofV1, EmittedBoolConditionProjectionV1,
    SourceCleanupPlanV2, SourceLoopCleanupPlanV2, SourceLoopExitV2, SourceLoopPhysicalProofV2,
};

pub(crate) use root_home::{CheckedFieldWriteGraphV1, EmittedBorrowedFieldWriteV1};
pub(in crate::mir) use root_home::{
    EmittedFieldWriteRhsV1, FieldWriteRhsNodeV1, FieldWriteRhsProofV1, FieldWriteValueV1,
};

pub(crate) use self::root_home::{
    order_displaced_home_v2, fault_indices_after_normal_step_v2,
};
