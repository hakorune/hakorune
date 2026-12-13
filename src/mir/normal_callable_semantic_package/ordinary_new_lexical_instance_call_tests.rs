//! Lexical instance-call disposition pins: parameter receivers proven by
//! caller-side ordinary-new claim edges and claim-local receivers proven by
//! their sole initializer. Unproven shapes — call-result arguments, rebound
//! parameters, ambiguous caller classes, call-result receivers — must stay
//! unarmed so the loop route coverage names them.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::coseal_issue::{source_claims, test_support::local_construction_classes};
use super::lexical_instance_call::{prepare_lexical_source_targets_v1, PreparedSourceCallNeedV1};
use super::result_class_claim::{with_source_claims_fixture, OrdinaryNewResultClassV1};
use crate::mir::builder::{CanonicalSameModuleCallableKeyV1, SelectedNormalCallableKeyV1};
use crate::mir::resolved_semantics::{BindingKindV1, OwnedExprSiteV1};

/// Find `(owner, call_site)` for the first method call carrying `selector`
/// anywhere in the package. Each fixture keeps selectors unique.
pub(super) fn call_site_of(
    package: &super::super::VerifiedNormalCallableSemanticPackageV1,
    selector: &str,
) -> (
    crate::mir::resolved_semantics::FunctionOwnerIdV1,
    crate::mir::resolved_semantics::SourceExprSiteV1,
) {
    package
        .batch()
        .declarations()
        .find_map(|declaration| {
            package
                .batch()
                .with_lowering_input(declaration.batch_slot(), |input| {
                    input
                        .function()
                        .method_calls()
                        .find(|(_, call)| call.selector() == selector)
                        .map(|(site, _)| (declaration.owner(), site.clone()))
                })
                .expect("batch loan")
        })
        .unwrap_or_else(|| panic!("call site for {selector} not found"))
}

const PARAM_RECEIVER_SOURCE: &str = r#"
box ParamStore {
    birth() { }
    readData(cid): i64 { return cid + 1 }
    release(cid) { }
}
box ParamManifest {
    birth() { }
    materialize(store): i64 {
        local i = 0
        local out = 0
        loop(i < 2) {
            local data = store.readData(i)
            out = out + data
            i = i + 1
        }
        return out
    }
    releaseAll(store) {
        local i = 0
        loop(i < 2) {
            store.release(i)
            i = i + 1
        }
    }
}
static box Main {
    main() {
        local store = new ParamStore()
        local manifest = new ParamManifest()
        local a = manifest.materialize(store)
        local b = manifest.releaseAll(store)
        return 0
    }
}
"#;

/// Parameter receiver co-sealed: `store` is `Parameter{0}` of the callee,
/// every caller edge passes a `new ParamStore()` claim local, and the
/// `InstanceBoxMethod` target resolves uniquely. Both the value-position
/// (`readData`) and statement-position (`release`) rows must be armed.
#[test]
fn lexical_instance_call_arms_parameter_receiver_with_claim_edge() {
    with_source_claims_fixture(
        PARAM_RECEIVER_SOURCE,
        |batch, selected, constructors, parameters, main, writers| {
            let (fields, _, classes, _) = source_claims::prepare_source_claims(
                batch,
                selected,
                main,
                constructors,
                parameters,
                Rc::clone(writers),
                None,
            )
            .expect("prepare parameter receiver claims");
            let names: Vec<Box<str>> = batch
                .ordinary_box_coverage()
                .rows()
                .iter()
                .map(|row| row.name().into())
                .collect();
            let new_classes = local_construction_classes(
                batch,
                selected,
                constructors,
                main.map(|main| main.batch_slot()),
            );
            let needs = prepare_lexical_source_targets_v1(
                batch,
                selected,
                &[],
                &new_classes,
                &names,
                &fields,
                &classes,
                parameters,
                main.map(|main| main.caller_source_ref_v1()),
                &BTreeMap::new(),
                &mut |_, _, _| Ok(None),
                None,
                None,
                None,
            )
            .expect("prepare parameter receiver targets");
            for (method, selector) in [("materialize", "readData"), ("releaseAll", "release")] {
                let key = SelectedNormalCallableKeyV1::Cataloged(
                    CanonicalSameModuleCallableKeyV1::instance_box_method(
                        "ParamManifest",
                        method,
                        1,
                    ),
                );
                let slot = selected
                    .batch_slot(&key)
                    .expect("original ParamManifest method");
                batch
                    .with_lowering_input(slot, |input| {
                        let (site, _) = input
                            .function()
                            .method_calls()
                            .find(|(_, call)| call.selector() == selector)
                            .expect("original method call");
                        let site = OwnedExprSiteV1::new(input.owner(), site.clone());
                        let mut rows = needs.iter().filter_map(|need| {
                            match need.as_ref().expect("source need") {
                                Some(PreparedSourceCallNeedV1::Lexical(row))
                                    if row.call_site() == &site =>
                                {
                                    Some(row)
                                }
                                _ => None,
                            }
                        });
                        let row = rows.next().expect("parameter receiver must be armed");
                        assert!(
                            rows.next().is_none(),
                            "only one source target may own the site"
                        );
                        assert_eq!(
                            row.target(),
                            &CanonicalSameModuleCallableKeyV1::instance_box_method(
                                "ParamStore",
                                selector,
                                1,
                            )
                        );
                        let binding = row.receiver_binding().expect("lexical receiver binding");
                        assert_eq!(binding.owner(), input.owner());
                        assert_eq!(
                            input
                                .function()
                                .binding(binding)
                                .map(|record| record.kind()),
                            Some(BindingKindV1::Parameter { index: 0 }),
                        );
                    })
                    .expect("borrow original ParamManifest method");
            }
        },
    );
}

/// Claim-local receiver: `local manifest = new ParamManifest()` inside the
/// callee proves the class without any caller edge.
#[test]
fn lexical_instance_call_arms_claim_local_receiver() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        r#"
box ParamManifest {
    birth() { }
    seal(): i64 { return 1 }
}
box ParamDriver {
    birth() { }
    run(): i64 {
        local manifest = new ParamManifest()
        local i = 0
        loop(i < 2) {
            local r = manifest.seal()
            i = i + 1
        }
        return i
    }
}
static box Main {
    main() {
        local d = new ParamDriver()
        return d.run()
    }
}
"#,
    )
    .expect("claim-local receiver source package");
    let ledger = &package.ordinary_new_claim_ledger;
    let (owner, site) = call_site_of(&package, "seal");
    let row = ledger
        .take_lexical_instance_call(owner, &site)
        .expect("take armed row")
        .expect("claim-local disposition row");
    assert_eq!(row.target().name(), "seal");
    assert_eq!(row.target().owner(), "ParamManifest");
}

/// A call-result argument carries no ordinary-new claim, so the callee's
/// parameter stays unarmed — issuance still succeeds; the loop route names
/// the uncovered site at lowering time.

/// A callee-side call-result receiver (`local m2 = m.make()`) has no
/// initializer claim, so `m2.seal()` stays unarmed.

/// Caller edges disagreeing on the argument's claim class veto the
/// parameter: `materialize` is entered with `ParamStore` and `ParamOther`
/// arguments, so no single class can be proven.
#[test]
fn lexical_instance_call_vetoes_ambiguous_argument_classes() {
    let package = super::super::brand_catalog_tests::issue_with_brand_catalog(
        r#"
box ParamStore {
    birth() { }
    readData(cid): i64 { return cid + 1 }
}
box ParamOther {
    birth() { }
}
box ParamManifest {
    birth() { }
    materialize(store): i64 {
        local i = 0
        loop(i < 2) {
            local data = store.readData(i)
            i = i + 1
        }
        return i
    }
}
static box Main {
    main() {
        local s = new ParamStore()
        local o = new ParamOther()
        local m = new ParamManifest()
        local a = m.materialize(s)
        local b = m.materialize(o)
        return 0
    }
}
"#,
    )
    .expect("ambiguous argument source package");
    let ledger = &package.ordinary_new_claim_ledger;
    let (owner, site) = call_site_of(&package, "readData");
    assert!(
        !ledger.lexical_instance_call_covered(owner, &site),
        "disagreeing caller classes must veto the parameter"
    );
}

/// A rebound parameter can hold a different object at call time; the
/// receiver call must stay unarmed.

/// Parameter receiver proven through a field-read caller edge: `run`'s
/// `inner` is initialized by `me.inner`, and `birth`'s sole write
/// `me.inner = new Inner()` seals the field class. The universal edge
/// proof transports that class into `consume`'s parameter.

/// Claim-local receiver via field read: `local inner = me.inner` inside
/// `run` carries the sealed field class, so `inner.seal()` arms without
/// any caller edge.
#[test]
fn lexical_instance_call_arms_field_read_claim_local_receiver() {
    for (initializer, armed) in [
        ("local inner = me.inner", true),
        (
            "local parent = new Outer() local inner = parent.inner",
            true,
        ),
        (
            "local parent = new Outer() parent = null local inner = parent.inner",
            false,
        ),
    ] {
        let text = r#"
box Inner {
    birth() { }
    seal(): i64 { return 1 }
}
box Outer {
    init { inner }
    birth() { me.inner = new Inner() }
    run(): i64 {
        local inner = me.inner
        local i = 0
        loop(i < 2) {
            local r = inner.seal()
            i = i + 1
        }
        return i
    }
}
static box Main {
    main() {
        local o = new Outer()
        return o.run()
    }
}
"#
        .replace("local inner = me.inner", initializer);
        let package = super::super::brand_catalog_tests::issue_with_brand_catalog(&text)
            .unwrap_or_else(|issue| panic!("{initializer}: {issue:?}"));
        let ledger = &package.ordinary_new_claim_ledger;
        let (owner, site) = call_site_of(&package, "seal");
        let row = ledger
            .take_lexical_instance_call(owner, &site)
            .expect("take original source row");
        assert_eq!(row.is_some(), armed, "{initializer}");
        if let Some(row) = row {
            assert_eq!(row.target().owner(), "Inner");
            assert_eq!(row.target().name(), "seal");
        }
    }
}

/// Call-result receiver proven through the callee's result-class claim:
/// `node` is initialized by `maker.make(i)`, `maker` resolves to
/// `TreeMaker` through the parameter edge (`me.go(maker)` passes a
/// field-read local proven by `me.maker = new TreeMaker()`), and
/// `TreeMaker.make/1` constructs `new TreeNode` on every `return`, so
/// `node.check()` arms.
#[test]
fn lexical_instance_call_arms_call_result_receiver_with_result_class() {
    assert_call_result_receiver(
        r#"
box TreeNode {
    init { v }
    birth(v) { me.v = v }
    check(): i64 { return 1 }
}
box TreeMaker {
    birth() { }
    make(i) { return new TreeNode(i) }
}
box Driver {
    init { maker }
    birth() { me.maker = new TreeMaker() }
    go(maker): i64 {
        local i = 0
        local out = 0
        loop(i < 2) {
            local node = maker.make(i)
            local v = node.check()
            out = out + v
            i = i + 1
        }
        return out
    }
    run(): i64 {
        local maker = me.maker
        return me.go(maker)
    }
}
static box Main {
    main() {
        local d = new Driver()
        return d.run()
    }
}
"#,
        Some("TreeNode"),
    );
}

/// A callee whose `return` paths disagree on the constructed class
/// carries no result-class claim, so the call-result receiver stays
/// unarmed.
#[test]
fn lexical_instance_call_vetoes_mixed_return_classes() {
    assert_call_result_receiver(
        r#"
box TreeNode {
    init { v }
    birth(v) { me.v = v }
    check(): i64 { return 1 }
}
box OtherNode {
    init { v }
    birth(v) { me.v = v }
    check(): i64 { return 2 }
}
box TreeMaker {
    birth() { }
    make(i) {
        if i == 0 {
            return new TreeNode(i)
        }
        return new OtherNode(i)
    }
}
box Driver {
    init { maker }
    birth() { me.maker = new TreeMaker() }
    go(maker): i64 {
        local i = 0
        local out = 0
        loop(i < 2) {
            local node = maker.make(i)
            local v = node.check()
            out = out + v
            i = i + 1
        }
        return out
    }
    run(): i64 {
        local maker = me.maker
        return me.go(maker)
    }
}
static box Main {
    main() {
        local d = new Driver()
        return d.run()
    }
}
"#,
        None,
    );
}

/// A callee with no `return` at all (`make` only stores a marker)
/// carries no result-class claim, so the call-result receiver stays
/// unarmed.
#[test]
fn lexical_instance_call_keeps_fallthrough_result_unarmed() {
    assert_call_result_receiver(
        r#"
box TreeNode {
    init { v }
    birth(v) { me.v = v }
    check(): i64 { return 1 }
}
box TreeMaker {
    birth() { }
    make(i) {
        local marker = i
    }
}
box Driver {
    init { maker }
    birth() { me.maker = new TreeMaker() }
    go(maker): i64 {
        local i = 0
        local out = 0
        loop(i < 2) {
            local node = maker.make(i)
            local v = node.check()
            out = out + v
            i = i + 1
        }
        return out
    }
    run(): i64 {
        local maker = me.maker
        return me.go(maker)
    }
}
static box Main {
    main() {
        local d = new Driver()
        return d.run()
    }
}
"#,
        None,
    );
}

/// A callee whose `return` value is not a `new` construction carries no
/// result-class claim, so the call-result receiver stays unarmed even
/// though the receiver parameter itself is proven.
#[test]
fn lexical_instance_call_keeps_non_new_return_unarmed() {
    assert_call_result_receiver(
        r#"
box TreeNode {
    init { v }
    birth(v) { me.v = v }
    check(): i64 { return 1 }
}
box TreeMaker {
    init { spare }
    birth() { me.spare = new TreeNode(0) }
    make(i) { return me.spare }
}
box Driver {
    init { maker }
    birth() { me.maker = new TreeMaker() }
    go(maker): i64 {
        local i = 0
        local out = 0
        loop(i < 2) {
            local node = maker.make(i)
            local v = node.check()
            out = out + v
            i = i + 1
        }
        return out
    }
    run(): i64 {
        local maker = me.maker
        return me.go(maker)
    }
}
static box Main {
    main() {
        local d = new Driver()
        return d.run()
    }
}
"#,
        None,
    );
}


fn assert_call_result_receiver(source: &str, expected_class: Option<&str>) {
    with_source_claims_fixture(
        source,
        |batch, selected, constructors, parameters, main, writers| {
            let (fields, _, classes, _) = source_claims::prepare_source_claims(
                batch,
                selected,
                main,
                constructors,
                parameters,
                Rc::clone(writers),
                None,
            )
            .expect("prepare result-class claims");
            let maker =
                CanonicalSameModuleCallableKeyV1::instance_box_method("TreeMaker", "make", 1);
            assert_eq!(
                classes.get(&maker),
                expected_class
                    .map(|class| OrdinaryNewResultClassV1::Object(class.into()))
                    .as_ref(),
            );

            let names: Vec<Box<str>> = batch
                .ordinary_box_coverage()
                .rows()
                .iter()
                .map(|row| row.name().into())
                .collect();
            let needs = prepare_lexical_source_targets_v1(
                batch,
                selected,
                &[],
                &BTreeMap::new(),
                &names,
                &fields,
                &classes,
                parameters,
                main.map(|main| main.caller_source_ref_v1()),
                &BTreeMap::new(),
                &mut |_, _, _| Ok(None),
                None,
                None,
                None,
            )
            .expect("prepare call-result receiver targets");
            let driver = SelectedNormalCallableKeyV1::Cataloged(
                CanonicalSameModuleCallableKeyV1::instance_box_method("Driver", "go", 1),
            );
            let slot = selected
                .batch_slot(&driver)
                .expect("original Driver.go method");
            let site = batch
                .with_lowering_input(slot, |input| {
                    let (site, _) = input
                        .function()
                        .method_calls()
                        .find(|(_, call)| call.selector() == "check")
                        .expect("original node.check call");
                    OwnedExprSiteV1::new(input.owner(), site.clone())
                })
                .expect("borrow original Driver.go method");
            let mut rows =
                needs
                    .iter()
                    .filter_map(|need| match need.as_ref().expect("source need") {
                        Some(PreparedSourceCallNeedV1::Lexical(row))
                            if row.call_site() == &site =>
                        {
                            Some(row)
                        }
                        _ => None,
                    });
            assert_eq!(
                rows.next().map(|row| row.target().clone()),
                expected_class.map(
                    |class| CanonicalSameModuleCallableKeyV1::instance_box_method(
                        class, "check", 0
                    )
                ),
            );
            assert!(
                rows.next().is_none(),
                "only one source target may own the site"
            );
        },
    );
}
