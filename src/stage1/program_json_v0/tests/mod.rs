use super::{
    emit_program_json_v0_for_current_stage1_build_box_mode,
    emit_program_json_v0_for_stage1_bridge_emit_program_json,
    emit_program_json_v0_for_stage1_build_box, emit_program_json_v0_for_strict_authority_source,
    routing, source_to_program_json_v0_relaxed, source_to_program_json_v0_strict,
    strict_authority_program_json_v0_source_rejection, STAGE1_PROGRAM_JSON_V0_FREEZE_TAG,
};
use std::collections::BTreeSet;
use crate::test_support::ScopedTestConfig;

fn with_features<R>(features: Option<&str>, f: impl FnOnce() -> R) -> R {
    let _guard = ScopedTestConfig::apply(&[("NYASH_FEATURES", features)]);
    f()
}

mod basics_and_enums;
mod classification_contract;
mod records_and_metadata;
mod routing_and_emission;
mod stage1_sources;
mod typed_arrays_and_generic_arity;
