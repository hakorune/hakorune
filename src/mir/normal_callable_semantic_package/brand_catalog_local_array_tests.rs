// Focused tests for a counted local Array (`local a = new ArrayBox()`)
// whose pushes are proved plain I64 values, through the real pipeline.

/// A counted local Array of proved I64 pushes lowers each Push once as a
/// checked Scalar write, and the closed executable issues its V4 input. A Text
/// Push shares the holder with them; an escaping holder stays refused.
#[test]
fn counted_local_integer_pushes_lower_as_checked_scalar_writes() {
    use crate::mir::instruction::{ArrayElementWriteValueV1, InvokeOperation};
    use crate::mir::{ArrayElementWriteKind, MirInstruction};
    let compile = |text: &str| {
        let source = crate::mir::test_support::callable_source(text, ParserBuildConfig::default());
        crate::mir::MirCompiler::with_options(false).compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .for_closed_app_executable(),
            |view, verification| {
                verification.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let main = view.module().functions.get("main").ok_or("main")?;
                let pushes = main.blocks.values().filter_map(|block| block.terminator.as_ref()).filter(|terminator| matches!(terminator,
                    MirInstruction::Invoke { operation: InvokeOperation::ArrayElementWrite {
                        kind: ArrayElementWriteKind::Push, index: None, value: ArrayElementWriteValueV1::Scalar(_), .. }, .. })).count();
                Ok((pushes, view.issue_lifecycle_physical_abi_input().is_ok()))
            },
        ).map(|outcome| match outcome {
            crate::mir::NormalPublishedCompileOutcome::Consumed(seen) => seen,
            crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(_) => (0, false),
        })
    };
    let checked = compile("static box Main { main() { local a = new ArrayBox() a.push(10) a.push(20) print(a.length()) return 0 } }")
        .expect("plain I64 holder");
    assert_eq!(checked, (2, true), "two checked Scalar pushes and a V4 input");
    let mixed = compile("static box Main { main() { local a = new ArrayBox() a.push(1) a.push(\"x\") return 0 } }");
    assert_eq!(mixed.expect("mixed holder"), (1, true), "one Scalar Push beside a Text Push");
    let escaped = compile("static box Main { take(a) { return 0 } main() { local a = new ArrayBox() a.push(1) me.take(a) return 0 } }");
    assert!(format!("{escaped:?}").contains("array-holder/append-source"), "{escaped:?}");
    // No consumer takes a plain read as Main's return value: Resolve refuses
    // that use by name instead of leaving an unconsumed package row.
    for element in ["3", "\"x\""] {
        let returned = compile(&format!(
            "static box Main {{ main() {{ local a = new ArrayBox() a.push({element}) return a.get(0) }} }}"));
        let text = format!("{returned:?}");
        assert!(returned.is_err() && !text.contains("callable-semantic-package/port"), "{element}: {text}");
    }
}

/// An unannotated Array literal of proved I64 elements is the counted local
/// holder's acquisition: each element is one checked LiteralAppend and the
/// closed executable issues its V4 input. Escaping and unproved literals are
/// not acquired, and a Text literal has no Scalar LiteralAppend.
#[test]
fn integer_array_literal_acquires_with_checked_literal_appends() {
    use crate::mir::instruction::{ArrayElementWriteValueV1, InvokeOperation};
    use crate::mir::{ArrayElementWriteKind, ArrayWriteProducerKind, MirInstruction};
    let literal_appends = |body: &str, methods: &str| {
        let text = format!("static box Main {{ {methods} main() {{ {body} }} }}");
        let source = crate::mir::test_support::callable_source(&text, ParserBuildConfig::default());
        crate::mir::MirCompiler::with_options(false).compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .for_closed_app_executable(),
            |view, verification| {
                verification.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let main = view.module().functions.get("main").ok_or("main")?;
                let count = main.blocks.values().filter_map(|block| block.terminator.as_ref()).filter(|terminator| matches!(terminator,
                    MirInstruction::Invoke { operation: InvokeOperation::ArrayElementWrite {
                        kind: ArrayElementWriteKind::LiteralAppend, producer: ArrayWriteProducerKind::Literal,
                        index: None, value: ArrayElementWriteValueV1::Scalar(_), .. }, .. })).count();
                Ok((count, view.issue_lifecycle_physical_abi_input().is_ok()))
            },
        ).map(|outcome| match outcome {
            crate::mir::NormalPublishedCompileOutcome::Consumed(seen) => seen,
            crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(_) => (0, false),
        })
    };
    for (body, elements) in [
        ("local a = [] print(a.length()) return 0", 0),
        ("local a = [7] print(a.length()) return 0", 1),
        ("local a = [10, 20] a.push(30) print(a.length()) return 0", 2),
        ("local x = 4 local a = [x, 2] print(a.length()) return 0", 2),
        ("local x = \"x\" x = 3 local a = [x] print(a.get(0))", 1),
        ("local a = [1, 2] a.push(\"x\") return 0", 2),
    ] {
        assert_eq!(literal_appends(body, "").expect(body), (elements, true), "{body}");
    }
    for (body, methods) in [
        ("local a = [1, 2] me.take(a) return 0", "take(a) { return 0 }"),
        ("local a = [me.make()] return 0", "make() { return 1 }"),
        ("local a = [\"a\", \"b\"] print(a.length()) return 0", ""),
    ] {
        let seen = literal_appends(body, methods);
        assert!(!matches!(seen, Ok((count, _)) if count > 0), "not acquired: {body}: {seen:?}");
    }
}

/// Set, Insert and a plain index assignment on a counted local holder lower
/// once each as a checked indexed write of the original surface, in source
/// order, and the closed executable issues its V4 input. A non-Integer index
/// is refused. Escapes, unproved Insert values, and Text yield no scalar write.
#[test]
fn counted_local_indexed_writes_lower_as_checked_set_and_insert() {
    use crate::mir::instruction::{ArrayElementWriteValueV1, InvokeOperation};
    use crate::mir::{ArrayElementWriteKind as Kind, ArrayWriteProducerKind as Producer, MirInstruction};
    let writes = |body: &str, methods: &str| {
        let text = format!("static box Main {{ {methods} main() {{ {body} }} }}");
        let source = crate::mir::test_support::callable_source(&text, ParserBuildConfig::default());
        crate::mir::MirCompiler::with_options(false).compile_normal_with_published(
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .for_closed_app_executable(),
            |view, verification| {
                verification.as_ref().map_err(|errors| format!("{errors:?}"))?;
                let main = view.module().functions.get("main").ok_or("main")?;
                let mut rows: Vec<_> = main.blocks.values().filter_map(|block| match &block.terminator {
                    Some(MirInstruction::Invoke { operation: InvokeOperation::ArrayElementWrite {
                        site_id, kind, producer, index, value: ArrayElementWriteValueV1::Scalar(_), .. }, .. }) =>
                        Some((*site_id, *kind, *producer, index.is_some())),
                    _ => None,
                }).collect();
                rows.sort();
                Ok((rows.into_iter().map(|(_, kind, producer, indexed)| (kind, producer, indexed)).collect::<Vec<_>>(),
                    view.issue_lifecycle_physical_abi_input().is_ok()))
            },
        ).map(|outcome| match outcome {
            crate::mir::NormalPublishedCompileOutcome::Consumed(seen) => seen,
            crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(_) => (Vec::new(), false),
        })
    };
    let all = writes("local values = [1] values.push(1) values.set(0, 3) values.insert(1, 4) values[0] = 5 values[1] = 6 return 0", "")
        .expect("AW-I0");
    assert_eq!(all, (vec![
        (Kind::LiteralAppend, Producer::Literal, false),
        (Kind::Push, Producer::MethodCall, false),
        (Kind::Set, Producer::MethodCall, true),
        (Kind::Insert, Producer::MethodCall, true),
        (Kind::Set, Producer::IndexAssignment, true),
        (Kind::Set, Producer::IndexAssignment, true),
    ], true));
    let local = writes("local i = 0 local v = 9 local a = new ArrayBox() a.insert(i, v) a[i] = v print(a.length()) return 0", "")
        .expect("integer locals");
    assert_eq!(local.0.iter().filter(|(_, _, indexed)| *indexed).count(), 2, "{local:?}");
    let call_body = "local a = [1] a.set(me.make(), 2) return 0";
    let from_call = writes(call_body, "make() { return 0 }").expect("Integer index from a call");
    assert_eq!(from_call, (vec![
        (Kind::LiteralAppend, Producer::Literal, false),
        (Kind::Set, Producer::MethodCall, true),
    ], true));
    let wrong_kind = writes(call_body, "make() { return true }").unwrap_err();
    assert!(format!("{wrong_kind:?}").contains("[array-element/index-not-integer]"), "{wrong_kind:?}");
    for (body, methods) in [
        ("local a = [1] a.set(0, 2) me.take(a) return 0", "take(a) { return 0 }"),
        ("local a = [1] local b = a a.set(0, 2) me.take(b) return 0", "take(a) { return 0 }"),
        ("local a = [1] a.insert(0, me.make()) return 0", "make() { return 0 }"),
        ("local a = [1] a[0] = \"x\" return 0", ""),
        ("local a = [1] a.set(0, \"x\") return 0", ""),
    ] {
        let seen = writes(body, methods);
        assert!(!matches!(&seen, Ok((rows, _)) if rows.iter().any(|(_, _, indexed)| *indexed)),
            "not acquired: {body}: {seen:?}");
    }
}
