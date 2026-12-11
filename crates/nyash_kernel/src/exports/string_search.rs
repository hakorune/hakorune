use super::string_view::{resolve_string_span_from_handle, resolve_string_span_pair_from_handles};
use crate::plugin::TextRef;
use hakorune_runtime::runtime::host_handles as handles;

#[inline(always)]
pub(crate) fn bool_to_i64(value: bool) -> i64 {
    if value {
        1
    } else {
        0
    }
}

pub(crate) fn with_string_pair_fast_str<R>(
    a_h: i64,
    b_h: i64,
    f: impl FnOnce(TextRef<'_>, TextRef<'_>) -> R,
) -> Option<R> {
    if a_h <= 0 || b_h <= 0 {
        return None;
    }
    handles::with_str_pair(a_h as u64, b_h as u64, |a, b| {
        f(TextRef::new(a), TextRef::new(b))
    })
}

pub(crate) fn with_string_pair_span<R>(
    a_h: i64,
    b_h: i64,
    f: impl FnOnce(TextRef<'_>, TextRef<'_>) -> R,
) -> Option<R> {
    let (a_span, b_span) = resolve_string_span_pair_from_handles(a_h, b_h)?;
    Some(f(a_span.as_text(), b_span.as_text()))
}

pub(crate) fn with_string_pair_lossy_span<R>(
    a_h: i64,
    b_h: i64,
    f: impl FnOnce(TextRef<'_>, TextRef<'_>) -> R,
) -> R {
    let empty = TextRef::new("");
    let a_span = resolve_string_span_from_handle(a_h);
    let b_span = resolve_string_span_from_handle(b_h);
    let a = a_span.as_ref().map(|span| span.as_text()).unwrap_or(empty);
    let b = b_span.as_ref().map(|span| span.as_text()).unwrap_or(empty);
    f(a, b)
}

pub(crate) fn with_lossy_string_pair<R>(
    a_h: i64,
    b_h: i64,
    f: impl FnOnce(TextRef<'_>, TextRef<'_>) -> R,
) -> R {
    let mut f_opt = Some(f);
    if let Some(out) = with_string_pair_fast_str(a_h, b_h, |a, b| {
        let f = f_opt
            .take()
            .expect("[string/export] with_lossy_string_pair closure missing (fast)");
        f(a, b)
    }) {
        return out;
    }
    if let Some(out) = with_string_pair_span(a_h, b_h, |a, b| {
        let f = f_opt
            .take()
            .expect("[string/export] with_lossy_string_pair closure missing (span)");
        f(a, b)
    }) {
        return out;
    }
    with_string_pair_lossy_span(a_h, b_h, |a, b| {
        let f = f_opt
            .take()
            .expect("[string/export] with_lossy_string_pair closure missing (lossy)");
        f(a, b)
    })
}

#[inline(always)]
pub(crate) fn compare_string_pair_hh(lhs_h: i64, rhs_h: i64, cmp: fn(&str, &str) -> bool) -> i64 {
    with_lossy_string_pair(lhs_h, rhs_h, |lhs, rhs| {
        bool_to_i64(cmp(lhs.as_str(), rhs.as_str()))
    })
}
