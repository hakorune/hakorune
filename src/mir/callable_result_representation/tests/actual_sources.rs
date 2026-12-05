use crate::mir::resolved_semantics::SourcePathSegmentV1;

use super::super::{VerifiedCallableResultDispositionV1, VerifiedCallableResultEvidenceV1};
use super::support::{
    declarations, extend_current_owner_targets, key, qualified_targets, seal_with_targets, site,
    CallSiteSpecV1,
};

fn exact(requirements: &[u32]) -> VerifiedCallableResultDispositionV1 {
    VerifiedCallableResultDispositionV1::ExactI64 {
        required_i64_arguments: requirements.into(),
    }
}

#[test]
fn actual_string_helpers_and_parser_wrapper_share_one_complete_result_catalog() {
    assert_checked_integer_normal_exits();
    let source = format!(
        "{}\n{}",
        include_str!(concat!(
            "../../../../lang/src/shared/common/",
            "string_helpers.hako"
        )),
        include_str!(concat!(
            "../../../../lang/src/compiler/parser/scan/",
            "parser_string_utils_box.hako"
        )),
    );
    let declarations = declarations(&source);
    let wrapper = key(&declarations, "ParserStringUtilsBox", "skip_ws", 2);
    let to_i64 = key(&declarations, "StringHelpers", "to_i64", 1);
    let wrapper_site = site(vec![
        SourcePathSegmentV1::Body(0),
        SourcePathSegmentV1::Value,
    ]);
    let digit_site = site(vec![
        SourcePathSegmentV1::Body(12),
        SourcePathSegmentV1::LoopBody(2),
        SourcePathSegmentV1::Initializer(0),
    ]);
    let length_site = site(vec![
        SourcePathSegmentV1::Body(2),
        SourcePathSegmentV1::Initializer(0),
    ]);

    let targets = qualified_targets(
        &declarations,
        &[("StringHelpers", "StringHelpers")],
        &[CallSiteSpecV1 {
            caller_owner: "ParserStringUtilsBox",
            caller_name: "skip_ws",
            caller_arity: 2,
            site: wrapper_site.clone(),
        }],
    );
    let targets = extend_current_owner_targets(
        targets,
        &declarations,
        &[CallSiteSpecV1 {
            caller_owner: "StringHelpers",
            caller_name: "to_i64",
            caller_arity: 1,
            site: digit_site.clone(),
        }],
    );
    let results = seal_with_targets(&declarations, &targets);

    for (owner, name, arity, expected) in [
        ("StringHelpers", "skip_ws", 2, exact(&[1])),
        ("ParserStringUtilsBox", "skip_ws", 2, exact(&[1])),
        ("StringHelpers", "to_i64", 1, exact(&[])),
        ("StringHelpers", "_digit_value", 1, exact(&[])),
    ] {
        assert_eq!(
            results.disposition(&key(&declarations, owner, name, arity)),
            Some(&expected),
            "unexpected result row for {owner}.{name}/{arity}",
        );
    }

    let wrapper_row = results.call_result(&wrapper, &wrapper_site).unwrap();
    assert_eq!(
        wrapper_row.static_target_key().unwrap().owner(),
        "StringHelpers"
    );
    assert_eq!(wrapper_row.required_i64_arguments(), &[1]);

    let digit_row = results.call_result(&to_i64, &digit_site).unwrap();
    assert_eq!(
        digit_row.static_target_key().unwrap().name(),
        "_digit_value"
    );

    // Capture both dependency lists and the exact original route before the
    // borrowed target catalog expires. They must survive the consuming move.
    let original_target = targets.target(&wrapper, &wrapper_site).unwrap().clone();
    let original_callee_requirements = match wrapper_row.evidence() {
        VerifiedCallableResultEvidenceV1::SameModuleStatic {
            callee_required_i64_arguments,
            ..
        } => callee_required_i64_arguments.clone(),
        _ => panic!("static source row required"),
    };
    let length_row = results.call_result(&to_i64, &length_site).unwrap();
    let original_contract = match length_row.evidence() {
        VerifiedCallableResultEvidenceV1::CoreStringMethod { contract, .. } => {
            assert_eq!(contract.receiver_box, "StringBox");
            assert_eq!(contract.canonical, "length");
            *contract
        }
        VerifiedCallableResultEvidenceV1::SameModuleStatic { .. } => {
            panic!("expected Core String result evidence")
        }
    };
    let (function_rows, call_rows, _, _, _) = results.into_source_rows();
    drop(targets);
    assert_eq!(function_rows.get(&to_i64), Some(&exact(&[])));
    let wrapper_row = &call_rows[&(wrapper.clone(), wrapper_site)];
    assert_eq!(wrapper_row.required_i64_arguments(), &[1]);
    match wrapper_row.evidence() {
        super::super::CallableResultEvidenceV1::SameModuleStatic {
            source_target,
            callee_required_i64_arguments,
            ..
        } => {
            assert_eq!(source_target, &original_target);
            assert_eq!(callee_required_i64_arguments, &original_callee_requirements);
        }
        _ => panic!("owned projection must retain the original static route"),
    }
    let length_row = &call_rows[&(to_i64, length_site)];
    match length_row.evidence() {
        super::super::CallableResultEvidenceV1::CoreStringMethod {
            contract,
            receiver_fact,
        } => {
            assert!(std::ptr::eq(*contract, original_contract));
            assert_eq!(
                *receiver_fact,
                crate::mir::source_core_receiver::SourceCoreReceiverFactV1::ExactStringOnSuccess
            );
            assert_eq!(contract.canonical, "length");
        }
        _ => panic!("owned projection must retain Core source evidence"),
    }
}

fn assert_checked_integer_normal_exits() {
    use super::super::function_proof::prove_function;
    use super::super::normal_return::NormalResultV1;
    use crate::mir::builder::SameModuleCallableNamespaceV1::StaticBoxMethod;
    use std::collections::BTreeMap;

    let source = format!(
        "{}\n{}\n{}",
        include_str!("../../../../lang/src/hako_alloc/memory/size_class_box.hako"),
        include_str!("../../../../lang/src/shared/common/string_ops.hako"),
        r#"
            static box Flow {
                reversed(value) {
                    if 0 > value { return 1 }
                    return value
                }
                checked_left(value, flag) {
                    if value < 0 && flag { return 1 }
                    return value
                }
                optional_check(value, flag) {
                    if flag && value < 0 { return 1 }
                    return value
                }
                required_check(value, flag) {
                    if !(flag && value < 0) { return 1 }
                    return value
                }
                same_value(value) {
                    local alias = value
                    if alias < 0 { return 1 }
                    return value
                }
                unrelated(value, other) {
                    if other < 0 { return 1 }
                    return value
                }
                reassigned(value, other) {
                    if value < 0 { return 1 }
                    value = other
                    return value
                }
                one_side(value, flag) {
                    if flag {
                        if value < 0 { return 1 }
                    }
                    return value
                }
                equality(value) {
                    if value == 0 { return 1 }
                    return value
                }
                arithmetic(value) {
                    if value < 0 { return 1 }
                    return value * 2
                }
                checked_subtraction(value, flag) {
                    if flag { return 1 }
                    local difference = value - 2
                    return value
                }
                unmodeled_write(value) {
                    if value < 0 { return 1 }
                    local ignored = { value = true; false }
                    return value
                }
            }
        "#,
    );
    let declarations = declarations(&source);
    let targets = qualified_targets(&declarations, &[], &[]);
    let exact_normal = Some(true);
    let carrier_normal = Some(false);
    for (owner, name, arity, expected) in [
        ("SizeClassBox", "normalize_size", 1, exact_normal),
        ("StringOps", "index_of_from", 3, exact_normal),
        ("Flow", "reversed", 1, exact_normal),
        ("Flow", "checked_left", 2, exact_normal),
        ("Flow", "optional_check", 2, carrier_normal),
        ("Flow", "required_check", 2, exact_normal),
        ("Flow", "same_value", 1, exact_normal),
        ("Flow", "unrelated", 2, carrier_normal),
        ("Flow", "reassigned", 2, carrier_normal),
        ("Flow", "one_side", 2, carrier_normal),
        ("Flow", "equality", 1, carrier_normal),
        ("Flow", "arithmetic", 1, exact_normal),
        ("Flow", "checked_subtraction", 2, exact_normal),
        ("Flow", "unmodeled_write", 1, None),
    ] {
        let declaration = declarations
            .declaration_for(StaticBoxMethod, owner, name, arity)
            .unwrap();
        let proof = prove_function(declaration, &targets, &BTreeMap::new(), &BTreeMap::new())
            .expect("source proof must complete without caller premises");
        assert_eq!(
            proof
                .normal_abi
                .as_ref()
                .map(|result| result == &NormalResultV1::I64),
            expected,
            "unexpected Normal result for {owner}.{name}/{arity}: {:?}",
            proof.normal_abi,
        );
    }
}
