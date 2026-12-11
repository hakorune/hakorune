//! TypeAnnotationBox — MIR 値への型注釈（仕様不変の最小）

use crate::mir::builder::MirBuilder;
use crate::mir::{MirType, ValueId};

/// 関数名から既知の戻り型を注釈する（最小ハードコード）。
/// 例: "StringBox.str/0" → MirType::String
#[inline]
pub fn annotate_from_function(builder: &mut MirBuilder, dst: ValueId, func_name: &str) {
    if let Some(ty) = infer_return_type(func_name) {
        builder.function_state.type_ctx.value_types.insert(dst, ty);
    }
}

pub(crate) fn infer_return_type(func_name: &str) -> Option<MirType> {
    if let Some(id) = crate::mir::naming::StaticMethodId::parse(func_name) {
        if let Some(arity) = id.arity {
            if let Some(ty) = infer_method_return_type(Some(&id.box_name), &id.method, Some(arity))
            {
                return Some(ty);
            }
        }
    }

    // Very small whitelist; 仕様不変（既知の戻り型のみ）
    // Normalize forms like "JsonNode.str/0" or "StringBox.length/0" if needed
    if func_name.ends_with(".str/0") {
        return Some(MirType::String);
    }
    if func_name.ends_with(".length/0") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".size/0") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".len/0") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".substring/2") {
        return Some(MirType::String);
    }
    if func_name.ends_with(".esc_json/0") {
        return Some(MirType::String);
    }
    if func_name.ends_with(".indexOf/1") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".indexOf/2") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".lastIndexOf/1") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".lastIndexOf/2") {
        return Some(MirType::Integer);
    }
    if func_name.ends_with(".is_digit_char/1") {
        return Some(MirType::Bool);
    }
    if func_name.ends_with(".is_hex_digit_char/1") {
        return Some(MirType::Bool);
    }
    if func_name.ends_with(".is_alpha_char/1") {
        return Some(MirType::Bool);
    }
    // Fallback: none (変更なし)
    None
}

pub(crate) fn infer_method_return_type(
    box_name: Option<&str>,
    method: &str,
    arity: Option<usize>,
) -> Option<MirType> {
    if box_name == Some("StringBox") {
        let method_id = match arity {
            Some(arity) => hakorune_runtime::boxes::basic::StringMethodId::from_name_and_arity(method, arity),
            None => hakorune_runtime::boxes::basic::StringMethodId::from_name(method),
        };
        if let Some(method_id) = method_id {
            return Some(infer_string_method_return_type(method_id));
        }
    }

    if box_name == Some("ArrayBox") {
        let method_id = match arity {
            Some(arity) => hakorune_runtime::boxes::array::ArrayMethodId::from_name_and_arity(method, arity),
            None => hakorune_runtime::boxes::array::ArrayMethodId::from_name(method),
        };
        if let Some(method_id) = method_id {
            return infer_array_method_return_type(method_id);
        }
    }

    if box_name == Some("MapBox") {
        let method_id = match arity {
            Some(arity) => hakorune_runtime::boxes::MapMethodId::from_name_and_arity(method, arity),
            None => hakorune_runtime::boxes::MapMethodId::from_name(method),
        };
        if let Some(method_id) = method_id {
            return infer_map_method_return_type(method_id);
        }
    }

    if arity.is_some() {
        return None;
    }

    // Method-only compatibility rows that predate catalog-backed CoreBox rows.
    if method == "length" || method == "size" || method == "len" {
        return Some(MirType::Integer);
    }
    if method == "str" {
        return Some(MirType::String);
    }
    if method == "substring" || method == "substr" {
        return Some(MirType::String);
    }
    if method == "esc_json" {
        return Some(MirType::String);
    }
    if method == "indexOf" || method == "find" || method == "lastIndexOf" {
        return Some(MirType::Integer);
    }
    if method == "is_digit_char" || method == "is_hex_digit_char" || method == "is_alpha_char" {
        return Some(MirType::Bool);
    }
    if method == "has" && box_name == Some("MapBox") {
        return Some(MirType::Bool);
    }
    if method == "push" {
        return Some(MirType::Void);
    }

    None
}

fn infer_string_method_return_type(method: hakorune_runtime::boxes::basic::StringMethodId) -> MirType {
    match method {
        hakorune_runtime::boxes::basic::StringMethodId::Length
        | hakorune_runtime::boxes::basic::StringMethodId::IndexOf
        | hakorune_runtime::boxes::basic::StringMethodId::IndexOfFrom
        | hakorune_runtime::boxes::basic::StringMethodId::LastIndexOf
        | hakorune_runtime::boxes::basic::StringMethodId::LastIndexOfFrom => MirType::Integer,
        hakorune_runtime::boxes::basic::StringMethodId::Contains
        | hakorune_runtime::boxes::basic::StringMethodId::StartsWith => MirType::Bool,
        hakorune_runtime::boxes::basic::StringMethodId::SubstringFrom
        | hakorune_runtime::boxes::basic::StringMethodId::Substring
        | hakorune_runtime::boxes::basic::StringMethodId::Concat
        | hakorune_runtime::boxes::basic::StringMethodId::Replace
        | hakorune_runtime::boxes::basic::StringMethodId::Trim
        | hakorune_runtime::boxes::basic::StringMethodId::Upper
        | hakorune_runtime::boxes::basic::StringMethodId::Lower => MirType::String,
    }
}

fn infer_array_method_return_type(method: hakorune_runtime::boxes::array::ArrayMethodId) -> Option<MirType> {
    match method {
        hakorune_runtime::boxes::array::ArrayMethodId::Length
        | hakorune_runtime::boxes::array::ArrayMethodId::IndexOf => Some(MirType::Integer),
        hakorune_runtime::boxes::array::ArrayMethodId::Join
        | hakorune_runtime::boxes::array::ArrayMethodId::Sort
        | hakorune_runtime::boxes::array::ArrayMethodId::Reverse => Some(MirType::String),
        hakorune_runtime::boxes::array::ArrayMethodId::Contains => Some(MirType::Bool),
        hakorune_runtime::boxes::array::ArrayMethodId::Set
        | hakorune_runtime::boxes::array::ArrayMethodId::Push
        | hakorune_runtime::boxes::array::ArrayMethodId::Clear
        | hakorune_runtime::boxes::array::ArrayMethodId::Insert => Some(MirType::Void),
        hakorune_runtime::boxes::array::ArrayMethodId::Slice => Some(MirType::Box("ArrayBox".to_string())),
        hakorune_runtime::boxes::array::ArrayMethodId::Get
        | hakorune_runtime::boxes::array::ArrayMethodId::Pop
        | hakorune_runtime::boxes::array::ArrayMethodId::Remove => None,
    }
}

fn infer_map_method_return_type(method: hakorune_runtime::boxes::MapMethodId) -> Option<MirType> {
    match method {
        hakorune_runtime::boxes::MapMethodId::Size | hakorune_runtime::boxes::MapMethodId::Len => Some(MirType::Integer),
        hakorune_runtime::boxes::MapMethodId::Has => Some(MirType::Bool),
        hakorune_runtime::boxes::MapMethodId::Get => None,
        hakorune_runtime::boxes::MapMethodId::Set
        | hakorune_runtime::boxes::MapMethodId::Delete
        | hakorune_runtime::boxes::MapMethodId::Clear => Some(MirType::String),
        hakorune_runtime::boxes::MapMethodId::Keys | hakorune_runtime::boxes::MapMethodId::Values => {
            Some(MirType::Box("ArrayBox".to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corebox_surface_aliases_use_catalog_return_type() {
        assert_eq!(
            infer_return_type("StringBox.substr/2"),
            Some(MirType::String)
        );
        assert_eq!(
            infer_return_type("StringBox.find/1"),
            Some(MirType::Integer)
        );
        assert_eq!(
            infer_return_type("StringBox.lastIndexOf/2"),
            Some(MirType::Integer)
        );
        assert_eq!(
            infer_return_type("StringBox.contains/1"),
            Some(MirType::Bool)
        );
        assert_eq!(
            infer_return_type("StringBox.startsWith/1"),
            Some(MirType::Bool)
        );
        assert_eq!(
            infer_return_type("StringBox.substring/1"),
            Some(MirType::String)
        );
        assert_eq!(infer_return_type("StringBox.substring/3"), None);
        assert_eq!(
            infer_return_type("ArrayBox.length/0"),
            Some(MirType::Integer)
        );
        assert_eq!(infer_return_type("ArrayBox.size/0"), Some(MirType::Integer));
        assert_eq!(infer_return_type("ArrayBox.len/0"), Some(MirType::Integer));
        assert_eq!(infer_return_type("ArrayBox.push/1"), Some(MirType::Void));
        assert_eq!(infer_return_type("ArrayBox.set/2"), Some(MirType::Void));
        assert_eq!(infer_return_type("ArrayBox.clear/0"), Some(MirType::Void));
        assert_eq!(
            infer_return_type("ArrayBox.contains/1"),
            Some(MirType::Bool)
        );
        assert_eq!(
            infer_return_type("ArrayBox.indexOf/1"),
            Some(MirType::Integer)
        );
        assert_eq!(infer_return_type("ArrayBox.join/1"), Some(MirType::String));
        assert_eq!(
            infer_return_type("ArrayBox.reverse/0"),
            Some(MirType::String)
        );
        assert_eq!(infer_return_type("ArrayBox.sort/0"), Some(MirType::String));
        assert_eq!(infer_return_type("ArrayBox.insert/2"), Some(MirType::Void));
        assert_eq!(
            infer_return_type("ArrayBox.slice/2"),
            Some(MirType::Box("ArrayBox".to_string()))
        );
        assert_eq!(infer_return_type("ArrayBox.get/1"), None);
        assert_eq!(infer_return_type("ArrayBox.pop/0"), None);
        assert_eq!(infer_return_type("ArrayBox.remove/1"), None);
        assert_eq!(infer_return_type("MapBox.size/0"), Some(MirType::Integer));
        assert_eq!(infer_return_type("MapBox.length/0"), Some(MirType::Integer));
        assert_eq!(infer_return_type("MapBox.len/0"), Some(MirType::Integer));
        assert_eq!(infer_return_type("MapBox.has/1"), Some(MirType::Bool));
        assert_eq!(infer_return_type("MapBox.get/1"), None);
        assert_eq!(infer_return_type("MapBox.set/2"), Some(MirType::String));
        assert_eq!(infer_return_type("MapBox.delete/1"), Some(MirType::String));
        assert_eq!(infer_return_type("MapBox.remove/1"), Some(MirType::String));
        assert_eq!(infer_return_type("MapBox.clear/0"), Some(MirType::String));
    }
}
