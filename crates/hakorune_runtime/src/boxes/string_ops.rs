//! Shared code-point operations on UTF-8 text.

/// Count Unicode scalar values in UTF-8 text.
pub fn code_point_count(text: &str) -> usize {
    text.chars().count()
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

pub fn index_of(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let start = start.unwrap_or(0).max(0);
    if needle.is_empty() {
        return start.min(code_point_count(haystack) as i64);
    }
    let Ok(start) = usize::try_from(start) else {
        return -1;
    };
    let Some(offset) = byte_offset_for_cp(haystack, start) else {
        return -1;
    };
    haystack[offset..]
        .find(needle)
        .map_or(-1, |relative| (start + code_point_count(&haystack[offset..offset + relative])) as i64)
}

pub fn last_index_of_from(haystack: &str, needle: &str, start: Option<i64>) -> i64 {
    let Some(start) = start else {
        return haystack.rfind(needle).map_or(-1, |offset| code_point_count(&haystack[..offset]) as i64);
    };
    let len = code_point_count(haystack);
    let start = clamp_range(len, start, None).start;
    if needle.is_empty() {
        return start as i64;
    }

    let mut last = -1;
    for (position, (offset, _)) in haystack.char_indices().enumerate().take(start + 1) {
        if haystack[offset..].starts_with(needle) {
            last = position as i64;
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
    use super::last_index_of_from;

    #[test]
    fn last_index_of_from_uses_start_position_with_ascii_text() {
        assert_eq!(last_index_of_from("banana", "na", None), 4);
        assert_eq!(
            last_index_of_from("banana", "na", Some(3)),
            2
        );
        assert_eq!(
            last_index_of_from("banana", "na", Some(1)),
            -1
        );
    }

    #[test]
    fn last_index_of_from_clamps_and_handles_empty_needle() {
        assert_eq!(
            last_index_of_from("banana", "na", Some(99)),
            4
        );
        assert_eq!(
            last_index_of_from("banana", "", Some(3)),
            3
        );
        assert_eq!(
            last_index_of_from("banana", "", Some(-5)),
            0
        );
    }

    #[test]
    fn last_index_of_from_uses_codepoint_position_with_multibyte_text() {
        assert_eq!(
            last_index_of_from("éxéx", "é", Some(2)),
            2
        );
        assert_eq!(
            last_index_of_from("éxéx", "é", Some(1)),
            0
        );
    }
}
