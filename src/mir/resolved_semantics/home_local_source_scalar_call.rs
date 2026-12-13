//! Exact source scalar Return/Discard from the same package result loan.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind;
use crate::mir::normal_callable_semantic_package::BorrowedScalarResultSourceLoanV1;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

/// Source-recorded result class of one local direct-call continuation.
/// `Map` marks a call into an unannotated callee whose sealed terminal
/// relation proves a Map return; `I64` marks the exact-i64 lane.
/// `Handle` marks a call into an unannotated callee whose sealed terminal
/// relation proves a `return new` construction — the caller receives the
/// transferred object as an owned Home and owes exactly one release.
/// `Nullable` marks a `me.m(..)` receiver call whose callee claim is
/// `NullableObject` — the caller receives an owned object or the `Void`
/// sentinel and owes a checked release, never an unconditional one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalCallResultClassV1 {
    Unit,
    /// Opaque self-contained Dynamic carrier, preserving the runtime tag.
    Dynamic,
    OwnedDynamic,
    I64,
    Bool,
    /// The ordinary call transfers one owned String pair only on Normal.
    Text,
    Map,
    Handle,
    Nullable,
    /// Source-proved nullable borrowed identity; owns no received Home.
    BorrowedNullable,
    /// Fresh or borrowed (or Null); non-null alone never proves ownership.
    MixedObject,
}

impl LocalCallResultClassV1 {
    /// K1/K2: the one table from a call's result kind to its published call result. Classes that
    /// need more than a kind to publish (a borrowed or mixed result) answer `None`.
    pub(crate) const fn invoke_result(
        self,
    ) -> Option<crate::mir::instruction::InvokeCallResultKind> {
        use crate::mir::instruction::InvokeCallResultKind as Kind;
        match self {
            Self::I64 => Some(SourceScalarKind::Integer.invoke_result()),
            Self::Bool => Some(SourceScalarKind::Bool.invoke_result()),
            Self::Text => Some(Kind::OwnedString),
            Self::Handle => Some(Kind::Handle),
            Self::Nullable => Some(Kind::NullableHandle),
            Self::Map => Some(Kind::Map),
            Self::Unit => Some(Kind::Unit),
            Self::Dynamic => Some(Kind::NullableText),
            Self::OwnedDynamic => Some(Kind::OwnedDynamicCarrier),
            Self::BorrowedNullable | Self::MixedObject => None,
        }
    }

    pub(crate) const fn is_carrier(self) -> bool {
        matches!(self, Self::Dynamic | Self::OwnedDynamic)
    }

    /// R15 (K5): the scalar rows of the table. Only I64 and Bool are scalar; every other class
    /// answers `None`, so a Text or Handle result never passes a scalar gate.
    pub(crate) const fn scalar_invoke_result(
        self,
    ) -> Option<crate::mir::instruction::InvokeCallResultKind> {
        match self {
            Self::I64 | Self::Bool => self.invoke_result(),
            _ => None,
        }
    }
}

impl SourceScalarKind {
    pub(crate) const fn invoke_result(self) -> crate::mir::instruction::InvokeCallResultKind {
        use crate::mir::instruction::InvokeCallResultKind as Kind;
        match self {
            Self::Integer => Kind::I64,
            Self::Bool => Kind::Bool,
        }
    }
}

/// The original result source, shared by expression qualification and the
/// existing Call packet. Retention alone grants no executable result or Home.
#[derive(Debug, Clone)]
pub(crate) enum LocalCallResultSourceV1 {
    Scalar(crate::mir::normal_callable_semantic_package::BorrowedScalarResultSourceLoanV1),
    Ordinary(crate::mir::normal_callable_semantic_package::OrdinaryResultSourceLoanV1),
    DynamicInvocation(crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1),
}
impl PartialEq for LocalCallResultSourceV1 {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scalar(a), Self::Scalar(b)) => a == b,
            (Self::Ordinary(a), Self::Ordinary(b)) => a == b,
            (Self::DynamicInvocation(a), Self::DynamicInvocation(b)) => a == b,
            _ => false,
        }
    }
}
impl Eq for LocalCallResultSourceV1 {}
impl LocalCallResultSourceV1 {
    pub(crate) fn call_site(&self) -> &OwnedExprSiteV1 {
        match self {
            Self::Scalar(loan) => loan.source().call_site(),
            Self::Ordinary(loan) => loan.call_site(),
            Self::DynamicInvocation(loan) => {
                // Dynamic target rows carry an exact expression site; the
                // observation's owner is checked when the loan is issued.
                // This accessor is used only by the common source matcher.
                // Keep a stable owned site in the loan for that purpose.
                loan.call_site()
            }
        }
    }
    pub(crate) fn receiver_site(&self) -> &SourceExprSiteV1 {
        match self {
            Self::Scalar(loan) => loan.source().receiver_site(),
            Self::Ordinary(loan) => loan.receiver_site(),
            Self::DynamicInvocation(loan) => loan.target().receiver_site(),
        }
    }
    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        match self {
            Self::Scalar(loan) => loan.source().argument_sites(),
            Self::Ordinary(loan) => loan.argument_sites(),
            Self::DynamicInvocation(loan) => loan.argument_sites(),
        }
    }
    pub(crate) fn result(&self) -> LocalCallResultClassV1 {
        match self {
            Self::Scalar(loan) => match loan.kind() {
                SourceScalarKind::Integer => LocalCallResultClassV1::I64,
                SourceScalarKind::Bool => LocalCallResultClassV1::Bool,
            },
            Self::Ordinary(loan) => loan.result(),
            Self::DynamicInvocation(_) => LocalCallResultClassV1::Dynamic,
        }
    }
}

pub(super) enum SourceScalarDemandV1 {
    Unselected,
    Refused,
    Ready {
        loan: BorrowedScalarResultSourceLoanV1,
        arguments: Box<[LocalCallArgumentV1]>,
    },
}

pub(super) fn demand_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    receiver_acquisition: Option<&super::super::HomePrefixUnavailableV1>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<SourceScalarDemandV1, E> {
    let Some(response) = borrowed_arguments(
        site,
        BorrowedCallActualRequestV1::SourceResultArguments {
            expression: None,
            checked_local_text_inputs: false,
            receiver_acquisition,
        },
    )?
    else {
        return Ok(SourceScalarDemandV1::Unselected);
    };
    let BorrowedCallArgumentsV1::SourceResult { loan, arguments } = response else {
        return Ok(SourceScalarDemandV1::Refused);
    };
    if !result_matches_source_v1(input, site, &loan, &arguments) {
        return Ok(SourceScalarDemandV1::Refused);
    }
    let LocalCallResultSourceV1::Scalar(loan) = loan else {
        return Ok(SourceScalarDemandV1::Refused);
    };
    Ok(SourceScalarDemandV1::Ready { loan, arguments })
}

pub(super) fn observation_v1(
    owner: FunctionOwnerIdV1,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    destination: LocalCallDestinationV1,
    prior_homes: &[LiveHomeV1],
    loan: BorrowedScalarResultSourceLoanV1,
    arguments: Box<[LocalCallArgumentV1]>,
) -> LocalCallObservationV1 {
    result_observation_v1(
        owner,
        statement,
        site,
        destination,
        prior_homes,
        LocalCallResultSourceV1::Scalar(loan),
        arguments,
    )
}

fn result_matches_source_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    loan: &LocalCallResultSourceV1,
    arguments: &[LocalCallArgumentV1],
) -> bool {
    let arity = match loan {
        LocalCallResultSourceV1::Scalar(loan) => loan.source().target().arity(),
        LocalCallResultSourceV1::Ordinary(loan) => {
            if !loan.corroborates_input_v1(input) {
                return false;
            }
            loan.target().arity()
        }
        LocalCallResultSourceV1::DynamicInvocation(loan) => {
            let target = loan.target();
            let envelope = loan.envelope();
            if target.owner() != input.owner()
                || loan.call_site().owner() != input.owner()
                || target.call_site() != loan.call_site().site()
                || target.result_site() != loan.call_site().site()
                || envelope.effect()
                    != crate::mir::dynamic_invocation_contract::DynamicInvocationEffectV1::OpaqueObservable
                || envelope.ordering()
                    != crate::mir::dynamic_invocation_contract::DynamicInvocationOrderingV1::SynchronousNonDetached
                || envelope.outcome()
                    != crate::mir::dynamic_invocation_contract::DynamicInvocationOutcomeV1::NormalSelfContainedDynamicCarrierOrFault
                || envelope.input_home()
                    != crate::mir::dynamic_invocation_contract::DynamicInvocationInputHomeV1::BorrowedNoEscapeForInvocation
            {
                return false;
            }
            target.dispatch().arity()
        }
    };
    input.owner() == site.owner()
        && loan.call_site() == site
        && input
            .function()
            .method_call(site.site())
            .is_some_and(|call| {
                call.owner() == input.owner()
                    && call.receiver_site() == loan.receiver_site()
                    && call.arity() == arity
                    && arguments.len() == arity as usize
                    && call
                        .arguments()
                        .iter()
                        .map(|argument| argument.site())
                        .eq(loan.argument_sites().iter())
            })
        && lexical_local_call::corroborate_received_arguments_v1(input, site, arguments)
}

fn result_observation_v1(
    owner: FunctionOwnerIdV1,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    destination: LocalCallDestinationV1,
    prior_homes: &[LiveHomeV1],
    loan: LocalCallResultSourceV1,
    arguments: Box<[LocalCallArgumentV1]>,
) -> LocalCallObservationV1 {
    LocalCallObservationV1 {
        owner,
        statement: statement.clone(),
        site: site.clone(),
        destination,
        prior_homes: prior_homes.into(),
        entry_ownership: None,
        arguments,
        result: loan.result(),
        result_source: Some(loan),
        unit_source: None,
        borrowed_nullable: None,
        mixed: None,
        field_alias: None,
    }
}

/// Selection keeps a refused original scalar demand distinct from absence.
pub(crate) enum SourceScalarConditionCallV1 {
    Unselected,
    Refused,
    Ready(LocalCallObservationV1),
}

pub(crate) fn issue_source_scalar_condition_call_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    statement: &SourceStmtSiteV1,
    site: &OwnedExprSiteV1,
    prior_homes: &[LiveHomeV1],
    receiver_path: &mut impl FnMut(BindingRefV1) -> Option<super::super::FieldAliasPathV1>,
    borrowed_arguments: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<SourceScalarConditionCallV1, E> {
    if input.function().method_call(site.site()).is_none()
        || input
            .function()
            .with_if_region_for_condition(site.site(), |row| row.site().clone())
            .ok()
            .as_ref()
            != Some(statement)
    {
        return Ok(SourceScalarConditionCallV1::Unselected);
    }
    let (loan, arguments) = match demand_v1(input, site, None, borrowed_arguments)? {
        SourceScalarDemandV1::Unselected => return Ok(SourceScalarConditionCallV1::Unselected),
        SourceScalarDemandV1::Refused => return Ok(SourceScalarConditionCallV1::Refused),
        SourceScalarDemandV1::Ready { loan, arguments }
            if loan.kind() == SourceScalarKind::Bool =>
        {
            (loan, arguments)
        }
        SourceScalarDemandV1::Ready { .. } => return Ok(SourceScalarConditionCallV1::Refused),
    };
    let field_alias = loan
        .source()
        .receiver_binding()
        .ok()
        .and_then(receiver_path);
    let mut observation = observation_v1(
        input.owner(),
        statement,
        site,
        LocalCallDestinationV1::ExpressionValue,
        prior_homes,
        loan,
        arguments,
    );
    observation.field_alias = field_alias;
    Ok(SourceScalarConditionCallV1::Ready(observation))
}

/// Borrow the exact resolved condition root and its original method call.
fn condition_call_source_v1<'a>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &'a crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    site: &OwnedExprSiteV1,
) -> Option<(&'a SourceStmtSiteV1, &'a SourceExprSiteV1)> {
    use crate::mir::resolved_value_profile::expression_plan::{
        ExpressionNodeSourceV1 as Node, ExpressionPlanRootV1 as Root,
    };
    let (statement, condition) = match source.root() {
        Root::IfCondition { statement, condition, bundle } => {
            let exact = input.function().with_if_region_for_condition(condition, |row|
                row.site() == statement && row.bundle() == *bundle
            ).ok()?;
            if !exact { return None; }
            (statement, condition)
        }
        Root::LoopCondition { statement, condition, bundle, frame } => {
            let ledger = input.forest().callable_source_ledger(input.owner()).ok()?;
            let membership = ledger.resolved_loop_source(statement).ok()?;
            if input.function().loop_region_bundle(statement).ok() != Some(bundle)
                || !membership.source().matches_identity(
                    input.function().function_origin(), input.function().source_kind(), statement)
                || membership.scope_region() != bundle.loop_pair()
                || !membership.frame().matches(frame)
            {
                return None;
            }
            (statement, condition)
        }
        _ => return None,
    };
    (source.owner() == input.owner()
        && site.owner() == source.owner()
        && source.nodes().first().is_some_and(|root| root.site() == condition)
        && source.nodes().iter().any(|node|
            node.site() == site.site() && matches!(node.source(), Node::MethodCall)))
        .then_some((statement, condition))
}

/// A whole original condition borrows both primitive scalar result kinds
/// from the same canonical demand. Print and direct-Bool entry policies stay exact.
pub(crate) fn issue_source_scalar_frame_call_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    site: &OwnedExprSiteV1,
    prior_homes: &[LiveHomeV1],
    receiver_path: &mut impl FnMut(BindingRefV1) -> Option<super::super::FieldAliasPathV1>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<LocalCallObservationV1>, E> {
    let Some((statement, _)) = condition_call_source_v1(input, source, site) else {
        return Ok(None);
    };
    let SourceScalarDemandV1::Ready { loan, arguments } = demand_v1(input, site, None, actuals)? else {
        return Ok(None);
    };
    let field_alias = loan
        .source()
        .receiver_binding()
        .ok()
        .and_then(receiver_path);
    let mut observation = observation_v1(
        input.owner(),
        statement,
        site,
        LocalCallDestinationV1::ExpressionValue,
        prior_homes,
        loan,
        arguments,
    );
    observation.field_alias = field_alias;
    crate::mir::resolved_semantics::home_new_prefix::attach_expression_entry_facts_v1(
        input,
        &mut observation,
        actuals,
    )?;
    Ok(Some(observation))
}

/// Borrow an original static Bool result, or a qualified exact-i64 result at an
/// argument-frame position, into the same whole-condition expression frame. The static result and its original arguments remain owned by the
/// sealed source-result loan; this creates no alternate Bool inference path.
pub(crate) fn issue_source_static_scalar_frame_call_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    site: &OwnedExprSiteV1,
    prior_homes: &[LiveHomeV1],
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<LocalCallObservationV1>, E> {
    let Some((statement, condition)) = condition_call_source_v1(input, source, site) else {
        return Ok(None);
    };
    let Some(BorrowedCallArgumentsV1::SourceResult { loan, arguments }) = port(
        site,
        BorrowedCallActualRequestV1::SourceResultArguments {
            expression: Some(source),
            checked_local_text_inputs: false,
            receiver_acquisition: None,
        },
    )?
    else {
        return Ok(None);
    };
    // Bool occupies the whole condition. An I64 operand borrows the original
    // resolved static result, whether the declaration was explicitly qualified
    // or selected by CurrentOwner.
    let admitted = matches!(&loan, LocalCallResultSourceV1::Ordinary(result) if match result.result() {
        LocalCallResultClassV1::Bool => result.static_source().is_some() && site.site() == condition,
        LocalCallResultClassV1::I64 => result.static_source().is_some_and(|original|
            original.source_scalar_result_v1() == Some(LocalCallResultClassV1::I64))
            && crate::mir::resolved_value_profile::expression_position::CallExecutorV1::at(site.site()).is_argument_frame(),
        _ => false,
    });
    if !admitted
        || !result_matches_source_v1(input, site, &loan, &arguments)
        || !super::lexical_local_call::corroborate_received_arguments_v1(input, site, &arguments)
    {
        return Ok(None);
    }
    let mut observation = result_observation_v1(
        input.owner(),
        statement,
        site,
        LocalCallDestinationV1::ExpressionValue,
        prior_homes,
        loan,
        arguments,
    );
    crate::mir::resolved_semantics::home_new_prefix::attach_expression_entry_facts_v1(
        input,
        &mut observation,
        port,
    )?;
    Ok(Some(observation))
}

/// One mutable callback lends either the original Core receipt or the existing
/// ordinary Call proof. A refused selected request never enters another writer.
pub(crate) fn issue_source_expression_call_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &std::rc::Rc<
        crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    >,
    site: &OwnedExprSiteV1,
    prior_homes: &[LiveHomeV1],
    local_core: Option<crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    receiver_path: &mut impl FnMut(BindingRefV1) -> Option<super::super::FieldAliasPathV1>,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<crate::mir::resolved_semantics::home_new_prefix::ExpressionCallSourceV1>, E> {
    use crate::mir::resolved_semantics::home_new_prefix::ExpressionCallSourceV1 as Call;
    if let Some(core) = local_core {
        return Ok(Some(Call::Core(core)));
    }
    match port(
        site,
        BorrowedCallActualRequestV1::ExpressionCoreSource {
            input,
            plan: source,
        },
    )? {
        Some(BorrowedCallArgumentsV1::ExpressionCoreSource(core)) => {
            return Ok(Some(Call::Core(core)))
        }
        Some(_) => return Ok(None),
        None => {}
    }
    match port(
        site,
        BorrowedCallActualRequestV1::DynamicInvocationSource {
            input,
            plan: source,
        },
    )? {
        Some(BorrowedCallArgumentsV1::DynamicInvocationSource { loan, arguments }) => {
            if !result_matches_source_v1(
                input,
                site,
                &LocalCallResultSourceV1::DynamicInvocation(loan.clone()),
                &arguments,
            ) {
                return expression_call_declined(site, 1);
            }
            let mut observation = result_observation_v1(
                input.owner(),
                source.root().statement(),
                site,
                LocalCallDestinationV1::ExpressionValue,
                prior_homes,
                LocalCallResultSourceV1::DynamicInvocation(loan),
                arguments,
            );
            crate::mir::resolved_semantics::home_new_prefix::attach_expression_entry_facts_v1(
                input,
                &mut observation,
                port,
            )?;
            // Target identity is earlier than argument qualification. An
            // enclosing expression can borrow a result once all inputs have
            // their original kind-preserving evaluations.
            if !observation.entry_ownership_v1().is_some_and(|entry| {
                entry.arguments.len() == observation.arguments().len()
                    && entry.arguments.iter().all(|frame| frame.source_loan().preserves_original_kind())
            }) {
                return expression_call_declined(site, 4);
            }
            return Ok(Some(Call::Ordinary(observation)));
        }
        Some(_) => return Ok(None),
        None => {}
    }
    let Some(BorrowedCallArgumentsV1::SourceResult { loan, arguments }) = port(
        site,
        BorrowedCallActualRequestV1::SourceResultArguments {
            expression: Some(source),
            checked_local_text_inputs: false,
            receiver_acquisition: None,
        },
    )?
    else {
        return expression_call_declined(site, 2);
    };
    if !result_matches_source_v1(input, site, &loan, &arguments) {
        return expression_call_declined(site, 3);
    }
    let plain_assignment = matches!(source.root(),
        crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { assignment }
            if assignment.form() == crate::mir::resolved_semantics::ResolvedAssignmentFormV1::Plain);
    let field_alias = match &loan {
        LocalCallResultSourceV1::Scalar(loan) if loan.kind() == SourceScalarKind::Integer =>
            loan.source().receiver_binding().ok().and_then(receiver_path),
        LocalCallResultSourceV1::Ordinary(loan) if loan.static_source().is_some()
            && loan.result() == LocalCallResultClassV1::I64
            && (loan.has_ordinary_static_input_v1()
                || loan.static_source().is_some_and(|original| original.is_scalar_return_source_v1(source))
                || crate::mir::resolved_value_profile::expression_position::CallExecutorV1::at(site.site()).is_argument_frame()) => None,
        LocalCallResultSourceV1::Ordinary(loan) if loan.static_source().is_some() && loan.result() == LocalCallResultClassV1::Text && (plain_assignment || matches!(source.root(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { .. }
                | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::LocalInitializer { .. }
                | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                    role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::PrintValue
                        | crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue, .. })) => None,
        LocalCallResultSourceV1::Ordinary(loan) if loan.result() == LocalCallResultClassV1::Text
            && loan.instance_source().is_some() && (plain_assignment || matches!(source.root(),
                crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument { .. }
                | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::LocalInitializer { .. }
                | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                    role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::PrintValue
                        | crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue
                        | crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::DiscardValue, .. })) => None,
        LocalCallResultSourceV1::DynamicInvocation(_) => None,
        // The enclosing expression verifies the carrier's one acquisition and End.
        LocalCallResultSourceV1::Ordinary(loan) if loan.result().is_carrier() => None,
        _ => return expression_call_declined(site, 90),
    };
    let mut observation = result_observation_v1(
        input.owner(),
        source.root().statement(),
        site,
        LocalCallDestinationV1::ExpressionValue,
        prior_homes,
        loan,
        arguments,
    );
    observation.field_alias = field_alias;
    crate::mir::resolved_semantics::home_new_prefix::attach_expression_entry_facts_v1(
        input,
        &mut observation,
        port,
    )?;
    Ok(Some(Call::Ordinary(observation)))
}

/// Default-off: which gate refused this expression call source.
fn expression_call_declined<T, E>(site: &OwnedExprSiteV1, gate: u32) -> Result<Option<T>, E> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[expression-call] {site:?} declined gate={gate}");
    }
    Ok(None)
}

impl LocalCallObservationV1 {
    /// Dispatch comes from the original source variant, independently of the
    /// result's opaque carrier transport and lifetime obligation.
    pub(crate) fn dynamic_invocation_source_v1(
        &self,
    ) -> Option<&crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1> {
        match self.result_source() {
            Some(LocalCallResultSourceV1::DynamicInvocation(loan)) => Some(loan),
            _ => None,
        }
    }
}

/// Borrow the first exact CurrentOwner I64 result that selects the checked
/// comparison owner. The expression walk still verifies every operand.
pub(crate) fn select_static_comparison_operand_v1<E>(
    input: ResolvedFunctionLoweringInputV1<'_>,
    source: &std::rc::Rc<crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1>,
    homes: &[LiveHomeV1],
    path_calls: &std::collections::BTreeSet<OwnedExprSiteV1>,
    actuals: &mut impl FnMut(
        &OwnedExprSiteV1,
        BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<BorrowedCallArgumentsV1>, E>,
) -> Result<Option<LocalCallObservationV1>, E> {
    use crate::mir::resolved_semantics::home_new_prefix::scalar_expression::is_comparison_operator_v1;
    use crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1;
    let Some(comparison) = source
        .nodes()
        .first()
        .and_then(|node| node.binary())
        .filter(|binary| is_comparison_operator_v1(binary.operator()))
    else {
        return Ok(None);
    };
    for operand in [comparison.lhs(), comparison.rhs()] {
        let site = OwnedExprSiteV1::new(input.owner(), operand.clone());
        if path_calls.contains(&site)
            || !input
                .function()
                .method_call(operand)
                .is_some_and(|call| call.receiver() == ResolvedMethodCallReceiverSourceV1::CurrentOwner)
        {
            continue;
        }
        if let Some(call) =
            issue_source_static_scalar_frame_call_v1(input, source, &site, homes, actuals)?
                .filter(|call| call.result() == LocalCallResultClassV1::I64)
        {
            return Ok(Some(call));
        }
    }
    Ok(None)
}
