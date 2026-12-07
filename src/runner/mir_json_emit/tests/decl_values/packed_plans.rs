use super::super::super::collect_static_data_plan_values;
use crate::mir::function::StaticDataPlan;
use crate::mir::MirModule;
use serde_json::json;

#[test]
fn collect_static_data_plan_values_preserves_backend_row_truth() {
    let mut module = MirModule::new("test".to_string());
    module.metadata.static_data_plans.push(StaticDataPlan {
        source_name: "SIZE_CLASS".to_string(),
        symbol: ".hako.static.SIZE_CLASS".to_string(),
        element: "u16".to_string(),
        align: 2,
        linkage: "private".to_string(),
        unnamed_addr: true,
        values: vec![8, 16, 24, 32],
    });

    let plans = collect_static_data_plan_values(&module);

    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0]["source_name"], "SIZE_CLASS");
    assert_eq!(plans[0]["symbol"], ".hako.static.SIZE_CLASS");
    assert_eq!(plans[0]["element"], "u16");
    assert_eq!(plans[0]["align"], 2);
    assert_eq!(plans[0]["linkage"], "private");
    assert_eq!(plans[0]["unnamed_addr"], true);
    assert_eq!(plans[0]["values"], json!([8, 16, 24, 32]));
}
