use super::PreparedLocatedRawLoopChildEntryV1;
use crate::mir::builder::control_flow::plan::LoopFactsPolicyFrameV1;
use crate::mir::builder::normal_callable_loop_source_route::CallableLoopSourceTargetProbeV1;
use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use crate::mir::builder::MirBuilder;
use crate::mir::ValueId;
use std::cell::RefCell;
use std::rc::Rc;

impl<'source> PreparedLocatedRawLoopChildEntryV1<'source> {
    pub(in crate::mir::builder) fn lower_with_invocation_port_v2(
        self, builder: &mut MirBuilder, function_name: &str,
        policy: LoopFactsPolicyFrameV1,
        invocation: &mut crate::mir::builder::recursive_child_lowering::RawInvocationChildPortV1<'_, '_>,
        source_target_probe: CallableLoopSourceTargetProbeV1,
    ) -> Result<Option<ValueId>, String> {
        let ledger = invocation.source_ledger.callable().cloned()
            .ok_or("[freeze:contract][raw-loop-child-entry/callable-ledger-missing]")?;
        let input = invocation.source_input.ok_or("[freeze:contract][raw-loop-child-entry/source-input-missing]")?;
        self.lower_with_callable_source_v2(builder, function_name, policy,
            Some(invocation), Some(&ledger), Some(input), source_target_probe)
    }
}

/// The existing semantic ledger owns the affine checked loop source transport.
pub(super) fn take_preissued_source_plan_v1(
    ledger: Option<&Rc<RefCell<CallableSemanticLoweringState>>>,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    site: Option<&crate::mir::resolved_semantics::SourceNodeSiteV1>,
) -> Result<Option<crate::mir::builder::PreissuedCallableLoopSourcePlanV1>, String> {
    match (ledger, site) {
        (Some(ledger), Some(site)) => match ledger.borrow().ordinary_new_claim_ledger() {
            Some(claims) => claims.take_preissued_loop_source_handoff_v2(owner,
                &crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(site.clone())),
            None => Ok(None),
        },
        _ => Ok(None),
    }
}

/// Why the current owner's walk left this loop without a checked route.
pub(super) fn loop_refusal_cause_v1(
    ledger: Option<&Rc<RefCell<CallableSemanticLoweringState>>>,
    site: Option<&crate::mir::resolved_semantics::SourceNodeSiteV1>,
) -> String {
    let (Some(ledger), Some(site)) = (ledger, site) else { return "no-source-ledger".to_owned() };
    let state = ledger.borrow();
    match state.ordinary_new_claim_ledger() {
        Some(claims) => claims.loop_refusal_cause_v1(state.owner(),
            &crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(site.clone())),
        None => "no-claim-ledger".to_owned(),
    }
}

/// Respect a prior positive canonical selection before unrelated legacy probes.
/// The paired handoff is still consumed exactly once by the existing issuer.
pub(super) fn has_checked_source_selection_v2(
    ledger: Option<&Rc<RefCell<CallableSemanticLoweringState>>>,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    site: Option<&crate::mir::resolved_semantics::SourceNodeSiteV1>,
) -> Result<bool, String> {
    let (Some(ledger), Some(site)) = (ledger, site) else { return Ok(false) };
    let state = ledger.borrow();
    let selected = match state.ordinary_new_claim_ledger() {
        Some(claims) => claims.retained_source_loop_product_v2(owner,
            &crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(site.clone()))?.is_some(),
        None => false,
    };
    if selected && state.owner() != owner { return Err("[freeze:contract][callable-loop/selected-source-owner]".into()); }
    Ok(selected)
}
