use serde_json::json;
use std::io::Write;

mod a_prime_i64_capability;
mod agg_local;
mod array_metadata;
mod array_write;
mod canonical_transport;
pub(crate) mod control_edge_args;
mod core_metadata;
mod decls;
mod dynamic_v2_aot_admission;
mod emitters;
mod exact_numeric;
mod fastmem_metadata;
mod helpers;
mod io;
mod local_contracts;
mod metadata;
mod metadata_seed;
mod order;
#[cfg(test)]
mod ownership_ssa;
mod parameter_contracts;
mod placement_effect;
mod plan_metadata;
mod plans;
mod proof_envelope;
mod record_contracts;
mod return_contracts;
mod root;
mod route_json;
mod route_metadata;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::emitted_fixture_op;
mod typed_array_contracts;
mod weak_field_contracts;

#[cfg(test)]
use decls::{
    collect_array_record_autouse_eligibility_plan_values,
    collect_array_record_materialization_boundary_plan_values,
    collect_array_record_packed_autouse_pilot_plan_values,
    collect_array_record_storage_plan_values,
    collect_hako_alloc_aligned_small_packed_store_pilot_plan_values,
    collect_hako_alloc_huge_page_packed_store_pilot_plan_values,
    collect_record_layout_plan_values,
    collect_sorted_enum_decl_values, collect_sorted_record_decl_values,
    collect_sorted_user_box_decl_values, collect_source_packed_array_autouse_pilot_plan_values,
    collect_static_data_plan_values, collect_typed_object_plan_values,
};
#[cfg(test)]
pub(crate) use io::emit_mir_json_string_for_unpublished_candidate;
pub(crate) use io::emit_published_view_body;
pub(crate) use io::emit_mir_json_string_with_profile;
pub(crate) use root::JsonEgressProfile;
pub(crate) use io::{emit_canonical_v1_value_for_reference, emit_mir_json_for_published_view};
pub use io::{
    emit_mir_json_for_harness, emit_mir_json_for_harness_bin,
    emit_mir_json_for_selected_dynamic_candidate, emit_mir_json_string_for_harness_bin,
};
#[cfg(test)]
use order::ordered_harness_functions;
use root::build_mir_json_root;
