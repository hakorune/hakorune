//! Caller-prefix Home availability, issued from one resolved source loan.
//! A successful prefix describes Normal-path installations, not runtime
//! cleanup readiness. Construction/argument unwind remains a required
//! dependency; unknown prefix meaning never becomes an empty Home list.

#[path = "home_field_source.rs"]
mod field_source;
pub(crate) use crate::mir::loop_recipe_contract::RetainedSourceLoopProductV1;
pub(crate) use field_source::{
    HomeFieldSourceConsultV1, NoScalarFieldSourceV1,
};

use super::{
    BindingRefV1, ExprChildRoleV1, FunctionOwnerIdV1, HomeDemandV1, OwnedExprSiteV1,
    ResolvedLexicalRefV1, ResolvedLiteralSourceV1, ResolvedMethodCallReceiverSourceV1,
    SourceBindingSiteV1, SourceExprSiteV1, SourcePathSegmentV1, SourceStmtSiteV1,
    VerifiedInstanceEntryHomeLoanV1,
};
use crate::ast::ASTNode;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;

use crate::mir::normal_callable_semantic_package::ObjectReturnCallQualificationV1;
use crate::mir::resolved_control_flow::{
    issue_new_fault_continuation_v1, issue_result_new_fault_continuation_v1, issue_shared_new_fault_continuation_v1, NewFaultContinuationV1,
};
use std::collections::{BTreeMap, BTreeSet};

/// Exact source-use request; this port consults original evidence only.
#[derive(Clone, Copy)]
pub(crate) enum BorrowedViewUseRequestV1<'a> {
    TaggedStaticArgument {
        binding: BindingRefV1,
        formal: BindingRefV1,
    },
    FormalFieldWriteReceiver {
        target: &'a SourceExprSiteV1,
        binding: BindingRefV1,
        root: BindingRefV1,
    },
    FormalFieldWriteValue {
        target: &'a SourceExprSiteV1,
    },
    ArrayElementFieldIndexValue {
        call: &'a SourceExprSiteV1,
        index: &'a SourceExprSiteV1,
        binding: BindingRefV1,
        root: BindingRefV1,
    },
    Operand,
    CheckedCompareOperand {
        binary: &'a OwnedExprSiteV1,
    },
    CheckedAddOperand {
        binary: &'a OwnedExprSiteV1,
    },
    IntegerReturn {
        exit: &'a SourceStmtSiteV1,
        binding: BindingRefV1,
    },
    IntegerFieldArrayReturn {
        exit: &'a SourceStmtSiteV1,
    },
    IntegerNestedFieldReturn {
        exit: &'a SourceStmtSiteV1,
        receiver: BindingRefV1,
    },
    IntegerMulReturn {
        exit: &'a SourceStmtSiteV1,
    },
}

#[path = "selected_new_arguments.rs"]
mod selected_new_arguments;
pub(crate) use selected_new_arguments::{
    QualifiedStaticCallArgumentKindV1,
    argument_source_unavailable_tag_v1, SelectedNewArgumentKindV1, SelectedNewArgumentObservationV1, SelectedNewArgumentUnavailableV1,
    SelectedNewArgumentV1,
};

pub(in crate::mir::resolved_semantics) const TEXT_ACQUISITION_OUTSIDE_DECLARATION_ORDER: &str =
    "text-acquisition-outside-declaration-order";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HomePrefixUnavailableV1 {
    EntryDemandMissing,
    SourceMismatch,
    LexicalCarrierEndUnproved,
    MoveUnsupported(SourceExprSiteV1),
    ArrayIndexKind(SourceExprSiteV1),
    SharedOperandUnsupported { site: SourceExprSiteV1, guidance: &'static str },
    UseAfterMove(SourceExprSiteV1),
    /// The first statement the walk could not cover, and why when an evaluator
    /// said. Only the site and the kind select anything; the reason is text.
    PrefixNotCovered(SourceStmtSiteV1, Option<&'static str>),
    ArgumentNotCovered(SourceExprSiteV1),
    OverridesNotCovered(SourceExprSiteV1),
    TerminalNotCovered,
    MapCandidateNotCovered(SourceExprSiteV1),
    ReturnValueNotCovered(SourceStmtSiteV1),
    /// An owned dynamic call result reaches a `new` argument or an exit which
    /// cannot receive it. Passing the carrier there is not supported yet.
    DynamicResultUseUnsupported(SourceExprSiteV1),
    /// The `If` branches fell through with disagreeing surviving Homes or
    /// local classes. Both branch states are retained for diagnostics; the
    /// joined path never substitutes a union or an empty list.
    HomeFlowBranchDivergent {
        site: SourceStmtSiteV1,
        then_homes: Box<[LiveHomeV1]>,
        else_homes: Box<[LiveHomeV1]>,
    },
}

impl HomePrefixUnavailableV1 {
    pub(crate) fn prefix_reason_v1(&self) -> Option<&'static str> {
        match self {
            Self::PrefixNotCovered(_, reason) => *reason,
            _ => None,
        }
    }

    fn reason_v1(&self) -> (Option<&super::SourceNodeSiteV1>, &'static str) {
        match self {
            Self::EntryDemandMissing => (None, "entry-demand-missing"),
            Self::SourceMismatch => (None, "source-mismatch"),
            Self::LexicalCarrierEndUnproved => (None, "lexical-carrier-end-unproved"),
            Self::MoveUnsupported(site) => (Some(site.node()), "move-unsupported"),
            Self::ArrayIndexKind(site) => (Some(site.node()), "array-index-kind"),
            Self::SharedOperandUnsupported { site, .. } => (Some(site.node()), "shared-operand-unsupported"),
            Self::UseAfterMove(site) => (Some(site.node()), "use-after-move"),
            Self::PrefixNotCovered(site, reason) => (Some(site.node()), reason.unwrap_or("prefix-not-covered")),
            Self::ArgumentNotCovered(site) => (Some(site.node()), "argument-not-covered"),
            Self::OverridesNotCovered(site) => (Some(site.node()), "overrides-not-covered"),
            Self::TerminalNotCovered => (None, "terminal-not-covered"),
            Self::MapCandidateNotCovered(site) => (Some(site.node()), "map-candidate-not-covered"),
            Self::ReturnValueNotCovered(site) => (Some(site.node()), "return-value-not-covered"),
            Self::DynamicResultUseUnsupported(site) => (Some(site.node()), "dynamic-result-use-unsupported"),
            Self::HomeFlowBranchDivergent { site, .. } => (Some(site.node()), "home-flow-branch-divergent"),
        }
    }
}

/// The one way a later stage repeats an earlier refusal with a known cause.
pub(crate) fn refusal_with_cause_v1(refusal: String, cause: Option<&str>) -> String {
    match cause {
        Some(reason) => format!("{refusal} cause={reason}"),
        None => refusal,
    }
}

/// Immutable source facts. Cloning preserves the same owner/site identities;
/// no physical value, storage policy, or cleanup implementation is issued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallerNewHomePrefixV1 {
    destination: BindingRefV1,
    prior_homes: Box<[LiveHomeV1]>,
    normal_homes: Box<[LiveHomeV1]>,
    outward_fault: NewFaultContinuationV1,
    replacement: Option<LocalHomeReplacementV1>,
}

impl CallerNewHomePrefixV1 {
    /// S3b-R3a: both edge lists come from the one transition type, with the arguments
    /// that leave the frame on the Normal edge named.
    fn from_transition(
        destination: BindingRefV1,
        homes: &HomesV1,
        moved: &[BindingRefV1],
        outward_fault: NewFaultContinuationV1,
    ) -> Self {
        Self {
            destination,
            prior_homes: homes.fault_order(),
            normal_homes: homes.normal_order_after(moved),
            outward_fault,
            replacement: None,
        }
    }
    pub(crate) fn replacement(&self) -> Option<&LocalHomeReplacementV1> {
        self.replacement.as_ref()
    }
    pub(crate) fn normal_homes(&self) -> &[LiveHomeV1] {
        &self.normal_homes
    }
    pub(crate) fn destination(&self) -> BindingRefV1 {
        self.destination
    }
    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }
    pub(crate) fn required_unwind(&self) -> &OwnedExprSiteV1 {
        self.outward_fault.site()
    }
    #[cfg(test)]
    pub(crate) fn outward_fault(&self) -> &NewFaultContinuationV1 {
        &self.outward_fault
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalHomeReplacementV1 {
    pub(crate) target: SourceExprSiteV1,
    pub(crate) previous: Option<LiveHomeV1>,
}

/// Destination-less prefix facts for a return-position `new`. The fresh
/// object's ownership transfers to the caller at the Return edge, so this
/// prefix carries no destination binding and no local installation — only
/// the prior Homes used on Fault and the remaining Homes after Normal argument
/// moves, the outward fault continuation, and the covered statement inventory.
/// Both outcome projections come from the same original terminal walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResultNewHomePrefixV1 {
    purpose: ResultNewPurposeV1,
    prior_homes: Box<[LiveHomeV1]>,
    normal_homes: Box<[LiveHomeV1]>,
    outward_fault: NewFaultContinuationV1,
    covered_statements: Box<[SourceStmtSiteV1]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResultNewPurposeV1 {
    Return,
    TakenArgument { call: OwnedExprSiteV1, ordinal: u32 },
    SharedPayload { shared_site: OwnedExprSiteV1, binding: BindingRefV1 },
}

/// Original source of one Shared handle; fresh payloads have no fake local.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SharedPayloadSourceV1 {
    Existing { from: BindingRefV1, acquisition: OwnedExprSiteV1, is_clone: bool },
    Fresh { site: OwnedExprSiteV1 },
}

impl ResultNewHomePrefixV1 {
    /// S3b-R3a: see `CallerNewHomePrefixV1::from_transition`.
    fn from_transition(
        purpose: ResultNewPurposeV1,
        homes: &HomesV1,
        moved: &[BindingRefV1],
        outward_fault: NewFaultContinuationV1,
        covered: &[SourceStmtSiteV1],
    ) -> Self {
        Self {
            purpose,
            prior_homes: homes.fault_order(),
            normal_homes: homes.normal_order_after(moved),
            outward_fault,
            covered_statements: covered.to_vec().into_boxed_slice(),
        }
    }
    /// The enclosing evaluator lends the responsibility set at this exact
    /// acquisition. Construction retains its own completion/Fault contract.
    pub(crate) fn at_taken_argument_state_v1(
        &self, acquisition: &OwnedExprSiteV1, current: &[LiveHomeV1],
    ) -> Result<Self, &'static str> {
        let ResultNewPurposeV1::TakenArgument { call, ordinal } = &self.purpose else {
            return Err("taken-argument/result-source");
        };
        if acquisition.owner() != call.owner()
            || !acquisition.site().is_argument_of(call.site(), *ordinal)
            || self.required_unwind() != acquisition || self.prior_homes != self.normal_homes {
            return Err("taken-argument/result-source");
        }
        let mut projected = self.clone();
        projected.prior_homes = HomesV1::snapshot(current).fault_order();
        projected.normal_homes = projected.prior_homes.clone();
        Ok(projected)
    }
    pub(crate) fn purpose(&self) -> &ResultNewPurposeV1 { &self.purpose }
    pub(crate) fn normal_homes(&self) -> &[LiveHomeV1] {
        &self.normal_homes
    }
    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }
    pub(crate) fn required_unwind(&self) -> &OwnedExprSiteV1 {
        self.outward_fault.site()
    }
    #[cfg(test)]
    pub(crate) fn covered_statements(&self) -> &[SourceStmtSiteV1] {
        &self.covered_statements
    }
}

#[path = "home_new_prefix_binding_rebind.rs"]
mod binding_rebind;
#[path = "home_expression_plan.rs"]
mod expression_plan;
pub(crate) use expression_plan::{
    qualify_binding_rebind_expression_with_loop_dynamic_v1, qualify_condition_expression_v1,
    qualify_print_expression_v1, BindingRebindDestinationV1, CheckedArgumentExpressionFrameV1, CheckedStaticArgumentTransportV1,
    CheckedBindingRebindFrameV1, CheckedBoolConditionFrameV1, CheckedExpressionEvaluationV1,
    ComparisonExecutionKindV1, ComparisonExecutionPlanV1, DirectLocalReadV1,
    attach_expression_entry_facts_v1, expression_entry_facts_at_v1, AcquireBoxShareV1, CountedArrayMapReadV1, CountedMapSlotReadV1, ExpressionOwnershipV1, ExpressionOwnershipStateV1, ExpressionCallEntryFactsV1,
    CheckedExpressionReferenceV1, CheckedExpressionOperationLoanV1, CheckedFieldWriteFrameV1, CheckedInitializerExpressionFrameV1,
    CheckedPrintExpressionFrameV1, CheckedScalarReferenceV1, ExpressionCallSourceV1, ExpressionReadDemandV1,
    ExpressionFieldRequirementV1, ExpressionScalarOperationLoanV1, FieldWritePlanV1,
    HomeExpressionPlanV1, QualifiedFieldWriteRhsV1, BorrowedResultReadV1, DeclaredReadValueV1, DeclaredReadReceiverV1, BranchCallResultSourceV1, DeclaredCallReadSourceV1, SourceCallResultReadV1, NullableResultReferenceV1,
};

#[path = "home_prefix_local_flow.rs"]
mod local_flow;
#[cfg(test)]
pub(crate) use local_flow::assert_text_residence_identity_for_test;
pub(crate) use local_flow::source_loop::{
    BranchNormalDynamicSourceV1, BranchNormalTextSourceV1, DynamicBranchInputV1, LoopDynamicReadV1, SourceLoopPortKindV1,
    PendingSourceLoopScanV1, SourceLoopDynamicProducerV1, SourceLoopRefusalV1, SourceLoopScanSummaryV1,
    SourceLoopTextProducerV1, SourceLoopValueProducerV1, TextBranchJoinFailureV1,
};
pub(crate) use local_flow::{
    HomesV1, BranchNormalScalarSourceV1, CurrentScalarProducerV1, CurrentScalarReadV1, FieldAliasPathV1,
    FieldAliasRootSourceV1,
    LiveHomeV1, LexicalBodyEndV1, LexicalBodyEndsV1, LoopHeaderValueBasisV1, LoopI64PreStateRequestV1, LoopTextReadV1, SourceScalarKind,
    NonNullScalarOperandV1, NullComparisonEvidenceV1,
    StaticTextReadV1, TextResidenceAcquisitionV1,
};
pub(crate) use local_flow::TaggedDynamicReadV1;
use local_flow::{LocalExpressionTextReadsV1, OrdinaryObservation};
pub(super) use local_flow::PrefixLocalFlow;
#[path = "home_local_call_flow.rs"]
mod local_call_flow;
pub(crate) use local_call_flow::{
    borrowed_actual_source_atom_v1, issue_source_expression_call_v1, ArgumentCallObservationV1,
    BorrowedCallActualCandidateV1, BorrowedCallActualValueV1, BorrowedCarrierOriginV1, LocalCallArgumentV1,
    LocalCallObservationV1, LocalCallResultClassV1, LocalCallResultSourceV1,
    QualifiedStaticCallClaimV1,
};
#[path = "home_static_scalar_call_claim.rs"]
mod static_scalar_call_claim;
pub(crate) use static_scalar_call_claim::StaticScalarCallClaimV1;
#[path = "home_local_call_route.rs"]
mod local_call_route;
pub(crate) use local_call_route::LocalCallRouteV1;
#[path = "home_map_descendant_flow.rs"]
mod map_descendant_flow;
#[path = "home_map_flow.rs"]
mod map_flow;
#[path = "home_terminal_relation.rs"]
mod terminal_relation;
pub(crate) use map_flow::{
    ArrayElementSource, LifecyclePrefixSourceV1, MapDestinationV1, MapEntryBorrowKindV1,
    MapEntryStoreClassV1, MapFieldGetLocalV1, MapFieldInstallV1, MapLocalStoreV1, MapHomeEntry, MapHomeFlow,
    MapHomeObservation, MapValueSource, RootHomeExitKeyV1, RootHomeExitV1, RootHomeFlow,
};
pub(crate) use terminal_relation::issue_terminal_integer_literal_return_from_completion_v1;
use terminal_relation::{
    finite_entry_return, map_literal_keys, return_scalar,
    terminal_map_get, terminal_returned_source, ReturnScalar,
};
pub(crate) use terminal_relation::{
    BorrowedNullableReturnV1, TerminalBoolLiteralReturnV1, TerminalCallArgumentV1,
    TerminalI64CallReturnV1,  TerminalScalarReturnV1,
    TerminalIntegerLiteralReturnV1, TerminalMapGetReturnV1,
    TerminalOpaqueCallReturnV1, TerminalRelationV1, TerminalReturnedSourceV1, TerminalUnitReturnV1,
    TerminalValueReturnV1,
};


#[path = "home_new_prefix_arguments.rs"]
mod arguments;
pub(crate) use arguments::{
    issue_new_home_prefixes_probing_fields_v1, issue_new_home_prefixes_with_arguments_v1,
};
#[path = "home_new_prefix_branch.rs"]
mod branch;
pub(crate) use branch::SourceNullExclusionV1;
#[path = "home_new_prefix_field_call.rs"]
mod field_call;
pub(crate) use field_call::CheckedFieldArrayTextAppendV1;
#[path = "home_new_prefix_field_read.rs"]
mod field_read;
#[path = "home_new_prefix_scalar_expression.rs"]
mod scalar_expression;
pub(crate) use field_read::{
    BorrowedArrayFieldSourceV1, LocalFieldReadDemandV1, LocalFieldReadRequestV1,
    LocalFieldReadResultV1, ReceivedFieldReadRequestV1,
};
pub(in crate::mir) use scalar_expression::contains_static_eq_lhs_source_v1;
#[path = "home_new_prefix_field_write.rs"]
mod field_write;
#[path = "home_terminal_object_return.rs"]
mod object_return;
pub(crate) use object_return::{ObjectReturnAcquisitionV1, TerminalObjectReturnObligationV1};
#[path = "home_new_prefix_named_array.rs"]
mod named_array;
pub(crate) use named_array::NamedArrayHomeObservationV1;

#[path = "home_new_prefix_condition.rs"]
mod condition;
#[path = "home_new_prefix_local_statement.rs"]
mod local_statement;
#[path = "home_new_prefix_mixed_call.rs"]
mod mixed_call;
#[path = "home_new_prefix_new_local.rs"]
mod new_local;
#[path = "home_new_prefix_scan.rs"]
mod scan;
#[path = "home_new_prefix_source_loop.rs"]
mod source_loop;
pub(crate) use condition::{
    requires_condition_expression_walk_v1, requires_nested_call_argument_walk_v1,
};
#[path = "home_new_prefix_argument_expression.rs"]
mod argument_expression;
#[path = "home_new_prefix_initializer_expression.rs"]
mod initializer_expression;
#[cfg(test)]
pub(crate) use argument_expression::observe_for_test as observe_argument_expression_for_test;
#[cfg(test)]
pub(crate) use initializer_expression::observe_for_test as observe_local_initializers_for_test;
#[path = "home_new_prefix_print.rs"]
mod print;
#[path = "home_new_prefix_terminal.rs"]
mod terminal;
#[path = "home_terminal_literal.rs"]
mod terminal_literal;
use scan::{scan_statement_flow, PrefixWalkContext, PrefixWalkPath};

/// One source walk supplies both New-failure prefixes and terminal ownership.
/// The caller must take the terminal from the Completion verified on this input.
pub(crate) fn scan_new_home_flow<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    selected: &BTreeMap<OwnedExprSiteV1, BindingRefV1>,
    parameters: impl IntoIterator<
        Item = (
            u32,
            BindingRefV1,
            crate::mir::callable_parameter_contract::CallableParameterContractKindV1,
            crate::mir::resolved_semantics::HomeDemandV1,
        ),
    >,
    entry_home: Option<&VerifiedInstanceEntryHomeLoanV1>,
    source_value_class_facts: Option<std::rc::Rc<crate::mir::resolved_semantics::source_value_class::SourceValueClassFactsV1>>,
    exit_sites: &[SourceStmtSiteV1],
    uncovered_implicit_exit: bool,
    result_sites: &BTreeSet<OwnedExprSiteV1>,
    map_compatible: &mut impl FnMut(&OwnedExprSiteV1, BindingRefV1) -> Result<bool, E>,
    terminal_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    // The issuer's lexical instance-call membership for the exact-i64
    // result lane — `local x = recv.m(..)` on a claim-local `new` binding.
    local_call_route: &mut impl FnMut(&OwnedExprSiteV1) -> Result<Option<LocalCallRouteV1>, E>,
    scalar_field: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    borrowed_actuals: &mut impl FnMut(
        &crate::mir::resolved_semantics::OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
    // The issuer's dominated-view use membership — `true` only when the
    // sealed borrowed-formal draft admits an `ArrayElementValue`,
    // `AddOperand`, or `NewArgument` value use at this exact leaf site.
    // Coverage consult only; the draft stays the sole admission authority.
    view_use: &mut impl FnMut(&OwnedExprSiteV1, BorrowedViewUseRequestV1<'_>) -> Result<bool, E>,
    loop_prestate: &mut impl FnMut(
        LoopI64PreStateRequestV1,
    ) -> Result<Option<std::rc::Rc<RetainedSourceLoopProductV1>>, E>,
    object_return: &mut impl FnMut(
        &OwnedExprSiteV1,
    ) -> Result<Option<ObjectReturnCallQualificationV1>, E>,
) -> Result<
    (
        BTreeMap<OwnedExprSiteV1, Result<CallerNewHomePrefixV1, HomePrefixUnavailableV1>>,
        RootHomeFlow,
        BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
        BTreeMap<OwnedExprSiteV1, SelectedNewArgumentObservationV1>,
        BTreeMap<OwnedExprSiteV1, Result<ResultNewHomePrefixV1, HomePrefixUnavailableV1>>,
        Vec<crate::mir::resolved_control_flow::NoDisplacedHomeV1>,
    ),
    E,
> {
    let mut results = BTreeMap::new();
    // The walk writes each return it reaches; one it never reaches gets its
    // row after the walk, from the walk's own first missing site.
    let mut exit_homes: BTreeMap<
        SourceStmtSiteV1,
        Result<RootHomeExitV1, HomePrefixUnavailableV1>,
    > = BTreeMap::new();
    let mut maps = Vec::new();
    let mut local_calls = Vec::new();
    let mut path_calls = BTreeSet::new();
    let mut terminal_relations = BTreeMap::new();
    let mut argument_observations = BTreeMap::new();
    let mut result_prefixes = BTreeMap::new();
    let mut no_displaced_homes = Vec::new();
    let function = input.core();
    // Capture demands are never covered by an entry loan — they keep the
    // named unavailability either way. A receiver demand is covered only by
    // the sole Home ABI issuer's loan for this exact declaration.
    let mut unavailable = (!input
        .forest()
        .ordered_capture_demands(input.owner())
        .is_empty()
        || (function
            .declaration_sites()
            .any(|site| matches!(site, SourceBindingSiteV1::Receiver))
            && entry_home.is_none()))
    .then_some(HomePrefixUnavailableV1::EntryDemandMissing)
    .or_else(|| HomeExpressionPlanV1::validate_shared_local_positions_v1(input).err());
    let Ok(body) = input.source().root_body() else {
        return Ok((
            selected
                .keys()
                .map(|site| (site.clone(), Err(HomePrefixUnavailableV1::SourceMismatch)))
                .collect(),
            RootHomeFlow {
                lexical_ends: Default::default(),
                named_arrays: Vec::new(),
                exits: exit_sites
                    .iter()
                    .map(|site| {
                        (
                            RootHomeExitKeyV1::Explicit(site.clone()),
                            Err(HomePrefixUnavailableV1::SourceMismatch),
                        )
                    })
                    .chain(uncovered_implicit_exit.then_some((
                        RootHomeExitKeyV1::ImplicitBodyEnd,
                        Err(HomePrefixUnavailableV1::SourceMismatch),
                    )))
                    .collect(),
                maps,
                local_calls,
                plugin_calls: Default::default(),
                expression_plans: Vec::new(),
                expression_consumers: Default::default(),
                initializer_scalar_call_dependencies: Default::default(),
                comparison_prefix_homes: Default::default(),
                null_comparisons: Default::default(),
                comparison_operand_classes: Default::default(),
            },
            terminal_relations,
            argument_observations,
            result_sites
                .iter()
                .map(|site| (site.clone(), Err(HomePrefixUnavailableV1::SourceMismatch)))
                .collect(),
            no_displaced_homes,
        ));
    };
    let parameters: Vec<_> = parameters.into_iter().collect();
    // Ownership is projected only from the common declaration contract. The
    // local observation state still stores passive views, not extra Homes.
    let entry_homes: Vec<_> = match entry_home {
        Some(loan) => loan.parameters().iter().filter(|row| row.demand() == HomeDemandV1::Home)
            .map(|row| LiveHomeV1::Stable(row.binding())).collect(),
        None => parameters.iter().filter(|(_, _, _, demand)| *demand == HomeDemandV1::Home)
            .map(|(_, binding, _, _)| LiveHomeV1::Stable(*binding)).collect(),
    };
    let comparison_sources = local_flow::comparison_sources(
        input,
        &mut |read, binding, formal| {
            view_use(
                &OwnedExprSiteV1::new(input.owner(), read.clone()),
                BorrowedViewUseRequestV1::TaggedStaticArgument { binding, formal },
            )
        },
        &mut |operand| {
            use super::{BodyExpressionShapeV1, BodyMeReceiverV1};
            let Some(shape) = input.body_shape() else { return Ok(false); };
            let Some(BodyExpressionShapeV1::FieldAccess { object, field, .. }) =
                shape.expression_shape(operand)
            else { return Ok(false); };
            let Some(BodyExpressionShapeV1::Me {
                receiver: BodyMeReceiverV1::Lexical(receiver), ..
            }) = shape.expression_shape(object)
            else { return Ok(false); };
            scalar_field.comparison_i64_field(
                &OwnedExprSiteV1::new(input.owner(), operand.clone()),
                *receiver,
                field,
            )
        },
    )?;
    let mut locals = PrefixLocalFlow::with_source_value_class_facts(
        input, source_value_class_facts, comparison_sources,
    );
    // A lent entry installs the loan's own verified receiver/parameter
    // bindings; without one the caller's declared parameter rows install.
    let installed = match entry_home {
        Some(loan) => locals.install_entry_home(loan),
        None => locals.install_parameters(parameters.into_iter().map(|(ordinal, binding, kind, _)| (ordinal, binding, kind))),
    };
    if !installed {
        unavailable = Some(HomePrefixUnavailableV1::EntryDemandMissing);
    }
    for home in &entry_homes { locals.mark_nonnull(home.binding()); }
    let mut homes = HomesV1::entry(entry_homes);
    let mut covered_statements = Vec::new();
    let mut selected_seen = Vec::new();
    let exit_set: BTreeSet<SourceStmtSiteV1> = exit_sites.iter().cloned().collect();
    let mut walk = PrefixWalkContext {
        input,
        exit_sites: &exit_set,
        selected,
        result_sites,
        results: &mut results,
        exit_homes: &mut exit_homes,
        maps: &mut maps,
        local_calls: &mut local_calls,
        terminal_relations: &mut terminal_relations,
        no_displaced_homes: &mut no_displaced_homes,
        argument_observations: &mut argument_observations,
        result_prefixes: &mut result_prefixes,
        map_compatible,
        terminal_call,
        local_call_route,
        scalar_field,
        borrowed_actuals,
        view_use,
        loop_prestate,
        object_return,
    };
    let terminated = scan_statement_flow(
        &mut walk,
        &body,
        PrefixWalkPath {
            calls: &mut path_calls,
            locals: &mut locals,
            homes: &mut homes,
            covered: &mut covered_statements,
            selected_seen: &mut selected_seen,
            unavailable: &mut unavailable,
        },
    )?;
    // Capture exactly the same path state at the original body boundary.
    // A failed walk retains its failure; an empty Home list is not assumed.
    let implicit_exit = uncovered_implicit_exit.then(|| {
        let end = u32::try_from(body.statements().len())
            .map_err(|_| HomePrefixUnavailableV1::SourceMismatch)?;
        if terminated {
            return Err(unavailable
                .clone()
                .unwrap_or(HomePrefixUnavailableV1::TerminalNotCovered));
        }
        if let Some(issue) = &unavailable {
            return Err(issue.clone());
        }
        Ok(RootHomeExitV1::implicit_from_live_v1(
            body.site().clone(),
            end,
            &homes,
            path_calls.iter().cloned().collect(),
            covered_statements.clone().into_boxed_slice(),
        ))
    });
    // Statements after the terminal are never walked; their sealed map
    // literals still owe loop1 one row each — issue Unavailable rows.
    map_descendant_flow::issue_unobserved_descendants(input, &mut maps);
    for site in selected.keys() {
        results.entry(site.clone()).or_insert_with(|| {
            Err(unavailable
                .clone()
                .unwrap_or(HomePrefixUnavailableV1::SourceMismatch))
        });
    }
    // A return the walk never reached keeps the same unavailability as every
    // other unwalked site: the walk's first missing site and reason.
    for site in exit_sites {
        exit_homes.entry(site.clone()).or_insert_with(|| {
            Err(unavailable
                .clone()
                .unwrap_or(HomePrefixUnavailableV1::TerminalNotCovered))
        });
    }
    // A claim-member return-position `new` the terminal point never reached
    // keeps the same unavailability as every other unwalked site — claim
    // membership alone never fabricates coverage.
    for site in result_sites {
        result_prefixes.entry(site.clone()).or_insert_with(|| {
            Err(unavailable
                .clone()
                .unwrap_or(HomePrefixUnavailableV1::TerminalNotCovered))
        });
    }
    let plugin_calls = locals.plugin_calls.borrow().clone();
    let expression_plans = locals.expression_plans();
    let named_arrays = locals.named_array_observations();
    let expression_consumers = RootHomeFlow::index_expression_consumers_v1(&expression_plans, &maps, &named_arrays);
    Ok((
        results,
        RootHomeFlow {
            lexical_ends: locals.lexical_ends(),
            named_arrays,
            exits: exit_homes
                .into_iter()
                .map(|(site, row)| (RootHomeExitKeyV1::Explicit(site), row))
                .chain(implicit_exit.map(|row| (RootHomeExitKeyV1::ImplicitBodyEnd, row)))
                .collect(),
            maps,
            local_calls,
            plugin_calls,
            initializer_scalar_call_dependencies: RootHomeFlow::initializer_scalar_call_dependencies_v1(
                &expression_plans,
            ),
            expression_plans,
            expression_consumers,
            comparison_prefix_homes: locals.comparison_prefix_homes(),
            null_comparisons: locals.null_comparisons(),
            comparison_operand_classes: locals.comparison_operand_classes(),
        },
        terminal_relations,
        argument_observations,
        result_prefixes,
        no_displaced_homes,
    ))
}

pub(in crate::mir) type PluginHomeCallsV1 = BTreeMap<
    SourceExprSiteV1,
    (crate::mir::plugin_source_calls::PluginSourceCallV1, Vec<LiveHomeV1>),
>;

/// Observe the selected producer at its resolved lexical result destination.
fn observe_external_write_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    write: super::ResolvedLocalWriteV1<'_>,
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    unavailable: &mut Option<HomePrefixUnavailableV1>,
) -> bool {
    let Some(call) = input.plugin_call(write.value) else { return false };
    if unavailable.is_none()
        && (call.write.as_ref() != Some(&write.into())
            || (write.replacement.is_some() && locals.replaceable_home_v1(write.binding, homes) != Some(None))
            || !observe_plugin_call_v1(locals, homes, call, write.value))
    {
        unavailable.get_or_insert(HomePrefixUnavailableV1::SourceMismatch);
    }
    true
}

/// The common walk owns the acquisition and the original live prefix on Fault.
fn observe_plugin_call_v1(
    locals: &mut PrefixLocalFlow<'_>,
    homes: &mut HomesV1,
    call: &crate::mir::plugin_source_calls::PluginSourceCallV1,
    site: &SourceExprSiteV1,
) -> bool {
    let destination = call.write.as_ref().map(|write| write.binding);
    let live = homes.contains(&LiveHomeV1::Stable(call.binding));
    match call.declaration.role {
        hakorune_runtime::box_callable::BoxCallableRole::Birth if !live && destination == Some(call.binding) => {},
        hakorune_runtime::box_callable::BoxCallableRole::Method if live => {},
        _ => return false,
    }
    if locals.plugin_calls.borrow_mut().insert(site.clone(), (call.clone(), homes.to_vec())).is_some() {
        return false;
    }
    if call.receiver_site.is_none() {
        locals.acquire_external_home(homes, call.binding);
    } else if let Some(binding) = destination {
        locals.install_scalar_call_result(binding, SourceScalarKind::Integer);
    }
    true
}

#[path = "home_borrowed_call_port.rs"]
mod borrowed_call_port;
pub(crate) use borrowed_call_port::{
    BorrowedCallActualRequestV1, BorrowedCallArgumentsV1, ObjectCallSourceSupportV1, ObservedCallReceiverV1,
};

#[cfg(test)]
pub(crate) use local_call_flow::issue_static_source_local_for_test;

#[cfg(test)]
pub(crate) use local_flow::source_loop::assert_original_loop_source_walk_for_test;

pub(crate) use local_flow::{BorrowedReadFlowV1, BorrowedFlowReadV1};
