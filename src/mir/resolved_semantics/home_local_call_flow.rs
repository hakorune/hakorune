//! Source relation for the bounded local direct-call continuation.
//!
//! This is a child of the existing `RootHomeFlow`, not a second call
//! inventory.  The target and its affine row remain owned by the direct-call
//! resolver; this relation only records where the source places the returned
//! value and which Homes were live before the call.

use std::rc::Rc;
use super::local_flow::{OrdinaryObservation, PrefixLocalFlow, SourceScalarKind};
use super::{
    BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, ResolvedLexicalRefV1,
    ResolvedLiteralSourceV1, ResolvedMethodCallReceiverSourceV1, SourceBindingSiteV1,
    SourceExprSiteV1, SourceStmtSiteV1,
};
use super::{BorrowedCallActualRequestV1, BorrowedCallArgumentsV1};
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

/// Whether this source read names a local which received an owned dynamic result.
pub(super) fn reads_carrier_call_result_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
    calls: &[LocalCallObservationV1],
) -> bool {
    use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
    let function = input.core();
    let Some(ResolvedLexicalRefV1::Local(binding)) = function.variable_ref(site) else { return false };
    let Some(flow) = function.expression_source().value_flow() else { return false };
    matches!(flow.read(site, binding).and_then(|value| flow.origin(value)),
        Some(SourceValueOriginV1::Expression(origin)) if calls.iter().any(|call|
            call.result().is_carrier() && call.site().site() == origin))
}

/// Package-issued membership proof for one qualified static-box call site.
///
/// The issuer's sealed index is the sole authority: this row exists only for
/// a `QualifiedUnbound` receiver whose sealed target is a `StaticBoxMethod`
/// declaration whose result disposition is `ExactI64`.  The carried ordinals
/// are the callee's required-i64 parameter positions — the flow helper seals
/// every argument's source class and must see i64-class evidence at these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QualifiedStaticCallClaimV1 {
    required_i64_arguments: Box<[u32]>,
    result: LocalCallResultClassV1,
}

impl QualifiedStaticCallClaimV1 {
    pub(crate) fn new(required_i64_arguments: Box<[u32]>, result: LocalCallResultClassV1) -> Self {
        Self {
            required_i64_arguments,
            result,
        }
    }

    pub(crate) const fn result(&self) -> LocalCallResultClassV1 {
        self.result
    }

    pub(crate) fn required_i64_arguments(&self) -> &[u32] {
        &self.required_i64_arguments
    }
}

/// One sealed source argument on a local-call continuation row.
///
/// `Integer`/`Bool` carry the exact literal; `Scalar` names a local or
/// parameter binding the homes flow already proved trivial-scalar.
/// `CallResult` is a nested i64-result lexical call sitting directly in
/// argument position — its sealed row carries the inner call's own
/// arguments and the live prior-Home set at the enclosing statement, so
/// the emitter can re-run the same call evidence without re-reading
/// source.  No other argument shape is admitted — a missing seal keeps
/// the site unclaimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LocalCallArgumentV1 {
    Integer(i64),
    Bool(bool),
    Scalar(BindingRefV1),
    CallResult(Box<ArgumentCallObservationV1>),
    /// Nonopaque source expression obligation; its canonical frame remains in
    /// the existing argument ordinal owner, never inferred from this marker.
    Expression {
        ordinal: u32,
        site: SourceExprSiteV1,
    },
    /// Original opaque argument reference; the package ledger owns its domain.
    BorrowedActual {
        ordinal: u32,
        site: SourceExprSiteV1,
    },
}

/// One proven-i64 lexical call sitting in direct argument position of a
/// claimed call — `local x = recv.m(recv2.m2(..))` seals the inner call
/// here.  There is no destination binding or `local` statement for an
/// argument-position call, so this row is intentionally not a
/// `LocalCallObservationV1`; the emitter folds the inner Invoke into the
/// outer call's recorded binding group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArgumentCallObservationV1 {
    site: OwnedExprSiteV1,
    prior_homes: Box<[LiveHomeV1]>,
    pub(super) entry_ownership: Option<Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionCallEntryFactsV1>>,
    arguments: Box<[LocalCallArgumentV1]>,
}

impl ArgumentCallObservationV1 {
    fn issue(
        site: OwnedExprSiteV1,
        prior_homes: Box<[LiveHomeV1]>,
        arguments: Box<[LocalCallArgumentV1]>,
    ) -> Self {
        Self {
            site,
            prior_homes,
            entry_ownership: None,
            arguments,
        }
    }

    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        &self.site
    }

    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }

    pub(crate) fn arguments(&self) -> &[LocalCallArgumentV1] {
        &self.arguments
    }
}

/// Exact source destination; discard never installs a binding or owns a Home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LocalCallDestinationV1 {
    LocalBinding {
        declaration: SourceBindingSiteV1,
        binding: BindingRefV1,
    },
    Discard,
    /// A value at its exact expression site; no receiving local or Home.
    ExpressionValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalCallObservationV1 {
    owner: FunctionOwnerIdV1,
    statement: SourceStmtSiteV1,
    site: OwnedExprSiteV1,
    destination: LocalCallDestinationV1,
    prior_homes: Box<[LiveHomeV1]>,
    pub(super) entry_ownership: Option<Rc<crate::mir::resolved_semantics::home_new_prefix::ExpressionCallEntryFactsV1>>,
    arguments: Box<[LocalCallArgumentV1]>,
    result: LocalCallResultClassV1,
    field_alias: Option<super::FieldAliasPathV1>,
    unit_source:
        Option<crate::mir::normal_callable_semantic_package::LexicalInstanceCallSourceTargetV1>,
    result_source: Option<LocalCallResultSourceV1>,
    borrowed_nullable: Option<
        Box<crate::mir::normal_callable_semantic_package::BorrowedCallSourceLoanV1>,
    >,
    mixed: Option<Box<crate::mir::normal_callable_semantic_package::MixedLocalCallSourceLoanV1>>,
}

impl LocalCallObservationV1 {
    pub(crate) fn issue(
        owner: FunctionOwnerIdV1,
        statement: SourceStmtSiteV1,
        site: OwnedExprSiteV1,
        declaration: SourceBindingSiteV1,
        destination: BindingRefV1,
        prior_homes: Box<[LiveHomeV1]>,
        arguments: Box<[LocalCallArgumentV1]>,
        result: LocalCallResultClassV1,
    ) -> Self {
        assert!(
            !matches!(
                result,
                LocalCallResultClassV1::BorrowedNullable
                    | LocalCallResultClassV1::Unit
                    | LocalCallResultClassV1::MixedObject
                    | LocalCallResultClassV1::Text
            ),
            "borrowed nullable observation requires its dedicated source loan issuer"
        );
        Self {
            owner,
            statement,
            site,
            destination: LocalCallDestinationV1::LocalBinding {
                declaration,
                binding: destination,
            },
            prior_homes,
            entry_ownership: None,
            arguments,
            result,
            result_source: None,
            unit_source: None,
            borrowed_nullable: None,
            mixed: None,
            field_alias: None,
        }
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }
    pub(crate) fn mixed(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::MixedLocalCallSourceLoanV1> {
        self.mixed.as_deref()
    }

    pub(crate) fn statement(&self) -> &SourceStmtSiteV1 {
        &self.statement
    }

    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        &self.site
    }

    /// Owned-result consumers must explicitly require a receiving local.
    pub(crate) fn local_binding(&self) -> Option<(&SourceBindingSiteV1, BindingRefV1)> {
        match &self.destination {
            LocalCallDestinationV1::LocalBinding {
                declaration,
                binding,
            } => Some((declaration, *binding)),
            LocalCallDestinationV1::Discard | LocalCallDestinationV1::ExpressionValue => None,
        }
    }

    pub(crate) fn is_expression_value(&self) -> bool {
        matches!(self.destination, LocalCallDestinationV1::ExpressionValue)
    }

    pub(crate) fn field_alias(&self) -> Option<&super::FieldAliasPathV1> {
        self.field_alias.as_ref()
    }

    pub(crate) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }

    pub(crate) fn arguments(&self) -> &[LocalCallArgumentV1] {
        &self.arguments
    }

    pub(crate) const fn result(&self) -> LocalCallResultClassV1 {
        self.result
    }
    pub(crate) fn unit_source(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::LexicalInstanceCallSourceTargetV1>
    {
        self.unit_source.as_ref()
    }
    pub(crate) fn borrowed_scalar(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::BorrowedScalarResultSourceLoanV1>
    {
        match self.result_source.as_ref() {
            Some(LocalCallResultSourceV1::Scalar(loan)) => Some(loan),
            _ => None,
        }
    }
    pub(crate) fn result_source(&self) -> Option<&LocalCallResultSourceV1> {
        self.result_source.as_ref()
    }
    /// Opaque result lifetime for both ordinary and Dynamic dispatch. Select
    /// dispatch with `dynamic_invocation_source_v1`, never this lifetime law.
    /// This lends no provider, physical slot or runtime-call authority.
    pub(crate) fn dynamic_invocation_result_lifecycle_v1(
        &self,
    ) -> Option<crate::mir::dynamic_carrier_contract::DynamicCarrierLifecycleObligationV1> {
        if let Some(LocalCallResultSourceV1::Ordinary(loan)) = self.result_source.as_ref() {
            // The ordinary call publishes the same opaque carrier as dynamic dispatch.
            return (self.result.is_carrier()
                && loan.result() == self.result
                && self.is_expression_value()
                && self.owner == self.site.owner()
                && loan.call_site() == &self.site)
                .then_some(crate::mir::dynamic_carrier_contract::DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded);
        }
        let Some(LocalCallResultSourceV1::DynamicInvocation(loan)) = self.result_source.as_ref()
        else {
            return None;
        };
        let target = loan.target();
        let envelope = loan.envelope();
        (self.result == LocalCallResultClassV1::Dynamic
            && self.is_expression_value()
            && self.owner == self.site.owner()
            && target.owner() == self.owner
            && target.call_site() == self.site.site()
            && target.result_site() == self.site.site()
            && loan.call_site() == &self.site
            && envelope.outcome()
                == crate::mir::dynamic_invocation_contract::DynamicInvocationOutcomeV1::NormalSelfContainedDynamicCarrierOrFault
            && envelope.input_home()
                == crate::mir::dynamic_invocation_contract::DynamicInvocationInputHomeV1::BorrowedNoEscapeForInvocation)
            .then(|| envelope.result_lifecycle())
    }
    pub(crate) fn borrowed_nullable_call(&self) -> Option<&crate::mir::normal_callable_semantic_package::BorrowedCallSourceLoanV1> {
        self.borrowed_nullable.as_deref()
    }
    pub(crate) fn borrowed_nullable(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1>
    {
        self.borrowed_nullable.as_deref()?.local()
    }
}

pub(crate) use source_scalar_call::{
    issue_source_expression_call_v1,
    issue_source_scalar_frame_call_v1, issue_source_static_scalar_frame_call_v1,
    select_static_comparison_operand_v1,
    LocalCallResultClassV1, LocalCallResultSourceV1,
};
pub(super) use source_scalar_call::{
    issue_source_scalar_condition_call_v1, SourceScalarConditionCallV1,
};

#[path = "home_local_source_scalar_call.rs"]
mod source_scalar_call;

#[path = "home_local_borrowed_nullable_call.rs"]
mod borrowed_nullable_call;
pub(crate) use borrowed_nullable_call::{issue_borrowed_nullable_local_call, issue_borrowed_nullable_return_call};
#[path = "home_local_mixed_call.rs"]
mod mixed_call;
pub(crate) use mixed_call::issue_mixed_local_call;

#[path = "home_local_lexical_call.rs"]
mod lexical_local_call;
pub(crate) use lexical_local_call::issue_lexical_local_call;
pub(crate) use lexical_local_call::issue_received_producer_local_call_with_alias_v1;



#[path = "home_static_value_call.rs"]
mod static_value_call;
pub(super) use static_value_call::{
    issue_current_owner_i64_direct_value_call, issue_static_i64_value_call,
    project_current_owner_i64_staged_value_call,
};

/// Issue an exact lexical instance-call local continuation. The package
/// callback lends a selected borrowed call's original ordered arguments;
/// otherwise the existing strict-I64 predicate owns membership. Result class
/// remains source-proved I64 and is corroborated at physical emission.
pub(crate) fn issue_lexical_i64_local_call<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    declaration: SourceBindingSiteV1,
    destination: BindingRefV1,
    prior_homes: &[LiveHomeV1],
    locals: &PrefixLocalFlow<'_>,
    is_selected_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
) -> Result<Option<LocalCallObservationV1>, E> {
    issue_lexical_i64_call(
        input,
        statement,
        site,
        LocalCallDestinationV1::LocalBinding {
            declaration,
            binding: destination,
        },
        prior_homes,
        locals,
        true,
        is_selected_call,
        borrowed_arguments,
    )
}

/// Issue an exact lexical instance-call local continuation whose selected
/// callee carries the sealed `NullableObject` claim — `local x = recv.m(..)`
/// on a claim-local receiver where every callee exit is `return null` or
/// `return new ..`. The nullable-result predicate is sole membership for
/// this site and is demanded before any argument evidence is consumed;
/// the sealed arguments come from the same source sealer the i64 lane
/// uses — borrowed actuals first, then strict i64-shaped literals and
/// scalar bindings, with nested argument calls still proven by the i64
/// predicate. The minted row carries `Nullable`: the caller receives a
/// checked-release Home, never an unconditional one.
pub(crate) fn issue_lexical_nullable_local_call<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    declaration: SourceBindingSiteV1,
    destination: BindingRefV1,
    prior_homes: &[LiveHomeV1],
    locals: &PrefixLocalFlow<'_>,
    local_lexical_i64_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
) -> Result<Option<LocalCallObservationV1>, E> {
    let Some(arguments) = seal_lexical_i64_arguments_at(
        input,
        site,
        prior_homes,
        locals,
        true,
        BorrowedCallActualRequestV1::ScalarArguments,
        &mut |candidate| {
            // The outer result already has Nullable membership. Only
            // distinct argument-call sites demand an I64 result proof.
            if candidate == site {
                Ok(true)
            } else {
                local_lexical_i64_call(candidate)
            }
        },
        borrowed_arguments,
    )?
    else {
        return Ok(None);
    };
    Ok(Some(LocalCallObservationV1 {
        owner: input.owner(),
        statement: statement.clone(),
        site: site.clone(),
        destination: LocalCallDestinationV1::LocalBinding {
            declaration,
            binding: destination,
        },
        prior_homes: prior_homes.iter().cloned().collect(),
        entry_ownership: None,
        arguments: arguments.into_boxed_slice(),
        result: LocalCallResultClassV1::Nullable,
        result_source: None,
        unit_source: None,
        borrowed_nullable: None,
        mixed: None,
        field_alias: None,
    }))
}

/// Only an exact statement call with selected borrowed-I64 evidence can discard.
pub(crate) fn issue_lexical_i64_discard_call<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    prior_homes: &[LiveHomeV1],
    locals: &PrefixLocalFlow<'_>,
    is_selected_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
) -> Result<Option<LocalCallObservationV1>, E> {
    if statement.owner() != input.owner()
        || !matches!(statement.node(), crate::ast::ASTNode::MethodCall { .. })
    {
        return Ok(None);
    }
    let site = OwnedExprSiteV1::new(
        input.owner(),
        SourceExprSiteV1::from_node(statement.site().node().clone()),
    );
    match unit_discard::demand_v1(
        input,
        statement,
        &site,
        prior_homes,
        locals,
        borrowed_arguments,
    )? {
        unit_discard::UnitDiscardDemandV1::Unselected => {}
        unit_discard::UnitDiscardDemandV1::Refused => return terminal_call_absent(input.owner(), statement, "discard: unit-discard source refused"),
        unit_discard::UnitDiscardDemandV1::Ready(observation) => return Ok(Some(observation)),
    }
    issue_lexical_i64_call(
        input,
        statement.site(),
        &site,
        LocalCallDestinationV1::Discard,
        prior_homes,
        locals,
        false,
        is_selected_call,
        borrowed_arguments,
    )
}

fn issue_lexical_i64_call<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    destination: LocalCallDestinationV1,
    prior_homes: &[LiveHomeV1],
    locals: &PrefixLocalFlow<'_>,
    allow_strict: bool,
    is_selected_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
) -> Result<Option<LocalCallObservationV1>, E> {
    match source_scalar_call::demand_v1(input, site, None, borrowed_arguments)? {
        source_scalar_call::SourceScalarDemandV1::Ready { loan, arguments } => {
            if !matches!(destination, LocalCallDestinationV1::Discard)
                && loan.kind() != SourceScalarKind::Integer
            {
                return Ok(None);
            }
            return Ok(Some(source_scalar_call::observation_v1(
                input.owner(),
                statement,
                site,
                destination,
                prior_homes,
                loan,
                arguments,
            )));
        }
        source_scalar_call::SourceScalarDemandV1::Refused => return terminal_call_absent_at(input.owner(), site, "i64 call: source scalar demand refused"),
        source_scalar_call::SourceScalarDemandV1::Unselected => {}
    }
    let Some(arguments) = seal_lexical_i64_arguments_at(
        input,
        site,
        prior_homes,
        locals,
        allow_strict,
        BorrowedCallActualRequestV1::I64ResultArguments,
        is_selected_call,
        borrowed_arguments,
    )?
    else {
        return terminal_call_absent_at(input.owner(), site, "i64 call: lexical i64 arguments not sealed");
    };
    Ok(Some(LocalCallObservationV1 {
        owner: input.owner(),
        statement: statement.clone(),
        site: site.clone(),
        destination,
        prior_homes: prior_homes.iter().cloned().collect(),
        entry_ownership: None,
        arguments: arguments.into_boxed_slice(),
        result: LocalCallResultClassV1::I64,
        result_source: None,
        unit_source: None,
        borrowed_nullable: None,
        mixed: None,
        field_alias: None,
    }))
}

#[inline(never)]
fn terminal_call_absent_at<T, E>(owner: FunctionOwnerIdV1, site: &OwnedExprSiteV1, why: &str) -> Result<Option<T>, E> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[terminal-call-issue] owner={owner:?} site={:?}: {why}", site.site());
    }
    Ok(None)
}

/// Default-off (builder debug flag): why no direct-return call relation was issued.
#[inline(never)]
fn terminal_call_absent<T, E>(
    owner: FunctionOwnerIdV1,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    why: &str,
) -> Result<Option<T>, E> {
    note_terminal_call(owner, statement, why);
    Ok(None)
}

#[inline(never)]
fn note_terminal_call(
    owner: FunctionOwnerIdV1,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    why: &str,
) {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[terminal-call-issue] owner={owner:?} statement={:?}: {why}", statement.site());
    }
}

/// Direct ReturnValue only; this does not create a local/discard continuation.
pub(super) fn issue_borrowed_i64_terminal_call<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    receiver_acquisition: Option<&super::HomePrefixUnavailableV1>,
    prior_homes: &[LiveHomeV1],
    locals: &PrefixLocalFlow<'_>,
    is_selected_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<bool, E>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        crate::mir::resolved_semantics::home_new_prefix::BorrowedCallActualRequestV1<'_>,
    ) -> Result<
        Option<crate::mir::resolved_semantics::home_new_prefix::BorrowedCallArgumentsV1>,
        E,
    >,
) -> Result<Option<super::TerminalI64CallReturnV1>, E> {
    if statement.owner() != input.owner()
        || !matches!(
            statement.node(),
            crate::ast::ASTNode::Return { value: Some(_), .. }
        )
    {
        return terminal_call_absent(input.owner(), statement, "the statement is not a Return with a value");
    }
    let Ok(value) = input.source().child_expr_from_stmt(
        statement,
        crate::mir::resolved_semantics::ExprChildRoleV1::ReturnValue,
    ) else {
        return terminal_call_absent(input.owner(), statement, "the return value child expression is unavailable");
    };
    if !matches!(value.node(), crate::ast::ASTNode::MethodCall { .. }) {
        return terminal_call_absent(input.owner(), statement, "the return value is not a method call");
    }
    let site = OwnedExprSiteV1::new(input.owner(), value.site().clone());
    match source_scalar_call::demand_v1(input, &site, receiver_acquisition, borrowed_arguments)? {
        source_scalar_call::SourceScalarDemandV1::Ready { loan, arguments } => {
            return Ok(Some(super::TerminalI64CallReturnV1::issue_source_scalar(
                input.owner(),
                statement.site().clone(),
                value.site().clone(),
                arguments
                    .into_vec()
                    .into_iter()
                    .map(super::TerminalCallArgumentV1::Lexical)
                    .collect(),
                loan,
            )));
        }
        source_scalar_call::SourceScalarDemandV1::Refused => return terminal_call_absent(input.owner(), statement, "the source scalar demand was refused (result does not match the source loan)"),
        source_scalar_call::SourceScalarDemandV1::Unselected => note_terminal_call(input.owner(), statement, "no source scalar result was lent for this call; trying borrowed i64 arguments"),
    }
    let Some(arguments) = seal_lexical_i64_arguments_at(
        input,
        &site,
        prior_homes,
        locals,
        true,
        BorrowedCallActualRequestV1::I64ResultArguments,
        is_selected_call,
        borrowed_arguments,
    )?
    else {
        return terminal_call_absent(input.owner(), statement, "the lexical i64 argument row is unavailable");
    };
    // Plain Integer-literal arguments carry no borrowed evidence: they use the
    // same `I64` terminal argument as the static terminal and never select the
    // borrowed seam. Any other plain argument shape stays unavailable.
    let terminal_arguments = if borrowed_actuals::contains_borrowed_actual_v1(&arguments) {
        arguments.into_iter().map(super::TerminalCallArgumentV1::Lexical).collect()
    } else {
        let Some(literals) = arguments
            .iter()
            .map(|argument| match argument {
                LocalCallArgumentV1::Integer(value) => Some(super::TerminalCallArgumentV1::I64(*value)),
                _ => None,
            })
            .collect::<Option<Box<[_]>>>()
        else {
            return terminal_call_absent(input.owner(), statement, "the call has no borrowed actual and a non-literal argument");
        };
        literals
    };
    Ok(Some(super::TerminalI64CallReturnV1::issue(
        input.owner(),
        statement.site().clone(),
        value.site().clone(),
        terminal_arguments,
    )))
}

/// Issue one `local x = me.m(..)` receiver-call continuation whose site
/// already carries the package's nullable receiver-call observation. The
/// predicate is the sole membership authority — this helper never re-reads
/// the expression or infers a callee class. Typed argument evidence stays
/// on the package row (`ReceiverCallClassObservationV1`); the flow row
/// records no argument literals because they are not `i64` literals alone.
#[path = "home_receiver_local_call.rs"]
mod receiver;
pub(crate) use receiver::issue_receiver_local_call;

/// Issue one exact literal-argument local Call from already-resolved source.
/// The route (package, once per site) already named the call and its result
/// class; this helper checks the direct-call structure and seals the literal
/// arguments. It never resolves a target or turns a missing observation into a
/// default call.
pub(crate) fn issue_local_call(
    input: ResolvedOwnerLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    declaration: SourceBindingSiteV1,
    destination: BindingRefV1,
    prior_homes: &[LiveHomeV1],
    result: LocalCallResultClassV1,
) -> Option<LocalCallObservationV1> {
    let (_, observation) = input
        .core()
        .direct_call_observations()
        .find(|(observed_site, _)| *observed_site == site.site())?;
    let arguments = observation
        .argument_sites()
        .iter()
        .map(
            |argument| match input.core().expression_source().literal(argument) {
                Some(ResolvedLiteralSourceV1::Integer(value)) => {
                    Some(LocalCallArgumentV1::Integer(*value))
                }
                _ => None,
            },
        )
        .collect::<Option<Vec<_>>>()?;
    Some(LocalCallObservationV1::issue(
        input.owner(),
        statement.clone(),
        site.clone(),
        declaration,
        destination,
        prior_homes.iter().cloned().collect(),
        arguments.into_boxed_slice(),
        result,
    ))
}

#[path = "home_local_call_borrowed_actuals.rs"]
mod borrowed_actuals;
pub(crate) use borrowed_actuals::{
    borrowed_actual_source_atom_v1, BorrowedCallActualCandidateV1, BorrowedCallActualValueV1, BorrowedCarrierOriginV1,
};
pub(super) use borrowed_actuals::{
    observe_borrowed_call_actuals, select_condition_actuals_v1,
    stage_argument_expressions, stage_expression_actuals_v1, stage_selected_call_actuals_v1,
    stage_statement_actuals,
};

#[path = "home_local_call_arguments.rs"]
mod arguments;
use arguments::seal_lexical_i64_arguments_at;
pub(crate) use arguments::issue_static_scalar_local_call;

#[cfg(test)]
#[path = "home_lexical_nullable_call_tests.rs"]
mod nullable_tests;

#[cfg(test)]
pub(crate) fn issue_static_source_local_for_test(
    input: ResolvedOwnerLoweringInputV1<'_>,
    original: &LocalCallObservationV1,
    claim: &QualifiedStaticCallClaimV1,
    callback: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, String>,
) -> Result<Option<LocalCallObservationV1>, String> {
    let (declaration, destination) = original.local_binding().unwrap();
    issue_static_scalar_local_call(
        input,
        original.statement(),
        original.site(),
        declaration.clone(),
        destination,
        original.prior_homes(),
        &PrefixLocalFlow::new(input),
        super::StaticScalarCallClaimV1::qualified(claim.clone()),
        callback,
    )
}

#[path = "home_local_unit_discard.rs"]
mod unit_discard;
