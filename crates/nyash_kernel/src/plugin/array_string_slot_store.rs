use super::super::handle_cache::valid_handle_idx;
use super::super::handle_cache::{cache_probe_kind, CacheProbeKind as HandleCacheProbeKind};
use super::super::value_codec::{
    int_arg_to_box, with_array_store_str_source, ArrayStoreStrSource, KernelTextSlot,
    StringHandleSourceKind, StringLikeProof,
};
use super::super::value_lane::{
    array_text_cell_store_lane_plan, array_text_degrade_generic_lane_plan, ValueLaneAction,
    ValueLanePlan,
};
use super::array_string_slot_helpers::{
    array_text_owned_cell_demand, record_store_array_str_plan, StoreArrayStrPlanAction,
    StoreArrayStrPlanSlotKind, StoreArrayStrPlanSourceKind,
};
use crate::observe::{self, CacheProbeKind as ObserveCacheProbeKind};
use hakorune_runtime::runtime::host_handles as handles;

#[inline(always)]
fn store_array_str_plan_source_kind(
    source_kind: StringHandleSourceKind,
) -> StoreArrayStrPlanSourceKind {
    match source_kind {
        StringHandleSourceKind::StringLike => StoreArrayStrPlanSourceKind::StringLike,
        StringHandleSourceKind::OtherObject => StoreArrayStrPlanSourceKind::OtherObject,
        StringHandleSourceKind::Missing => StoreArrayStrPlanSourceKind::Missing,
    }
}

#[inline(always)]
fn store_array_str_plan_action(lane_action: ValueLaneAction) -> StoreArrayStrPlanAction {
    if matches!(lane_action, ValueLaneAction::TextCellResidence) {
        StoreArrayStrPlanAction::StoreFromSource
    } else {
        StoreArrayStrPlanAction::NeedStableObject
    }
}

#[inline(always)]
fn select_store_array_str_lane_plan(source_kind: StringHandleSourceKind) -> ValueLanePlan {
    if matches!(source_kind, StringHandleSourceKind::StringLike) {
        array_text_cell_store_lane_plan()
    } else {
        array_text_degrade_generic_lane_plan()
    }
}

#[inline(always)]
fn record_store_array_str_source_shape(source: &ArrayStoreStrSource) {
    if !observe::enabled() {
        return;
    }
    match source {
        ArrayStoreStrSource::StringLike(source_text) => match source_text.proof() {
            StringLikeProof::StringBox => observe::record_store_array_str_source_string_box(),
            StringLikeProof::StringView => observe::record_store_array_str_source_string_view(),
        },
        ArrayStoreStrSource::OtherObject => {}
        ArrayStoreStrSource::Missing => observe::record_store_array_str_source_missing(),
    }
}

#[inline(always)]
fn record_store_array_str_contract(
    idx: usize,
    len: usize,
    value_h: i64,
    source_kind: StringHandleSourceKind,
    lane_action: ValueLaneAction,
    source: &ArrayStoreStrSource,
) {
    if observe::enabled() {
        if idx < len {
            observe::record_store_array_str_existing_slot();
        } else {
            observe::record_store_array_str_append_slot();
        }
        if matches!(
            source_kind,
            StringHandleSourceKind::StringLike | StringHandleSourceKind::OtherObject
        ) {
            observe::record_store_array_str_reason_source_kind_via_object();
        }
    }
    record_store_array_str_source_shape(source);
    record_store_array_str_plan(
        store_array_str_plan_source_kind(source_kind),
        StoreArrayStrPlanSlotKind::Other,
        store_array_str_plan_action(lane_action),
    );
    if matches!(source_kind, StringHandleSourceKind::StringLike) {
        observe::record_store_array_str_source_store();
        if observe::len_route_matches_latest_fresh_handle(value_h) {
            observe::record_store_array_str_latest_fresh_source_store();
        }
    } else {
        observe::record_store_array_str_non_string_source();
    }
}

#[cfg_attr(feature = "perf-observe", inline(never))]
#[cfg_attr(not(feature = "perf-observe"), inline(always))]
fn execute_store_array_str_contract_on_session(
    session: super::super::array_handle_cache::ArrayTextSession<'_>,
    idx: i64,
    value_h: i64,
    source_kind: StringHandleSourceKind,
    lane_action: ValueLaneAction,
    source: ArrayStoreStrSource,
) -> i64 {
    let idx_usize = idx as usize;
    let len = session.len();
    if idx_usize > len {
        return 0;
    }
    record_store_array_str_contract(idx_usize, len, value_h, source_kind, lane_action, &source);
    match lane_action {
        ValueLaneAction::TextCellResidence => {
            let Some(value) = (match source {
                ArrayStoreStrSource::StringLike(source_text) => Some(
                    source_text
                        .with_text(|text| text.as_str().to_owned())
                        .expect("string-like array store source should materialize"),
                ),
                ArrayStoreStrSource::OtherObject | ArrayStoreStrSource::Missing => None,
            }) else {
                return 0;
            };
            if session.slot_store_text_raw(idx, value) {
                1
            } else {
                0
            }
        }
        ValueLaneAction::GenericBoxResidence => {
            let value = int_arg_to_box(value_h);
            if session.slot_store_box_raw(idx, value) {
                1
            } else {
                0
            }
        }
    }
}

#[cfg_attr(feature = "perf-observe", inline(never))]
#[cfg_attr(not(feature = "perf-observe"), inline(always))]
fn execute_store_array_str_contract(handle: i64, idx: i64, value_h: i64) -> i64 {
    if !valid_handle_idx(handle, idx) || value_h <= 0 {
        return 0;
    }
    let drop_epoch = handles::drop_epoch();
    observe::record_store_array_str_enter();
    if observe::enabled() {
        let kind = match cache_probe_kind(handle, drop_epoch) {
            HandleCacheProbeKind::Hit => ObserveCacheProbeKind::Hit,
            HandleCacheProbeKind::MissHandle => ObserveCacheProbeKind::MissHandle,
            HandleCacheProbeKind::MissDropEpoch => ObserveCacheProbeKind::MissDropEpoch,
        };
        observe::record_store_array_str_cache_probe(kind);
    }
    with_array_store_str_source(value_h, |source_kind, source| {
        let lane_plan = select_store_array_str_lane_plan(source_kind);
        super::super::array_handle_cache::with_array_text_session_cached(handle, |session| {
            execute_store_array_str_contract_on_session(
                session,
                idx,
                value_h,
                source_kind,
                lane_plan.action,
                source,
            )
        })
        .unwrap_or(0)
    })
}

#[inline(always)]
pub(in super::super) fn array_string_store_handle_at(handle: i64, idx: i64, value_h: i64) -> i64 {
    // The MIR-level `store.array.str` contract chooses the text source and
    // storage action. Runtime only stores text residence or degrades
    // mixed/generic arrays back to Boxed.
    if !observe::enabled() {
        if let Some(value) = handles::with_str_handle_ready(value_h as u64, str::to_owned) {
            return super::super::array_handle_cache::with_array_text_session_cached(
                handle,
                |session| {
                    let idx_usize = idx as usize;
                    let len = session.len();
                    if idx_usize > len {
                        return 0;
                    }
                    if session.slot_store_text_raw(idx, value) {
                        1
                    } else {
                        0
                    }
                },
            )
            .unwrap_or(0);
        }
    }
    execute_store_array_str_contract(handle, idx, value_h)
}

#[inline(always)]
pub(in super::super) fn array_string_store_kernel_text_slot_at(
    handle: i64,
    idx: i64,
    slot: &mut KernelTextSlot,
) -> i64 {
    let _demand = array_text_owned_cell_demand();
    if !valid_handle_idx(handle, idx) {
        return 0;
    }
    observe::record_store_array_str_enter();
    super::super::array_handle_cache::with_array_text_session_cached(handle, |session| {
        let idx_usize = idx as usize;
        let len = session.len();
        if idx_usize > len {
            return 0;
        }
        let Some(value) = slot
            .take_materialized_owned_bytes()
            .map(|bytes| bytes.into_string())
        else {
            return 0;
        };
        let lane_plan = array_text_cell_store_lane_plan();
        debug_assert_eq!(lane_plan.action, ValueLaneAction::TextCellResidence);
        if observe::enabled() {
            if idx_usize < len {
                observe::record_store_array_str_existing_slot();
            } else {
                observe::record_store_array_str_append_slot();
            }
            observe::record_store_array_str_source_store();
        }
        if session.slot_store_text_raw(idx, value) {
            1
        } else {
            0
        }
    })
    .unwrap_or(0)
}
