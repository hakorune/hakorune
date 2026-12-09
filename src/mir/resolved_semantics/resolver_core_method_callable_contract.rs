//! Resolver-owned contract for one bounded Loop MethodCall.
//!
//! This is the first bridge between the resolver's exact source row, its
//! sealed Loop placement/frame, and an already-issued CoreMethod target. It
//! not select by spelling, issue a Recipe relation, or expose MIR identity.

use super::body_shape::{ResolvedMethodCallReceiverSourceV1, VerifiedResolvedMethodCallSourceV1};
use super::callable_source_ledger::{
    CallableSemanticSourceLedgerView, VerifiedCallableLoopMembershipV1,
};
use super::core_method_instance_target::{
    CoreMethodHomeAbiProfileV1, CoreMethodHomeExecutionPolicyV1, CoreMethodHomeReceiverRelationV1,
    CoreMethodHomeResultRelationV1, CoreMethodHomeSchemaV1,
    VerifiedCoreMethodInstanceTargetV1,
};
use super::ids::FunctionOwnerIdV1;
use super::records::ResolvedLexicalRefV1;
use super::source_site::{SourceExprSiteV1, SourceStmtSiteV1};
use super::{
    LoopExecutionFrameKeyV1, ResolvedLoopPlacementV1, ResolvedLoopRegionLookupErrorV1,
    ResolvedMethodCallArgumentSourceV1,
};
use crate::mir::core_method_op::CoreMethodOp;
use crate::mir::core_method_result_kind::{
    CoreMethodEffectV1, CoreMethodResultKindV1, CORE_METHOD_MANIFEST_BRAND_V2,
};

/// Fail-closed boundary for the bounded resolver contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolverCoreMethodCallableContractRejectV1 {
    ForeignCallOwner,
    NamedArrayRequirementMismatch,
    ForeignSourceRow,
    MissingSourceSite(SourceExprSiteV1),
    Loop(ResolvedLoopRegionLookupErrorV1),
    ForeignLoopMembership,
    PlacementMismatch {
        site: SourceExprSiteV1,
        expected: ResolvedLoopPlacementV1,
        actual: Option<ResolvedLoopPlacementV1>,
    },
    UnsupportedReceiver,
    ReceiverBindingMismatch(SourceExprSiteV1),
    ResultSiteMismatch,
    ArgumentCardinality {
        expected: u32,
        actual: usize,
    },
    ArgumentOrdinal {
        expected: u32,
        actual: u32,
    },
    TargetManifestBrandMismatch,
    TargetSchemaMismatch,
    TargetReceiverMismatch,
    TargetPolicyMismatch,
    TargetOperationMismatch {
        op: CoreMethodOp,
        arity: u32,
    },
    TargetPlacementMismatch {
        op: CoreMethodOp,
        expected: ResolvedLoopPlacementV1,
        actual: ResolvedLoopPlacementV1,
    },
    TargetArityMismatch {
        expected: u32,
        actual: u32,
    },
    TargetParameterMismatch,
    TargetEffectMismatch,
    SelectorMismatch(Box<str>),
}

/// One non-Clone source/frame/target contract for a selected resolver call.
#[derive(Debug)]
pub(crate) struct VerifiedResolverCoreMethodCallableContractV1 {
    source: std::sync::Arc<VerifiedResolvedMethodCallSourceV1>,
    loop_site: SourceStmtSiteV1,
    frame: LoopExecutionFrameKeyV1,
    placement: ResolvedLoopPlacementV1,
    target: VerifiedCoreMethodInstanceTargetV1,
    named_array: Option<super::NamedArrayRequirementV1>,
}

impl VerifiedResolverCoreMethodCallableContractV1 {
    pub(crate) fn source(&self) -> &std::sync::Arc<VerifiedResolvedMethodCallSourceV1> {
        &self.source
    }

    pub(crate) fn named_array_requirement(&self) -> Option<&super::NamedArrayRequirementV1> {
        self.named_array.as_ref()
    }

    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.source.owner()
    }

    pub(crate) fn call_site(&self) -> &SourceExprSiteV1 {
        self.source.site()
    }

    pub(crate) fn receiver_site(&self) -> &SourceExprSiteV1 {
        self.source.receiver_site()
    }

    pub(crate) fn arguments(&self) -> &[ResolvedMethodCallArgumentSourceV1] {
        self.source.arguments()
    }

    pub(crate) fn result_site(&self) -> &SourceExprSiteV1 {
        self.source.result_site()
    }

    pub(crate) fn loop_site(&self) -> &SourceStmtSiteV1 {
        &self.loop_site
    }

    pub(crate) fn frame(&self) -> &LoopExecutionFrameKeyV1 {
        &self.frame
    }

    pub(crate) const fn placement(&self) -> ResolvedLoopPlacementV1 {
        self.placement
    }

    pub(crate) fn target(&self) -> &VerifiedCoreMethodInstanceTargetV1 {
        &self.target
    }
}

/// Issues one exact source/frame/target contract without reselecting meaning.
pub(crate) struct ResolverCoreMethodCallableContractIssuerV1;

impl ResolverCoreMethodCallableContractIssuerV1 {
    /// Source/target correspondence only. The ordinary consumer must separately
    /// retain its closed Text/I64 operand loan; no Loop evidence is fabricated.
    pub(crate) fn issue_ordinary_source(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        target: VerifiedCoreMethodInstanceTargetV1,
    ) -> Result<VerifiedResolverOrdinaryCoreMethodSourceV1, ResolverCoreMethodCallableContractRejectV1> {
        let source = verify_source_identity(ledger, call)?;
        verify_arguments(call, &target)?;
        if !matches!(
            target.schema(),
            CoreMethodHomeSchemaV1::StringBoxText
                | CoreMethodHomeSchemaV1::MapTextPresence
                | CoreMethodHomeSchemaV1::MapTextKeys
                | CoreMethodHomeSchemaV1::ArrayCount
                | CoreMethodHomeSchemaV1::ArrayDynamicRead
                | CoreMethodHomeSchemaV1::MapTextGet
                | CoreMethodHomeSchemaV1::MapTextSet
                | CoreMethodHomeSchemaV1::MapTextDelete
                | CoreMethodHomeSchemaV1::MapEntryCount
        ) {
            return Err(ResolverCoreMethodCallableContractRejectV1::TargetSchemaMismatch);
        }
        verify_target(&target, call)?;
        Ok(VerifiedResolverOrdinaryCoreMethodSourceV1 { source: std::sync::Arc::clone(source), target })
    }
    pub(crate) fn issue(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        membership: &VerifiedCallableLoopMembershipV1,
        placement: ResolvedLoopPlacementV1,
        target: VerifiedCoreMethodInstanceTargetV1,
    ) -> Result<
        VerifiedResolverCoreMethodCallableContractV1,
        ResolverCoreMethodCallableContractRejectV1,
    > {
        Self::issue_with_requirement(ledger, call, membership, placement, target, None)
    }

    pub(crate) fn issue_named_array(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        membership: &VerifiedCallableLoopMembershipV1,
        placement: ResolvedLoopPlacementV1,
        target: VerifiedCoreMethodInstanceTargetV1,
        requirement: super::NamedArrayRequirementV1,
    ) -> Result<
        VerifiedResolverCoreMethodCallableContractV1,
        ResolverCoreMethodCallableContractRejectV1,
    > {
        Self::issue_with_requirement(
            ledger,
            call,
            membership,
            placement,
            target,
            Some(requirement),
        )
    }

    fn issue_with_requirement(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        call: &VerifiedResolvedMethodCallSourceV1,
        membership: &VerifiedCallableLoopMembershipV1,
        placement: ResolvedLoopPlacementV1,
        target: VerifiedCoreMethodInstanceTargetV1,
        named_array: Option<super::NamedArrayRequirementV1>,
    ) -> Result<
        VerifiedResolverCoreMethodCallableContractV1,
        ResolverCoreMethodCallableContractRejectV1,
    > {
        if call.owner() != ledger.owner() {
            return Err(ResolverCoreMethodCallableContractRejectV1::ForeignCallOwner);
        }
        if membership.source().function_origin() != ledger.function_origin()
            || membership.source().source_kind() != ledger.source_kind()
        {
            return Err(ResolverCoreMethodCallableContractRejectV1::ForeignLoopMembership);
        }
        let source = verify_source_identity(ledger, call)?;

        let receiver = match call.receiver() {
            ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding))
                if binding.owner() == ledger.owner()
                    && ledger.variable_ref(call.receiver_site())
                        == Some(ResolvedLexicalRefV1::Local(binding)) =>
            {
                call.receiver()
            }
            ResolvedMethodCallReceiverSourceV1::Lexical(_) => {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::ReceiverBindingMismatch(
                        call.receiver_site().clone(),
                    ),
                )
            }
            ResolvedMethodCallReceiverSourceV1::QualifiedUnbound
            | ResolvedMethodCallReceiverSourceV1::CurrentOwner
            | ResolvedMethodCallReceiverSourceV1::Other => {
                return Err(ResolverCoreMethodCallableContractRejectV1::UnsupportedReceiver)
            }
        };

        verify_arguments(call, &target)?;

        verify_target_placement(&target, placement)?;
        for site in std::iter::once(call.site())
            .chain(std::iter::once(call.receiver_site()))
            .chain(call.arguments().iter().map(|argument| argument.site()))
            .chain(std::iter::once(call.result_site()))
        {
            let actual = ledger
                .resolved_loop_placement(membership.source().site(), site)
                .map_err(ResolverCoreMethodCallableContractRejectV1::Loop)?;
            if actual != Some(placement) {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::PlacementMismatch {
                        site: site.clone(),
                        expected: placement,
                        actual,
                    },
                );
            }
        }

        match (&named_array, target.schema()) {
            (None, CoreMethodHomeSchemaV1::StringBoxText | CoreMethodHomeSchemaV1::ArrayDynamicRead) => {
            }
            (
                Some(requirement),
                schema @ (CoreMethodHomeSchemaV1::ArrayTextAppend
                | CoreMethodHomeSchemaV1::ArrayIntegerAppend),
            ) if requirement.owner() == ledger.owner()
                && requirement.call() == call.site()
                && call
                    .arguments()
                    .first()
                    .is_some_and(|arg| arg.site() == requirement.argument())
                && receiver
                    == ResolvedMethodCallReceiverSourceV1::Lexical(
                        ResolvedLexicalRefV1::Local(requirement.binding()),
                    )
                && matches!(
                    requirement,
                    super::NamedArrayRequirementV1::Construction(_)
                ) == (schema == CoreMethodHomeSchemaV1::ArrayTextAppend) => {}
            _ => {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::NamedArrayRequirementMismatch,
                )
            }
        }
        verify_target(&target, call)?;

        Ok(VerifiedResolverCoreMethodCallableContractV1 {
            source: std::sync::Arc::clone(source),
            loop_site: membership.source().site().clone(),
            frame: membership.frame().clone(),
            placement,
            target,
            named_array,
        })
    }
}

/// Ordinary source identity plus existing generated target. This is distinct
/// from a Loop contract and has no frame, membership, or physical authority.
#[derive(Debug)]
pub(crate) struct VerifiedResolverOrdinaryCoreMethodSourceV1 {
    source: std::sync::Arc<VerifiedResolvedMethodCallSourceV1>,
    target: VerifiedCoreMethodInstanceTargetV1,
}
impl VerifiedResolverOrdinaryCoreMethodSourceV1 {
    pub(crate) fn source(&self) -> &std::sync::Arc<VerifiedResolvedMethodCallSourceV1> { &self.source }
    pub(crate) fn target(&self) -> &VerifiedCoreMethodInstanceTargetV1 { &self.target }
}


/// Common source identity and ordered-argument checks. Loop policy stays in
/// its wrapper; ordinary calls require their separate closed operand loan.
fn verify_source_identity<'a>(
    ledger: &'a CallableSemanticSourceLedgerView<'_>,
    call: &VerifiedResolvedMethodCallSourceV1,
) -> Result<&'a std::sync::Arc<VerifiedResolvedMethodCallSourceV1>, ResolverCoreMethodCallableContractRejectV1> {
    if call.owner() != ledger.owner() {
        return Err(ResolverCoreMethodCallableContractRejectV1::ForeignCallOwner);
    }
        let source = ledger
            .method_call_source_v1(call.site())
            .filter(|source| std::ptr::eq(source.as_ref(), call))
            .ok_or(ResolverCoreMethodCallableContractRejectV1::ForeignSourceRow)?;

        let source_sites = ledger.source_site_inventory();
        for site in std::iter::once(call.site())
            .chain(std::iter::once(call.receiver_site()))
            .chain(call.arguments().iter().map(|argument| argument.site()))
            .chain(std::iter::once(call.result_site()))
        {
            if !source_sites.contains_expression(site) {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::MissingSourceSite(site.clone()),
                );
            }
        }
        if call.result_site() != call.site() {
            return Err(ResolverCoreMethodCallableContractRejectV1::ResultSiteMismatch);
        }

    Ok(source)
}

fn verify_arguments(
    call: &VerifiedResolvedMethodCallSourceV1,
    target: &VerifiedCoreMethodInstanceTargetV1,
) -> Result<(), ResolverCoreMethodCallableContractRejectV1> {
        let expected_arity = target.row().arity();
        if call.arity() != expected_arity {
            return Err(
                ResolverCoreMethodCallableContractRejectV1::TargetArityMismatch {
                    expected: expected_arity,
                    actual: call.arity(),
                },
            );
        }
        if call.arguments().len() != expected_arity as usize {
            return Err(
                ResolverCoreMethodCallableContractRejectV1::ArgumentCardinality {
                    expected: expected_arity,
                    actual: call.arguments().len(),
                },
            );
        }
        for (expected, argument) in call.arguments().iter().enumerate() {
            if argument.ordinal() != expected as u32 {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::ArgumentOrdinal {
                        expected: expected as u32,
                        actual: argument.ordinal(),
                    },
                );
            }
        }

    Ok(())
}

/// Bounded Loop placements admitted for one target (op, arity). This set
/// is the verify-side mirror of the arm vocabulary: the sealed placement
/// must be a member, and the contract records the site's actual resolved
/// placement. `expected` on a mismatch reports the admitted placements.
fn allowed_target_placements(op: CoreMethodOp, arity: u32) -> &'static [ResolvedLoopPlacementV1] {
    match (op, arity) {
        (CoreMethodOp::StringLen, 0) => &[
            ResolvedLoopPlacementV1::Condition,
            ResolvedLoopPlacementV1::Body,
        ],
        (CoreMethodOp::StringSubstring, 2) => &[
            ResolvedLoopPlacementV1::Body,
            ResolvedLoopPlacementV1::Condition,
        ],
        (CoreMethodOp::ArrayPush, 1) => &[ResolvedLoopPlacementV1::Body],
        (CoreMethodOp::ArrayGet, 1) => &[ResolvedLoopPlacementV1::Body],
        (CoreMethodOp::StringIndexOf, 1) => &[ResolvedLoopPlacementV1::Body],
        _ => &[],
    }
}

fn verify_target_placement(
    target: &VerifiedCoreMethodInstanceTargetV1,
    placement: ResolvedLoopPlacementV1,
) -> Result<(), ResolverCoreMethodCallableContractRejectV1> {
    let op = target.row().row().op;
    let arity = target.row().arity();
    let allowed = allowed_target_placements(op, arity);
    let Some(expected) = allowed.first().copied() else {
        return Err(
            ResolverCoreMethodCallableContractRejectV1::TargetOperationMismatch { op, arity },
        );
    };
    if !allowed.contains(&placement) {
        return Err(
            ResolverCoreMethodCallableContractRejectV1::TargetPlacementMismatch {
                op,
                expected,
                actual: placement,
            },
        );
    }
    Ok(())
}

fn verify_target(
    target: &VerifiedCoreMethodInstanceTargetV1,
    call: &VerifiedResolvedMethodCallSourceV1,
) -> Result<(), ResolverCoreMethodCallableContractRejectV1> {
    if target.manifest_brand() != CORE_METHOD_MANIFEST_BRAND_V2 {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetManifestBrandMismatch);
    }
    let (receiver, effect, receiver_name, abi_profile) = match target.schema() {
        CoreMethodHomeSchemaV1::MapTextKeys => (
            CoreMethodHomeReceiverRelationV1::MapReceiver, CoreMethodEffectV1::PureRead,
            "MapBox", CoreMethodHomeAbiProfileV1::MapTextKeysV1,
        ),
        CoreMethodHomeSchemaV1::ArrayCount => (
            CoreMethodHomeReceiverRelationV1::NamedArrayReceiver, CoreMethodEffectV1::PureRead,
            "ArrayBox", CoreMethodHomeAbiProfileV1::NamedArrayReadV1,
        ),
        CoreMethodHomeSchemaV1::MapTextPresence => (
            CoreMethodHomeReceiverRelationV1::MapReceiver, CoreMethodEffectV1::PureRead,
            "MapBox", CoreMethodHomeAbiProfileV1::MapTextPresenceV1,
        ),
        CoreMethodHomeSchemaV1::MapTextGet => (
            CoreMethodHomeReceiverRelationV1::MapReceiver,
            CoreMethodEffectV1::PureRead,
            "MapBox",
            CoreMethodHomeAbiProfileV1::MapTextGetV1,
        ),
        CoreMethodHomeSchemaV1::MapTextSet => (
            CoreMethodHomeReceiverRelationV1::MapReceiver,
            CoreMethodEffectV1::MutatesSlot,
            "MapBox",
            CoreMethodHomeAbiProfileV1::MapTextSetV1,
        ),
        CoreMethodHomeSchemaV1::MapTextDelete => (
            CoreMethodHomeReceiverRelationV1::MapReceiver,
            CoreMethodEffectV1::MutatesShape,
            "MapBox",
            CoreMethodHomeAbiProfileV1::MapTextDeleteV1,
        ),
        CoreMethodHomeSchemaV1::MapEntryCount => (
            CoreMethodHomeReceiverRelationV1::MapReceiver,
            CoreMethodEffectV1::PureRead,
            "MapBox",
            CoreMethodHomeAbiProfileV1::MapEntryCountV1,
        ),
        CoreMethodHomeSchemaV1::StringBoxText => (
            CoreMethodHomeReceiverRelationV1::StringBoxReceiver,
            CoreMethodEffectV1::PureRead,
            "StringBox",
            CoreMethodHomeAbiProfileV1::StringBoxTextV1,
        ),
        CoreMethodHomeSchemaV1::ArrayTextAppend => (
            CoreMethodHomeReceiverRelationV1::NamedArrayReceiver,
            CoreMethodEffectV1::MutatesShape,
            "ArrayBox",
            CoreMethodHomeAbiProfileV1::NamedArrayTextV1,
        ),
        CoreMethodHomeSchemaV1::ArrayIntegerAppend => (
            CoreMethodHomeReceiverRelationV1::NamedArrayReceiver,
            CoreMethodEffectV1::MutatesShape,
            "ArrayBox",
            CoreMethodHomeAbiProfileV1::NamedArrayIntegerV1,
        ),
        CoreMethodHomeSchemaV1::ArrayDynamicRead => (
            CoreMethodHomeReceiverRelationV1::NamedArrayReceiver,
            CoreMethodEffectV1::PureRead,
            "ArrayBox",
            CoreMethodHomeAbiProfileV1::NamedArrayReadV1,
        ),
    };
    if target.receiver() != receiver {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetReceiverMismatch);
    }
    if target.execution_policy() != CoreMethodHomeExecutionPolicyV1::NonSuspendingNonControl {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetPolicyMismatch);
    }
    let row = target.row().row();
    if row.effect != effect {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetEffectMismatch);
    }
    if row.receiver_box != receiver_name {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetReceiverMismatch);
    }
    if row.canonical != call.selector() && !row.aliases.contains(&call.selector()) {
        return Err(
            ResolverCoreMethodCallableContractRejectV1::SelectorMismatch(call.selector().into()),
        );
    }
    // Map contract laws are read from the generated row itself; the target
    // issuer's own checks are not consulted.
    use crate::mir::core_method_result_kind::CoreMethodSemanticLawV2 as Law;
    let map_law = |schema, law, result_kind| {
        target.schema() == schema
            && target.row().semantic_law_for_arity() == Some(law)
            && row.result_kind == result_kind
    };
    match (row.op, target.row().arity(), target.result()) {
        (CoreMethodOp::MapGet, 1, CoreMethodHomeResultRelationV1::DynamicToCaller)
            if map_law(
                CoreMethodHomeSchemaV1::MapTextGet,
                Law::MapTextGetPresentOrFault,
                CoreMethodResultKindV1::Dynamic,
            ) => {}
        (CoreMethodOp::MapSet, 2, CoreMethodHomeResultRelationV1::DynamicToCaller)
            if map_law(
                CoreMethodHomeSchemaV1::MapTextSet,
                Law::MapTextSetReplaceOrInsert,
                CoreMethodResultKindV1::Dynamic,
            ) => {}
        (CoreMethodOp::MapDelete, 1, CoreMethodHomeResultRelationV1::BoolToCaller)
            if map_law(
                CoreMethodHomeSchemaV1::MapTextDelete,
                Law::MapTextDeleteReportsPresence,
                CoreMethodResultKindV1::BoolValue,
            ) => {}
        (CoreMethodOp::MapLen, 0, CoreMethodHomeResultRelationV1::I64ToCaller)
            if map_law(
                CoreMethodHomeSchemaV1::MapEntryCount,
                Law::MapEntryCount,
                CoreMethodResultKindV1::I64Value,
            ) => {}
        (CoreMethodOp::MapKeys, 0, CoreMethodHomeResultRelationV1::TextArrayToCaller)
            if target.checked_text_keys_law_v1() => {},
        (CoreMethodOp::ArrayLen, 0, CoreMethodHomeResultRelationV1::I64ToCaller)
            if target.checked_array_count_law_v1() => {},
        (CoreMethodOp::MapHas, 1, CoreMethodHomeResultRelationV1::BoolToCaller)
        | (CoreMethodOp::StringLen, 0, CoreMethodHomeResultRelationV1::I64ToCaller)
        | (CoreMethodOp::StringSubstring, 1 | 2, CoreMethodHomeResultRelationV1::TextToCaller)
        | (CoreMethodOp::ArrayPush, 1, CoreMethodHomeResultRelationV1::NoValue)
        | (CoreMethodOp::ArrayGet, 1, CoreMethodHomeResultRelationV1::DynamicToCaller)
        | (CoreMethodOp::StringIndexOf | CoreMethodOp::StringLastIndexOf, 1 | 2, CoreMethodHomeResultRelationV1::I64ToCaller)
        | (CoreMethodOp::StringContains, 1, CoreMethodHomeResultRelationV1::BoolToCaller) => {}
        (op, arity, _) => {
            return Err(
                ResolverCoreMethodCallableContractRejectV1::TargetOperationMismatch { op, arity },
            )
        }
    }
    use super::CoreMethodHomeParameterRelationV1 as Parameter;
    let expected_parameters: &[Parameter] = match (row.op, target.row().arity()) {
        (CoreMethodOp::StringLen | CoreMethodOp::MapKeys | CoreMethodOp::ArrayLen | CoreMethodOp::MapLen, _) => &[],
        (CoreMethodOp::MapGet | CoreMethodOp::MapDelete, _) => &[Parameter::TextParameter],
        (CoreMethodOp::MapSet, _) => &[Parameter::TextParameter, Parameter::ValueRetainedByReceiver],
        (CoreMethodOp::StringSubstring, 1) => &[Parameter::I64Parameter],
        (CoreMethodOp::StringSubstring, 2) => &[Parameter::I64Parameter, Parameter::I64Parameter],
        (CoreMethodOp::ArrayPush, _) => match target.schema() {
            CoreMethodHomeSchemaV1::ArrayTextAppend => &[Parameter::TextRetainedByReceiver],
            CoreMethodHomeSchemaV1::ArrayIntegerAppend => &[Parameter::I64Parameter],
            CoreMethodHomeSchemaV1::MapTextPresence
            | CoreMethodHomeSchemaV1::MapTextKeys
            | CoreMethodHomeSchemaV1::MapTextGet
            | CoreMethodHomeSchemaV1::MapTextSet
            | CoreMethodHomeSchemaV1::MapTextDelete
            | CoreMethodHomeSchemaV1::MapEntryCount
            | CoreMethodHomeSchemaV1::ArrayCount
            | CoreMethodHomeSchemaV1::ArrayDynamicRead
            | CoreMethodHomeSchemaV1::StringBoxText => {
                return Err(
                    ResolverCoreMethodCallableContractRejectV1::TargetOperationMismatch {
                        op: row.op,
                        arity: target.row().arity(),
                    },
                )
            }
        },
        (CoreMethodOp::ArrayGet, _) => &[Parameter::I64Parameter],
        (CoreMethodOp::StringIndexOf | CoreMethodOp::StringLastIndexOf, 2) => &[Parameter::TextParameter, Parameter::I64Parameter],
        (CoreMethodOp::StringIndexOf | CoreMethodOp::StringLastIndexOf | CoreMethodOp::StringContains | CoreMethodOp::MapHas, _) =>
            &[Parameter::TextParameter],
        (op, _) => {
            return Err(
                ResolverCoreMethodCallableContractRejectV1::TargetOperationMismatch {
                    op,
                    arity: target.row().arity(),
                },
            )
        }
    };
    if target.parameters() != expected_parameters {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetParameterMismatch);
    }
    if target.abi_profile() != abi_profile || target.target_brand().ordinal() == 0 {
        return Err(ResolverCoreMethodCallableContractRejectV1::TargetSchemaMismatch);
    }
    Ok(())
}
