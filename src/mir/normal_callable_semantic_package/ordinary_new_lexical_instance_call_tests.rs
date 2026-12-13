//! Lexical instance-call disposition pins: parameter receivers proven by
//! caller-side ordinary-new claim edges and claim-local receivers proven by
//! their sole initializer. Unproven shapes — call-result arguments, rebound
//! parameters, ambiguous caller classes, call-result receivers — must stay
//! unarmed so the loop route coverage names them.


use super::result_class_claim::{
    with_source_preflight_fixture, OrdinaryNewResultClassV1,
};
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
    with_source_preflight_fixture(PARAM_RECEIVER_SOURCE, |fixture| {
        let batch = fixture.batch;
        let selected = fixture.selected;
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
                    let mut rows = fixture.targets
                        .iter()
                        .filter_map(|row| row.as_ref().expect("resolved source target").as_ref())
                        .filter(|row| row.call_site() == &site);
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
    });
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
        false,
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
        false,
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
        false,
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
        true,
    );
    assert_uninitialized_field_receiver();
}

/// An external writer that never runs cannot initialize the receiver.
fn assert_uninitialized_field_receiver() {
    let source = include_str!(
        "../../../tests/mir_snapshots/uninitialized_field_receiver.hako"
    );
    with_source_preflight_fixture(source, |fixture| {
        assert_driver_receiver(&fixture, "make", None);
        assert_driver_receiver(&fixture, "check", None);
    });
}

fn assert_driver_receiver(
    fixture: &super::result_class_claim::SourcePreflightFixture<'_>,
    selector: &str,
    expected: Option<&CanonicalSameModuleCallableKeyV1>,
) {
    let driver = SelectedNormalCallableKeyV1::Cataloged(
        CanonicalSameModuleCallableKeyV1::instance_box_method("Driver", "go", 1),
    );
    let slot = fixture.selected.batch_slot(&driver).expect("original Driver.go method");
    let site = fixture.batch.with_lowering_input(slot, |input| {
        let (site, _) = input.function().method_calls()
            .find(|(_, call)| call.selector() == selector)
            .expect("original receiver call");
        OwnedExprSiteV1::new(input.owner(), site.clone())
    }).expect("borrow original Driver.go method");
    let mut rows = fixture.targets.iter()
        .filter_map(|row| row.as_ref().expect("resolved source target").as_ref())
        .filter(|row| row.call_site() == &site);
    assert_eq!(rows.next().map(|row| row.target()), expected, "{selector}");
    assert!(rows.next().is_none(), "only one source target may own the site");
}

fn assert_call_result_receiver(
    source: &str,
    expected_class: Option<&str>,
    expects_writer_loan: bool,
) {
    with_source_preflight_fixture(source, |fixture| {
        let maker = CanonicalSameModuleCallableKeyV1::instance_box_method("TreeMaker", "make", 1);
        let result_class = expected_class.map(|class| OrdinaryNewResultClassV1::Object(class.into()));
        assert_eq!(fixture.classes.get(&maker), result_class.as_ref());

        assert_driver_receiver(&fixture, "make", Some(&maker));
        let check = expected_class
            .map(|class| CanonicalSameModuleCallableKeyV1::instance_box_method(class, "check", 0));
        assert_driver_receiver(&fixture, "check", check.as_ref());

        if expects_writer_loan {
            let ingress = fixture.ingress.as_ref().expect("original borrowed ingress");
            let field = fixture.fields.value_source("Driver", "maker")
                .expect("original maker writer").as_ref().expect("closed writer inventory");
            assert!(field.has_source_only_birth_v1());
            let field_sum = ingress.source_field_value_sum_v1(fixture.fields, field)
                .expect("original writer SUM");
            assert_eq!(field_sum.object_class_v1(), Some("TreeMaker"));

            let run = SelectedNormalCallableKeyV1::Cataloged(
                CanonicalSameModuleCallableKeyV1::instance_box_method("Driver", "run", 0),
            );
            let run_slot = fixture.selected.batch_slot(&run).expect("original Driver.run method");
            let (call, actual, binding) = fixture.batch.with_lowering_input(run_slot, |input| {
                let (site, call) = input.function().method_calls()
                    .find(|(_, call)| call.selector() == "go").expect("original me.go call");
                let actual = call.arguments()[0].site();
                let Some(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) =
                    input.function().variable_ref(actual) else { panic!("original local actual") };
                (OwnedExprSiteV1::new(input.owner(), site.clone()), actual.clone(), binding)
            }).expect("borrow original Driver.run method");
            let go = fixture.targets.iter()
                .filter_map(|row| row.as_ref().expect("resolved source target").as_ref())
                .find(|target| target.call_site() == &call)
                .expect("original Driver.run call to Driver.go");
            let formal = fixture.parameters.for_owner(go.callee_owner()).next()
                .expect("Driver.go parameter contract").parameters[0].binding;
            let actual_sum = ingress.source_actual_value_sum_v1(&call, 0, &actual, Some(binding))
                .expect("original local actual loan");
            let formal_sum = ingress.source_value_sum_v1(formal).expect("Driver.go formal SUM");
            assert_eq!(actual_sum.alternatives(), field_sum.alternatives());
            assert_eq!(actual_sum.alternatives(), formal_sum.alternatives());
            assert!(ingress.source_actual_value_sum_v1(&call, 0, &actual, Some(formal)).is_none());
            assert!(ingress.source_actual_value_sum_v1(&call, 1, &actual, Some(binding)).is_none());
            assert!(ingress.source_actual_value_sum_v1(&call, 0, call.site(), Some(binding)).is_none());
        }
    });
}
