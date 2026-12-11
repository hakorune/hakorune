/*!
 * Planner-owned route decisions.
 *
 * RouteDecisionV0 is a report-only outcome view: planners may prefer fast
 * routes, but MIRBuilder must only preserve origins/spans/types and lowering
 * must consume the selected route instead of re-deciding policy.
 */

mod typed_object;

pub use typed_object::refresh_module_typed_object_exact_slot_route_decisions;

use crate::mir::direct_array_access_plan::{DirectArrayAccessOp, DirectArrayAccessPlan};
use crate::mir::{BasicBlockId, MirFunction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDecision {
    pub site_id: String,
    pub block: BasicBlockId,
    pub instruction_index: usize,
    pub semantic_op: &'static str,
    pub access_kind: &'static str,
    pub preferred_route: &'static str,
    pub selected_route: &'static str,
    pub fallback_route: &'static str,
    pub fallback_policy: &'static str,
    pub proof_ids: Vec<&'static str>,
    pub miss_reason: Option<&'static str>,
    pub source_plan_kind: &'static str,
    pub selected_lowering_form: Option<&'static str>,
    pub selected_bridge_symbol: Option<&'static str>,
    pub selected_slot: Option<u32>,
    pub selected_storage: Option<&'static str>,
    pub receiver_box_name: Option<String>,
    pub field_id: Option<String>,
}

impl RouteDecision {
    pub(super) fn from_direct_array_access_plan(plan: &DirectArrayAccessPlan) -> Self {
        let (semantic_op, access_kind, fallback_route) = match plan.op() {
            DirectArrayAccessOp::Load => (
                "ArrayGet",
                "direct_array_i64_load",
                "generic_array_get_helper",
            ),
            DirectArrayAccessOp::Store => (
                "ArraySet",
                "direct_array_i64_store",
                "generic_array_set_helper",
            ),
        };
        Self {
            site_id: format!("b{}.i{}", plan.block().as_u32(), plan.instruction_index()),
            block: plan.block(),
            instruction_index: plan.instruction_index(),
            semantic_op,
            access_kind,
            preferred_route: plan.route(),
            selected_route: plan.route(),
            fallback_route,
            fallback_policy: "opportunistic",
            proof_ids: plan.proof_ids().to_vec(),
            miss_reason: None,
            source_plan_kind: "DirectArrayAccessPlan",
            selected_lowering_form: None,
            selected_bridge_symbol: None,
            selected_slot: None,
            selected_storage: None,
            receiver_box_name: None,
            field_id: None,
        }
    }

}

pub fn refresh_function_route_decisions(function: &mut MirFunction) {
    let mut decisions = function
        .metadata
        .direct_array_access_plans
        .iter()
        .map(RouteDecision::from_direct_array_access_plan)
        .collect::<Vec<_>>();

    decisions.sort_by_key(|decision| {
        (
            decision.block.as_u32(),
            decision.instruction_index,
            decision.source_plan_kind,
            decision.semantic_op,
            decision.access_kind,
        )
    });
    function.metadata.route_decisions = decisions;
}

#[cfg(test)]
mod tests;
