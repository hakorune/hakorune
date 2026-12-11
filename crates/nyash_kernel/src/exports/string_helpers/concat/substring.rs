use hakorune_runtime::boxes::string_ops::{slice_part, substring, substring_part_ranges};
use hakorune_runtime::runtime::host_handles as handles;

use super::super::materialize::{shared_empty_string_handle, to_owned_string_handle_arg};
use crate::plugin::{freeze_owned_bytes_with_site, publish_owned_bytes_with_reason_and_site};
use crate::plugin::{PublishReason, StringPublishSite};

pub(in crate::exports::string) enum SubstringConcatPath {
    ReturnEmpty,
    SinglePiece { handle: i64, start: i64, end: i64 },
    Owned(String),
}

#[inline(always)]
pub(in crate::exports::string) fn substring_concat_path_from_parts<const N: usize>(
    handles: &[i64; N],
    parts: &[&str; N],
    start: i64,
    end: i64,
) -> Option<SubstringConcatPath> {
    if handles.iter().any(|&handle| handle <= 0) {
        return None;
    }
    let ranges = substring_part_ranges(parts, start, end);
    let mut nonempty = ranges.iter().enumerate().filter(|(_, range)| !range.is_empty());
    let Some((part, range)) = nonempty.next() else {
        return Some(SubstringConcatPath::ReturnEmpty);
    };
    if nonempty.next().is_none() {
        return Some(SubstringConcatPath::SinglePiece {
            handle: handles[part],
            start: range.start as i64,
            end: range.end as i64,
        });
    }
    let text = parts.iter().zip(ranges).map(|(part, range)| slice_part(part, range)).collect();
    Some(SubstringConcatPath::Owned(text))
}

#[inline(always)]
pub(in crate::exports::string) fn concat3_substring_publish_owned_with_reason(
    a_h: i64,
    b_h: i64,
    c_h: i64,
    start: i64,
    end: i64,
    reason: PublishReason,
) -> i64 {
    let owned = handles::with_text_read_session(|session| {
        session
            .str3(a_h as u64, b_h as u64, c_h as u64, |a, b, c| {
                substring_concat_path_from_parts(&[a_h, b_h, c_h], &[a, b, c], start, end)
            })
            .flatten()
    })
    .and_then(|path| match path {
        SubstringConcatPath::ReturnEmpty => Some(String::new()),
        SubstringConcatPath::SinglePiece { handle, start, end } => {
            if handle <= 0 {
                return None;
            }
            let slice_owned = |text: &str| substring(text, start, Some(end));
            handles::with_text_read_session(|session| {
                session.str_handle(handle as u64, slice_owned)
            })
            .or_else(|| {
                let owned = to_owned_string_handle_arg(handle);
                Some(slice_owned(owned.as_str()))
            })
        }
        SubstringConcatPath::Owned(text) => Some(text),
    })
    .or_else(|| {
        let concat_h = super::concat3_fallback(a_h, b_h, c_h);
        if concat_h <= 0 {
            return None;
        }
        let slice_owned = |text: &str| substring(text, start, Some(end));
        handles::with_text_read_session(|session| session.str_handle(concat_h as u64, slice_owned))
            .or_else(|| {
                let owned = to_owned_string_handle_arg(concat_h);
                Some(slice_owned(owned.as_str()))
            })
    });

    match owned {
        Some(text) if text.is_empty() => shared_empty_string_handle(),
        Some(text) => publish_owned_bytes_with_reason_and_site(
            freeze_owned_bytes_with_site(text, StringPublishSite::StringSubstringConcatHhii),
            reason,
            StringPublishSite::StringSubstringConcatHhii,
        ),
        None => shared_empty_string_handle(),
    }
}
