use crate::StringInvokeOperand;
use hakorune_mir_core::ValueId;

const INVALID_SHAPE_TAG: &str = "[mir/array_write/invalid_shape]";

/// Function-local identity for one canonical Array mutation site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArrayWriteSiteId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArrayReadSiteId(pub u32);

impl ArrayWriteSiteId {
    pub const fn new(id: u32) -> Self {
        Self(id)
    }
}

impl ArrayReadSiteId {
    pub const fn new(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WeakFieldWriteSiteId(pub u32);

impl WeakFieldWriteSiteId {
    pub const fn new(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ArrayElementWriteKind {
    LiteralAppend,
    Push,
    Set,
    Insert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ArrayWriteProducerKind {
    Literal,
    MethodCall,
    IndexAssignment,
    CompoundIndexAssignment,
    LegacyCanonicalized,
}

impl ArrayWriteProducerKind {
    /// The spelling `as_str` writes, read back.
    pub fn from_wire(text: &str) -> Option<Self> {
        [Self::Literal, Self::MethodCall, Self::IndexAssignment, Self::CompoundIndexAssignment, Self::LegacyCanonicalized]
            .into_iter().find(|kind| kind.as_str() == text)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Literal => "literal",
            Self::MethodCall => "method_call",
            Self::IndexAssignment => "index_assignment",
            Self::CompoundIndexAssignment => "compound_index_assignment",
            Self::LegacyCanonicalized => "legacy_canonicalized",
        }
    }
}

impl ArrayElementWriteKind {
    fn accepts_index(self, index: Option<ValueId>) -> bool {
        match self {
            Self::LiteralAppend | Self::Push => index.is_none(),
            Self::Set | Self::Insert => index.is_some(),
        }
    }

    pub fn validate_shape(self, index: Option<ValueId>) -> Result<(), String> {
        if self.accepts_index(index) {
            Ok(())
        } else {
            Err(format!("{INVALID_SHAPE_TAG} kind={}", self.as_str()))
        }
    }

    /// The spelling `as_str` writes, read back.
    pub fn from_wire(text: &str) -> Option<Self> {
        [Self::LiteralAppend, Self::Push, Self::Set, Self::Insert].into_iter().find(|kind| kind.as_str() == text)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LiteralAppend => "literal_append",
            Self::Push => "push",
            Self::Set => "set",
            Self::Insert => "insert",
        }
    }
}

/// Operation-specific Array read operands. Generic visitors borrow the operand
/// API; source and backend consumers remain responsible for operation admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayReadOperationV1 {
    Element { index: ValueId },
    Count,
}

impl ArrayReadOperationV1 {
    pub fn used_values(self) -> impl Iterator<Item = ValueId> {
        match self {
            Self::Element { index } => Some(index),
            Self::Count => None,
        }
        .into_iter()
    }
    pub fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Element { index } => rewrite(index),
            Self::Count => {}
        }
    }
}

/// Physical Array write payload. Text keeps its complete descriptor; a
/// static byte string has no invented scalar SSA identity or String Home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrayElementWriteValueV1 {
    Scalar(ValueId),
    Text(StringInvokeOperand),
    DynamicCarrier(ValueId),
    /// A Bool or a missing value: the slot keeps its kind, never an integer.
    Bool(ValueId),
    Null(ValueId),
    /// A Float: the slot keeps the double, never an integer.
    F64(ValueId),
}
impl serde::Serialize for ArrayElementWriteValueV1 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Scalar(value) => serializer.serialize_u32(value.as_u32()),
            Self::Text(value) => serde::Serialize::serialize(value, serializer),
            Self::DynamicCarrier(value) => serde::Serialize::serialize(
                &StringInvokeOperand::DynamicCarrier(*value),
                serializer,
            ),
            // Tagged, so that no reader takes any for a plain integer.
            Self::Bool(value) | Self::Null(value) | Self::F64(value) => {
                use serde::ser::SerializeMap;
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("kind", match self {
                    Self::Bool(_) => "bool",
                    Self::F64(_) => "f64",
                    _ => "null",
                })?;
                map.serialize_entry("value", &value.as_u32())?;
                map.end()
            }
        }
    }
}
impl ArrayElementWriteValueV1 {
    pub fn scalar(&self) -> Option<ValueId> {
        match self {
            Self::Scalar(value) => Some(*value),
            Self::Text(_) | Self::DynamicCarrier(_) | Self::Bool(_) | Self::Null(_)
            | Self::F64(_) => None,
        }
    }
    pub fn used_values(&self) -> std::option::IntoIter<ValueId> {
        match self {
            Self::Scalar(value) | Self::DynamicCarrier(value) | Self::Bool(value) | Self::Null(value)
            | Self::F64(value) => Some(*value),
            Self::Text(operand) => operand.value(),
        }
        .into_iter()
    }
    pub fn rewrite_values(&mut self, rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Scalar(value) | Self::DynamicCarrier(value) | Self::Bool(value) | Self::Null(value)
            | Self::F64(value) => {
                let mut rewrite = rewrite;
                rewrite(value);
            }
            Self::Text(operand) => operand.rewrite_value(rewrite),
        }
    }
    pub fn valid_for(
        &self,
        kind: ArrayElementWriteKind,
        producer: ArrayWriteProducerKind,
        index: Option<ValueId>,
    ) -> bool {
        match self {
            Self::Scalar(_) => kind.accepts_index(index),
            Self::Bool(_) | Self::Null(_) | Self::F64(_) => kind != ArrayElementWriteKind::Insert && kind.accepts_index(index),
            Self::DynamicCarrier(_) => {
                borrowing_write(kind, producer) && kind.accepts_index(index)
            }
            Self::Text(value) => {
                (borrowing_write(kind, producer)
                    || matches!((kind, producer),
                        (ArrayElementWriteKind::LiteralAppend, ArrayWriteProducerKind::Literal)))
                    && kind.accepts_index(index)
                    && value.is_text()
            }
        }
    }
}

/// A write that may borrow a Text or Dynamic value: a Push, or a Set.
fn borrowing_write(kind: ArrayElementWriteKind, producer: ArrayWriteProducerKind) -> bool {
    matches!(
        (kind, producer),
        (ArrayElementWriteKind::Push | ArrayElementWriteKind::Set, ArrayWriteProducerKind::MethodCall)
            | (ArrayElementWriteKind::Set, ArrayWriteProducerKind::IndexAssignment)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_enforces_kind_index_shape() {
        assert!(ArrayElementWriteKind::Push.validate_shape(None).is_ok());
        let error = ArrayElementWriteKind::Set.validate_shape(None).unwrap_err();
        assert!(error.contains(INVALID_SHAPE_TAG));
    }

    /// A literal writes any Text its element evaluation made, only through its
    /// own producer. The public readers still take a static Text alone.
    #[test]
    fn a_literal_writes_fixed_and_computed_text() {
        use ArrayElementWriteKind::{LiteralAppend, Push};
        use ArrayWriteProducerKind::{Literal, MethodCall};
        let text = |operand| ArrayElementWriteValueV1::Text(operand);
        let fixed = text(StringInvokeOperand::StaticText { utf8: "p".into() });
        let owned = text(StringInvokeOperand::OwnedString(ValueId::new(1)));
        for value in [&fixed, &owned] {
            assert!(value.valid_for(LiteralAppend, Literal, None));
            assert!(value.valid_for(Push, MethodCall, None));
            assert!(!value.valid_for(LiteralAppend, MethodCall, None));
            assert!(!value.valid_for(Push, Literal, None));
            assert!(!value.valid_for(LiteralAppend, Literal, Some(ValueId::new(2))));
        }
        let number = text(StringInvokeOperand::NormalInteger(ValueId::new(1)));
        assert!(!number.valid_for(LiteralAppend, Literal, None));
        let carrier = ArrayElementWriteValueV1::DynamicCarrier(ValueId::new(1));
        assert!(!carrier.valid_for(LiteralAppend, Literal, None));
        assert!(carrier.valid_for(Push, MethodCall, None));
    }
}
