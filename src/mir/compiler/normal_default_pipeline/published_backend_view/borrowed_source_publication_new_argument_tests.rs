//! Constructor-argument view publication: non-literal i64 birth actuals and
//! the lent `new`-argument pair through the lifecycle ABI.
use super::*;

#[test]
fn nonliteral_i64_birth_actuals_publish_integer_payload_tag() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "box Item { id: i64 serial: i64 birth(id, serial) { me.id = id me.serial = serial } } \
            box Store { limit: i64 birth() { me.limit = 10 } \
            check(p): i64 { if p > me.limit { return 0 } local h = new Item(me.limit, 3) return 1 } \
            } \
            static box Main { main() { local s = new Store() return s.check(1) } }";
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(text), |view, verification| -> Result<(), String> {
                require_artifact_verification(verification);
                let input = view.issue_lifecycle_physical_abi_input()?;
                let (wire, json) = crate::mir::test_support::lifecycle_json(&input)?;
                let functions = json["functions"].as_array().unwrap();
                let make = crate::mir::test_support::published_function(functions, "Store.check/1")
                    .expect("Store.check/1 published");
                let birth_ops: Vec<_> = make["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|block| {
                        block["instructions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|row| &row["instruction"])
                            .chain(std::iter::once(
                                &block["terminator"]["instruction"]["operation"],
                            ))
                    })
                    .filter(|ins| ins["op"] == "birth_call" || ins["kind"] == "birth_call")
                    .collect();
                assert_eq!(birth_ops.len(), 1, "{wire}");
                let args = birth_ops[0]["call"]["args"].as_array().unwrap();
                assert_eq!(args.len(), 2);
                assert_eq!(args[0]["kind"], 1, "me.limit field actual is i64 payload");
                assert_eq!(args[1]["kind"], 1, "i64 formal actual is i64 payload");
                for arg in args {
                    assert!(arg["value"].is_u64(), "{arg}");
                }
                std::fs::write(
                    std::env::temp_dir().join("hako-issued-birth-actual-i64.json"),
                    wire,
                )
                .unwrap();
                Ok(())
            })
            .unwrap();
    });
}

#[test]
fn dominated_new_argument_preserves_checked_caller_representation() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (suffix, argument) in [
            ("ok", "5"),
            ("over", "20"),
            ("bool", "true"),
            ("object", "c"),
        ] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p): i64 {{ if p > me.limit {{ return 0 }} local h = new Item(p, 3) return 1 }} \
                }} static box Main {{ main() {{ local s = new Store() local c = new Store() \
                return s.check({argument}) }} }}",
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        require_artifact_verification(verification);
                        let input = view.issue_lifecycle_physical_abi_input()?;
                        let wire =
                            super::super::super::physical_program_json::emit_lifecycle_physical_abi_json(
                                &input,
                            )?;
                        let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
                        let functions = json["functions"].as_array().unwrap();
                        let make = crate::mir::test_support::published_function(functions, "Store.check/1")
                            .expect("Store.check/1 published");
                        assert!(make["params"].as_array().unwrap().iter().any(|p| {
                            p["representation"] == "borrowed_kind_payload_v1"
                        }));
                        let birth_ops: Vec<_> = make["blocks"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .flat_map(|block| {
                                block["instructions"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .map(|row| &row["instruction"])
                            })
                            .chain(make["blocks"].as_array().unwrap().iter().map(|block| {
                                &block["terminator"]["instruction"]["operation"]
                            }).filter(|op| op["kind"] == "birth_call").map(|op| op))
                            .filter(|ins| {
                                ins["op"] == "birth_call" || ins["kind"] == "birth_call"
                            })
                            .collect();
                        assert_eq!(birth_ops.len(), 1, "{suffix}: {wire}");
                        let args = birth_ops[0]["call"]["args"].as_array().unwrap();
                        assert_eq!(args.len(), 2, "{suffix}");
                        let signed = matches!(suffix, "ok" | "over");
                        assert_eq!(make["params"][0]["integer_view"] == true, signed,
                            "{suffix}: only Integer callers lend a signed entry");
                        assert_eq!(args[0]["kind"],
                            if signed { serde_json::json!(1) } else { serde_json::json!("tagged") },
                            "{suffix}: the actual preserves the caller's checked representation");
                        assert_eq!(args[1]["kind"], 1, "{suffix}: literal actual stays i64 payload");
                        for arg in args {
                            assert!(arg["value"].is_u64(), "{suffix}: {arg}");
                        }
                        reject_drifted_ctor_view(&input);
                        std::fs::write(
                            std::env::temp_dir()
                                .join(format!("hako-issued-new-argument-{suffix}.json")),
                            wire,
                        )
                        .unwrap();
                        Ok(())
                    },
                )
                .unwrap_or_else(|error| panic!("{suffix}: {error}"));
        }
    });
}

/// The dominated `new`-argument view cannot drift to another operand or lose
/// its admission: mutating the published birth-call actual rejects at the
/// same projection boundary as the compare/add/set lanes.
fn reject_drifted_ctor_view(input: &super::super::super::PublishedLifecyclePhysicalAbiInputV1<'_>) {
    use crate::mir::instruction::{BirthArgumentV1 as Actual, StringInvokeOperand};
    let mut drifted = [0, 0];
    for (fi, function) in input.program().functions().iter().enumerate() {
        for (bi, block) in function.blocks().iter().enumerate() {
            for (ri, row) in block.instructions().iter().chain(std::iter::once(&block.terminator())).enumerate() {
                for text_kind in [false, true] {
                    let mut changed = row.instruction().clone();
                    match &mut changed {
                        MirInstruction::Call(call) if !text_kind
                            && matches!(call.callee, crate::mir::Callee::BirthConstructor { .. })
                            && !call.args.is_empty() => call.args[0] = ValueId(998),
                        MirInstruction::Invoke { operation: InvokeOperation::Birth(call), .. } => {
                            let Some(Actual::Value(value)) = call.arguments.first() else { continue };
                            // Same SSA dependency, different logical kind: Text
                            // must not inherit the original Integer admission.
                            call.arguments[0] = if text_kind { Actual::Text(StringInvokeOperand::BorrowedText(*value)) }
                                else { Actual::Value(ValueId(998)) };
                        }
                        _ => continue,
                    }
                    let mut program = input.program().clone();
                    let block_mut = &mut program.functions[fi].blocks[bi];
                    if ri < block_mut.instructions.len() { block_mut.instructions[ri].instruction = &changed; }
                    else { block_mut.terminator.instruction = &changed; }
                    let error = super::super::super::physical_program_json::emit_lifecycle_physical_program_value(
                        &program, Some(input)).unwrap_err();
                    assert!(error.contains("borrowed-carrier-projection-drift") || error.contains("borrowed-use/"), "{error}");
                    drifted[usize::from(text_kind)] += 1;
                }
            }
        }
    }
    assert!(drifted.iter().all(|count| *count > 0), "value and same-SSA Text mutations must both hit original Birth actuals");
}

/// The published rows of an accepted `new Item(..)` in `Store.check`: the
/// lent actual's spelling and the representation of the receiving formal.
pub(super) fn assert_item_birth_rows(
    json: &serde_json::Value,
    actual_kind: serde_json::Value,
    formal_representation: &str,
    label: &str,
) {
    let functions = json["functions"].as_array().unwrap();
    let check = crate::mir::test_support::published_function(functions, "Store.check/1")
        .expect("Store.check/1 published");
    let mut births = check["blocks"].as_array().unwrap().iter().flat_map(|block| {
        block["instructions"].as_array().unwrap().iter()
            .map(|row| &row["instruction"])
            .chain(std::iter::once(&block["terminator"]["instruction"]["operation"]))
    }).filter(|row| row["op"] == "birth_call" || row["kind"] == "birth_call");
    let call = &births.next().expect("one Item birth call")["call"];
    assert!(births.next().is_none(), "{label}: one Item birth call");
    assert_eq!(call["args"][0]["kind"], actual_kind, "{label}");
    let target = call["target"].as_u64().unwrap() as usize;
    assert_eq!(functions[target]["role"], "birth_unit", "{label}");
    assert_eq!(functions[target]["params"][0]["representation"], formal_representation, "{label}");
}

/// Forwarding a lent pair into `new` owes no guard: the receiving formal takes
/// the pair and the check stays where the value is declared or stored. The
/// issued JSON is executed by
/// `published_lifecycle_v4_birth_formal_execution_test.py`.
#[test]
fn unguarded_new_argument_view_publishes_the_pair() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        const STORING: &str = "box Item { id: i64 serial: i64 birth(id, serial) { me.id = id me.serial = serial } }";
        const DECLARED: &str = "box Item { id: i64 birth(x: i64) { me.id = 0 } }";
        const UNGUARDED: &str = "local h = new Item(p, 3) return 1";
        const USED: &str = "local h = new Item(p, 3) if p > 5 { return 1 } return 0";
        const UNUSED: &str = "local h = new Item(p, 3) return 0";
        const PRE_GUARD: &str = "local h = new Item(p, 3) if p > me.limit { return 0 } return 1";
        const BYPASS: &str = "if me.limit == 0 { if p <= me.limit { return 0 } } local h = new Item(p, 3) return 1";
        const EXACT: &str = "local h = new Item(p) return 1";
        for (label, item, body, argument) in [
            ("unguarded-int", STORING, UNGUARDED, "7"),
            ("unguarded-bool", STORING, UNGUARDED, "true"),
            ("used-int", STORING, USED, "7"),
            ("used-bool", STORING, USED, "true"),
            ("unused-int", STORING, UNUSED, "7"),
            ("unused-bool", STORING, UNUSED, "true"),
            ("pre-guard-int", STORING, PRE_GUARD, "7"),
            ("bypass-int", STORING, BYPASS, "7"),
            ("declared-int", DECLARED, EXACT, "7"),
            ("declared-bool", DECLARED, EXACT, "true"),
        ] {
            let text = format!(
                "{item} box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p): i64 {{ {body} }} }} \
                static box Main {{ main() {{ local s = new Store() return s.check({argument}) }} }}",
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let (wire, json) = crate::mir::test_support::lifecycle_json(&input)?;
                    assert_item_birth_rows(
                        &json,
                        if argument == "true" { serde_json::json!("tagged") } else { serde_json::json!(1) },
                        if item == DECLARED { "i64" } else { "kind_payload_v1" },
                        label,
                    );
                    std::fs::write(
                        std::env::temp_dir().join(format!("hako-issued-birth-formal-{label}.json")),
                        wire,
                    )
                    .unwrap();
                    Ok(())
                })
                .unwrap_or_else(|error| panic!("{label}: {error}"));
        }
    });
}

/// `new` inside an `if` arm is still refused. The literal argument is refused
/// under the same name, so the lent view is not the cause.
#[test]
fn new_argument_inside_arm_still_rejects() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for argument in ["p", "1"] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p): i64 {{ if p > me.limit {{ local h = new Item({argument}, 3) return 0 }} return 1 }} \
                }} \
                static box Main {{ main() {{ local s = new Store() return s.check(1) }} }}",
            );
            let error = published_borrowed_argument_error(&text, argument);
            assert!(
                error.contains("[mir/callable-semantic-package/port] IncompleteOrdinaryNewCoverage"),
                "{argument}: {error}"
            );
        }
    });
}

/// A borrowed nullable result (`return null` / `return new ..`) reached
/// through `local h = recv.m(..)` publishes the sole physical lane: the
/// callee row carries `ordinary_nullable_handle`, the invoke spells
/// `"nullable_handle"`, the callee materializes `const_null`, and the
/// caller owes exactly one `home_release_if_live` — never an unconditional
/// release on a maybe-null handle.
#[test]
fn borrowed_nullable_result_lexical_call_publishes_checked_release() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "box Item { id: i64 serial: i64 birth(id, serial) { me.id = id me.serial = serial } } \
            box Store { limit: i64 birth() { me.limit = 10 } \
            check(p) { if p > me.limit { return null } return new Item(p, 3) } } \
            static box Main { main() { local s = new Store() local h = s.check(5) return 0 } }";
        MirCompiler::with_options(false)
            .compile_normal_with_published(request(text), |view, verification| -> Result<(), String> {
                require_artifact_verification(verification);
                let input = view.issue_lifecycle_physical_abi_input()?;
                let (wire, json) = crate::mir::test_support::lifecycle_json(&input)?;
                let functions = json["functions"].as_array().unwrap();
                let callee = crate::mir::test_support::published_function(functions, "Store.check/1")
                    .expect("Store.check/1 published");
                assert_eq!(callee["role"], "ordinary_nullable_handle", "{wire}");
                let callee_instructions = crate::mir::test_support::ordered_lifecycle_instructions(callee);
                assert!(
                    callee_instructions
                        .iter()
                        .any(|row| row["op"] == "const_null"),
                    "callee materializes the Void null sentinel: {wire}"
                );
                let caller = crate::mir::test_support::published_function(functions, "main")
                    .expect("caller row");
                let instructions = crate::mir::test_support::ordered_lifecycle_instructions(caller);
                let call = instructions
                    .iter()
                    .find(|row| row["operation"]["kind"] == "ordinary_call")
                    .expect("nullable call edge");
                assert_eq!(call["operation"]["result"], "nullable_handle", "{wire}");
                let checked: Vec<&serde_json::Value> = instructions
                    .iter()
                    .filter(|row| row["operation"]["kind"] == "home_release_if_live")
                    .copied()
                    .collect();
                assert_eq!(
                    checked.len(),
                    1,
                    "exactly one checked release for the nullable result: {wire}"
                );
                let released = checked[0]["operation"]["value"].clone();
                assert!(
                    !instructions
                        .iter()
                        .any(|row| row["operation"]["kind"] == "home_release"
                            && row["operation"]["value"] == released),
                    "a maybe-null result never owes an unconditional release: {wire}"
                );
                Ok(())
            })
            .unwrap();
    });
}

fn published_borrowed_argument_error(text: &str, label: &str) -> String {
    MirCompiler::with_options(false)
        .compile_normal_with_published(request(text), |view, verification| {
            require_artifact_verification(verification);
            view.issue_lifecycle_physical_abi_input().map(|_| ())
        })
        .err()
        .unwrap_or_else(|| panic!("{label}: unexpectedly admitted"))
}
#[test]
fn borrowed_nullable_result_rejects_mixed_and_unproved_returns() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (label, callee, consumer, token, cause) in [
            (
                "mixed",
                "check(p) { if p > me.limit { return null } return 1 }",
                "return 0",
                "[ordinary-new/local-commit/artifact-source-unavailable]",
                "PrefixNotCovered",
            ),
            (
                "bool-return",
                "check(p) { return true }",
                "return 0",
                "[ordinary-new/local-commit/artifact-source-unavailable]",
                "TerminalHomesUnavailable",
            ),
        ] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} {callee} }} \
                static box Main {{ main() {{ local s = new Store() local h = s.check(5) {consumer} }} }}",
            );
            let error = published_borrowed_argument_error(&text, label);
            assert!(
                error.contains(token) && error.contains(cause),
                "{label}: {error}"
            );
        }
    });
}

/// A String result is never null: the two fixed kinds answer `h == null`,
/// so the artifact publishes without reading either operand.
#[test]
fn string_result_against_null_publishes() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for operator in ["==", "!="] {
            let text = format!(
                "box Store {{ birth() {{}} check(p) {{ return \"s\" }} }} \
                static box Main {{ main() {{ local s = new Store() local h = s.check(5) if h {operator} null {{ return 1 }} return 0 }} }}",
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&text), |view, verification| {
                    require_artifact_verification(verification);
                    view.issue_lifecycle_physical_abi_input().map(|_| ())
                })
                .unwrap_or_else(|error| panic!("{operator}: {error}"));
        }
    });
}

#[test]
fn borrowed_nullable_result_frontiers_stay_fail_closed() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (label, caller, callee, token) in [
            (
                "me-receiver",
                "main() { local s = new Store() return s.run(5) }",
                "run(q) { local h = me.check(q) return 0 }",
                "i64-result-mismatch",
            ),
            (
                "forward",
                "main() { local s = new Store() local h = s.run(5) return 0 }",
                "run(q) { local h = me.check(q) if h == null { return 0 } return h.id }",
                "source-not-i64",
            ),
        ] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p) {{ if p > me.limit {{ return null }} return new Item(p, 3) }} {callee} }} \
                static box Main {{ {caller} }}",
            );
            let error = published_borrowed_argument_error(&text, label);
            assert!(error.contains(token), "{label}: {error}");
        }
    });
}

/// A terminated `h == null` arm narrows the surviving fall-through: the
/// received nullable binding is proven non-null, its sealed `NullableObject`
/// claim names the field's class authority, and the checked release still
/// discharges the caller's ownership exactly once. Both published shapes —
/// the terminal `return h.id` and the `local v = h.id` initializer —
/// emit `object_field_get` on the invoke result.
#[test]
fn nullable_field_read_publishes_guarded_object_field_get() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (label, tail) in [
            (
                "terminal",
                "if h == null { return s.limit } return h.id",
            ),
            (
                "initializer",
                "if h == null { return s.limit } local v = h.id return s.limit",
            ),
        ] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p) {{ if p > me.limit {{ return null }} return new Item(p, 3) }} }} \
                static box Main {{ main() {{ local s = new Store() local h = s.check(5) {tail} }} }}",
            );
            MirCompiler::with_options(false)
                .compile_normal_with_published(request(&text), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let (wire, json) = crate::mir::test_support::lifecycle_json(&input)?;
                    let functions = json["functions"].as_array().unwrap();
                    let caller = crate::mir::test_support::published_function(functions, "main")
                        .expect("caller row");
                    let instructions = crate::mir::test_support::ordered_lifecycle_instructions(caller);
                    let call = instructions
                        .iter()
                        .find(|row| row["operation"]["kind"] == "ordinary_call")
                        .expect("nullable call edge");
                    assert_eq!(
                        call["operation"]["result"], "nullable_handle",
                        "{label}: {wire}"
                    );
                    let result_values: Vec<serde_json::Value> = instructions
                        .iter()
                        .filter(|row| row["op"] == "invoke_normal_result")
                        .map(|row| row["dst"].clone())
                        .collect();
                    let reads: Vec<&serde_json::Value> = instructions
                        .iter()
                        .filter(|row| {
                            row["op"] == "object_field_get"
                                && result_values.contains(&row["base"])
                        })
                        .copied()
                        .collect();
                    assert_eq!(
                        reads.len(),
                        1,
                        "{label}: exactly one field read on the nullable invoke result: {wire}"
                    );
                    let exits = instructions
                        .iter()
                        .filter(|row| row["op"] == "return")
                        .count();
                    let checked: Vec<&serde_json::Value> = instructions
                        .iter()
                        .filter(|row| row["operation"]["kind"] == "home_release_if_live")
                        .copied()
                        .collect();
                    assert_eq!(
                        checked.len(),
                        exits,
                        "{label}: one checked release per exit for the nullable result: {wire}"
                    );
                    assert!(
                        result_values.iter().all(|result| !instructions.iter().any(
                            |row| row["operation"]["kind"] == "home_release"
                                && row["operation"]["value"] == *result
                        )),
                        "{label}: a maybe-null result never owes an unconditional release: {wire}"
                    );
                    Ok(())
                })
                .unwrap_or_else(|error| panic!("{label}: {error}"));
        }
    });
}

#[test]
fn nullable_field_read_stays_fail_closed() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (label, tail) in [
            ("unguarded", "return h.id"),
            (
                "inside-null-arm",
                "if h == null { return h.id } return s.limit",
            ),
            (
                "unknown-field",
                "if h == null { return s.limit } return h.missing",
            ),
        ] {
            let text = format!(
                "box Item {{ id: i64 serial: i64 birth(id, serial) {{ me.id = id me.serial = serial }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p) {{ if p > me.limit {{ return null }} return new Item(p, 3) }} }} \
                static box Main {{ main() {{ local s = new Store() local h = s.check(5) {tail} }} }}",
            );
            let error = published_borrowed_argument_error(&text, label);
            assert!(
                error.contains("IncompleteOrdinaryNewCoverage")
                    || error.contains("artifact-source-unavailable"),
                "{label}: {error}"
            );
        }
    });
}


#[test]
fn nonscalar_birth_actuals_still_reject() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for (label, body) in [
            ("null", "local h = new Item(null) return 1"),
            (
                "handle",
                "local g = new Item(5) local h = new Item(g) return 1",
            ),
        ] {
            let text = format!(
                "box Item {{ id: i64 birth(id) {{ me.id = id }} }} \
                box Store {{ limit: i64 birth() {{ me.limit = 10 }} \
                check(p): i64 {{ if p > me.limit {{ return 0 }} {body} }} \
                }} \
                static box Main {{ main() {{ local s = new Store() return s.check(1) }} }}",
            );
            let error = published_borrowed_argument_error(&text, label);
            assert!(
                error.contains("actual-kind-unavailable"),
                "{label}: {error}"
            );
        }
    });
}

/// A borrowed child comes from the original returned wrapper, without its own
/// Home. Both physical optimization modes must preserve its exact argument use.
#[test]
fn returned_wrapper_field_argument_reaches_published_call() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let text = "box Token {} box Wrapper { child: Token birth(child) { me.child = child } }
            box Maker { make() { return new Token() }
                wrap() { local h = me.make() return new Wrapper(h) }
                consume(h) { if h == null { return 0 } return 1 } }
            static box Main { main() { local maker = new Maker()
                local w = maker.wrap() maker.consume(w.child) return 0 } }";
        for optimize in [false, true] {
            MirCompiler::with_options(optimize).compile_normal_with_published(
                request(text), |view, verification| -> Result<(), String> {
                    require_artifact_verification(verification);
                    let input = view.issue_lifecycle_physical_abi_input()?;
                    let (wire, json) = crate::mir::test_support::lifecycle_json(&input)?;
                    let main = json["functions"].as_array().unwrap().iter()
                        .find(|row| row["name"] == "main").unwrap();
                    let instructions: Vec<_> = main["blocks"].as_array().unwrap().iter()
                        .flat_map(|block| block["instructions"].as_array().unwrap().iter()
                            .chain(std::iter::once(&block["terminator"]["instruction"])))
                        .map(|row| row.get("instruction").unwrap_or(row)).collect();
                    let reads: Vec<_> = instructions.iter().filter(|row| row["op"] == "object_field_get").collect();
                    assert_eq!(reads.len(), 1, "{wire}");
                    let child = &reads[0]["dst"];
                    assert!(instructions.iter().any(|row| row["operation"]["kind"] == "ordinary_call"
                        && row["operation"]["call"]["args"].as_array().is_some_and(|args|
                            args.iter().any(|arg| arg.get("value").unwrap_or(arg) == child))), "{wire}");
                    Ok(())
                }).unwrap_or_else(|issue| panic!("optimize={optimize}: {issue}"));
        }
    });
}
