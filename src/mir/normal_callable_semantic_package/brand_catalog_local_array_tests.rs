// Focused tests for a counted local Array (`local a = new ArrayBox()`)
// whose pushes are proved plain I64 values, through the real pipeline.

/// A counted local Array of proved I64 pushes lowers each Push once as a
/// checked Scalar write, and the closed executable issues its V4 input. Text
/// and I64 never share one holder; an escaping holder stays refused.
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
    assert!(!matches!(mixed, Ok((count, _)) if count > 0), "Text and I64 never share one holder: {mixed:?}");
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
