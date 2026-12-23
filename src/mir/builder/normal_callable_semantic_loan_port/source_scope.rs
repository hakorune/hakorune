use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::{
    OrdinaryNewClaimLedgerV1,
};
use crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1;
use crate::mir::MirBuilder;
use crate::parser::CallableMethodSourceObservationV1;

use super::super::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use super::super::raw_invocation_source_transport::{
    RawInvocationRootLineageV1, RawInvocationSourceTransportV1, RawSourceTransportPortV1,
};
use super::super::recursive_child_lowering::RawInvocationChildPortV1;
use super::SelectedCallableLoweringInputRefV1;
use crate::mir::normal_callable_semantic_package::SelectedSourceCoreMethodCallV1;

pub(super) fn with_selected_source_scope<'port, 'collector, R>(
    inner: &mut RawInvocationChildPortV1<'port, 'collector>,
    lineage: RawInvocationRootLineageV1,
    input: SelectedCallableLoweringInputRefV1<'_>,
    core_method_calls: BTreeMap<
        crate::mir::resolved_semantics::SourceExprSiteV1,
        SelectedSourceCoreMethodCallV1,
    >,
    named_array_emissions: Rc<
        crate::mir::normal_callable_semantic_package::NamedArrayEmissionCollectorV1,
    >,
    ordinary_new_claim_ledger: Rc<OrdinaryNewClaimLedgerV1>,
    owned_array_source: Option<
        crate::mir::normal_callable_semantic_package::OwnedArrayLifecycleSourceLoanV1<'_>,
    >,
    execute: impl FnOnce(
        &mut RawInvocationChildPortV1<'_, 'collector>,
        RawInvocationSourceTransportV1<()>,
    ) -> Result<R, String>,
) -> Result<R, String> {
    for row in core_method_calls.values() {
        row.require_selected(input.selected_key(), input.source().owner())?;
    }
    let dynamic_source = match input.semantic() {
        crate::mir::normal_callable_semantic_package::SelectedCallableSemanticRefV1::Dynamic {
            source,
            ..
        } => Some(Rc::clone(source)),
        crate::mir::normal_callable_semantic_package::SelectedCallableSemanticRefV1::Ordinary => {
            None
        }
    };
    let borrowed_entry =
        ordinary_new_claim_ledger.stage_borrowed_ordinary_entry_structure_v1(&input);
    let owner = input.source().owner();
    use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
    use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
    let exact_usize = input
        .parameter_contracts()
        .filter_map(|(ordinal, binding, kind)| {
            (kind
                == CallableParameterContractKindV1::ExactTrivial(ExactTrivialParameterAbiV1::USIZE))
            .then_some((ordinal, binding))
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    with_callable_source_scope(
        inner,
        lineage,
        input.source(),
        dynamic_source,
        core_method_calls,
        input.method_source_observation().cloned(),
        Some(named_array_emissions),
        ordinary_new_claim_ledger,
        owned_array_source,
        move |inner, transport| {
            {
                let state = inner.source_ledger.callable().ok_or_else(|| {
                    "[freeze:contract][borrowed-entry/callable-state-missing]".to_owned()
                })?;
                state
                    .borrow_mut()
                    .stage_borrowed_entry_formals(owner, borrowed_entry)?;
                state
                    .borrow_mut()
                    .stage_exact_usize_entry_formals(owner, exact_usize)?;
            }
            execute(inner, transport)
        },
    )
}

pub(super) fn with_callable_source_scope<'port, 'collector, 'source, R>(
    inner: &mut RawInvocationChildPortV1<'port, 'collector>,
    lineage: RawInvocationRootLineageV1,
    input: ResolvedOwnerLoweringInputV1<'source>,
    dynamic_source: Option<Rc<crate::mir::builder::VerifiedSourceBackedDynamicCallableV1>>,
    core_method_calls: BTreeMap<
        crate::mir::resolved_semantics::SourceExprSiteV1,
        SelectedSourceCoreMethodCallV1,
    >,
    observation: Option<CallableMethodSourceObservationV1>,
    named_array_emissions: Option<
        Rc<crate::mir::normal_callable_semantic_package::NamedArrayEmissionCollectorV1>,
    >,
    ordinary_new_claim_ledger: Rc<OrdinaryNewClaimLedgerV1>,
    owned_array_source: Option<
        crate::mir::normal_callable_semantic_package::OwnedArrayLifecycleSourceLoanV1<'_>,
    >,
    execute: impl FnOnce(
        &mut RawInvocationChildPortV1<'_, 'collector>,
        RawInvocationSourceTransportV1<()>,
    ) -> Result<R, String>,
) -> Result<R, String> {
    let source_scope_ledger = Rc::clone(&ordinary_new_claim_ledger);
    let _source_scope = source_scope_ledger.branch_source_scope_v1(input.owner());
    let transport = RawInvocationSourceTransportV1::root((), lineage);
    let mut state = CallableSemanticLoweringState::from_exact_source_with_dynamic_source_and_core_methods(
        input,
        dynamic_source,
        core_method_calls,
    )?;
    state.lend_ordinary_new_claim_ledger(Rc::clone(&ordinary_new_claim_ledger));
    let state = Rc::new(RefCell::new(state));
    let mut scoped_inner = inner.reborrow();
    scoped_inner.source_ledger =
        crate::mir::builder::recursive_child_lowering::SourceLedgerV1::Callable(state.clone());
    scoped_inner.source_input = Some(input);
    super::super::raw_invocation_source_transport::refuse_comparison_domain_v1(
        input,
        &ordinary_new_claim_ledger,
    )?;
    if let Some(source) = owned_array_source {
        source.require_same_ledger_v1(&ordinary_new_claim_ledger)?;
    }
    scoped_inner.owned_array_source = owned_array_source;
    scoped_inner.ordinary_new_claim_ledger = Some(Rc::clone(&ordinary_new_claim_ledger));
    let result = scoped_inner
        .with_callable_method_source_observation(observation, |inner| execute(inner, transport));
    drop(scoped_inner);
    match result {
        Ok(value) => {
            let mut rows = Rc::try_unwrap(state)
                .map_err(|_| "[freeze:contract][mir/callable-semantic/ledger-loan]".to_owned())?
                .into_inner()
                .finish_with_named_arrays()?;
            rows.extend(ordinary_new_claim_ledger.capture_owned_array_holders_v1(input.owner())?);
            rows.extend(ordinary_new_claim_ledger.capture_field_text_appends_v1(input.owner())?);
            match named_array_emissions {
                Some(collector) => collector.hand_back(rows)?,
                None if rows.is_empty() => {}
                None => return Err("[freeze:contract][named-array/collector-missing]".into()),
            }
            Ok(value)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "exact_usize_entry_scope_tests.rs"]
mod exact_usize_tests;
#[cfg(test)]
#[path = "borrowed_entry_scope_tests.rs"]
mod tests;

impl RawInvocationChildPortV1<'_, '_> {
    /// Lend the Script root's own state for the whole program lowering.
    pub(in crate::mir::builder) fn with_covered_script_root_v1<R>(
        &mut self,
        builder: &mut MirBuilder,
        input: ResolvedOwnerLoweringInputV1<'_>,
        completion: Rc<VerifiedFunctionCompletionV1>,
        ledger: Rc<OrdinaryNewClaimLedgerV1>,
        array_loans: Option<(
            crate::mir::normal_callable_semantic_package::OwnedArrayLifecycleSourceLoanV1<'_>,
            Rc<crate::mir::normal_callable_semantic_package::NamedArrayEmissionCollectorV1>,
        )>,
        execute: impl FnOnce(&mut MirBuilder, &mut RawInvocationChildPortV1<'_, '_>) -> Result<R, String>,
    ) -> Result<R, String> {
        ledger.register_new_root(input.owner(), Some(completion))?;
        let (owned_array_source, named_array_emissions) = array_loans.unzip();
        with_callable_source_scope(
            self,
            RawInvocationRootLineageV1::CoveredScriptRoot,
            input,
            None,
            BTreeMap::new(),
            None,
            named_array_emissions,
            ledger,
            owned_array_source,
            |inner, _| {
                inner.with_source_transport_v1(
                    RawInvocationSourceTransportV1::covered_script_root(()),
                    |inner, ()| execute(builder, inner),
                )
            },
        )
    }
}
