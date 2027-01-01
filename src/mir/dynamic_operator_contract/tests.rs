use super::issuer::{issue_dynamic_operator_execution_envelope_v1, DynamicOperatorEnvelopeIssueV1};
use super::model::{
    DynamicOperatorControlV1, DynamicOperatorEffectV1, DynamicOperatorFaultV1,
    DynamicOperatorInputAccessV1, DynamicOperatorOrderingV1, DynamicOperatorSuspensionV1,
};
use super::*;
use crate::mir::dynamic_carrier_contract::DynamicCarrierLifecycleObligationV1;

fn issue(
    family: DynamicOperatorFamilyV1,
    left: DynamicOperatorValueClassV1,
    right: DynamicOperatorValueClassV1,
) -> Result<&'static VerifiedDynamicOperatorExecutionEnvelopeV1, DynamicOperatorEnvelopeIssueV1> {
    issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(family, left, right))
}

#[test]
fn add_issues_complete_owned_result_contracts() {
    use DynamicOperatorNormalResultV1::{OwnedStringValue, SelfContainedNonAliasingDynamicCarrier};
    use DynamicOperatorValueClassV1::{Dynamic, NormalInteger, String, I64};
    for (left, right, result) in [
        (Dynamic, I64, SelfContainedNonAliasingDynamicCarrier),
        (String, String, OwnedStringValue),
        (String, NormalInteger, OwnedStringValue),
        (String, Dynamic, OwnedStringValue),
    ] {
        let envelope = issue(DynamicOperatorFamilyV1::Add, left, right).unwrap();

        assert_eq!(envelope.effect(), DynamicOperatorEffectV1::OpaqueObservable);
        assert_eq!(
            envelope.ordering(),
            DynamicOperatorOrderingV1::SynchronousNonDetached
        );
        assert_eq!(
            envelope.suspension(),
            DynamicOperatorSuspensionV1::MaySuspend
        );
        assert_eq!(
            envelope.control(),
            DynamicOperatorControlV1::ExpressionBounded
        );
        assert_eq!(
            envelope.input_access(),
            DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation
        );
        assert_eq!(envelope.normal_result(), result);
        assert_eq!(
            envelope.fault(),
            DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind
        );
        assert_eq!(
            envelope.lifecycle(),
            Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded)
        );
        assert_eq!(
            envelope.domain(),
            DynamicOperatorDomainV1::new(DynamicOperatorFamilyV1::Add, left, right)
        );
    }
}

#[test]
fn dynamic_less_and_mixed_string_comparisons_keep_complete_contracts() {
    let dynamic = DynamicOperatorValueClassV1::Dynamic;
    let string = DynamicOperatorValueClassV1::String;
    let i64 = DynamicOperatorValueClassV1::I64;
    for (left, right) in [
        (dynamic, dynamic),
        (dynamic, i64),
        (i64, dynamic),
        (dynamic, string),
        (string, dynamic),
    ] {
        let envelope = issue(DynamicOperatorFamilyV1::Less, left, right).unwrap();
        assert_eq!(
            envelope.normal_result(),
            DynamicOperatorNormalResultV1::TrivialBool
        );
        assert_eq!(envelope.domain(), DynamicOperatorDomainV1::new(DynamicOperatorFamilyV1::Less, left, right));
        assert_eq!(envelope.lifecycle(), None);
        assert_eq!(
            envelope.fault(),
            DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind
        );
    }

    for family in [
        DynamicOperatorFamilyV1::Equal,
        DynamicOperatorFamilyV1::NotEqual,
        DynamicOperatorFamilyV1::Greater,
        DynamicOperatorFamilyV1::GreaterEqual,
        DynamicOperatorFamilyV1::LessEqual,
    ] {
        for (left, right) in [(dynamic, string), (string, dynamic)] {
            let envelope = issue(family, left, right).unwrap();
            assert_eq!(envelope.domain(), DynamicOperatorDomainV1::new(family, left, right));
            assert_eq!(envelope.normal_result(), DynamicOperatorNormalResultV1::TrivialBool);
            assert_eq!(envelope.lifecycle(), None);
            assert_eq!(
                envelope.suspension(),
                if matches!(family, DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual) {
                    DynamicOperatorSuspensionV1::NonSuspending
                } else {
                    DynamicOperatorSuspensionV1::MaySuspend
                }
            );
            assert_eq!(
                envelope.fault(),
                if matches!(family, DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual) {
                    DynamicOperatorFaultV1::MalformedCarrierBeforeResultNoOperandMutationNoRebind
                } else {
                    DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind
                }
            );
        }
    }
}

/// The bounded borrowed-value/null equality: one envelope in either
/// operand order, TrivialBool result, read-only operands, no suspension
/// and no lifecycle obligation — Null is the only kind answering true.
#[test]
fn equal_dynamic_null_issues_non_suspending_trivial_bool() {
    for (left, right) in [
        (
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::Null,
        ),
        (
            DynamicOperatorValueClassV1::Null,
            DynamicOperatorValueClassV1::Dynamic,
        ),
    ] {
        let envelope = issue(DynamicOperatorFamilyV1::Equal, left, right).unwrap();
        assert_eq!(
            envelope.normal_result(),
            DynamicOperatorNormalResultV1::TrivialBool
        );
        assert_eq!(envelope.lifecycle(), None);
        assert_eq!(
            envelope.suspension(),
            DynamicOperatorSuspensionV1::NonSuspending
        );
        assert_eq!(
            envelope.input_access(),
            DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation
        );
        assert_eq!(
            envelope.fault(),
            DynamicOperatorFaultV1::NoSourceFault
        );
    }
    // This null envelope grants neither unrestricted tagged equality nor a
    // comparison between null and an exact numeric value.
    for (left, right) in [
        (
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::Dynamic,
        ),
        (
            DynamicOperatorValueClassV1::I64,
            DynamicOperatorValueClassV1::Null,
        ),
        (
            DynamicOperatorValueClassV1::Null,
            DynamicOperatorValueClassV1::NormalInteger,
        ),
    ] {
        assert_eq!(
            issue(DynamicOperatorFamilyV1::Equal, left, right),
            Err(DynamicOperatorEnvelopeIssueV1::UnsupportedDomain)
        );
    }
}

#[test]
fn unsupported_domains_fail_without_fallback() {
    for domain in [
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::Null,
        ),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::I64,
        ),
        (
            DynamicOperatorFamilyV1::Add,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::String,
        ),
        (
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::String,
            DynamicOperatorValueClassV1::String,
        ),
        (
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::Dynamic,
            DynamicOperatorValueClassV1::I64,
        ),
        (
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::I64,
            DynamicOperatorValueClassV1::I64,
        ),
        (
            DynamicOperatorFamilyV1::Mul,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::Null,
        ),
    ] {
        assert_eq!(
            issue(domain.0, domain.1, domain.2),
            Err(DynamicOperatorEnvelopeIssueV1::UnsupportedDomain)
        );
    }
}

/// A `+` with a Dynamic side that is not a String left is decided at run time.
#[test]
fn dynamic_add_pairs_issue_one_checked_carrier_contract() {
    use DynamicOperatorValueClassV1 as Class;
    for (left, right) in [
        (Class::Dynamic, Class::I64),
        (Class::I64, Class::Dynamic),
        (Class::Dynamic, Class::String),
        (Class::Dynamic, Class::Dynamic),
    ] {
        let envelope = issue(DynamicOperatorFamilyV1::Add, left, right).unwrap();
        assert_eq!(envelope.normal_result(),
            DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier);
        assert_eq!(envelope.lifecycle(),
            Some(DynamicCarrierLifecycleObligationV1::EndExactlyOnceUnlessForwarded));
    }
}

#[test]
fn checked_integer_arithmetic_produces_fresh_result_under_one_complete_contract() {
    for family in [DynamicOperatorFamilyV1::Add, DynamicOperatorFamilyV1::Mul] {
        let domain = DynamicOperatorDomainV1::new(
            family,
            DynamicOperatorValueClassV1::NormalInteger,
            DynamicOperatorValueClassV1::NormalInteger,
        );
        let envelope = issue_dynamic_operator_execution_envelope_v1(domain).unwrap();
        assert!(std::ptr::eq(
            envelope,
            issue_dynamic_operator_execution_envelope_v1(domain).unwrap()
        ));
        assert_eq!(envelope.domain(), domain);
        assert_eq!(
            envelope.normal_result(),
            DynamicOperatorNormalResultV1::NormalInteger
        );
        assert_eq!(
            envelope.input_access(),
            DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation
        );
        assert_eq!(
            envelope.ordering(),
            DynamicOperatorOrderingV1::SynchronousNonDetached
        );
        assert_eq!(
            envelope.suspension(),
            DynamicOperatorSuspensionV1::MaySuspend
        );
        assert_eq!(
            envelope.control(),
            DynamicOperatorControlV1::ExpressionBounded
        );
        assert_eq!(envelope.effect(), DynamicOperatorEffectV1::OpaqueObservable);
        assert_eq!(
            envelope.fault(),
            DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind
        );
        assert_eq!(envelope.lifecycle(), None);
    }
}

#[test]
fn module_contains_no_partial_or_physical_authority() {
    let model = include_str!("model.rs");
    let issuer = include_str!("issuer.rs");
    for forbidden in [
        "dynamic_invocation_contract",
        "LoopRecipe",
        "MirType",
        "ValueId",
        "BasicBlockId",
        "provider",
        "runtime tag",
        "retry",
        "fallback",
    ] {
        assert!(!model.contains(forbidden), "model contains {forbidden}");
        assert!(!issuer.contains(forbidden), "issuer contains {forbidden}");
    }
    assert!(!model.contains("pub(crate) const fn sealed"));
}

#[test]
fn checked_comparisons_preserve_complete_borrowed_normal_fault_contract() {
    for domain in [DynamicOperatorValueClassV1::NormalInteger, DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::String]
        .into_iter().flat_map(|class| [
            DynamicOperatorFamilyV1::Equal,
            DynamicOperatorFamilyV1::NotEqual,
            DynamicOperatorFamilyV1::Less,
            DynamicOperatorFamilyV1::Greater,
            DynamicOperatorFamilyV1::GreaterEqual,
            DynamicOperatorFamilyV1::LessEqual,
        ].map(|family| DynamicOperatorDomainV1::new(family, class, class)))
        .chain([DynamicOperatorFamilyV1::Equal, DynamicOperatorFamilyV1::NotEqual]
            .map(|family| DynamicOperatorDomainV1::new(family,
                DynamicOperatorValueClassV1::Bool, DynamicOperatorValueClassV1::Bool)))
    {
        let envelope = issue_dynamic_operator_execution_envelope_v1(domain).unwrap();
        assert!(std::ptr::eq(
            envelope,
            issue_dynamic_operator_execution_envelope_v1(domain).unwrap()
        ));
        assert_eq!(envelope.domain(), domain);
        assert_eq!(envelope.effect(), DynamicOperatorEffectV1::OpaqueObservable);
        assert_eq!(
            envelope.ordering(),
            DynamicOperatorOrderingV1::SynchronousNonDetached
        );
        let exact = domain.left() != DynamicOperatorValueClassV1::NormalInteger;
        assert_eq!(envelope.suspension(), if exact {
            DynamicOperatorSuspensionV1::NonSuspending
        } else { DynamicOperatorSuspensionV1::MaySuspend });
        assert_eq!(
            envelope.control(),
            DynamicOperatorControlV1::ExpressionBounded
        );
        assert_eq!(
            envelope.input_access(),
            DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation
        );
        assert_eq!(
            envelope.normal_result(),
            DynamicOperatorNormalResultV1::TrivialBool
        );
        assert_eq!(envelope.fault(), if exact {
            DynamicOperatorFaultV1::NoSourceFault
        } else { DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind });
        assert_eq!(envelope.lifecycle(), None);
    }
}

#[test]
fn checked_comparisons_refuse_every_other_operand_domain() {
    let classes = [
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::String,
        DynamicOperatorValueClassV1::I64,
        DynamicOperatorValueClassV1::NormalInteger,
        DynamicOperatorValueClassV1::Null,
        DynamicOperatorValueClassV1::Bool,
    ];
    for family in [
        DynamicOperatorFamilyV1::Equal,
        DynamicOperatorFamilyV1::NotEqual,
        DynamicOperatorFamilyV1::Less,
        DynamicOperatorFamilyV1::Greater,
        DynamicOperatorFamilyV1::GreaterEqual,
        DynamicOperatorFamilyV1::LessEqual,
    ] {
        for left in classes {
            for right in classes {
                if matches!(
                    (left, right),
                    (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::I64)
                        | (DynamicOperatorValueClassV1::I64, DynamicOperatorValueClassV1::Dynamic)
                ) && matches!(family, DynamicOperatorFamilyV1::Less | DynamicOperatorFamilyV1::Greater
                    | DynamicOperatorFamilyV1::LessEqual | DynamicOperatorFamilyV1::GreaterEqual)
                {
                    let envelope = issue(family, left, right).unwrap();
                    assert_eq!(envelope.domain(), DynamicOperatorDomainV1::new(family, left, right));
                    assert_eq!(envelope.normal_result(), DynamicOperatorNormalResultV1::TrivialBool);
                    assert_eq!(envelope.input_access(), DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation);
                    assert_eq!(envelope.fault(), DynamicOperatorFaultV1::TypeErrorBeforeResultNoOperandMutationNoRebind);
                    assert_eq!(envelope.suspension(), DynamicOperatorSuspensionV1::MaySuspend);
                    assert_eq!(envelope.lifecycle(), None);
                    continue;
                }
                use DynamicOperatorValueClassV1::{Bool, Dynamic, I64};
                if matches!(family, DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual)
                    && matches!((left, right), (Dynamic, I64 | Bool) | (I64 | Bool, Dynamic))
                {
                    let envelope = issue(family, left, right).unwrap();
                    assert_eq!(envelope.domain(), DynamicOperatorDomainV1::new(family, left, right));
                    assert_eq!(envelope.normal_result(), DynamicOperatorNormalResultV1::TrivialBool);
                    assert_eq!(envelope.input_access(), DynamicOperatorInputAccessV1::BorrowedNoEscapeForOperation);
                    assert_eq!(envelope.fault(),
                        DynamicOperatorFaultV1::MalformedCarrierBeforeResultNoOperandMutationNoRebind);
                    assert_eq!(envelope.suspension(), DynamicOperatorSuspensionV1::NonSuspending);
                    assert_eq!(envelope.lifecycle(), None);
                    continue;
                }
                if matches!(left, DynamicOperatorValueClassV1::NormalInteger | DynamicOperatorValueClassV1::I64 | DynamicOperatorValueClassV1::String) && right == left {
                    continue;
                }
                if left == DynamicOperatorValueClassV1::Bool && right == left
                    && matches!(family, DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual) {
                    continue;
                }
                // Retain the independently supported Dynamic domains. They
                // never grant the checked NormalInteger operand view.
                if (family == DynamicOperatorFamilyV1::Equal
                    && matches!((left, right),
                        (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::Null)
                        | (DynamicOperatorValueClassV1::Null, DynamicOperatorValueClassV1::Dynamic)))
                    || (matches!(family, DynamicOperatorFamilyV1::Equal | DynamicOperatorFamilyV1::NotEqual
                        | DynamicOperatorFamilyV1::Less | DynamicOperatorFamilyV1::Greater
                        | DynamicOperatorFamilyV1::GreaterEqual | DynamicOperatorFamilyV1::LessEqual)
                        && matches!((left, right),
                            (DynamicOperatorValueClassV1::Dynamic, DynamicOperatorValueClassV1::String)
                            | (DynamicOperatorValueClassV1::String, DynamicOperatorValueClassV1::Dynamic)))
                    || (family == DynamicOperatorFamilyV1::Less
                        && left == DynamicOperatorValueClassV1::Dynamic
                        && right == DynamicOperatorValueClassV1::Dynamic)
                {
                    assert_ne!(issue(family, left, right).unwrap().domain().left(),
                        DynamicOperatorValueClassV1::NormalInteger);
                    continue;
                }
                assert_eq!(
                    issue(family, left, right),
                    Err(DynamicOperatorEnvelopeIssueV1::UnsupportedDomain),
                    "{family:?} {left:?}/{right:?}"
                );
            }
        }
    }
    let general_less = issue(
        DynamicOperatorFamilyV1::Less,
        DynamicOperatorValueClassV1::Dynamic,
        DynamicOperatorValueClassV1::Dynamic,
    )
    .unwrap();
    assert_eq!(
        general_less.domain().family(),
        DynamicOperatorFamilyV1::Less
    );
    assert_ne!(
        general_less.domain().left(),
        DynamicOperatorValueClassV1::NormalInteger
    );
}

#[test]
fn the_law_lets_a_dynamic_left_side_join_any_non_null_side() {
    use OperandKindV1::{Bool, Dynamic, Float, Null, Reference, String, I64};
    use OperatorLawV1::{Allowed, RuntimeCheck, TypeError};
    let add = |left, right| operator_law_v1(OperatorUseV1::Binary(BinaryRuleV1::Add, left, right));
    // types.md 4.1: the Dynamic value may be a String at run time.
    for right in [Bool, Reference] {
        assert_eq!(add(Dynamic, right), RuntimeCheck(String), "{right:?}");
    }
    assert_eq!(add(Dynamic, Float), RuntimeCheck(Dynamic));
    assert_eq!(add(Dynamic, Null), TypeError);
    // A right-hand Dynamic and a non-String left side keep their answers.
    for left in [Bool, Null, Reference] {
        assert_eq!(add(left, Dynamic), TypeError, "{left:?}");
    }
    assert_eq!(add(I64, Bool), TypeError);
    assert_eq!(add(I64, String), TypeError);
    assert_eq!(add(String, Bool), Allowed(String));
}
