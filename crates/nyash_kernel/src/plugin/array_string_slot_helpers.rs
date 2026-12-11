use super::super::value_demand::{DemandSet, ARRAY_TEXT_OWNED_CELL, ARRAY_TEXT_READ_REF};
use crate::c_string::c_string_text;
use crate::observe;
use std::cell::RefCell;

pub(super) struct CachedNeedle {
    pub(super) handle: i64,
    pub(super) drop_epoch: u64,
    pub(super) value: String,
}

thread_local! {
    pub(super) static ARRAY_STRING_INDEXOF_NEEDLE_CACHE: RefCell<Option<CachedNeedle>> = const {
        RefCell::new(None)
    };
}

#[inline(always)]
pub(crate) fn array_text_read_ref_demand() -> DemandSet {
    ARRAY_TEXT_READ_REF
}

#[inline(always)]
pub(crate) fn array_text_owned_cell_demand() -> DemandSet {
    ARRAY_TEXT_OWNED_CELL
}

#[inline(always)]
pub(super) fn with_compiler_const_utf8_ptr_len<R>(
    ptr: *const i8,
    len: i64,
    f: impl FnOnce(&str) -> R,
) -> Option<R> {
    if ptr.is_null() || len < 0 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    debug_assert!(std::str::from_utf8(bytes).is_ok());
    // Runtime-private direct lowering passes compiler-emitted UTF-8 string
    // constants with explicit length. The CStr public aliases keep validation.
    Some(f(unsafe { std::str::from_utf8_unchecked(bytes) }))
}

#[inline(always)]
pub(crate) fn with_cstr_utf8_ptr<R>(ptr: *const i8, f: impl FnOnce(&str) -> R) -> Option<R> {
    c_string_text(ptr).map(f)
}

#[inline(always)]
pub(crate) fn with_cstr_utf8_ptr2<R>(
    a: *const i8,
    b: *const i8,
    f: impl FnOnce(&str, &str) -> R,
) -> Option<R> {
    let Some(a) = c_string_text(a) else {
        return None;
    };
    let Some(b) = c_string_text(b) else {
        return None;
    };
    Some(f(a, b))
}

#[inline(always)]
pub(crate) fn with_cstr_utf8_ptr3<R>(
    a: *const i8,
    b: *const i8,
    c: *const i8,
    f: impl FnOnce(&str, &str, &str) -> R,
) -> Option<R> {
    let Some(a) = c_string_text(a) else {
        return None;
    };
    let Some(b) = c_string_text(b) else {
        return None;
    };
    let Some(c) = c_string_text(c) else {
        return None;
    };
    Some(f(a, b, c))
}

#[derive(Clone, Copy)]
pub(super) enum StoreArrayStrPlanSourceKind {
    StringLike,
    OtherObject,
    Missing,
}

#[derive(Clone, Copy)]
pub(super) enum StoreArrayStrPlanSlotKind {
    Other,
}

#[derive(Clone, Copy)]
pub(super) enum StoreArrayStrPlanAction {
    StoreFromSource,
    NeedStableObject,
}

#[inline(always)]
pub(super) fn record_store_array_str_plan(
    source_kind: StoreArrayStrPlanSourceKind,
    slot_kind: StoreArrayStrPlanSlotKind,
    action: StoreArrayStrPlanAction,
) {
    if !observe::enabled() {
        return;
    }
    match source_kind {
        StoreArrayStrPlanSourceKind::StringLike => {
            observe::record_store_array_str_plan_source_kind_string_like();
        }
        StoreArrayStrPlanSourceKind::OtherObject => {
            observe::record_store_array_str_plan_source_kind_other_object();
        }
        StoreArrayStrPlanSourceKind::Missing => {
            observe::record_store_array_str_plan_source_kind_missing();
        }
    }
    match slot_kind {
        StoreArrayStrPlanSlotKind::Other => {
            observe::record_store_array_str_plan_slot_kind_other();
        }
    }
    match action {
        StoreArrayStrPlanAction::StoreFromSource => {
            observe::record_store_array_str_plan_action_store_from_source();
        }
        StoreArrayStrPlanAction::NeedStableObject => {
            observe::record_store_array_str_plan_action_need_stable_object();
        }
    }
}
