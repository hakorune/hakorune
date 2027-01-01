use crate::mir::dynamic_carrier_contract::DynamicCarrierLifecycleObligationV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorFamilyV1 {
    Add,
    Sub,
    Mul,
    Less,
    Greater,
    GreaterEqual,
    LessEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorValueClassV1 {
    Dynamic,
    /// Exact immutable String value, established from original source facts.
    String,
    I64,
    /// Logical signed-integer operand proven by a checked view, never by
    /// storage spelling (`usize`/U64Bits lanes stay physical detail).
    NormalInteger,
    /// Exact source-qualified Boolean, never an integer or a truthiness view.
    Bool,
    /// Exact source Float, only ever displayed.
    Float,
    /// The exact source `null` literal producer; Integer zero and Bool
    /// false are never this class.
    Null,
}

/// A kind the language's operator rules know for one operand. An operand of
/// unknown kind has none, and its caller does not ask the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperandKindV1 {
    I64,
    Float,
    String,
    Bool,
    Null,
    Dynamic,
    /// An Array, Map or Box object.
    Reference,
}

impl From<DynamicOperatorValueClassV1> for OperandKindV1 {
    fn from(class: DynamicOperatorValueClassV1) -> Self {
        match class {
            DynamicOperatorValueClassV1::Dynamic => Self::Dynamic,
            DynamicOperatorValueClassV1::String => Self::String,
            DynamicOperatorValueClassV1::I64 | DynamicOperatorValueClassV1::NormalInteger => Self::I64,
            DynamicOperatorValueClassV1::Bool => Self::Bool,
            DynamicOperatorValueClassV1::Float => Self::Float,
            DynamicOperatorValueClassV1::Null => Self::Null,
        }
    }
}

/// The binary operators that share one kind rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BinaryRuleV1 {
    Add,
    /// `- * / %`
    Arithmetic,
    /// `& | ^ << >>`
    Bitwise,
    Ordering,
    Equality,
    /// `&&` and `||`
    Logical,
}

/// One operator with the kinds of its operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperatorUseV1 {
    Unary(crate::mir::UnaryOp, OperandKindV1),
    Binary(BinaryRuleV1, OperandKindV1, OperandKindV1),
}

/// The language's answer; the kind is the one a Normal result has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperatorLawV1 {
    Allowed(OperandKindV1),
    TypeError,
    /// It depends on a Dynamic value: checked at run time.
    RuntimeCheck(OperandKindV1),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DynamicOperatorDomainV1 {
    family: DynamicOperatorFamilyV1,
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
}

impl DynamicOperatorDomainV1 {
    pub(crate) const fn new(
        family: DynamicOperatorFamilyV1,
        left: DynamicOperatorValueClassV1,
        right: DynamicOperatorValueClassV1,
    ) -> Self {
        Self {
            family,
            left,
            right,
        }
    }

    pub(crate) const fn family(&self) -> DynamicOperatorFamilyV1 {
        self.family
    }

    pub(crate) const fn left(&self) -> DynamicOperatorValueClassV1 {
        self.left
    }

    pub(crate) const fn right(&self) -> DynamicOperatorValueClassV1 {
        self.right
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorEffectV1 {
    OpaqueObservable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorOrderingV1 {
    SynchronousNonDetached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorSuspensionV1 {
    MaySuspend,
    /// The envelope's evaluation completes at its own expression site: no
    /// allocation, dispatch or suspension point. Non-suspending equality
    /// never suspends where the unrelated Dynamic Add envelope may.
    NonSuspending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorControlV1 {
    ExpressionBounded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorInputAccessV1 {
    BorrowedNoEscapeForOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorNormalResultV1 {
    SelfContainedNonAliasingDynamicCarrier,
    /// One independently owned String result. Immutable text storage may be
    /// shared; the result never borrows an operand ownership token.
    OwnedStringValue,
    TrivialBool,
    /// A fresh logical signed-integer value produced by an arithmetic view
    /// use; it carries no borrowed identity and no lifecycle obligation.
    NormalInteger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorFaultV1 {
    /// The admitted source operation itself cannot Fault; operand effects remain separate.
    NoSourceFault,
    TypeErrorBeforeResultNoOperandMutationNoRebind,
    /// Malformed carriers Fault, but well-formed values outside the compared
    /// source class still produce the contract's ordinary equality result.
    MalformedCarrierBeforeResultNoOperandMutationNoRebind,
}

/// One complete language-wide Dynamic operator contract.
///
/// Fields are private so callers cannot pair independent semantic axes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedDynamicOperatorExecutionEnvelopeV1 {
    domain: DynamicOperatorDomainV1,
    normal_result: DynamicOperatorNormalResultV1,
    suspension: DynamicOperatorSuspensionV1,
    lifecycle: Option<DynamicCarrierLifecycleObligationV1>,
    fault: DynamicOperatorFaultV1,
    _sealed: (),
}

impl VerifiedDynamicOperatorExecutionEnvelopeV1 {
    pub(super) const fn sealed(
        domain: DynamicOperatorDomainV1,
        normal_result: DynamicOperatorNormalResultV1,
        suspension: DynamicOperatorSuspensionV1,
        lifecycle: Option<DynamicCarrierLifecycleObligationV1>,
    ) -> Self {
        Self::sealed_with_fault(
            domain,
            normal_result,
            suspension,
            lifecycle,
            DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind,
        )
    }

    pub(super) const fn sealed_with_fault(
        domain: DynamicOperatorDomainV1,
        normal_result: DynamicOperatorNormalResultV1,
        suspension: DynamicOperatorSuspensionV1,
        lifecycle: Option<DynamicCarrierLifecycleObligationV1>,
        fault: DynamicOperatorFaultV1,
    ) -> Self {
        Self {
            domain,
            normal_result,
            suspension,
            lifecycle,
            fault,
            _sealed: (),
        }
    }

    pub(crate) const fn domain(&self) -> DynamicOperatorDomainV1 {
        self.domain
    }

    pub(crate) const fn effect(&self) -> DynamicOperatorEffectV1 {
        DynamicOperatorEffectV1::OpaqueObservable
    }

    pub(crate) const fn ordering(&self) -> DynamicOperatorOrderingV1 {
        DynamicOperatorOrderingV1::SynchronousNonDetached
    }

    pub(crate) const fn suspension(&self) -> DynamicOperatorSuspensionV1 {
        self.suspension
    }

    pub(crate) const fn control(&self) -> DynamicOperatorControlV1 {
        DynamicOperatorControlV1::ExpressionBounded
    }

    pub(crate) const fn input_access(&self) -> DynamicOperatorInputAccessV1 {
        DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation
    }

    pub(crate) const fn normal_result(&self) -> DynamicOperatorNormalResultV1 {
        self.normal_result
    }

    pub(crate) const fn fault(&self) -> DynamicOperatorFaultV1 {
        self.fault
    }

    pub(crate) const fn lifecycle(&self) -> Option<DynamicCarrierLifecycleObligationV1> {
        self.lifecycle
    }
}
