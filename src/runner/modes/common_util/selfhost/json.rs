use crate::mir::MirModule;
use serde_json::Value;

/// Extract the first MIR JSON v0 line from stdout text.
/// Heuristic: a line starting with '{' and containing key "functions".
pub fn first_mir_json_v0_line<S: AsRef<str>>(s: S) -> Option<String> {
    for line in s.as_ref().lines() {
        let t = line.trim();
        if t.starts_with('{') && t.contains("\"functions\"") {
            return Some(t.to_string());
        }
    }
    None
}

/// Parse a MIR JSON v0 line into MirModule.
pub fn parse_mir_json_v0_line(line: &str) -> Result<MirModule, String> {
    if strict_or_dev_enabled() {
        if let Some(msg) = legacy_callsite_reject_message(line) {
            return Err(msg);
        }
    }
    crate::runner::mir_json_v0::parse_mir_v0_to_module(line)
        .map_err(|e| format!("MIR JSON v0 parse error: {}", e))
}

fn strict_or_dev_enabled() -> bool {
    hakorune_runtime::config::env::joinir_dev::strict_enabled() || crate::config::env::joinir_dev_enabled()
}

fn legacy_callsite_reject_message(line: &str) -> Option<String> {
    let (reason, fn_name, bb, inst_idx, op) = detect_legacy_callsite_emit(line)?;
    Some(format!(
        "[freeze:contract][callsite-retire:{}] fn={} bb={} inst_idx={} op={}",
        reason, fn_name, bb, inst_idx, op
    ))
}

fn detect_legacy_callsite_emit(
    line: &str,
) -> Option<(&'static str, String, String, usize, String)> {
    let root: Value = serde_json::from_str(line).ok()?;
    let functions = root.get("functions")?.as_array()?;
    for func in functions {
        let fn_name = func
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        let Some(blocks) = func.get("blocks").and_then(Value::as_array) else {
            continue;
        };
        for block in blocks {
            let bb = block
                .get("id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string())
                .unwrap_or_else(|| "?".to_string());
            let Some(instructions) = block.get("instructions").and_then(Value::as_array) else {
                continue;
            };
            for (inst_idx, inst) in instructions.iter().enumerate() {
                let Some(op) = inst.get("op").and_then(Value::as_str) else {
                    continue;
                };
                let reason = match op {
                    "boxcall" => "legacy-boxcall",
                    "externcall" => "legacy-externcall",
                    _ => continue,
                };
                return Some((reason, fn_name, bb, inst_idx, op.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse_mir_json_v0_line;
    use crate::mir::{BasicBlockId, Callee, MirInstruction};
    use hakorune_runtime::test_support::ScopedTestConfig;

    fn legacy_boxcall_fixture() -> &'static str {
        r#"{"functions":[{"name":"main","blocks":[{"id":0,"instructions":[{"op":"boxcall","dst":2,"box":1,"method":"id","args":[]},{"op":"ret","value":2}]}]}]}"#
    }

    fn legacy_externcall_fixture() -> &'static str {
        r#"{"functions":[{"name":"main","blocks":[{"id":0,"instructions":[{"op":"externcall","dst":2,"func":"env.console.log","args":[1]},{"op":"ret","value":2}]}]}]}"#
    }

    fn release_mode_env_guard() -> ScopedTestConfig {
        ScopedTestConfig::apply(&[
            ("HAKO_JOINIR_STRICT", Some("0")),
            ("NYASH_JOINIR_STRICT", Some("0")),
            ("NYASH_JOINIR_DEV", Some("0")),
            ("HAKO_JOINIR_DEBUG", Some("0")),
            ("NYASH_JOINIR_DEBUG", Some("0")),
        ])
    }

    #[test]
    fn strict_or_dev_rejects_legacy_boxcall_emit() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_JOINIR_STRICT", Some("1")),
            ("NYASH_JOINIR_STRICT", Some("0")),
            ("NYASH_JOINIR_DEV", Some("0")),
            ("HAKO_JOINIR_DEBUG", Some("0")),
            ("NYASH_JOINIR_DEBUG", Some("0")),
        ]);

        let err = parse_mir_json_v0_line(legacy_boxcall_fixture())
            .expect_err("strict/dev must reject legacy boxcall emit");
        assert!(
            err.contains("[freeze:contract][callsite-retire:legacy-boxcall]"),
            "missing callsite-retire tag: {}",
            err
        );
        assert!(err.contains("op=boxcall"), "missing op in error: {}", err);
    }

    #[test]
    fn strict_or_dev_rejects_legacy_externcall_emit() {
        let _env = ScopedTestConfig::apply(&[
            ("HAKO_JOINIR_STRICT", Some("1")),
            ("NYASH_JOINIR_STRICT", Some("0")),
            ("NYASH_JOINIR_DEV", Some("0")),
            ("HAKO_JOINIR_DEBUG", Some("0")),
            ("NYASH_JOINIR_DEBUG", Some("0")),
        ]);

        let err = parse_mir_json_v0_line(legacy_externcall_fixture())
            .expect_err("strict/dev must reject legacy externcall emit");
        assert!(
            err.contains("[freeze:contract][callsite-retire:legacy-externcall]"),
            "missing callsite-retire tag: {}",
            err
        );
        assert!(
            err.contains("op=externcall"),
            "missing op in error: {}",
            err
        );
    }

    #[test]
    fn release_mode_keeps_legacy_callsite_compat() {
        let _env = release_mode_env_guard();

        let module = parse_mir_json_v0_line(legacy_boxcall_fixture())
            .expect("release/default path keeps legacy parse compatibility");
        let func = module.get_function("main").expect("main exists");
        let insts = &func
            .blocks
            .get(&BasicBlockId::new(0))
            .expect("bb0 exists")
            .instructions;
        assert!(matches!(
            &insts[0],
            MirInstruction::Call(crate::mir::definitions::MirCall {
                callee: Callee::Method { method, .. },
                ..
            }) if method == "id"
        ));
    }
}
