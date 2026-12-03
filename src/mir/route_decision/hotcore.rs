//! HotCore direct-exact route decision planning.

use super::RouteDecision;
use crate::mir::MirModule;

pub fn refresh_module_hotcore_route_decisions(module: &mut MirModule) {
    for function in module.functions.values_mut() {
        function
            .metadata
            .route_decisions
            .retain(|decision| decision.source_plan_kind != "DirectExactHotCoreCallPlan");
        function.metadata.route_decisions.extend(
            function
                .metadata
                .direct_exact_hotcore_call_plans
                .iter()
                .map(RouteDecision::from_direct_exact_hotcore_call_plan),
        );
    }
}
