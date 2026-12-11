/*!
 * String corridor compatibility semantic recovery.
 *
 * This module isolates legacy/helper/runtime-export name recovery from the
 * canonical string-corridor fact builder. It exists to preserve current
 * behavior during migration without letting domain fact builders own compat
 * semantics directly.
 */

use super::string_corridor::{StringCorridorCarrier, StringCorridorFact};
use crate::mir::string_corridor_names::{is_runtime_len_export, is_runtime_slice_export};

pub(crate) fn infer_compat_from_runtime_export(name: &str) -> Option<StringCorridorFact> {
    if is_runtime_slice_export(name) {
        Some(StringCorridorFact::str_slice(
            StringCorridorCarrier::RuntimeExport,
        ))
    } else if is_runtime_len_export(name) {
        Some(StringCorridorFact::str_len(
            StringCorridorCarrier::RuntimeExport,
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::string_corridor::{StringCorridorOp, StringCorridorRole};

    #[test]
    fn compat_runtime_export_recovery_accepts_substring_helper() {
        let fact = infer_compat_from_runtime_export("nyash.string.substring_hii")
            .expect("substring runtime export fact");
        assert_eq!(fact.op, StringCorridorOp::StrSlice);
        assert_eq!(fact.role, StringCorridorRole::BorrowProducer);
        assert_eq!(fact.carrier, StringCorridorCarrier::RuntimeExport);
    }
}
