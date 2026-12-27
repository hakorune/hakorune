//! A declared `: Bool` result (R1, R2, R9): it takes the same route as the same function with no
//! declaration, and a declaration the body does not support is refused rather than lowered.
use super::tests::request;
use crate::mir::compiler::normal_default_pipeline::MirCompiler;

fn compile(annotation: &str, body: &str) -> Result<(), String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = format!(
        "static box P {{\n  t(s){annotation} {{ {body} }}\n}}\n\
         box R {{\n  n: i64\n  birth() {{ me.n = 0 }}\n  run(line) {{\n    local b = P.t(line)\n    \
         if b {{ me.n = me.n + 1 }} else {{ me.n = me.n + 10 }}\n    return true\n  }}\n}}\n\
         static box Main {{\n  main() {{\n    local r = new R()\n    r.run(\"a\")\n    print(r.n)\n    return 0\n  }}\n}}\n"
    );
    compile_source(&source)
}

fn compile_source(source: &str) -> Result<(), String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(source), |view, _| {
                view.issue_lifecycle_physical_abi_input().map(|_| ())
            })
            .map(|_| ())
    })
}

const LITERALS: &str = "if s == \"a\" { return true } return false";

/// R9: the declaration changes nothing about the route. Whatever the undeclared function does, the
/// declared one does, with the same named outcome.
#[test]
fn declared_bool_result_takes_the_route_of_the_undeclared_one() {
    for body in [
        LITERALS,
        "return s == \"a\"",
        "local c = s == \"a\"; return c",
        "if s == \"a\" { return true } else { return false }",
    ] {
        let undeclared = compile("", body);
        let declared = compile(": Bool", body);
        assert_eq!(undeclared.is_ok(), declared.is_ok(), "{body}: {undeclared:?} / {declared:?}");
        if let (Err(undeclared), Err(declared)) = (&undeclared, &declared) {
            let tag = |error: &str| error.split(']').take(2).collect::<String>();
            assert_eq!(tag(undeclared), tag(declared), "{body}");
        }
    }
    compile(": Bool", LITERALS).unwrap_or_else(|error| panic!("declared Bool literal returns: {error}"));
}

/// R2: a body whose returns are not Bool is not lowered under `: Bool`, and the other spellings of
/// the type stay refused by the header.
#[test]
fn declared_bool_result_refuses_returns_that_are_not_bool() {
    // An exit that proves the other scalar class is refused by name at the contract row.
    for body in ["if s == \"a\" { return 1 } return 2", "if s == \"a\" { return true } return 2"] {
        let error = compile(": Bool", body).unwrap_err();
        assert!(error.contains("DeclaredResultDisagrees"), "{body}: {error}");
    }
    // Any other body that does not prove Bool is not lowered either.
    for body in ["if s == \"a\" { return \"x\" } return \"y\"", "return 1"] {
        compile(": Bool", body).expect_err(body);
    }
    for annotation in [": bool", ": Boolean", ": BoolBox"] {
        let error = compile(annotation, LITERALS).unwrap_err();
        assert!(error.contains("UnsupportedResultAnnotation"), "{annotation}: {error}");
    }
}

/// R12/R14/R16: a static Bool callee over exact-i64 input takes the route the i64 callee takes,
/// declared or not, and refuses what the i64 callee refuses.
#[test]
fn exact_i64_bool_call_takes_the_i64_callee_route() {
    let program = |callee: &str, call: &str| format!(
        "static box Main {{\n  {callee}\n  main() {{\n    local b = {call}\n    \
         if b {{ print(1) }} else {{ print(0) }}\n    return 0\n  }}\n}}\n");
    for body in ["return x > 1", "local c = x > 1\n    return c", "if x > 1 { return true }\n    return false"] {
        for annotation in [": Bool", ""] {
            compile_source(&program(&format!("t(x: i64){annotation} {{ {body} }}"), "Main.t(4)"))
                .unwrap_or_else(|error| panic!("{annotation} {body}: {error}"));
        }
    }
    // The Bool result never stands where an i64 does, and the required position stays exact-i64.
    let callee = "t(x: i64): Bool { return x > 1 }";
    compile_source(&program(callee, "Main.t(4) + 1")).expect_err("a Bool is not an i64 operand");
    compile_source(&program(callee, "Main.t(\"a\")")).expect_err("a Text actual at an i64 position");
    // R2: an exit that proves the other scalar kind is refused by name once the callee is lowered.
    let error = compile_source(&program("t(x: i64): Bool { if x > 1 { return true }\n    return x + 1 }", "Main.t(4)")).unwrap_err();
    assert!(error.contains("DeclaredResultDisagrees"), "{error}");
}

/// What the finished module's verification (or the compile) says about `source`.
fn verification_outcome(source: &str) -> String {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        match MirCompiler::with_options(false).compile_normal(request(source)) {
            Err(error) => error,
            Ok(result) => result
                .verification_result
                .err()
                .map(|errors| errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))
                .unwrap_or_default(),
        }
    })
}

fn declared_method(owner: &str, declared: &str, value: &str, called: bool) -> String {
    let method = format!("f(s): {declared} {{ return {value} }}");
    let call = |receiver: &str| if called { format!("local r = {receiver}.f(1)") } else { String::new() };
    match owner {
        "static" => format!(
            "static box Q {{\n  {method}\n}}\nstatic box Main {{\n  main() {{\n    {}\n    return 0\n  }}\n}}\n",
            call("Q")),
        "instance" => format!(
            "box Q {{\n  birth() {{ }}\n  {method}\n}}\nstatic box Main {{\n  main() {{\n    local q = new Q()\n    {}\n    return 0\n  }}\n}}\n",
            call("q")),
        _ => format!(
            "static box Main {{\n  {method}\n  main() {{\n    {}\n    return 0\n  }}\n}}\n",
            call("me")),
    }
}

/// A called function whose Return carries another kind than its declaration
/// names is refused at that Return, for every kind of method owner.
#[test]
fn a_return_of_another_kind_than_declared_is_refused_at_the_callee() {
    for owner in ["static", "instance", "Main"] {
        for (value, returns) in [("true", "Bool"), ("\"a\"", "String"), ("null", "null")] {
            let outcome = verification_outcome(&declared_method(owner, "i64", value, true));
            let expected = format!("callee-return-kind-mismatch function=");
            assert!(outcome.contains(&expected) && outcome.contains(&format!("declared=i64 returns={returns}")),
                "{owner} {value}: {outcome}");
        }
    }
}

/// The declared kind itself passes, and a body no call reaches is not judged.
#[test]
fn matching_and_uncalled_declared_returns_are_not_refused() {
    for owner in ["static", "instance", "Main"] {
        let matching = verification_outcome(&declared_method(owner, "i64", "7", true));
        assert!(!matching.contains("return-kind-mismatch"), "{owner}: {matching}");
        for value in ["true", "null"] {
            let uncalled = verification_outcome(&declared_method(owner, "i64", value, false));
            assert!(uncalled.is_empty(), "{owner} {value}: {uncalled}");
        }
    }
}

/// A later stage keeps its own name and repeats why the walk of the callee first
/// stopped, so the two can be told apart without a debug run.
#[test]
fn static_call_refusal_repeats_the_callees_first_reason() {
    let error = compile_source(
        "static box Main {\n  f(a: i64, b: i64) { if a / b == 1 { return 1 } return 2 }\n  \
         main() {\n    local r = Main.f(7, 0)\n    print(r)\n    return 0\n  }\n}\n",
    )
    .expect_err("an unproved divisor stays refused");
    assert!(
        error.contains("[static-execution/completion-not-ready] cause=scalar-original/divisor-unproven"),
        "{error}"
    );
}
