//! Typed eager-expression values and source-qualified non-owning read transport.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionReferenceV1 as Reference, NullableResultReferenceV1,
};

/// Internal evaluation values keep Bool separate from String/I64 operands.
/// Conversion borrows an existing domain; it never casts or stringifies Bool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EvaluatedExpressionValueV1 {
    Operand(Operand),
    Bool(ValueId),
    /// A source-qualified non-owning reference or sentinel, never a numeric/String operand.
    BoxReference(EvaluatedBoxReferenceV1),
    Null(ValueId),
    /// A Float literal or Float Local: carried and displayed, never computed.
    Float(ValueId),
}
impl From<Operand> for EvaluatedExpressionValueV1 {
    fn from(value: Operand) -> Self {
        Self::Operand(value)
    }
}
impl EvaluatedExpressionValueV1 {
    pub(in crate::mir) fn as_operand(&self) -> Result<&Operand, String> {
        match self {
            Self::Operand(value) => Ok(value),
            Self::Bool(_) | Self::BoxReference(_) | Self::Null(_) | Self::Float(_) => {
                Err(freeze("expression/scalar-continuation-result"))
            }
        }
    }
    /// The operand `print` consumes for this root value. A missing value has
    /// one display text.
    pub(in crate::mir) fn print_operand_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    ) -> Result<Operand, String> {
        let operand = match self {
            Self::Bool(value) => Operand::NormalBool(*value),
            Self::Float(value) => Operand::NormalFloat(*value),
            Self::Null(_) => Operand::StaticText { utf8: "null".into() },
            _ => frame.display_operand_v1(frame.source().nodes()[0].site(), self.as_operand()?.clone()),
        };
        Ok(frame.borrowed_carrier_operand_v1(0, &operand))
    }
    /// An operand of a binary node; String addition displays a Bool on its right.
    pub(in crate::mir) fn binary_operand_v1(&self) -> Result<Operand, String> {
        match self {
            Self::Bool(value) => Ok(Operand::NormalBool(*value)),
            Self::Float(value) => Ok(Operand::NormalFloat(*value)),
            _ => self.as_operand().cloned(),
        }
    }
    pub(in crate::mir) fn owned_carrier_operand_v1(
        &self,
        frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    ) -> Result<crate::mir::instruction::DynamicMaterializationOperandV1, String> {
        use crate::mir::{callable_result_representation::NormalReturnValueV1 as Normal,
            instruction::DynamicMaterializationOperandV1 as ResultOperand};
        match (frame.scalar_carrier_return_v1(), self) {
            (Some(Normal::I64), Self::Operand(Operand::NormalInteger(value))) => Ok(ResultOperand::I64(*value)),
            (Some(Normal::Bool), Self::Bool(value)) => Ok(ResultOperand::Bool(*value)),
            (Some(Normal::Null), Self::Null(value)) => Ok(ResultOperand::Null(*value)),
            (None, Self::Operand(Operand::Dynamic(value))) if frame.materialized_dynamic_read_v1().is_some() =>
                Ok(ResultOperand::Tagged(*value)),
            (None, Self::Operand(value)) if frame.is_literal_carrier_v1() => value.value()
                .map(ResultOperand::StaticText)
                .ok_or_else(|| freeze("expression/return-carrier-origin")),
            _ => Err(freeze("expression/return-carrier-origin")),
        }
    }

    pub(in crate::mir) fn value(&self) -> Option<ValueId> {
        match self {
            Self::Operand(value) => value.value(),
            Self::Bool(value) | Self::Null(value) | Self::Float(value) => Some(*value),
            Self::BoxReference(value) => Some(value.value()),
        }
    }
}

/// Ownership is value data, separate from its source origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EvaluatedBoxReferenceV1 {
    value: ValueId,
    ownership: BoxReferenceOwnershipV1,
    origin: BoxReferenceOriginV1,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BoxReferenceOwnershipV1 {
    Borrowed(BoxReferenceSupportV1),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxReferenceOriginV1 {
    Local,
    Field,
    Call,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BoxReferenceSupportV1 {
    Alias(Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionOperationLoanV1>),
    DeclaredFrom(crate::mir::resolved_semantics::home_new_prefix::DeclaredReadValueV1),
    Field(Rc<crate::mir::normal_callable_semantic_package::LocalFieldReadSourceV1>),
    /// A direct read of the one live Home of a Local.
    DirectHome(crate::mir::resolved_semantics::home_new_prefix::DirectLocalReadV1),
}
impl EvaluatedBoxReferenceV1 {
    pub(in crate::mir) fn value(&self) -> ValueId {
        self.value
    }
    pub(in crate::mir) fn field_source(
        &self,
    ) -> Option<&Rc<crate::mir::normal_callable_semantic_package::LocalFieldReadSourceV1>> {
        match &self.ownership {
            BoxReferenceOwnershipV1::Borrowed(BoxReferenceSupportV1::Field(source)) => Some(source),
            _ => None,
        }
    }
}
impl EvaluatedExpressionValueV1 {
    /// The value of a `ExpressionReadDemandV1::Declared` read.
    pub(in crate::mir) fn declared_value_v1(value: ValueId, reference: &Reference) -> Result<Self, String> {
        Ok(match reference {
            Reference::Direct(read) if read.acquisition.is_none() => Self::Null(value),
            Reference::FloatLocal(_) => Self::Float(value),
            reference => Self::borrowed_reference_v1(value, reference)?,
        })
    }
    pub(in crate::mir) fn borrowed_reference_v1(
        value: ValueId,
        reference: &Reference,
    ) -> Result<Self, String> {
        let (support, origin) = match reference {
            Reference::Alias(loan) => (
                BoxReferenceSupportV1::Alias(Rc::clone(loan)),
                BoxReferenceOriginV1::Local,
            ),
            Reference::NullableResult(NullableResultReferenceV1::DeclaredFrom(read)) => (
                BoxReferenceSupportV1::DeclaredFrom(read.clone()),
                BoxReferenceOriginV1::Call,
            ),
            Reference::Direct(read) if read.acquisition.is_some() => (
                BoxReferenceSupportV1::DirectHome(read.clone()),
                BoxReferenceOriginV1::Local,
            ),
            _ => return Err(freeze("expression/reference-source-node")),
        };
        Ok(Self::BoxReference(EvaluatedBoxReferenceV1 {
            value,
            ownership: BoxReferenceOwnershipV1::Borrowed(support),
            origin,
        }))
    }
    pub(in crate::mir) fn field_read_v1(
        value: ValueId,
        source: &Rc<crate::mir::normal_callable_semantic_package::LocalFieldReadSourceV1>,
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
    ) -> Self {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        if frame.class(node) == Some(Leaf::Value(Class::BoxReference)) {
            Self::BoxReference(EvaluatedBoxReferenceV1 {
                value,
                ownership: BoxReferenceOwnershipV1::Borrowed(BoxReferenceSupportV1::Field(
                    Rc::clone(source),
                )),
                origin: BoxReferenceOriginV1::Field,
            })
        } else if matches!(
            source.result(),
            crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1::Text(_)
        ) {
            Operand::OwnedString(value).into()
        } else {
            Operand::NormalInteger(value).into()
        }
    }
}

impl ExpressionReferenceReadV1 {
    pub(in crate::mir) fn declared_read_value_v1(
        &self,
        frame: &CheckedExpressionEvaluationV1,
        node: usize,
        context: CallValidationContextV1<'_>,
    ) -> Result<ValueId, String> {
        let reference = frame
            .references()
            .get(&node)
            .ok_or_else(|| freeze("expression/reference-source-node"))?;
        if !reference.matches_node(frame.source(), node) {
            return Err(freeze("expression/reference-source-node"));
        }
        if let Reference::Alias(_) | Reference::Direct(_) | Reference::FloatLocal(_) = reference {
            let initialized = self
                .exact_read_v1()
                .binding_observation_v2()
                .loan_current_value_v1(reference.binding())?;
            if self.definition().and_then(|(_, row)| row.dst_value()) != Some(initialized) {
                return Err(freeze("expression/reference-source-node"));
            }
            return self
                .exact_read_v1()
                .value_for(
                    frame.source().owner(),
                    frame.source().nodes()[node].site().node(),
                    reference.binding(),
                )
                .map_err(|error| error.to_string());
        }
        let Reference::NullableResult(NullableResultReferenceV1::DeclaredFrom(view)) = reference
        else {
            return Err(freeze("expression/reference-source-node"));
        };
        let (value, normal) = context.declared_value_read_v1(view, self.exact_read_v1())?;
        if self.definition() != Some(&normal) {
            return Err(freeze("expression/reference-source-node"));
        }
        Ok(value)
    }
}
