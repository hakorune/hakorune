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
}

impl DynamicMaterializationOperandV1 {
    pub(crate) fn value(&self) -> ValueId {
        match self {
            Self::Tagged(value) | Self::I64(value) | Self::Bool(value) | Self::Null(value) => *value,
        }
    }

    pub(super) fn rewrite_value(&mut self, rewrite: impl FnOnce(&mut ValueId)) {
        match self {
            Self::Tagged(value) | Self::I64(value) | Self::Bool(value) | Self::Null(value) => rewrite(value),
        }
    }
}

/// A selector and ordered actuals retained from one admitted source call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicInvocationOperationV1 {
    selector: Box<str>,
    receiver: DynamicInvocationOperandV1,
    arguments: Box<[DynamicInvocationOperandV1]>,
}

impl DynamicInvocationOperationV1 {
    pub(crate) fn from_source(
        source: &crate::mir::dynamic_invocation_contract::DynamicInvocationSourceLoanV1,
        receiver: DynamicInvocationOperandV1,
        arguments: Vec<DynamicInvocationOperandV1>,
    ) -> Result<Self, String> {
        let target = source.target();
        if arguments.len() != target.dispatch().arity() as usize
            || arguments.len() != source.argument_sites().len()
        {
            return Err("[freeze:contract][dynamic-invocation/arity-drift]".into());
        }
        if matches!(receiver, DynamicInvocationOperandV1::BorrowedText(_))
            || arguments.iter().any(|argument|
                matches!(argument, DynamicInvocationOperandV1::BorrowedText(operand) if !operand.is_text()))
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
    pub(crate) fn receiver(&self) -> &DynamicInvocationOperandV1 {
        &self.receiver
    }
    pub(crate) fn arguments(&self) -> &[DynamicInvocationOperandV1] {
        &self.arguments
    }

    pub(crate) fn used_values(&self) -> Vec<ValueId> {
        std::iter::once(&self.receiver)
            .chain(self.arguments.iter())
            .filter_map(DynamicInvocationOperandV1::value)
            .collect()
    }

    pub(crate) fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        self.receiver.rewrite_value(&mut rewrite);
        self.arguments
            .iter_mut()
            .for_each(|argument| argument.rewrite_value(&mut rewrite));
    }
}
