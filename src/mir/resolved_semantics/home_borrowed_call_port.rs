//! Requests through the same source-flow argument callback, with explicit roles.
use super::{
    BorrowedCallActualCandidateV1, LocalCallArgumentV1, QualifiedStaticCallClaimV1,
    StaticScalarCallClaimV1,
};
#[derive(Debug, Clone)]
pub(crate) enum ObservedCallReceiverV1 {
    Declared(super::DeclaredReadReceiverV1),
    Carrier(super::CheckedExpressionReferenceV1),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BorrowedCallActualRequestV1<'a> {
    /// Same admitted Call's source-proven moves, before any physical emission.
    CallEntryHomes(crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>),
    NamedArrayHolderInitializer(super::BindingRefV1),
    NamedArrayAppendStatement {
        binding: super::BindingRefV1,
        source: &'a crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
    },
    Observe(
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        &'a [BorrowedCallActualCandidateV1],
        Option<&'a ObservedCallReceiverV1>,
    ),
    ObserveQualifiedArguments(
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        &'a [BorrowedCallActualCandidateV1],
        Option<&'a ObservedCallReceiverV1>,
        &'a [std::rc::Rc<super::CheckedArgumentExpressionFrameV1>],
    ),
    ProspectiveComputedArgumentSource(
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        &'a BorrowedCallActualCandidateV1,
    ),
    /// Original argument plan and optional Core loan; no evaluation permission.
    ArgumentExpressionSource(
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        u32,
        Option<&'a super::CurrentScalarReadV1>,
    ),
    CompleteArgumentExpression {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        frame: &'a std::rc::Rc<super::CheckedArgumentExpressionFrameV1>,
    },
    ArgumentTextEntryRead {
        source: &'a crate::mir::normal_callable_semantic_package::ArgumentExpressionSourceLoanV1,
        read: &'a super::SourceExprSiteV1,
        binding: super::BindingRefV1,
        root: super::BindingRefV1,
    },
    FieldArrayTextEntryRead {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        source: &'a crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        read: &'a super::SourceExprSiteV1,
        binding: super::BindingRefV1,
        root: super::BindingRefV1,
    },
    FiniteEntryRead {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        read: &'a super::SourceExprSiteV1,
        binding: super::BindingRefV1,
        root: super::BindingRefV1,
    },
    /// The whole Return value of an entry formal, as a current-value read.
    ReturnEntryRead {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        read: &'a super::SourceExprSiteV1,
        binding: super::BindingRefV1,
        root: super::BindingRefV1,
    },
    /// Exact original untyped formal read; preserves its runtime tag and grants
    /// no concrete Dynamic alternative from source `Other`.
    DynamicEntryRead {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
        read: &'a super::SourceExprSiteV1,
        binding: super::BindingRefV1,
        root: super::BindingRefV1,
        integer_order: Option<&'a crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1>,
    },
    ExpressionCoreSource {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
    },
    /// Exact selected Dynamic target for this ordinary expression. The
    /// source loan remains separate from physical invocation admission.
    DynamicInvocationSource {
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'a>,
        plan: &'a std::rc::Rc<
            crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
        >,
    },
    /// Original whole storage-supported Return source; never an owning call.
    StoredMapSource,
    /// Exact get with its current original entry receiver; no execution grant.
    StoredMapGetSource,
    ScalarArguments,
    I64ResultArguments,
    SourceResultArguments {
        /// The SAME original expression purpose; scalar-only requests carry None.
        expression:
            Option<&'a crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
        // Diagnostic provenance only. It grants neither a result nor a transport.
        checked_local_text_inputs: bool,
        /// A failed Home observation to corroborate with the selected Call's receiver.
        receiver_acquisition: Option<&'a super::HomePrefixUnavailableV1>,
    },
    StaticScalarReturnArguments(
        &'a crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    ),
    SourceUnitDiscardArguments,
    ReceivedObjectArguments(
        crate::mir::resolved_semantics::BindingRefV1,
        super::LocalCallResultClassV1,
    ),
    /// The receiver is a source-proved declared field alias. The package
    /// compares its class and binding with the exact original call target.
    ReceivedFieldAliasObjectArguments {
        receiver: crate::mir::resolved_semantics::BindingRefV1,
        receiver_class: &'a str,
        alias_path: &'a crate::mir::resolved_semantics::home_new_prefix::FieldAliasPathV1,
        destination: crate::mir::resolved_semantics::BindingRefV1,
        result: super::LocalCallResultClassV1,
    },
    ReceivedHandleArguments(crate::mir::resolved_semantics::BindingRefV1),
    BorrowedNullableLocalArguments(crate::mir::resolved_semantics::BindingRefV1),
    BorrowedNullableReturnArguments(&'a crate::mir::resolved_semantics::SourceStmtSiteV1),
    MixedLocalArguments(crate::mir::resolved_semantics::BindingRefV1),
    ObjectArguments(
        &'a crate::mir::normal_callable_semantic_package::ObjectReturnCallQualificationV1,
        Option<crate::mir::resolved_semantics::BindingRefV1>,
    ),
    QualifiedStaticSourceArguments(&'a QualifiedStaticCallClaimV1),
    CurrentOwnerStaticSourceArguments(&'a StaticScalarCallClaimV1),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BorrowedCallArgumentsV1 {
    CallEntryHomes {
        taken: Box<[(super::BindingRefV1, super::BindingRefV1, super::OwnedExprSiteV1)]>,
        preserves_reads: bool,
        instance_input: bool,
        contract_proved: bool,
        fresh: Box<[(u32, super::OwnedExprSiteV1)]>,
        arguments: Box<[std::rc::Rc<super::CheckedArgumentExpressionFrameV1>]>,
    },
    StoredMapGetSource(crate::mir::normal_callable_semantic_package::StoredMapGetSourceLoanV1),
    StoredMapSource(
        std::rc::Rc<crate::mir::normal_callable_semantic_package::MapStoredResultSourceV1>,
    ),
    ExpressionCoreSource(crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1),
    DynamicInvocationSource {
        loan: crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    FiniteEntryRead(crate::mir::normal_callable_semantic_package::FiniteEntryReadV1),
    DynamicEntryRead(crate::mir::normal_callable_semantic_package::DynamicEntryReadV1),
    TextEntryRead(crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1),
    ArgumentExpressionSource(
        crate::mir::normal_callable_semantic_package::ArgumentExpressionSourceLoanV1,
    ),
    ComputedArgumentFrames(Box<[std::rc::Rc<super::CheckedArgumentExpressionFrameV1>]>),
    ArgumentExpressionFrame(std::rc::Rc<super::CheckedArgumentExpressionFrameV1>),
    MixedLocalSource {
        loan: crate::mir::normal_callable_semantic_package::MixedLocalCallSourceLoanV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    NamedArrayHolderSource(
        crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
    ),
    /// Original nullable borrow and argument observation only, never a Home.
    BorrowedNullableLocalSource {
        loan: crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    BorrowedNullableReturnSource {
        loan: crate::mir::normal_callable_semantic_package::BorrowedCallSourceLoanV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    /// The selected result cannot be demanded before its original receiver acquisition.
    SourceResultAcquisitionUnavailable,
    /// SAME sealed result source and original arguments; no execution permission.
    SourceResult {
        loan: super::LocalCallResultSourceV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    /// Original Unit statement demand and ordered source arguments, never executable actuals.
    SourceUnitDiscard {
        source: crate::mir::normal_callable_semantic_package::LexicalInstanceCallSourceTargetV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
    Scalar(Box<[LocalCallArgumentV1]>),
    StaticSource(Box<[LocalCallArgumentV1]>),
    /// Original Instance arguments only; cannot seal an executable call.
    SourceInstance(Box<[LocalCallArgumentV1]>),
    /// Source observation only; no result, entry or executable permission.
    HandleSource(Box<[LocalCallArgumentV1]>),
    /// Exact producer result class; input support retains its original phase.
    SourceObject {
        result: super::LocalCallResultClassV1,
        arguments: ObjectCallSourceSupportV1,
    },
    Object {
        qualification:
            crate::mir::normal_callable_semantic_package::ObjectReturnCallQualificationV1,
        arguments: ObjectCallSourceSupportV1,
    },
}

/// Retained source availability only; never a Normal or physical permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ObjectCallSourceSupportV1 {
    Observed(Box<[LocalCallArgumentV1]>),
    SourceOnly(Box<[LocalCallArgumentV1]>),
    Unavailable,
}
