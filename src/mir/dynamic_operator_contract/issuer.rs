use crate::mir::dynamic_carrier_contract::DynamicCarrierLifecycleObligationV1;

use super::{
    DynamicOperatorDomainV1, DynamicOperatorFamilyV1, DynamicOperatorFaultV1,
    DynamicOperatorNormalResultV1, DynamicOperatorSuspensionV1, DynamicOperatorValueClassV1,
    VerifiedDynamicOperatorExecutionEnvelopeV1,
};

/// `+` with a Dynamic side decides integer addition or concatenation at run
/// time; its Normal value is always one independent carrier.
const fn checked_dynamic_add_v1(
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> VerifiedDynamicOperatorExecutionEnvelopeV1 {
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(DynamicOperatorFamilyV1::Add, left, right),
        DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    )
}
const ADD_DYNAMIC_I64: VerifiedDynamicOperatorExecutionEnvelopeV1 = checked_dynamic_add_v1(
    DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::I64);
const ADD_I64_DYNAMIC: VerifiedDynamicOperatorExecutionEnvelopeV1 = checked_dynamic_add_v1(
    DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::Dynamic);
const ADD_DYNAMIC_STRING: VerifiedDynamicOperatorExecutionEnvelopeV1 = checked_dynamic_add_v1(
    DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::String);
const ADD_DYNAMIC_DYNAMIC: VerifiedDynamicOperatorExecutionEnvelopeV1 = checked_dynamic_add_v1(
    DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Dynamic);

const SUB_DYNAMIC_I64: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Sub,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::I64,
        ),
        DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

const ADD_STRING_STRING: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::String,
        ),
        DynamicOperatorNormalResultV1::OwnedStringValue,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

const ADD_STRING_NORMAL_INTEGER: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::NormalInteger,
        ),
        DynamicOperatorNormalResultV1::OwnedStringValue,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

/// An exact Bool displays as its language spelling; the result is a fresh String.
const ADD_STRING_BOOL: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Bool,
        ),
        DynamicOperatorNormalResultV1::OwnedStringValue,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

/// An exact Float displays by the same table as every other Float.
const ADD_STRING_FLOAT: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Float,
        ),
        DynamicOperatorNormalResultV1::OwnedStringValue,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

const ADD_STRING_DYNAMIC: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Dynamic,
        ),
        DynamicOperatorNormalResultV1::OwnedStringValue,
        DynamicOperatorSuspensionV1::MaySuspend,
        Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded),
    );

/// Exact scalar operands use their existing language comparison laws.
/// The source class and family stay attached to the complete borrowed contract.
const fn exact_comparison(family: DynamicOperatorFamilyV1, class: DynamicOperatorValueClassV1) -> VerifiedDynamicOperatorExecutionEnvelopeV1 {
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed_with_fault(
        DynamicOperatorDomainV1::new(family, class, class),
        DynamicOperatorNormalResultV1::TrivialBool,
        DynamicOperatorSuspensionV1::NonSuspending,
        None,
        DynamicOperatorFaultV1::NoSourceFault,
    )
}
const STRING_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 6] = [
    exact_comparison(DynamicOperatorFamilyV1::Equal, DynamicOperatorValueClassV1::String),
    exact_comparison(DynamicOperatorFamilyV1::NotEqual, DynamicOperatorValueClassV1::String),
    exact_comparison(DynamicOperatorFamilyV1::Less, DynamicOperatorValueClassV1::String),
    exact_comparison(DynamicOperatorFamilyV1::Greater, DynamicOperatorValueClassV1::String),
    exact_comparison(DynamicOperatorFamilyV1::GreaterEqual, DynamicOperatorValueClassV1::String),
    exact_comparison(DynamicOperatorFamilyV1::LessEqual, DynamicOperatorValueClassV1::String),
];

const I64_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 6] = [
    exact_comparison(DynamicOperatorFamilyV1::Equal, DynamicOperatorValueClassV1::I64),
    exact_comparison(DynamicOperatorFamilyV1::NotEqual, DynamicOperatorValueClassV1::I64),
    exact_comparison(DynamicOperatorFamilyV1::Less, DynamicOperatorValueClassV1::I64),
    exact_comparison(DynamicOperatorFamilyV1::Greater, DynamicOperatorValueClassV1::I64),
    exact_comparison(DynamicOperatorFamilyV1::GreaterEqual, DynamicOperatorValueClassV1::I64),
    exact_comparison(DynamicOperatorFamilyV1::LessEqual, DynamicOperatorValueClassV1::I64),
];

/// Only equality is defined for exact Boolean operands.
const BOOL_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] = [
    exact_comparison(DynamicOperatorFamilyV1::Equal, DynamicOperatorValueClassV1::Bool),
    exact_comparison(DynamicOperatorFamilyV1::NotEqual, DynamicOperatorValueClassV1::Bool),
];

const fn checked_comparison(
    family: DynamicOperatorFamilyV1,
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> VerifiedDynamicOperatorExecutionEnvelopeV1 {
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(family, left, right),
        DynamicOperatorNormalResultV1::TrivialBool,
        DynamicOperatorSuspensionV1::MaySuspend,
        None,
    )
}
const LESS_DYNAMIC_DYNAMIC: VerifiedDynamicOperatorExecutionEnvelopeV1 = checked_comparison(
    DynamicOperatorFamilyV1::Less, DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Dynamic,
);
/// Equality of two runtime-kinded values whose sources are both finite.
const FINITE_DYNAMIC_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] = [
    mixed_dynamic_comparison(DynamicOperatorFamilyV1::Equal,
        DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Dynamic),
    mixed_dynamic_comparison(DynamicOperatorFamilyV1::NotEqual,
        DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Dynamic),
];
/// The classes alone never grant this contract: the caller holds both finite
/// source proofs. Ordering is not part of it.
pub(crate) const fn issue_finite_dynamic_equality_v1(
    family: DynamicOperatorFamilyV1,
) -> Option<&'static VerifiedDynamicOperatorExecutionEnvelopeV1> {
    match comparison_index(family) {
        Some(index) if index < ORDERING_START => Some(&FINITE_DYNAMIC_EQUALITIES[index]),
        _ => None,
    }
}
/// Signed ordering has the same checked contract in either source order.
const fn mixed_integer_ordering(
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> [VerifiedDynamicOperatorExecutionEnvelopeV1; 4] {
    use DynamicOperatorFamilyV1 as Family;
    [
        checked_comparison(Family::Less, left, right),
        checked_comparison(Family::Greater, left, right),
        checked_comparison(Family::GreaterEqual, left, right),
        checked_comparison(Family::LessEqual, left, right),
    ]
}
const DYNAMIC_INTEGER_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 4] =
    mixed_integer_ordering(DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::I64);
const INTEGER_DYNAMIC_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 4] =
    mixed_integer_ordering(DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::Dynamic);

const fn mixed_dynamic_comparison(
    family: DynamicOperatorFamilyV1,
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> VerifiedDynamicOperatorExecutionEnvelopeV1 {
    let equality = matches!(
        family,
        DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual
    );
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed_with_fault(
        DynamicOperatorDomainV1::new(family, left, right),
        DynamicOperatorNormalResultV1::TrivialBool,
        if equality {
            DynamicOperatorSuspensionV1::NonSuspending
        } else {
            DynamicOperatorSuspensionV1::MaySuspend
        },
        None,
        if equality {
            DynamicOperatorFaultV1::MalformedCarrierBeforeResultNoOperandMutationNoRebind
        } else {
            DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind
        },
    )
}

const fn mixed_equalities(
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] {
    [
        mixed_dynamic_comparison(DynamicOperatorFamilyV1::Equal, left, right),
        mixed_dynamic_comparison(DynamicOperatorFamilyV1::NotEqual, left, right),
    ]
}

use DynamicOperatorValueClassV1::{Bool, Dynamic, I64};
const DYNAMIC_I64_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] =
    mixed_equalities(Dynamic, I64);
const I64_DYNAMIC_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] =
    mixed_equalities(I64, Dynamic);
const DYNAMIC_BOOL_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] =
    mixed_equalities(Dynamic, Bool);
const BOOL_DYNAMIC_EQUALITIES: [VerifiedDynamicOperatorExecutionEnvelopeV1; 2] =
    mixed_equalities(Bool, Dynamic);

const DYNAMIC_STRING_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 6] = [
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Equal,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::NotEqual,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Less,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Greater,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::GreaterEqual,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::LessEqual,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
    ),
];

const STRING_DYNAMIC_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 6] = [
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Equal,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::NotEqual,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Less,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::Greater,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::GreaterEqual,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
    mixed_dynamic_comparison(
        DynamicOperatorFamilyV1::LessEqual,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::Dynamic,
    ),
];

const ORDERING_START: usize = 2;

const fn comparison_index(family: DynamicOperatorFamilyV1) -> Option<usize> {
    match family {
        DynamicOperatorFamilyV1::Equal => Some(0),
        DynamicOperatorFamilyV1::NotEqual => Some(1),
        DynamicOperatorFamilyV1::Less => Some(ORDERING_START),
        DynamicOperatorFamilyV1::Greater => Some(ORDERING_START + 1),
        DynamicOperatorFamilyV1::GreaterEqual => Some(ORDERING_START + 2),
        DynamicOperatorFamilyV1::LessEqual => Some(ORDERING_START + 3),
        _ => None,
    }
}

/// The checked compare lends a Normal-Integer operand view: both operands
/// must prove the logical signed-integer class, and a fault arrives before
/// any result without operand mutation or rebind.
/// Inclusive checked comparison keeps the same borrowed operand and Fault
/// laws; the Boolean result does not change either operand's Integer class.
const fn checked_integer_comparison(family: DynamicOperatorFamilyV1) -> VerifiedDynamicOperatorExecutionEnvelopeV1 {
    checked_comparison(family, DynamicOperatorValueClassV1::NormalInteger, DynamicOperatorValueClassV1::NormalInteger)
}
const CHECKED_INTEGER_COMPARISONS: [VerifiedDynamicOperatorExecutionEnvelopeV1; 6] = [
    checked_integer_comparison(DynamicOperatorFamilyV1::Equal),
    checked_integer_comparison(DynamicOperatorFamilyV1::NotEqual),
    checked_integer_comparison(DynamicOperatorFamilyV1::Less),
    checked_integer_comparison(DynamicOperatorFamilyV1::Greater),
    checked_integer_comparison(DynamicOperatorFamilyV1::GreaterEqual),
    checked_integer_comparison(DynamicOperatorFamilyV1::LessEqual),
];

/// A dominated use of the same lent view: both operands must prove the
/// logical signed-integer class; the result is a fresh integer carrying
/// no borrowed identity and no lifecycle obligation.
const ADD_NORMAL_INTEGER_NORMAL_INTEGER: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::NormalInteger,
        ),
        DynamicOperatorNormalResultV1::NormalInteger,
        DynamicOperatorSuspensionV1::MaySuspend,
        None,
    );

const MUL_NORMAL_INTEGER_NORMAL_INTEGER: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::NormalInteger,
        ),
        DynamicOperatorNormalResultV1::NormalInteger,
        DynamicOperatorSuspensionV1::MaySuspend,
        None,
    );

/// The bounded borrowed-value/null equality: one operand is the borrowed
/// tagged carrier, the other the exact `null` literal producer, in either
/// source order. Equality reads the carrier kind — Null is true, every
/// well-formed non-null kind is false — never the payload as Integer, so
/// no TypeError arises for the admitted non-null kinds. The result is a
/// TrivialBool with no lifecycle obligation, and the read-only evaluation
/// completes at the expression site without suspending.
const EQUAL_DYNAMIC_NULL: VerifiedDynamicOperatorExecutionEnvelopeV1 =
    VerifiedDynamicOperatorExecutionEnvelopeV1::sealed_with_fault(
        DynamicOperatorDomainV1::new(
            DynamicOperatorFamilyV1::Equal,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::Null,
        ),
        DynamicOperatorNormalResultV1::TrivialBool,
        DynamicOperatorSuspensionV1::NonSuspending,
        None,
        DynamicOperatorFaultV1::NoSourceFault,
    );

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DynamicOperatorEnvelopeIssueV1 {
    UnsupportedDomain,
}

pub(crate) const fn issue_dynamic_operator_execution_envelope_v1(
    domain: DynamicOperatorDomainV1,
) -> Result<&'static VerifiedDynamicOperatorExecutionEnvelopeV1, DynamicOperatorEnvelopeIssueV1> {
    if let Some(index) = comparison_index(domain.family()) {
        match (domain.left(), domain.right()) {
            (Dynamic, I64) if index < ORDERING_START => return Ok(&DYNAMIC_I64_EQUALITIES[index]),
            (I64, Dynamic) if index < ORDERING_START => return Ok(&I64_DYNAMIC_EQUALITIES[index]),
            (Dynamic, Bool) if index < ORDERING_START => return Ok(&DYNAMIC_BOOL_EQUALITIES[index]),
            (Bool, Dynamic) if index < ORDERING_START => return Ok(&BOOL_DYNAMIC_EQUALITIES[index]),
            (DynamicOperatorValueClassV1::String, DynamicOperatorValueClassV1::String) => return Ok(&STRING_COMPARISONS[index]),
            (DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::I64) => return Ok(&I64_COMPARISONS[index]),
            (DynamicOperatorValueClassV1::NormalInteger, DynamicOperatorValueClassV1::NormalInteger) => return Ok(&CHECKED_INTEGER_COMPARISONS[index]),
            (DynamicOperatorValueClassV1::Bool, DynamicOperatorValueClassV1::Bool) if index < BOOL_EQUALITIES.len() => return Ok(&BOOL_EQUALITIES[index]),
            (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::String) => return Ok(&DYNAMIC_STRING_COMPARISONS[index]),
            (DynamicOperatorValueClassV1::String, DynamicOperatorValueClassV1::Dynamic) => return Ok(&STRING_DYNAMIC_COMPARISONS[index]),
            (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Dynamic) if index == ORDERING_START => return Ok(&LESS_DYNAMIC_DYNAMIC),
            (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::I64) if index >= ORDERING_START => {
                return Ok(&DYNAMIC_INTEGER_COMPARISONS[index - ORDERING_START]);
            }
            (DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::Dynamic) if index >= ORDERING_START => {
                return Ok(&INTEGER_DYNAMIC_COMPARISONS[index - ORDERING_START]);
            }
            _ => {}
        }
    }
    match (domain.family(), domain.left(), domain.right()) {
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::String,
        ) => Ok(&ADD_STRING_STRING),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::NormalInteger,
        ) => Ok(&ADD_STRING_NORMAL_INTEGER),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Bool,
        ) => Ok(&ADD_STRING_BOOL),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Float,
        ) => Ok(&ADD_STRING_FLOAT),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Dynamic,
        ) => Ok(&ADD_STRING_DYNAMIC),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::I64,
        ) => Ok(&ADD_DYNAMIC_I64),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::I64,
            DynamicOperatorValueClassV1::Dynamic,
        ) => Ok(&ADD_I64_DYNAMIC),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::String,
        ) => Ok(&ADD_DYNAMIC_STRING),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::Dynamic,
        ) => Ok(&ADD_DYNAMIC_DYNAMIC),
        (
            DynamicOperatorFamilyV1::Sub,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::I64,
        ) => Ok(&SUB_DYNAMIC_I64),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::NormalInteger,
        ) => Ok(&ADD_NORMAL_INTEGER_NORMAL_INTEGER),
        (
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::NormalInteger,
        ) => Ok(&MUL_NORMAL_INTEGER_NORMAL_INTEGER),
        // The borrowed carrier and the exact null literal share one
        // envelope in either source operand order.
        (
            DynamicOperatorFamilyV1::Equal,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::Null,
        )
        | (
            DynamicOperatorFamilyV1::Equal,
            DynamicOperatorValueClassV1::Null,
            DynamicOperatorValueClassV1::Dynamic,
        ) => Ok(&EQUAL_DYNAMIC_NULL),
        _ => Err(DynamicOperatorEnvelopeIssueV1::UnsupportedDomain),
    }
}

/// The law's answer for one comparison site: permitted with its envelope;
/// refused, when both operand classes are fixed, neither is Dynamic and the
/// ordering law has no envelope for the pair; or undetermined, when a class
/// is unknown or Dynamic. Equality across classes is never refused here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ComparisonDomainVerdictV1 {
    Permitted(&'static VerifiedDynamicOperatorExecutionEnvelopeV1),
    Refused {
        family: DynamicOperatorFamilyV1,
        left: DynamicOperatorValueClassV1,
        right: DynamicOperatorValueClassV1,
    },
    Undetermined,
}

pub(crate) fn comparison_domain_verdict_v1(
    family: DynamicOperatorFamilyV1,
    left: Option<DynamicOperatorValueClassV1>,
    right: Option<DynamicOperatorValueClassV1>,
) -> ComparisonDomainVerdictV1 {
    let (Some(left), Some(right)) = (left, right) else {
        return ComparisonDomainVerdictV1::Undetermined;
    };
    match issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(family, left, right)) {
        Ok(envelope) => ComparisonDomainVerdictV1::Permitted(envelope),
        Err(_) if comparison_index(family).is_some_and(|index| index >= ORDERING_START)
            && left != DynamicOperatorValueClassV1::Dynamic
            && right != DynamicOperatorValueClassV1::Dynamic =>
            ComparisonDomainVerdictV1::Refused { family, left, right },
        Err(_) => ComparisonDomainVerdictV1::Undetermined,
    }
}
