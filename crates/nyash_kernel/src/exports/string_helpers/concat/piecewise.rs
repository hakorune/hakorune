use hakorune_runtime::boxes::string_ops::{substring_byte_range, substring_slices};
use crate::observe;
use crate::plugin::{
    freeze_owned_string_into_slot, publish_kernel_text_slot,
    KernelTextSlot, KernelTextSlotState, TextRef,
};
use hakorune_runtime::runtime::host_handles as handles;

use super::super::materialize::shared_empty_string_handle;
use super::const_adapter::{insert_const_mid_fallback, with_insert_middle_text};

#[inline(always)]
fn record_piecewise_shape(prefix_hit: bool, middle_hit: bool, suffix_hit: bool) {
    match (prefix_hit, middle_hit, suffix_hit) {
        (true, false, false) => observe::record_piecewise_subrange_prefix_only(),
        (false, true, false) => observe::record_piecewise_subrange_middle_only(),
        (false, false, true) => observe::record_piecewise_subrange_suffix_only(),
        (true, true, false) => observe::record_piecewise_subrange_prefix_middle(),
        (false, true, true) => observe::record_piecewise_subrange_middle_suffix(),
        (true, false, true) => observe::record_piecewise_subrange_prefix_suffix(),
        (true, true, true) => observe::record_piecewise_subrange_all_three(),
        (false, false, false) => {}
    }
}

#[inline(always)]
pub(crate) fn piecewise_subrange_hsiii_into_slot(
    out: &mut KernelTextSlot,
    source_h: i64,
    middle_ptr: *const i8,
    split: i64,
    start: i64,
    end: i64,
) -> bool {
    out.clear();
    if source_h <= 0 {
        return false;
    }
    with_insert_middle_text(middle_ptr, |middle| {
        handles::with_text_read_session_ready(|session| {
            session.str_handle(source_h as u64, |source| {
                observe::record_piecewise_subrange_single_session_hit();
                let split = substring_byte_range(source, split, Some(split)).start;
                let (prefix, suffix) = source.split_at(split);
                let parts = [prefix, middle, suffix];
                let [prefix, middle, suffix] = substring_slices(parts, start, end);
                if prefix.is_empty() && middle.is_empty() && suffix.is_empty() {
                    observe::record_piecewise_subrange_empty_return();
                    return Some(());
                }
                record_piecewise_shape(!prefix.is_empty(), !middle.is_empty(), !suffix.is_empty());
                freeze_owned_string_into_slot(out, [prefix, middle, suffix].concat());
                Some(())
            })
        })
        .flatten()
        .flatten()
    })
    .is_some()
}

#[inline(always)]
pub(crate) fn substring_kernel_text_slot_in_place(
    slot: &mut KernelTextSlot,
    start: i64,
    end: i64,
) -> bool {
    if slot.state() == KernelTextSlotState::Empty {
        slot.clear();
        return true;
    }
    let Some(bytes) = slot.take_materialized_owned_bytes() else {
        slot.clear();
        return false;
    };
    let text = TextRef::new(bytes.as_str());
    let range = substring_byte_range(text.as_str(), start, Some(end));
    let (slice_start, slice_end) = (range.start, range.end);
    if slice_start == slice_end {
        slot.clear();
        return true;
    }
    if slice_start == 0 && slice_end == text.len() {
        slot.replace_owned_bytes(bytes);
        return true;
    }
    let Some(slice) = text.get(slice_start..slice_end) else {
        slot.clear();
        return false;
    };
    freeze_owned_string_into_slot(slot, slice.to_string());
    true
}

#[inline(always)]
pub(crate) fn piecewise_subrange_hsiii_fallback(
    source_h: i64,
    middle_ptr: *const i8,
    split: i64,
    start: i64,
    end: i64,
) -> i64 {
    observe::record_piecewise_subrange_enter();
    let mut slot = KernelTextSlot::empty();
    if piecewise_subrange_hsiii_into_slot(&mut slot, source_h, middle_ptr, split, start, end) {
        return publish_kernel_text_slot(&mut slot).unwrap_or_else(shared_empty_string_handle);
    }
    with_insert_middle_text(middle_ptr, |_middle| {
        observe::record_piecewise_subrange_fallback_insert();
        let inserted_h = insert_const_mid_fallback(source_h, middle_ptr, split);
        super::super::substring_fast_route(inserted_h, start, end)
    })
}
