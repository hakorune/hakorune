use super::generic_string_facts::GenericPureValueClass;

pub(super) fn generic_pure_select_value_class(
    then_class: GenericPureValueClass,
    else_class: GenericPureValueClass,
) -> Option<GenericPureValueClass> {
    if then_class == else_class {
        return Some(then_class);
    }
    match (then_class, else_class) {
        (GenericPureValueClass::String, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::String)
        | (GenericPureValueClass::StringOrVoid, GenericPureValueClass::String)
        | (GenericPureValueClass::String, GenericPureValueClass::StringOrVoid)
        | (GenericPureValueClass::StringOrVoid, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::StringOrVoid) => {
            Some(GenericPureValueClass::StringOrVoid)
        }
        (GenericPureValueClass::Array, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::Array)
        | (GenericPureValueClass::ArrayOrVoid, GenericPureValueClass::Array)
        | (GenericPureValueClass::Array, GenericPureValueClass::ArrayOrVoid)
        | (GenericPureValueClass::ArrayOrVoid, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::ArrayOrVoid) => {
            Some(GenericPureValueClass::ArrayOrVoid)
        }
        (GenericPureValueClass::Map, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::Map)
        | (GenericPureValueClass::MapOrVoid, GenericPureValueClass::Map)
        | (GenericPureValueClass::Map, GenericPureValueClass::MapOrVoid)
        | (GenericPureValueClass::MapOrVoid, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::MapOrVoid) => {
            Some(GenericPureValueClass::MapOrVoid)
        }
        (GenericPureValueClass::I64, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::I64)
        | (GenericPureValueClass::Bool, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::Bool)
        | (GenericPureValueClass::ScalarOrVoid, GenericPureValueClass::I64)
        | (GenericPureValueClass::I64, GenericPureValueClass::ScalarOrVoid)
        | (GenericPureValueClass::ScalarOrVoid, GenericPureValueClass::Bool)
        | (GenericPureValueClass::Bool, GenericPureValueClass::ScalarOrVoid)
        | (GenericPureValueClass::ScalarOrVoid, GenericPureValueClass::VoidSentinel)
        | (GenericPureValueClass::VoidSentinel, GenericPureValueClass::ScalarOrVoid) => {
            Some(GenericPureValueClass::ScalarOrVoid)
        }
        _ => None,
    }
}
