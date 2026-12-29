//! Source-bound admission claims for the first Raw ordinary-`New` cohort.
//!
//! The claim is issued from the parser's final ordinary-box coverage and the
//! resolver's exact direct-local initializer relation. Builder headers, symbol
//! scans, and post-lowering target inference are deliberately outside this
//! owner.

use super::instance_construction::{
    new_execution_profile_v1, AllocationOnlyNewExecutionV1, ConstructionEligibilityV1,
    ConstructionSourceEligibilityV1, ConstructionUnavailableV1, NewExecutionProfileRefV1,
};
use crate::mir::function::ObjectDestructionDispositionV1;
use crate::mir::resolved_semantics::home_new_prefix::RootHomeExitKeyV1;
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

type BranchSiteV1 = (SourceNodeSiteV1, FunctionOwnerIdV1);
type BranchSplitV1 = (BasicBlockId, (BasicBlockId, BasicBlockId), Option<BasicBlockId>, Option<BasicBlockId>);

#[derive(Debug, Default)]
pub(in crate::mir) struct BranchEmissionTableV1(RefCell<BTreeMap<BranchSiteV1, BranchEmissionV1>>);

#[derive(Debug, Default)]
struct BranchEmissionV1 {
    split: Option<BranchSplitV1>,
    entry: Option<(BasicBlockId, usize)>,
    statement_end: Option<(BasicBlockId, usize)>,
    text: BTreeMap<BindingRefV1, Rc<BranchTextPhiObservationV1>>,
    dynamic: BTreeMap<BindingRefV1, Rc<BranchDynamicPhiObservationV1>>,
}

impl BranchEmissionTableV1 {
    pub(in crate::mir) fn record_split(&self, site: BranchSiteV1, split: BranchSplitV1) -> Result<(), String> {
        let mut rows = self.0.borrow_mut();
        let row = rows.entry(site).or_default();
        if row.split.is_some() {
            return Err(format!("[freeze:contract][if-form/outer-branch-drift] split recorded twice: {split:?}"));
        }
        row.split = Some(split);
        Ok(())
    }

    pub(in crate::mir) fn record_point(&self, site: BranchSiteV1, point: (BasicBlockId, usize), at_end: bool) {
        let mut rows = self.0.borrow_mut();
        let row = rows.entry(site).or_default();
        if at_end {
            row.statement_end = Some(point);
        } else {
            row.entry.get_or_insert(point);
        }
    }
}

// The source projection is extended while input cohorts are finishing, then
// replaced by the checked result at the same exact source sites.
#[derive(Debug)]
enum StaticLocalSourceSelectionV1 {
    Pending(BTreeMap<OwnedExprSiteV1, Option<StaticLocalSourceRefusalV1>>),
    Sealed {
        sites: BTreeMap<OwnedExprSiteV1, Result<Option<Rc<super::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1>>, String>>,
        root_routes: BTreeMap<FunctionOwnerIdV1, Result<(), String>>,
    },
}

/// The original formal read that prevented this selected call from closing.
#[derive(Debug)]
struct StaticLocalSourceRefusalV1 {
    issue: String,
    ordinal: u32,
    actual_site: SourceExprSiteV1,
    read_site: SourceExprSiteV1,
}

impl StaticLocalSourceSelectionV1 {
    fn pending(sites: BTreeSet<OwnedExprSiteV1>) -> Self {
        Self::Pending(sites.into_iter().map(|site| (site, None)).collect())
    }
}

pub(crate) use self::birth_abi_handoff::BirthAbiHandoffV1;
use super::instance_constructor_semantic::{
    InstanceConstructorBirthLookupErrorV1, VerifiedInstanceConstructorSemanticBatchV1,
    VerifiedInstanceConstructorSemanticRowV1,
};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::instance_constructor_abi::{
    InstanceConstructorAbiErrorV1, InstanceConstructorAbiV1,
};
use crate::mir::resolved_semantics::home_new_prefix::{
    CallerNewHomePrefixV1, HomePrefixUnavailableV1, LiveHomeV1, ResultNewHomePrefixV1,
    TerminalMapGetReturnV1, TerminalRelationV1,
};
#[cfg(test)]
use crate::mir::resolved_semantics::home_new_prefix::{
    SelectedNewArgumentUnavailableV1, TerminalIntegerLiteralReturnV1, TerminalUnitReturnV1,
};
use crate::mir::resolved_semantics::DeclaredInstanceCallSemanticEffectV1;
use crate::mir::resolved_semantics::FunctionOwnerIdV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, OwnedExprSiteV1, SourceBindingSiteV1, SourceExprSiteV1, SourceNodeSiteV1,
    SourcePathSegmentV1, SourceStmtSiteV1,
};
use crate::mir::{BasicBlockId, Effect, EffectMask};
use hakorune_mir_defs::{CanonicalSameModuleCallableKeyV1, SameModuleCallableNamespaceV1};

#[path = "ordinary_new_call_routes.rs"]
mod call_routes;
pub(crate) use call_routes::{CallSlotTableV1, CallSlotV1, LocalRouteWriterV1};
pub(crate) type CallRouteTableV1 = call_routes::CallRouteTableV1<LifecycleEffectsV1>;
// Original expression evidence precedes argument qualification and effect-list validation.
pub(crate) type LifecycleEffectsV1 = Result<Result<Rc<[crate::mir::resolved_semantics::home_new_prefix::LifecyclePrefixSourceV1]>, &'static str>, String>;
use call_routes::insert_free_v1;
#[path = "ordinary_new_claim_access.rs"]
mod claim_access;
#[path = "ordinary_new_arguments.rs"]
mod ordinary_new_arguments;
pub(crate) use ordinary_new_arguments::{
    ArgumentFieldArrayReadSourceV1, NewClaimOriginalV1, SelectedNewArgumentKindV1,
    OrdinaryNewTrivialArgumentV1, QualifiedStaticCallArgumentKindV1,
};
#[path = "ordinary_new_branch_source_index.rs"]
mod branch_source_index;
#[path = "ordinary_new_completion_index.rs"]
mod completion_index;
#[path = "ordinary_new_completion_lookup.rs"]
mod completion_lookup;
#[path = "ordinary_new_object_end.rs"]
mod object_end;
#[path = "ordinary_new_scalar_operations.rs"]
mod scalar_operations;
pub(in crate::mir) use scalar_operations::OriginalScalarAppendV1;
#[path = "ordinary_new_coseal_helpers.rs"]
mod coseal_helpers;
#[path = "ordinary_new_field_reads.rs"]
mod field_reads;
pub(in crate::mir) use field_reads::LocalFieldReadSourceV1;
#[path = "ordinary_new_field_write_claim.rs"]
mod field_write_claim;
pub(crate) use field_write_claim::TextFieldValueSourceV1;
pub(super) use field_write_claim::{
    DeclaredFieldValueSourceV1, FieldValueSourcesV1, OrdinaryNewFieldWriteClaimsV1,
};
pub(crate) use field_write_claim::{
    EntryFieldWriteSourceV1, OriginalFieldWriteSourceLoanV1, OwnedLocalFieldWriteSourceV1,
};
pub(super) use field_write_claim::{
    OrdinaryNewFieldWriteClaimDraftV1, OriginalFieldWriterInventoryV1,
};
pub(super) use terminal_home::ExpressionFieldRootSourceV1;
// The helper owns the exact `SourcePathSegmentV1::Initializer` admission shape.
use coseal_helpers::no_birth_constructor_disposition;
#[path = "ordinary_new_coseal_issue.rs"]
mod coseal_issue;
pub(super) use coseal_issue::issue_ordinary_source_cohort_v1;
pub(in crate::mir) use coseal_issue::source_claims::StoredChildFieldSourceV1;
#[path = "ordinary_new_terminal_map_get_return.rs"]
mod terminal_map_get_return;
pub(crate) use terminal_map_get_return::{
    PreparedTerminalMapGetReturnV1, StoredMapGetReturnSourceLoanV1, StoredMapGetSourceLoanV1,
};
#[path = "birth_abi_handoff.rs"]
mod birth_abi_handoff;
#[path = "ordinary_new_candidate.rs"]
mod candidate;
pub(in crate::mir::normal_callable_semantic_package) use candidate::LocalNewRootSourceV1;
#[path = "ordinary_new_lexical_instance_call.rs"]
pub(super) mod lexical_instance_call;
pub(in crate::mir) use lexical_instance_call::CheckedIntegerGuardV1;
pub(super) use lexical_instance_call::ClosedOriginalCoreSourceV1;
pub(crate) use lexical_instance_call::LexicalInstanceCallSourceTargetV1;
pub(crate) use lexical_instance_call::ResultPathFieldSourceLoanV1;
pub(in crate::mir) use lexical_instance_call::{MainArgumentKindV1, MainArgumentsSourceV1};
#[cfg(test)]
pub(in crate::mir::normal_callable_semantic_package) use lexical_instance_call::{
    StoredReceiverSourceOriginV1, StoredReceiverSourceV1,
};
pub(in crate::mir::normal_callable_semantic_package) use lexical_instance_call::ArrayHolderLifecycleRecipeV1;
pub(in crate::mir::normal_callable_semantic_package) use lexical_instance_call::BorrowedAppMainSourceLoanV1;
pub(in crate::mir) use local_commit::EmittedDynamicInvocationCallProjectionV1;
pub(crate) use local_commit::EmittedOwnedArrayReadV1;
#[cfg(test)]
pub(in crate::mir) use local_commit::ExpressionPhysicalProjectionRefV1;

pub(crate) use local_commit::PreparedRootLexicalCallBindingGroupV1;
pub(crate) use local_commit::PreparedStaticTerminalPacketV1;
pub(crate) use local_commit::{
    checked_expression_core_with_index_v1, checked_scalar_invoke_operation_v1,
    FrameFreeExpressionReadV1,
};
pub(in crate::mir) use local_commit::{
    validate_expression_acquisition_prefix_v1, validate_expression_acquisition_scope_v1,
    BranchDynamicAcquisitionV1, BranchDynamicPhiObservationV1, BranchReadPhiObservationV1, BranchScalarPhiObservationV1, BranchTextPhiObservationV1,
    EvaluatedExpressionValueV1, ExpressionCallArgumentSourceV1, ExpressionCallTransientPrefixV1,
    ExpressionReferenceReadV1,
};
pub(crate) use local_commit::{EmittedReadArgumentV1, ReadActualSourceLoanV1};
pub(in crate::mir) use local_commit::{
    FinalizedObjectReturnOriginV1, FinalizedObjectReturnOutcomeV1,
};
pub(crate) use local_commit::{
    MapFieldInstallEmissionV1, PreparedMapFieldInstallV1, StoredMapGetLocalEmissionV1,
    StoredMapGetReadEmissionV1, StoredMapGetReturnEmissionV1,
};
pub(crate) use local_commit::{NewEmissionSelectionV1, NewEmissionUnavailableV1};
pub(crate) use local_commit::BodyEndValueV1;
pub(crate) use local_commit::release_array_first_v1;
pub(crate) use local_commit::{HomeCleanupActionV1, RootHomeFaultSequencesV1, RootHomeReleaseOriginV1, RootHomeReleaseSubjectV1};
#[path = "ordinary_new_local_commit.rs"]
mod local_commit;
pub(in crate::mir) use lexical_instance_call::BorrowedCompareCarrierOperandLoanV1;
pub(crate) use lexical_instance_call::BorrowedCompareIntegerLiteralLoanV1;
pub(in crate::mir) use lexical_instance_call::BorrowedCompareIntegerLiteralMaterializationV1;
pub(in crate::mir) use lexical_instance_call::BorrowedCompareMaterializationV1;
pub(crate) use lexical_instance_call::BorrowedCompareSourceLoanV1;
pub(crate) use lexical_instance_call::OrdinaryResultSourceLoanV1;
pub(in crate::mir) use lexical_instance_call::{
    BorrowedFormalActualSourceV1, BorrowedFormalDomainV1, PreparedBorrowedFormalActualV1,
};
pub(in crate::mir) use lexical_instance_call::{
    BorrowedMulMaterializationV1, BorrowedMulSourceLoanV1,
};
pub(crate) use lexical_instance_call::{
    BorrowedScalarResultSourceLoanV1, CallableResultSourceV1, CallableScalarResultSourceLoanV1,
    LexicalInstanceCallDispositionRowV1,
};
#[path = "ordinary_new_receiver_call_observation.rs"]
mod receiver_call_observation;
pub(crate) use receiver_call_observation::ReceiverCallClassObservationV1;
#[path = "ordinary_new_result_class_claim.rs"]
pub(super) mod result_class_claim;
pub(in crate::mir::normal_callable_semantic_package) use result_class_claim::verified_value_return_sites;
pub(crate) use result_class_claim::{
    BorrowedCallResultSourceLoanV1, BorrowedCallSourceLoanV1,
    BorrowedNullableLocalSourceLoanV1, MapStoredResultSourceV1, MixedLocalCallSourceLoanV1,
    ObjectReturnCallQualificationV1, OrdinaryNewResultClassV1, ResultExitOriginV1,
    ResultOriginWitnessV1, ResultValueOriginV1, ResultWitnessStepV1,
};
#[path = "ordinary_new_field_array_read_source.rs"]
mod field_array_read_source;
pub(crate) use field_array_read_source::{
    CanonicalArrayFieldReadSourceV1, CheckedFieldArrayAccessSourceV1,
};

#[path = "array_i64_fields.rs"]
mod array_i64_fields;
#[path = "container_field_uses.rs"]
mod container_field_uses;
#[path = "ordinary_new_root_instance_call.rs"]
mod root_instance_call;
#[path = "ordinary_new_terminal_access.rs"]
mod terminal_access;
#[path = "ordinary_new_terminal_home.rs"]
mod terminal_home;
use candidate::OrdinaryNewCandidate;
pub(in crate::mir::normal_callable_semantic_package) use terminal_home::{
    entry_receiver_box_proof, nullable_result_integer_field, receiver_array_field,
    receiver_scalar_field, source_declared_field,
};

pub(crate) use local_commit::{
    FinalizedBirthActualsV1, FinalizedRootResultAbiV1, FinalizedRootSourceHandoffV1,
    QualifiedFieldWriteReceiverV1, TerminalNullReturnSourceLoanV1,
};
pub(crate) use root_instance_call::RootInstanceCallDispositionRowV1;

#[derive(Debug)]
pub(crate) enum RootCallDispositionV1 {
    Direct(super::direct_call_loan::DirectCallDispositionRowV1),
    Instance(RootInstanceCallDispositionRowV1),
    Lexical(std::rc::Rc<local_commit::EmittedLexicalCallProjectionV1>),
}

pub(crate) use candidate::{OrdinaryNewConstructorDispositionV1, VerifiedOrdinaryNewBirthRecipeV1};

/// One sealed owned field child of an object, in declaration order.
/// `Array` children release through `OwnedFieldResidenceRelease`;
/// `Object` children release through `OwnedObjectFieldRelease`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OwnedFieldChildV1 {
    pub(crate) field: CanonicalFieldRefV1,
    pub(crate) kind: OwnedFieldChildKindV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnedFieldChildKindV1 {
    Residence(crate::mir::instruction::FieldResidenceEndModeV1),
    /// The child object's canonical identity. Eligible no-hook user children
    /// retain their sealed nested field inventory for teardown.
    Object(CanonicalObjectIdV1),
}

/// The sealed `new` evidence both claim families carry identically — one
/// shared core so the site/class/constructor/construction/object rows exist
/// once, never as duplicated fields to keep in sync.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OrdinaryNewClaimCoreV1 {
    site: OwnedExprSiteV1,
    class: Box<str>,
    arity: usize,
    constructor: OrdinaryNewConstructorDispositionV1,
    /// R's argument rows and construction plan; the take shares it read only.
    original: Rc<NewClaimOriginalV1>,
    construction_source: ConstructionSourceEligibilityV1,
    allocation_execution: Option<AllocationOnlyNewExecutionV1>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OrdinaryNewAdmissionClaimV1 {
    core: OrdinaryNewClaimCoreV1,
    destination: BindingRefV1,
    declaration: SourceBindingSiteV1,
    home_prefix: Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>,
}

/// Bounded return-position claim for `return new <class>(...)`. The fresh
/// object's ownership transfers to the caller at the Return edge, so the
/// claim carries no destination binding or local declaration — the
/// destination-less `ResultNewHomePrefixV1` stands in their place. The
/// emitted object value must land on `Return { value }` exactly; the
/// caller-side Handle result ABI is a separate downstream family.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OrdinaryNewResultClaimV1 {
    core: OrdinaryNewClaimCoreV1,
    home_prefix: Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OrdinaryNewClaimTakeErrorV1 {
    Unavailable,
    Mismatch,
}

#[path = "external_home_calls.rs"]
mod external_home_calls;

/// Lower's table of the claims not yet taken, kept beside the claim types.
/// Its rows are reachable only through the operations in its child module.
mod unacquired_claims {
    use super::*;

    /// Lower's unacquired ordinary `new` claims.
    ///
    /// Resolve issues every local and return-position claim once; Lower takes
    /// each at most once. Before its take a row is here; after it the pending
    /// commit in the ledger's local commits follows it, so a taken claim is never
    /// seen as unacquired. There is no separate Taken set and no route back to
    /// the ledger: readers get questions and read-only loans inside a closure.
    #[derive(Debug)]
    pub(in crate::mir) struct UnacquiredNewClaimsV1 {
        pub(in crate::mir::normal_callable_semantic_package) local:
            UnacquiredRowsV1<OrdinaryNewAdmissionClaimV1>,
        pub(in crate::mir::normal_callable_semantic_package) result:
            UnacquiredRowsV1<OrdinaryNewResultClaimV1>,
    }

    /// One kind of unacquired claim by exact site. Its questions, loans and
    /// take are the same for both kinds and open only to the co-seal; what
    /// one kind alone answers stays on `UnacquiredNewClaimsV1`.
    #[derive(Debug)]
    pub(in crate::mir::normal_callable_semantic_package) struct UnacquiredRowsV1<C> {
        rows: RefCell<BTreeMap<OwnedExprSiteV1, C>>,
    }

    mod operations;
}


#[derive(Debug)]
pub(crate) struct OrdinaryNewClaimLedgerV1 {
    physical_validation_scope: RefCell<Option<Rc<local_commit::PhysicalValidationState>>>,
    branch_source_scope: RefCell<Option<branch_source_index::BranchSourceScope>>,
    /// Lower's unacquired local and return-position claims. A take removes
    /// the row; the pending commit in `local_commits` then follows it.
    pub(in crate::mir) unacquired_new: unacquired_claims::UnacquiredNewClaimsV1,
    /// Lower's scalar-operation and null-comparison emission table. It lends
    /// operations only: recording stays inside this package.
    pub(in crate::mir) scalar_emissions: scalar_operations::ScalarEmissionTableV1,
    ordinary_box_names: Box<[Box<str>]>,
    original_object_sources: Option<
        Rc<
            [(
                crate::parser::ParserOrdinaryBoxSourceRowV1,
                CanonicalObjectIdV1,
            )],
        >,
    >,
    // Borrow the package's single immutable catalog; never reissue parameters.
    original_parameter_contracts: Rc<super::model::OwnedCallableParameterContractsV1>,
    // The original signature is issued after source assembly. This slot is
    // write-once and shares the signature cohort used at the package boundary.
    original_instance_input_issuance: std::cell::OnceCell<(
        Rc<super::selected_mapping::VerifiedSelectedCallableBatchMapV1>,
        Rc<super::physical_signature::VerifiedCallablePhysicalSignatureCohortV1>,
    )>,
    // Package-owned obligations; never stored back in source/Completion.
    array_holder_lifecycles:
        RefCell<BTreeMap<BindingRefV1, Rc<lexical_instance_call::ArrayHolderLifecycleRecipeV1>>>,
    // External Homes retain their checked End and exact Normal result.
    external_call_emissions: RefCell<BTreeMap<OwnedExprSiteV1, external_home_calls::ExternalCallEmissionV1>>,
    external_home_ends: RefCell<BTreeMap<BindingRefV1, (OwnedExprSiteV1, crate::mir::instruction::PluginInvokeV1)>>,
    local_commits: RefCell<BTreeMap<OwnedExprSiteV1, local_commit::LocalCommitV1>>,
    root_validation: RefCell<local_commit::RootNewValidation>,
    main_arguments_source: Option<Rc<MainArgumentsSourceV1>>,
    main_arguments: RefCell<Option<Rc<crate::mir::builder::MainArgumentsEmissionV1>>>,
    child_physical_validation:
        RefCell<BTreeMap<FunctionOwnerIdV1, local_commit::ChildPhysicalValidation>>,
    /// The last root Home exit validation of each owner: every explicit exit
    /// matched, or the first exit (or the whole owner) it could not reach.
    exit_ownership_rows:
        RefCell<BTreeMap<FunctionOwnerIdV1, Result<(), (Option<SourceStmtSiteV1>, &'static str)>>>,
    // One exit progress row per (owner, source exit statement site): a
    // function with several `return` statements carries independent evidence
    // and one exit's row can never satisfy another.
    root_exits: RefCell<
        BTreeMap<(FunctionOwnerIdV1, RootHomeExitKeyV1), local_commit::RootHomeExitProgress>,
    >,
    pub(in crate::mir) branch_emissions: BranchEmissionTableV1,
    // Physical closures of the original source flow’s lexical body ends.
    lexical_cleanup: RefCell<BTreeMap<
        FunctionOwnerIdV1,
        Vec<Rc<crate::mir::builder::EmittedSourceCleanupV2<crate::mir::resolved_semantics::SourceNodeSiteV1>>>,
    >>,
    // Physical bindings for the bounded source-local Call prefix. These are
    // consumed by the existing root Call entry; they do not issue a target or
    // create a second lifecycle owner.
    root_local_call_bindings:
        RefCell<BTreeMap<FunctionOwnerIdV1, Vec<local_commit::RootLifecyclePrefixBindingGroupV1>>>,
    /// Canonical LoopCond after roles. These permit exact
    /// PHI capture but issue no lifecycle or Loop authority here.
    loop_cond_after_roles: RefCell<
        BTreeMap<
            (FunctionOwnerIdV1, SourceStmtSiteV1),
            std::rc::Rc<crate::mir::builder::VerifiedLoopCondAfterPhysicalRoleV1>,
        >,
    >,
    // The local-call sites `co_seal_lifecycle` routed through the lifecycle
    // lane under each caller owner. Sealed I64 `local_calls()` rows are the
    // candidate set only: a callee with no sealed lifecycle product keeps
    // the scalar Call route and owes no binding group, so this marked subset
    // — not the whole sealed prefix — is the binding-group expectation.
    lifecycle_local_call_sites: RefCell<CallRouteTableV1>,
    // Physical bindings for the source-issued typed Map read chain. The
    // selected caller records these only after the typed Invoke and its
    // Normal/Fault projections are emitted.
    map_read_bindings: RefCell<
        BTreeMap<
            FunctionOwnerIdV1,
            Vec<(
                OwnedExprSiteV1,
                Vec<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>,
            )>,
        >,
    >,
    root_instance_calls:
        CallSlotTableV1<std::convert::Infallible, root_instance_call::RootInstanceCallDispositionRowV1>,
    lexical_source_targets:
        Option<lexical_instance_call::PreparedLexicalInstanceCallSourceTargetsV1>,
    // Original package-wide Dynamic member-call source rows. Loop source
    // classification borrows these exact resolver targets; it does not infer
    // calls from selector text or Home observations.
    source_dynamic_member_calls:
        Option<Box<[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1]>>,
    // Source-only transport closure. Errors are retained for the selected
    // prefix callback; neither Ok nor Err installs or changes a carrier.
    borrowed_formal_source:
        Option<Result<lexical_instance_call::PreparedBorrowedFormalIngressV1, String>>,
    // One source-bound product or refusal per Loop site. Home and raw entry
    // cannot consume it until their separate verified loan slices.
    selected_loop_products: coseal_issue::SelectedLoopProductV1,
    // The existing source dispatch projection retains per-site error scope.
    borrowed_static_source_sites: Option<Result<StaticLocalSourceSelectionV1, String>>,
    borrowed_formal_actuals: lexical_instance_call::PendingBorrowedFormalActualsV1,
    // Existing formal values joined to the borrowed source projection. This
    // correspondence does not install a carrier or authorize a backend.
    borrowed_i64_results: lexical_instance_call::BorrowedResultCohortV1,
    borrowed_entry_values: RefCell<
        BTreeMap<FunctionOwnerIdV1, lexical_instance_call::BorrowedOrdinaryEntryPhysicalV1>,
    >,
    lexical_instance_calls: CallSlotTableV1<
        lexical_instance_call::LexicalInstanceCallSourceTargetV1,
        lexical_instance_call::LexicalInstanceCallDispositionRowV1,
    >,
    root_instance_call_expected: RefCell<BTreeSet<FunctionOwnerIdV1>>,
    // Argument-position `receiver.field` reads keyed by the exact
    // `FieldAccess` argument expression site — issued only for argument
    // rows the sealed observation proved `I64Field`, consumed once by the
    // selected `new` admission's argument materialization.
    argument_field_reads: field_reads::ArgumentFieldReadTableV1,
    // Local-initializer `receiver.field` reads keyed by the exact
    // `FieldAccess` initializer expression site — issued by the sealed
    // `local_read_field` proof and consumed once by the raw field-read
    // interception inside the claimed body's local statement lowering.
    local_field_reads: field_reads::LocalFieldReadTableV1,
    birth_abi_handoffs: RefCell<BTreeMap<OwnedExprSiteV1, BirthAbiHandoffV1>>,
    // Destination-less verified `Birth` recipes for `new` sites outside the
    // local-commit claim lane (non-`[Body, Initializer]` positions). An entry
    // admits only the checked `InvokeOperation::Birth` edge at that site; it
    // issues no destination, home, or lifecycle authority.
    birth_site_index:
        RefCell<BTreeMap<OwnedExprSiteV1, (VerifiedOrdinaryNewBirthRecipeV1, BirthAbiHandoffV1)>>,
    /// Emitted provider `new` Birth edges recorded by the construction-store
    /// emitter; the final root handoff folds them into `birth_actuals` with
    /// the same per-site exclusivity as claim rows.
    provider_births: RefCell<Vec<local_commit::ProviderBirthRecordV1>>,
    // Field-class provenance: `(owning box, field)` claims a class only
    // when every package write to that field is an attributed `me.` write
    // storing `new` of one agreed ordinary box. Read-only after issuance;
    // missing/ambiguous writers simply produce no row.
    field_write_claims: field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    // Owned field children per canonical object, issued once with the
    // claims: `Some` means every residence-capable declared field has a
    // sealed birth-side residence and `None` means the destruction
    // disposition requires children the package never proved. Objects
    // outside the owned-field dispositions carry no row at all.
    pub(super) owned_field_children:
        BTreeMap<CanonicalObjectIdV1, Option<Box<[OwnedFieldChildV1]>>>,
    // Callable result-class provenance: a selected callable claims a class
    // only when its sealed body ends in a `return` and every `return` row
    // constructs `new` of one agreed ordinary box. Read-only after
    // issuance; non-uniform evidence simply produces no row.
    callable_result_classes: result_class_claim::OrdinaryNewResultClassClaimsV1,
    // Whole-Box `ArrayBox` element-integer census: `box name -> canonical
    // proven fields`, issued once before any walk. The probe lane, the
    // verified lane, and the borrowed-result return proof all consult this
    // one sealed set — a field outside it keeps the manifest `Dynamic`
    // get result everywhere.
    pub(super) array_i64_fields:
        BTreeMap<Box<str>, BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    // Claim-faithful `local x = me.m(..)` call-result observations, keyed
    // by the exact call site. Minted by the deferred pass after the
    // result-class fixpoint; `NullableObject` evidence never authorizes
    // Handle behavior.
    receiver_call_observations:
        BTreeMap<OwnedExprSiteV1, receiver_call_observation::ReceiverCallClassObservationV1>,
    // Terminal relations are keyed by the exact source exit statement site:
    // the App Main root map is owner-implied and the owner index shares
    // that SAME map alongside child maps. Physical scalar storage keeps
    // the original Root site-only and child owner+site books separately.
    // One exit's evidence is never borrowed for another.
    terminal_relation: Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>,
    // One signature-ready source seal; Some(empty) is also sealed.
    normal_return_dispositions: Option<
        BTreeMap<
            (FunctionOwnerIdV1, SourceStmtSiteV1),
            completion_index::NormalReturnDispositionV1,
        >,
    >,
    terminal_relation_index:
        BTreeMap<FunctionOwnerIdV1, Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>>,
    terminal_scalar_literal_value:
        RefCell<BTreeMap<SourceStmtSiteV1, terminal_access::TerminalScalarLiteralEmissionV1>>,
    terminal_scalar_literal_values: RefCell<
        BTreeMap<
            (FunctionOwnerIdV1, SourceStmtSiteV1),
            terminal_access::TerminalScalarLiteralEmissionV1,
        >,
    >,
    /// App Main's from issuance; the Script root's arrives at its registration.
    root_completion: std::cell::OnceCell<
        Result<
            Rc<crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1>,
            crate::mir::resolved_control_flow::FunctionCompletionVerificationErrorV1,
        >,
    >,
    completion_index: BTreeMap<
        FunctionOwnerIdV1,
        Result<
            Rc<crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1>,
            crate::mir::resolved_control_flow::FunctionCompletionVerificationErrorV1,
        >,
    >,
    // The parser-issued AppMain anchor travels with the Completion/terminal
    // source loan. It is comparison-only and never substitutes a key, name,
    // ABI, or physical root selection.
    app_main_identity: Option<crate::parser::CallableDeclarationIdentityV1>,
    app_main_catalog_key: Option<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>,
}
#[path = "ordinary_new_ledger.rs"]
mod ledger;

#[derive(Debug)]
pub(crate) enum OrdinaryNewCoSealIssueV1 {
    ResultKindConflict {
        issue: String,
    },
    CompletionSeed(super::physical_header::CallablePhysicalHeaderIssueV1),
    CompletionIndexRetention {
        reason: &'static str,
    },
    RootTerminalSource(HomePrefixUnavailableV1),
    BorrowedFormalIngress {
        site: OwnedExprSiteV1,
        issue: String,
    },
    /// An Array element which is itself an Array, in a use not built.
    ArrayElement(String),
    BatchLoan,
    SourceNavigation {
        site: OwnedExprSiteV1,
    },
    InitializerBindingMismatch {
        site: OwnedExprSiteV1,
    },
    NewStaticBox {
        diagnostic: String,
    },
    OrdinaryBoxCoverageMissing {
        site: OwnedExprSiteV1,
        class: Box<str>,
    },
    OrdinaryBoxCoverageDuplicate {
        site: OwnedExprSiteV1,
        class: Box<str>,
    },
    ConstructorLookup {
        site: OwnedExprSiteV1,
        class: Box<str>,
        error: InstanceConstructorBirthLookupErrorV1,
    },
    ConstructorAbi {
        site: OwnedExprSiteV1,
        class: Box<str>,
        error: InstanceConstructorAbiErrorV1,
    },
    BirthTargetInvalid {
        site: OwnedExprSiteV1,
        class: Box<str>,
        arity: usize,
    },
    BirthCompletionNotUnit {
        site: OwnedExprSiteV1,
        class: Box<str>,
    },
    BirthEffectUnsupported {
        site: OwnedExprSiteV1,
        class: Box<str>,
    },
    ConstructorRelationMismatch {
        site: OwnedExprSiteV1,
        class: Box<str>,
        arity: usize,
    },
    BirthConstructorMissing {
        site: OwnedExprSiteV1,
        class: Box<str>,
        arity: usize,
    },
    /// A `take` birth formal needs an explicit `move x` actual: there is no implicit move.
    TakeActualRequiresMove {
        site: OwnedExprSiteV1,
        class: Box<str>,
        ordinal: u32,
    },
    /// A `take` formal the birth never hands to a field: ownership would have nowhere to go.
    TakeFormalNotStored {
        site: OwnedExprSiteV1,
        class: Box<str>,
        ordinal: u32,
    },
    /// A `take` formal owns exactly one non-optional user box; any other declared
    /// type is refused by name at the source, before any lane or the backend view.
    TakeFormalDeclarationUnavailable {
        site: OwnedExprSiteV1,
        class: Box<str>,
        ordinal: u32,
    },
    /// The wrong spelling: a `take` formal is stored only by `me.f = move x`, and `move x`
    /// is only for `take` formals. `issue` is `TakeStoreRequiresMove` or `MoveRequiresTakeFormal`.
    BirthStoreOwnershipMismatch {
        site: OwnedExprSiteV1,
        class: Box<str>,
        issue: super::instance_construction::ConstructionUnavailableV1,
    },
    /// The birth owns a `take` formal and its source is spelled correctly, but the form
    /// is not connected yet (`issue` names why). A take birth has no legacy route.
    TakeBirthSourceUnconnected {
        site: OwnedExprSiteV1,
        class: Box<str>,
        issue: super::instance_construction::ConstructionUnavailableV1,
    },
    DuplicateSite {
        site: OwnedExprSiteV1,
    },
    FieldReadOwnerMismatch {
        site: OwnedExprSiteV1,
    },
    /// A sealed `I64Field` argument row reached the ledger without the
    /// staged issuer proof at its exact `FieldAccess` site.
    ArgumentFieldReadMissing {
        site: OwnedExprSiteV1,
    },
    FieldArrayArgumentSource {
        site: OwnedExprSiteV1,
        detail: Box<str>,
    },
    AppMainIdentityMissing,
    AppMainIdentityDuplicate,
}

impl OrdinaryNewCoSealIssueV1 {
    pub(super) fn borrowed_formal_ingress(site: OwnedExprSiteV1, issue: String) -> Self {
        Self::BorrowedFormalIngress { site, issue }
    }
}

#[cfg(test)]
#[path = "ordinary_new_lexical_instance_call_tests.rs"]
mod lexical_instance_call_tests;
#[cfg(test)]
#[path = "ordinary_new_terminal_result_tests.rs"]
mod terminal_result_tests;
#[cfg(test)]
#[path = "ordinary_new_coseal_tests.rs"]
mod tests;

pub(in crate::mir) use local_commit::{
    CallPacketSourceLoanV1, CallPacketSourceV1, EmittedLexicalCallProjectionV1,
    FinalizedLexicalCallContextV1, LexicalCallArgumentProjectionV1,
    PreparedLexicalCallProjectionV1,
    StoredReceiverFaultV1, StoredReceiverReadV1, TakenObjectArgumentOriginV1,
};

#[cfg(test)]
pub(in crate::mir::normal_callable_semantic_package) use result_class_claim::source_result_facts_for_test;

pub(crate) use local_commit::{
    EmittedFieldArrayAppendV1, EmittedOwnedArrayAppendV1, ExpressionEmissionV1,
    FieldAppendTextProjectionV1, OwnedArrayAppendCandidateV1, RootLifecyclePrefixBindingGroupV1,
};

pub(crate) use local_commit::EmittedOwnedArrayHolderV1;

pub(in crate::mir) use local_commit::{
    borrowed_source_loop_phi_relations_v2, BoolConditionCursorV1, BoolConditionNodeProjectionV1,
    BoolConditionSealV1, BoolConditionValueProofV1, EmittedBoolConditionProjectionV1,
    SourceCleanupPlanV2, SourceLoopCleanupPlanV2, SourceLoopExitV2, SourceLoopPhysicalProofV2,
};

pub(in crate::mir) use local_commit::CallValidationContextV1;

#[path = "ordinary_new_main_arguments.rs"]
mod main_arguments;

pub(in crate::mir) use lexical_instance_call::BorrowedArraySetSourceLoanV1;
pub(crate) use lexical_instance_call::{BorrowedFieldWriteSourceLoanV1, FieldWriteSourceLoanV1};

pub(crate) use local_commit::{CheckedFieldWriteGraphV1, EmittedBorrowedFieldWriteV1};
pub(in crate::mir) use local_commit::{
    EmittedFieldWriteRhsV1, FieldWriteRhsNodeV1, FieldWriteRhsProofV1, FieldWriteValueV1,
};

pub(crate) use lexical_instance_call::{
    ArgumentExpressionSourceLoanV1, DynamicEntryReadV1, FiniteEntryReadV1,
};

pub(crate) use lexical_instance_call::BorrowedFormalEntryReadRequirementV1;

pub(crate) use local_commit::{
    select_replacement_end_v2, fault_indices_after_normal_step_v2, CarrierHandoffV1,
};

pub(in crate::mir) use lexical_instance_call::SourceValueSumV1;

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn corroborate_field_map_source_v1(
        &self,
        source: &super::core_method_source::FieldMapReceiverSourceV1,
    ) -> bool {
        source.same_source(&self.field_write_claims)
    }
}

pub(in crate::mir) use local_commit::{
    EmittedNewArgumentV1, EmittedNewExpressionV1, NewArgumentCleanupV1,
};

pub(in crate::mir) use local_commit::{BorrowedCallArgumentOriginV1, FinalizedBorrowedCallPacketV1};

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn result_kind_catalog_v1(
        &self,
    ) -> Option<&super::callee_result_kind::CalleeResultKindCatalogV1> {
        self.callable_result_classes.result_catalog_v1()
    }
}
