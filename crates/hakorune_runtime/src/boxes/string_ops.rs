//! Shared string indexing helpers (byte vs codepoint).

/// Count Unicode scalar values in UTF-8 text.
pub fn code_point_count(text: &str) -> usize {
    text.chars().count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringIndexMode {
    Byte,
    CodePoint,
}

pub fn index_mode_from_env() -> StringIndexMode {
    if crate::config::env::string_codepoint_mode() {
        StringIndexMode::CodePoint
    } else {
        StringIndexMode::Byte
    }
}

pub fn index_of(haystack: &str, needle: &str, start: Option<i64>, mode: StringIndexMode) -> i64 {
    match mode {
        StringIndexMode::Byte => index_of_bytes(haystack, needle, start),
        StringIndexMode::CodePoint => index_of_codepoints(haystack, needle, start),
    }
}

pub fn last_index_of(haystack: &str, needle: &str, mode: StringIndexMode) -> i64 {
    last_index_of_from(haystack, needle, None, mode)
}

pub fn last_index_of_from(
    haystack: &str,
    needle: &str,
    start: Option<i64>,
    mode: StringIndexMode,
) -> i64 {
    match mode {
        StringIndexMode::Byte => last_index_of_bytes(haystack, needle, start),
        StringIndexMode::CodePoint => last_index_of_codepoints(haystack, needle, start),
    }
}

/// Clamp both code-point endpoints independently. Inverted slices are empty.
pub fn clamp_range(len: usize, start: i64, end: Option<i64>) -> std::ops::Range<usize> {
    let limit = i64::try_from(len).unwrap_or(i64::MAX);
    let start = start.clamp(0, limit) as usize;
    let end = end.unwrap_or(limit).clamp(0, limit) as usize;
    start..end.max(start)
}

/// Project a language code-point slice to byte offsets for UTF-8 storage.
pub fn substring_byte_range(text: &str, start: i64, end: Option<i64>) -> std::ops::Range<usize> {
    if text.is_ascii() {
        return clamp_range(text.len(), start, end);
    }
    let range = clamp_range(code_point_count(text), start, end);
    let mut offsets = text.char_indices().map(|(offset, _)| offset).chain([text.len()]);
    let start = offsets.nth(range.start).unwrap_or(text.len());
    let end = match range.len().checked_sub(1) {
        Some(distance) => offsets.nth(distance).unwrap_or(text.len()),
        None => start,
    };
    start..end
}

/// Project one code-point slice across a concatenation without joining the parts.
pub fn substring_part_ranges<const N: usize>(
    parts: &[&str; N],
    start: i64,
    end: i64,
) -> [std::ops::Range<usize>; N] {
    let lengths = parts.map(code_point_count);
    let range = clamp_range(lengths.iter().sum(), start, Some(end));
    let mut position = 0;
    lengths.map(|len| {
        let local = range.start.saturating_sub(position).min(len)
            ..range.end.saturating_sub(position).min(len);
        position += len;
        local
    })
}

pub fn slice_part(text: &str, range: std::ops::Range<usize>) -> &str {
    &text[substring_byte_range(text, range.start as i64, Some(range.end as i64))]
}

pub fn substring_slices<const N: usize>(
    parts: [&str; N],
    start: i64,
    end: i64,
) -> [&str; N] {
    let mut ranges = substring_part_ranges(&parts, start, end).into_iter();
    parts.map(|part| slice_part(part, ranges.next().expect("one range per part")))
}

pub fn substring(text: &str, start: i64, end: Option<i64>) -> String {
    text[substring_byte_range(text, start, end)].to_owned()
}

fn index_of_bytes(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let start_idx = start.unwrap_or(0).max(0) as usize;
    if start_idx > haystack.len() {
        return -1;
    }
    haystack[start_idx..]
        .find(needle)
        .map(|i| (start_idx + i) as i64)
        .unwrap_or(-1)
}

fn index_of_codepoints(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let start_idx = start.unwrap_or(0).max(0) as usize;
    let Some(byte_start) = byte_offset_for_cp(haystack, start_idx) else {
        return -1;
    };
    haystack[byte_start..]
        .find(needle)
        .map(|rel| {
            let abs = byte_start + rel;
            code_point_count(&haystack[..abs]) as i64
        })
        .unwrap_or(-1)
}

fn last_index_of_bytes(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let hay = haystack.as_bytes();
    let needle = needle.as_bytes();
    let len = hay.len();
    let pos = start.unwrap_or(len as i64).max(0).min(len as i64) as usize;
    if needle.is_empty() {
        return pos as i64;
    }
    if len < needle.len() {
        return -1;
    }
    let max_start = pos.min(len - needle.len());
    for i in (0..=max_start).rev() {
        if hay[i..].starts_with(needle) {
            return i as i64;
        }
    }
    -1
}

fn last_index_of_codepoints(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let len = code_point_count(haystack);
    let pos = start.unwrap_or(len as i64).max(0).min(len as i64) as usize;
    if needle.is_empty() {
        return pos as i64;
    }

    let mut last = -1;
    for (cp_idx, (byte_pos, _)) in haystack.char_indices().enumerate() {
        if cp_idx > pos {
            break;
        }
        if haystack[byte_pos..].starts_with(needle) {
            last = cp_idx as i64;
        }
    }
    last
}

fn byte_offset_for_cp(haystack: &str, cp_index: usize) -> Option<usize> {
    let mut count = 0usize;
    for (byte_pos, _) in haystack.char_indices() {
        if count == cp_index {
            return Some(byte_pos);
        }
        count += 1;
    }
    if count == cp_index {
        Some(haystack.len())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{last_index_of, last_index_of_from, StringIndexMode};

    #[test]
    fn last_index_of_from_uses_start_position_in_byte_mode() {
        assert_eq!(last_index_of("banana", "na", StringIndexMode::Byte), 4);
        assert_eq!(
            last_index_of_from("banana", "na", Some(3), StringIndexMode::Byte),
            2
        );
        assert_eq!(
            last_index_of_from("banana", "na", Some(1), StringIndexMode::Byte),
            -1
        );
    }

    #[test]
    fn last_index_of_from_clamps_and_handles_empty_needle() {
        assert_eq!(
            last_index_of_from("banana", "na", Some(99), StringIndexMode::Byte),
            4
        );
        assert_eq!(
            last_index_of_from("banana", "", Some(3), StringIndexMode::Byte),
            3
        );
        assert_eq!(
            last_index_of_from("banana", "", Some(-5), StringIndexMode::Byte),
            0
        );
    }

    #[test]
    fn last_index_of_from_uses_codepoint_position_in_codepoint_mode() {
        assert_eq!(
            last_index_of_from("éxéx", "é", Some(2), StringIndexMode::CodePoint),
            2
        );
        assert_eq!(
            last_index_of_from("éxéx", "é", Some(1), StringIndexMode::CodePoint),
            0
        );
    }
}
