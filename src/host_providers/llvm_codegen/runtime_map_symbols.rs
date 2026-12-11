//! One symbol census for checked Map and the advertised optional field ABI.
use super::RuntimeArchive;
use std::path::Path;
use hakorune_runtime::abi::fault_abi_v1::{
    NYRT_MAP_COUNTED_INSTALL_SYMBOL_V1, NYRT_MAP_COUNTED_READ_SYMBOL_V1,
};

const COUNTED_RESIDENCE_SYMBOLS: &[&str] = &[
    NYRT_MAP_COUNTED_INSTALL_SYMBOL_V1, NYRT_MAP_COUNTED_READ_SYMBOL_V1,
];
const SYMBOLS: &[&str] = &[
    "nyash.map.storage_init_v1",
    "nyash.map.checked_new_v1",
    "nyash.map.key_init_v1",
    "nyash.map.key_prepare_utf8_v1",
    "nyash.map.key_dispose_v1",
    "nyash.map.outcome_init_v1",
    "nyash.map.checked_install_indexed_end_v1",
    "nyash.map.checked_install_value_v1",
    "nyash.map.checked_install_text_v1",
    "nyash.map.checked_install_empty_array_v1",
    "nyash.map.checked_install_borrowed_array_v1",
    "nyash.map.outcome_end_v1",
    "nyash.map.outcome_dispose_v1",
    "nyash.map.checked_end_v1",
    "nyash.map.checked_get_i64_v1",
    "nyash.map.checked_array_length_v1",
    "nyash.map.checked_array_index_map_v1",
    "nyash.map.checked_get_text_v1",
    "nyash.map.storage_dispose_v1",
    "nyash.map.storage_move_v1",
];
const FIELD_SYMBOLS: &[&str] = &[
    "nyash.map.checked_has_v1",
    NYRT_MAP_COUNTED_READ_SYMBOL_V1,
    "nyash.object.checked_dynamic_replace_v1",
    "nyash.object.checked_dynamic_initialize_v1",
    "nyash.object.checked_dynamic_get_v1",
    "nyash.object.checked_dynamic_take_v1",
    "nyash.object.field_outcome_init_v1",
    "nyash.object.field_outcome_end_v1",
    "nyash.object.field_outcome_dispose_v1",
    "nyash.object.home_release_completed_fields_v1",
    "nyash.object.checked_map_field_install_v1",
    "nyash.object.checked_map_field_borrow_v1",
    "nyash.object.checked_map_field_has_v1",
    "nyash.object.checked_map_field_get_v1",
    "nyash.object.checked_map_field_install_indexed_v1",
    "nyash.object.checked_map_field_delete_indexed_v1",
];
pub(super) fn required_symbols(fields: bool) -> impl Iterator<Item = &'static str> {
    SYMBOLS.iter().chain(if fields { FIELD_SYMBOLS } else { &[] }).copied()
}
pub(super) fn require_checked_map_symbols(
    reader: &mut RuntimeArchive,
    archive: &Path,
    fields: bool,
) -> Result<(), String> {
    let wanted: Vec<_> = required_symbols(fields).collect();
    validate(&reader.defined_symbol_rows(archive, &wanted)?, &wanted)
}
pub(super) fn require_counted_residence_symbols(
    reader: &mut RuntimeArchive,
    archive: &Path,
) -> Result<(), String> {
    validate(&reader.defined_symbol_rows(archive, COUNTED_RESIDENCE_SYMBOLS)?, COUNTED_RESIDENCE_SYMBOLS)
}
fn validate(text: &str, symbols: &[&str]) -> Result<(), String> {
    // Read each nm row once. Keep original required-symbol order for diagnostics;
    // splitting/allocating every row once per required entry dominates opt0 builds.
    let mut inventory = vec![(0usize, true); symbols.len()];
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else {
            continue;
        };
        let Some(index) = symbols.iter().position(|symbol| *symbol == name) else {
            continue;
        };
        let (count, function) = &mut inventory[index];
        *count += 1;
        *function &= matches!(fields.next(), Some("T" | "W")) && fields.next().is_some();
    }
    for (symbol, (count, function)) in symbols.iter().zip(inventory) {
        if !function {
            return Err(format!("checked Map symbol is not a function: {symbol}"));
        }
        if count != 1 {
            return Err(format!("checked Map symbol missing or duplicate: {symbol}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_each_opaque_entry_exactly_once() {
        let basic: Vec<_> = required_symbols(false).collect();
        let fields: Vec<_> = required_symbols(true).collect();
        for symbols in [basic.as_slice(), fields.as_slice(), COUNTED_RESIDENCE_SYMBOLS] {
            let all = symbols.iter().map(|name| format!("{name} T 0 1\n")).collect::<String>();
            assert!(validate(&all, symbols).is_ok());
            for name in symbols {
                assert!(validate(&all.replace(&format!("{name} T"), &format!("{name} D")), symbols).is_err());
                assert!(validate(&all.replace(&format!("{name} T 0 1\n"), ""), symbols).is_err());
                assert!(validate(&format!("{all}{name} T 0 1\n"), symbols).is_err());
            }
        }
    }
}
