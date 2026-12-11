use super::*;
fn inline_record_test_array() -> ArrayBox {
    ArrayInlineRecordProbe::build(
        7,
        vec![
            ArrayInlineRecordColumn::i64(vec![10, 20]),
            ArrayInlineRecordColumn::bool_values(vec![true, false]),
            ArrayInlineRecordColumn::f64(vec![1.5, 2.5]),
        ],
    )
    .expect("record columns must have equal row counts")
}

mod clone_identity;
mod combined_region;
mod inline_record;
mod invoke_surface;
mod lane_store;
mod lane_update;
mod state_identity;

mod primitive_result;
