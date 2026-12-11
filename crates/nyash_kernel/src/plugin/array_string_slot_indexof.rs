use super::super::array_handle_cache::with_array_text_session_cached;
use super::super::handle_cache::valid_handle_idx;
use super::array_string_slot_helpers::{
    array_text_read_ref_demand, string_indexof_fast_str, with_compiler_const_utf8_ptr_len,
    CachedNeedle, ARRAY_STRING_INDEXOF_NEEDLE_CACHE,
};
use crate::exports::string_view::resolve_string_span_from_handle;
use hakorune_runtime::runtime::host_handles as handles;

#[inline(always)]
fn with_cached_needle_str<R>(needle_h: i64, f: impl FnOnce(&str) -> R) -> R {
    let drop_epoch = handles::drop_epoch();
    ARRAY_STRING_INDEXOF_NEEDLE_CACHE.with(|slot| {
        if let Some(cached) = slot.borrow().as_ref() {
            if cached.handle == needle_h && cached.drop_epoch == drop_epoch {
                return f(cached.value.as_str());
            }
        }
        let value = resolve_string_span_from_handle(needle_h)
            .map(|span| span.as_str().to_owned())
            .unwrap_or_default();
        *slot.borrow_mut() = Some(CachedNeedle {
            handle: needle_h,
            drop_epoch,
            value,
        });
        let borrowed = slot.borrow();
        let cached = borrowed
            .as_ref()
            .expect("[array/string_indexof] needle cache just initialized");
        f(cached.value.as_str())
    })
}

#[inline(always)]
pub(in super::super) fn array_string_len_by_index(handle: i64, idx: i64) -> i64 {
    let _demand = array_text_read_ref_demand();
    if !valid_handle_idx(handle, idx) {
        return 0;
    }
    with_array_text_session_cached(handle, |session| {
        session.slot_text_len_raw(idx).unwrap_or(0)
    })
    .unwrap_or(0)
}

#[inline(always)]
pub(in super::super) fn array_string_len_sum_region(
    handle: i64,
    loop_bound: i64,
    row_modulus: i64,
    initial_accumulator: i64,
) -> i64 {
    let _demand = array_text_read_ref_demand();
    if handle <= 0 || loop_bound < 0 || row_modulus <= 0 {
        return 0;
    }
    with_array_text_session_cached(handle, |session| {
        session
            .slot_text_len_sum_region_raw(loop_bound, row_modulus, initial_accumulator)
            .unwrap_or(0)
    })
    .unwrap_or(0)
}

#[inline(always)]
pub(in super::super) fn array_string_indexof_by_index(handle: i64, idx: i64, needle_h: i64) -> i64 {
    let _demand = array_text_read_ref_demand();
    with_cached_needle_str(needle_h, |needle| {
        array_string_indexof_by_index_str(handle, idx, needle)
    })
}

#[inline(always)]
pub(in super::super) fn array_string_session_indexof_by_index(
    handle: i64,
    idx: i64,
    needle_h: i64,
) -> i64 {
    array_string_indexof_by_index(handle, idx, needle_h)
}

#[inline(always)]
pub(in super::super) fn array_string_indexof_by_index_const_utf8(
    handle: i64,
    idx: i64,
    needle_ptr: *const i8,
    needle_len: i64,
) -> i64 {
    let _demand = array_text_read_ref_demand();
    with_compiler_const_utf8_ptr_len(needle_ptr, needle_len, |needle| {
        array_string_indexof_by_index_str(handle, idx, needle)
    })
    .unwrap_or(-1)
}

#[inline(always)]
pub(in super::super) fn array_string_session_indexof_by_index_const_utf8(
    handle: i64,
    idx: i64,
    needle_ptr: *const i8,
    needle_len: i64,
) -> i64 {
    array_string_indexof_by_index_const_utf8(handle, idx, needle_ptr, needle_len)
}

#[inline(always)]
pub(in super::super) fn array_string_indexof_const_found_count_region(
    handle: i64,
    loop_bound: i64,
    row_modulus: i64,
    needle_ptr: *const i8,
    needle_len: i64,
) -> i64 {
    let _demand = array_text_read_ref_demand();
    if handle <= 0 || loop_bound < 0 || row_modulus <= 0 {
        return 0;
    }
    with_compiler_const_utf8_ptr_len(needle_ptr, needle_len, |needle| {
        with_array_text_session_cached(handle, |session| {
            let loop_bound = usize::try_from(loop_bound).ok()?;
            let row_modulus = usize::try_from(row_modulus).ok()?;
            let row_modulus_mask = row_modulus.is_power_of_two().then_some(row_modulus - 1);
            let table_len = loop_bound.min(row_modulus);
            let mut found = Vec::with_capacity(table_len);

            for idx in 0..table_len {
                let hit = if needle.is_empty() {
                    true
                } else {
                    session
                        .slot_with_text_raw(idx as i64, |hay| {
                            string_indexof_fast_str(hay, needle) >= 0
                        })
                        .unwrap_or(false)
                };
                found.push(i64::from(hit));
            }

            let mut total = 0_i64;
            for step in 0..loop_bound {
                let idx = match row_modulus_mask {
                    Some(mask) => step & mask,
                    None => step % row_modulus,
                };
                total = total.checked_add(*found.get(idx)?)?;
            }
            Some(total)
        })
        .and_then(|value| value)
        .unwrap_or(0)
    })
    .unwrap_or(0)
}

#[inline(always)]
fn array_string_indexof_by_index_str(handle: i64, idx: i64, needle: &str) -> i64 {
    if !valid_handle_idx(handle, idx) {
        return if needle.is_empty() { 0 } else { -1 };
    }
    if needle.is_empty() {
        return 0;
    }
    with_array_text_session_cached(handle, |session| {
        session
            .slot_with_text_raw(idx, |hay| string_indexof_fast_str(hay, needle))
            .unwrap_or(-1)
    })
    .unwrap_or(-1)
}
