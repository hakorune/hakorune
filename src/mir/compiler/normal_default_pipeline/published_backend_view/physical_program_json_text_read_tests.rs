//! A `String` / `StringBox` / `String?` field is readable as a borrowed Text source in the
//! shapes the language reference lists; every other shape keeps its named refusal.
use super::tests::request;
use crate::mir::compiler::normal_default_pipeline::MirCompiler;

fn compile(field_type: &str, members: &str, main_body: &str) -> Result<(), String> {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = format!(
        "box Tag {{\n  name: {field_type}\n  n: i64\n  birth(name: {field_type}, n: i64) {{ me.name = name  me.n = n }}\n{members}\n}}\n\
         static box Main {{\n  main() {{\n    local t = new Tag(\"abc\", 3)\n    {main_body}\n  }}\n}}\n"
    );
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(&source), |view, _| {
                view.issue_lifecycle_physical_abi_input().map(|_| ())
            })
            .map(|_| ())
    })
}

#[test]
fn text_field_reads_compile_in_the_listed_shapes() {
    for field_type in ["String", "StringBox"] {
        for (members, body) in [
            ("", "print(t.name)  return 0"),
            ("", "print(t.name + \"x\")  return 0"),
            ("", "local s = t.name + \"x\"  print(s)  return 0"),
            ("", "local k = t.name.length()  return k"),
            ("  show(): i64 { print(me.name)  return 0 }", "return t.show()"),
            ("  show(): i64 { print(me.name + \"x\")  return 0 }", "return t.show()"),
            ("  len(): i64 { local k = me.name.length()  return k }", "return t.len()"),
            ("  get() { return me.name }", "print(t.get())  return 0"),
            // A Core call's receiver is its operand whatever the receiver is: a local here.
            ("  len(): i64 { local s = \"xyz\"; local k = s.length(); return k }", "return t.len()"),
            ("  len(): i64 { local s = \"xyz\"; local k = s.length() + 1; return k }", "return t.len()"),
            ("  len(): i64 { local s = \"xyz\"; local k = s.indexOf(\"z\"); return k }", "return t.len()"),
        ] {
            compile(field_type, members, body)
                .unwrap_or_else(|error| panic!("{field_type} / {members} / {body}: {error}"));
        }
    }
}

/// A type mismatch, a borrowed local alias, a terminal method call and a field that another
/// writer fills with a non-Text value are refused by name; none falls back to a copy or a borrow.
#[test]
fn text_field_reads_outside_the_listed_shapes_are_refused_by_name() {
    for (members, body, tag) in [
        ("", "print(t.n + \"x\")  return 0", "print-expression/source-unavailable"),
        ("  set(): i64 { me.name = 5  return 0 }", "print(t.name)  return 0", "print-expression/source-unavailable"),
        ("", "local s = t.name  print(s)  return 0", "artifact-source-unavailable"),
        ("", "return t.name.length()", "artifact-source-unavailable"),
    ] {
        let error = compile("String", members, body).expect_err(&format!("{members} / {body}"));
        assert!(error.contains(tag), "{members} / {body}: {error}");
    }
}

/// A method's Return is read like a Local initializer. A forwarded formal keeps
/// its carrier even when every caller passes Text, and mixed classes stay refused.
#[test]
fn a_method_returns_the_value_of_any_expression() {
    for (members, body) in [
        ("  get() { return \"n\" + me.n }", "local r = t.get()  print(r)  return 0"),
        ("  get(a) { return a + \"!\" }", "local r = t.get(\"k\")  print(r)  return 0"),
        ("  get(a) { return a }", "print(t.get(\"z\"))  return 0"),
    ] {
        compile("String", members, body)
            .unwrap_or_else(|error| panic!("{members} / {body}: {error}"));
    }
    let members = "  get(a: i64) { if a > 0 { return 1 }  return \"a\" }";
    let error = compile("String", members, "local r = t.get(1)  print(r)  return 0")
        .expect_err("mixed Return classes");
    assert!(error.contains("artifact-source-unavailable"), "{error}");
}

/// A Return is evaluated once, like a Local initializer: its class picks the exit,
/// and a declared `i64` result still refuses a computed Text.
#[test]
fn a_return_expression_takes_its_class_from_the_evaluation() {
    let body = "local r = t.get()  print(r)  return 0";
    compile("String", "  get() { return me.name + \"!\" }", body)
        .unwrap_or_else(|error| panic!("computed Text: {error}"));
    let members = "  get(): i64 { return me.name + \"!\" }";
    let error = compile("String", members, body)
        .expect_err("computed Text behind a declared i64 result");
    assert!(error.contains("artifact-source-unavailable"), "{error}");
}

/// A `main` without `return` prints integers only, and `+` with a Text side is Text:
/// an element written by it would print as a number.
#[test]
fn an_element_written_by_text_addition_is_not_printed_as_an_integer() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for element in ["\"n\" + 5", "\"n\" + 5 + 1", "\"n\" + \"m\""] {
        let source = format!(
            "static box Main {{\n  main() {{\n    local q = [{element}]\n    print(q.get(0))\n  }}\n}}\n");
        let error = hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&source), |view, _| {
                    view.issue_lifecycle_physical_abi_input().map(|_| ())
                })
                .map(|_| ())
        })
        .expect_err(element);
        assert!(error.contains("print-expression/source-unavailable"), "{element}: {error}");
    }
}

/// A nullable `String?` field has no connected read: the null arm is refused by name, not read as Text.
#[test]
fn nullable_text_field_read_is_refused_by_name() {
    let error = compile("String?", "", "print(t.name)  return 0").unwrap_err();
    // The same nullable Text contract may now refuse at source admission,
    // before a read projection or a physical Birth is constructed.
    let source_contract_refusal = error.contains("[mir/callable-semantic-package/issue]")
        && error.contains("[ordinary-new/argument-source-unavailable]")
        && error.contains("constructor Text formal contract is not connected");
    assert!(source_contract_refusal || error.contains("lexical-call-prior-home-unavailable")
        || error.contains("print-expression/source-unavailable"), "{error}");
}

/// A `take` birth whose source is spelled correctly but not connected is an unconnected form, not a
/// spelling mismatch; the two spelling errors keep `BirthStoreOwnershipMismatch`.
#[test]
fn take_birth_refusals_split_unconnected_from_spelling() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let compile_node = |node: &str| {
        let source = format!(
            "box Leaf {{\n  value: i64\n  birth(value) {{ me.value = value }}\n  get(): i64 {{ return me.value }}\n}}\n{node}\n\
             static box Main {{\n  main() {{\n    local leaf = new Leaf(1)\n    local n = new Node(move leaf)\n    return n.v\n  }}\n}}\n"
        );
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&source), |_, _| Ok::<(), String>(()))
                .map(|_| ())
        })
    };
    for node in [
        "box Node { next: Leaf  v: i64  birth(take next: Leaf) { me.v = next.value  me.next = move next } }",
        "box Node { v: i64  birth(take next: Leaf) { me.v = next.get() } }",
    ] {
        let error = compile_node(node).unwrap_err();
        assert!(error.contains("TakeBirthSourceUnconnected") && !error.contains("BirthStoreOwnershipMismatch"), "{node}: {error}");
    }
    for (node, issue) in [
        ("box Node { next: Leaf  v: i64  birth(take next: Leaf) { me.next = next  me.v = 1 } }", "TakeStoreRequiresMove"),
        ("box Node { next: Leaf  v: i64  birth(next: Leaf) { me.next = move next  me.v = 1 } }", "MoveRequiresTakeFormal"),
    ] {
        let error = compile_node(node).unwrap_err();
        assert!(error.contains("BirthStoreOwnershipMismatch") && error.contains(issue), "{node}: {error}");
    }
}

/// An unplanned `move` argument names the real reason its emission was not prepared.
#[test]
fn unplanned_move_names_the_unprepared_emission_cause() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = "box Leaf {\n  value: i64\n  birth(value) { me.value = value }\n}\n\
        box Holder { keep: Leaf  birth(take k: Leaf) { me.keep = move k } }\n\
        static box Main { main() { local x = new Leaf(1)  local h = new Holder(move x)  local y = new Leaf(2)  h.keep = move y  return 4 } }";
    let error = hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(source), |_, _| Ok::<(), String>(()))
            .map(|_| ())
    })
    .unwrap_err();
    assert!(error.contains("move-argument-unplanned") && error.contains("cause=NewEmissionUnavailable(")
        && !error.contains("cause=NewEmissionUnavailable "), "{error}");
}

/// An Array has no display yet: it is refused by name instead of showing an
/// internal number, printed or added to a String.
/// An Integer element of an Array still displays.
#[test]
fn array_display_is_refused_by_name_instead_of_showing_a_number() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let compile_source = |source: &str| {
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(source), |_, _| Ok::<(), String>(()))
                .map(|_| ())
        })
    };
    for body in [
        "local a = [1]  print(a)",
        "local a = [1]  local s = \"v=\" + a",
        "local a = [[1]]  print(a.get(0))",
    ] {
        let source = format!("static box Main {{ main() {{ {body} }} }}");
        let error = compile_source(&source).expect_err(&source);
        assert!(error.contains("the display of an Array or a Map"), "{source}: {error}");
    }
    for body in [
        "local a = [1]  print(a.get(0))",
        "local a = [1]  local b = [a]  print(a.get(0))",
        "local a = [[1]]  local c = [7]  print(c.get(0))",
    ] {
        compile_source(&format!("static box Main {{ main() {{ {body} }} }}"))
            .unwrap_or_else(|error| panic!("an Integer element displays: {body}: {error}"));
    }
    // An Array of Integers takes no Array element.
    let mixed = "static box Main { main() { local a = [1]  a.push([2])  print(a.get(0)) } }";
    let error = compile_source(mixed).expect_err(mixed);
    assert!(error.contains("[array-element/mixed-kinds]"), "{error}");
}
