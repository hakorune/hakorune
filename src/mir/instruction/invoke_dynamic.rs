//! Source-issued Dynamic invocation.
//!
//! The opaque carrier is a separate value class from tagged Dynamic input.
//! Runtime dispatch remains responsible for exact provider selection.

use crate::mir::ValueId;

pub use hakorune_mir_ir::DynamicInvocationOperandV1;

/// Input to the existing checked carrier acquisition. Scalar forms name
/// the SSA definition whose language kind must survive the acquisition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMaterializationOperandV1 {
    Tagged(ValueId),
    I64(ValueId),
    Bool(ValueId),
    Null(ValueId),
    StaticText(ValueId),
}

impl DynamicMaterializationOperandV1 {
    pub(crate) fn for_constant(value: ValueId, constant: &crate::mir::ConstValue) -> Option<Self> {
        use crate::mir::ConstValue;
        Some(match constant {
            ConstValue::Integer(_) => Self::I64(value),
            ConstValue::Bool(_) => Self::Bool(value),
            ConstValue::Null => Self::Null(value),
            ConstValue::String(_) => Self::StaticText(value),
            _ => return None,
        })
    }

    pub(crate) fn scalar_wire_kind(&self) -> Option<&'static str> {
        match self {
            Self::Tagged(_) => None,
            Self::I64(_) => Some("i64"),
            Self::Bool(_) => Some("bool"),
            Self::Null(_) => Some("null"),
            Self::StaticText(_) => Some("static_text"),
        }
    }

    pub(crate) fn value(&self) -> ValueId {
        match self {
            Self::Tagged(value) | Self::I64(value) | Self::Bool(value) | Self::Null(value)
            | Self::StaticText(value) => *value,
        }
    }

    pub(super) fn rewrite_value(&mut self, rewrite: impl FnOnce(&mut ValueId)) {
        match self {
            Self::Tagged(value) | Self::I64(value) | Self::Bool(value) | Self::Null(value)
            | Self::StaticText(value) => rewrite(value),
        }
    }
}

/// The published physical format already admits a live carrier in an Invoke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DynamicCallOperandV1 {
    Original(DynamicInvocationOperandV1),
    Carrier(ValueId),
}

impl DynamicCallOperandV1 {
    pub(crate) fn for_receiver(
        target: &crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1,
        value: ValueId,
    ) -> Self {
        if target.carrier_receiver_v1().is_some() {
            Self::Carrier(value)
        } else {
            DynamicInvocationOperandV1::TaggedDynamic(value).into()
        }
    }

    pub(crate) fn borrowed_text(&self) -> Option<&super::StringInvokeOperand> {
        match self {
            Self::Original(DynamicInvocationOperandV1::BorrowedText(operand)) => Some(operand),
            _ => None,
        }
    }

    pub(crate) fn tagged_value(&self) -> Option<ValueId> {
        match self {
            Self::Original(DynamicInvocationOperandV1::TaggedDynamic(value)) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn value(&self) -> Option<ValueId> {
        match self {
            Self::Original(operand) => operand.value(),
            Self::Carrier(value) => Some(*value),
        }
    }

    fn rewrite_value(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::Original(operand) => operand.rewrite_value(rewrite),
            Self::Carrier(value) => rewrite(value),
        }
    }
}

impl From<DynamicInvocationOperandV1> for DynamicCallOperandV1 {
    fn from(value: DynamicInvocationOperandV1) -> Self {
        Self::Original(value)
    }
}

impl serde::Serialize for DynamicCallOperandV1 {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Original(operand) => operand.serialize(serializer),
            Self::Carrier(value) => serde_json::json!({
                "kind": "dynamic_carrier",
                "value": value.as_u32(),
            }).serialize(serializer),
        }
    }
}

/// A selector and ordered actuals retained from one admitted source call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicInvocationOperationV1 {
    selector: Box<str>,
    receiver: DynamicCallOperandV1,
    arguments: Box<[DynamicCallOperandV1]>,
}

impl DynamicInvocationOperationV1 {
    pub(crate) fn from_source(
        source: &crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1,
        receiver: DynamicCallOperandV1,
        arguments: Vec<DynamicCallOperandV1>,
    ) -> Result<Self, String> {
        let target = source.target();
        if arguments.len() != target.dispatch().arity() as usize
            || arguments.len() != source.argument_sites().len()
        {
            return Err("[freeze:contract][dynamic-invocation/arity-drift]".into());
        }
        if receiver.borrowed_text().is_some()
            || arguments.iter().any(|argument|
                argument.borrowed_text().is_some_and(|operand| !operand.is_text()))
        {
            return Err("[freeze:contract][dynamic-invocation/text-argument-domain]".into());
        }
        Ok(Self {
            selector: target.dispatch().selector().into(),
            receiver,
            arguments: arguments.into_boxed_slice(),
        })
    }

    pub(crate) fn selector(&self) -> &str {
        &self.selector
    }
    pub(crate) fn receiver(&self) -> &DynamicCallOperandV1 {
        &self.receiver
    }
    pub(crate) fn arguments(&self) -> &[DynamicCallOperandV1] {
        &self.arguments
    }

    pub(crate) fn used_values(&self) -> Vec<ValueId> {
        std::iter::once(&self.receiver)
            .chain(self.arguments.iter())
            .filter_map(DynamicCallOperandV1::value)
            .collect()
    }

    pub(crate) fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        self.receiver.rewrite_value(&mut rewrite);
        self.arguments
            .iter_mut()
            .for_each(|argument| argument.rewrite_value(&mut rewrite));
    }
}
