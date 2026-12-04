//! Physical call operands shared by the instruction and descriptor transport.

use hakorune_mir_core::ValueId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringInvokeOperand {
    StaticText {
        utf8: String,
    },
    OwnedString(ValueId),
    /// Readonly tagged Text formal/view; never an owned acquisition.
    BorrowedText(ValueId),
    /// Internal by-value Text descriptor selected by a typed loop PHI.
    /// This is neither a formal borrow nor an owned String Home.
    TextOperand(ValueId),
    NormalInteger(ValueId),
    /// Exact source Bool displayed by Text Add; never an integer view.
    NormalBool(ValueId),
    /// Original tag/payload pair from a verified untyped formal; not Text.
    Dynamic(ValueId),
    /// Opaque result of a checked Dynamic invocation; never a tag/payload pair.
    DynamicCarrier(ValueId),
}
// One descriptor spelling for canonical transport and passive write census.
impl serde::Serialize for StringInvokeOperand {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = match self {
            Self::StaticText { utf8 } => serde_json::json!({"kind":"static_text", "utf8":utf8}),
            Self::BorrowedText(value) => {
                serde_json::json!({"kind":"borrowed_text", "value":value.as_u32()})
            }
            Self::OwnedString(value) => {
                serde_json::json!({"kind":"owned_string", "value":value.as_u32()})
            }
            Self::TextOperand(value) => {
                serde_json::json!({"kind":"text_operand", "value":value.as_u32()})
            }
            Self::NormalInteger(value) => {
                serde_json::json!({"kind":"normal_integer", "value":value.as_u32()})
            }
            Self::NormalBool(value) => {
                serde_json::json!({"kind":"normal_bool", "value":value.as_u32()})
            }
            Self::Dynamic(value) => {
                serde_json::json!({"kind":"tagged_dynamic", "value":value.as_u32()})
            }
            Self::DynamicCarrier(value) => {
                serde_json::json!({"kind":"dynamic_carrier", "value":value.as_u32()})
            }
        };
        serde::Serialize::serialize(&value, serializer)
    }
}
impl StringInvokeOperand {
    pub fn value(&self) -> Option<ValueId> {
        match self {
            Self::StaticText { .. } => None,
            Self::OwnedString(value)
            | Self::BorrowedText(value)
            | Self::TextOperand(value)
            | Self::NormalInteger(value)
            | Self::NormalBool(value)
            | Self::Dynamic(value) => Some(*value),
            Self::DynamicCarrier(value) => Some(*value),
        }
    }
    pub fn rewrite_value(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::StaticText { .. } => {}
            Self::OwnedString(value)
            | Self::BorrowedText(value)
            | Self::TextOperand(value)
            | Self::NormalInteger(value)
            | Self::NormalBool(value)
            | Self::Dynamic(value) => rewrite(value),
            Self::DynamicCarrier(value) => rewrite(value),
        }
    }
    pub fn is_text(&self) -> bool {
        !matches!(
            self,
            Self::NormalInteger(_)
                | Self::NormalBool(_)
                | Self::Dynamic(_)
                | Self::DynamicCarrier(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicInvocationOperandV1 {
    Null,
    Integer(ValueId),
    Bool(ValueId),
    TaggedDynamic(ValueId),
    BorrowedTypedObject(ValueId),
    BorrowedText(StringInvokeOperand),
    Carrier(ValueId),
}

impl serde::Serialize for DynamicInvocationOperandV1 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = match self {
            Self::Null => serde_json::json!({"kind":"null"}),
            Self::Integer(value) => serde_json::json!({"kind":"integer", "value":value.as_u32()}),
            Self::Bool(value) => serde_json::json!({"kind":"bool", "value":value.as_u32()}),
            Self::TaggedDynamic(value) => {
                serde_json::json!({"kind":"tagged_dynamic", "value":value.as_u32()})
            }
            Self::BorrowedTypedObject(value) => {
                serde_json::json!({"kind":"borrowed_typed_object", "value":value.as_u32()})
            }
            Self::BorrowedText(operand) => {
                serde_json::json!({"kind":"borrowed_text", "operand":operand})
            }
            Self::Carrier(value) => {
                serde_json::json!({"kind":"dynamic_carrier", "value":value.as_u32()})
            }
        };
        serde::Serialize::serialize(&value, serializer)
    }
}

impl DynamicInvocationOperandV1 {
    pub fn value(&self) -> Option<ValueId> {
        match self {
            Self::Null => None,
            Self::BorrowedText(operand) => operand.value(),
            Self::Integer(value)
            | Self::Bool(value)
            | Self::TaggedDynamic(value)
            | Self::BorrowedTypedObject(value)
            | Self::Carrier(value) => Some(*value),
        }
    }

    pub fn rewrite_value(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Null => {}
            Self::BorrowedText(operand) => operand.rewrite_value(rewrite),
            Self::Integer(value)
            | Self::Bool(value)
            | Self::TaggedDynamic(value)
            | Self::BorrowedTypedObject(value)
            | Self::Carrier(value) => rewrite(value),
        }
    }
}
