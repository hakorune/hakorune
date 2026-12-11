/*!
 * core_bridge.rs — NyVM wrapper bridge helpers
 *
 * Provides a JSON canonicalizer for NyVmDispatcher wrapper path.
 * Optional env toggle:
 *   - HAKO_BRIDGE_METHODIZE / NYASH_BRIDGE_METHODIZE:
 *       Retired; requests fail before JSON canonicalization.
 * Dumps payload when `HAKO_DEBUG_NYVM_BRIDGE_DUMP` is set to a file path.
 */

use std::{env, fs};

pub fn canonicalize_module_json(input: &str) -> Result<String, String> {
    ensure_methodize_disabled()?;
    ensure_singleton_injection_disabled()?;
    if let Ok(path) = env::var("HAKO_DEBUG_NYVM_BRIDGE_DUMP") {
        if !path.trim().is_empty() {
            if let Err(e) = fs::write(&path, input.as_bytes()) {
                // Phase 98: ConsoleService if available, otherwise eprintln
                hakorune_runtime::console_println!("[bridge/dump] write error: {}", e);
            }
        }
    }

    Ok(input.to_owned())
}

pub(crate) fn ensure_methodize_disabled() -> Result<(), String> {
    if env_flag("HAKO_BRIDGE_METHODIZE") || env_flag("NYASH_BRIDGE_METHODIZE") {
        return Err(
            "[freeze:contract][mir-json-bridge/methodize-retired] methodize compatibility reissuer is retired"
                .to_owned(),
        );
    }
    Ok(())
}

pub(crate) fn ensure_singleton_injection_disabled() -> Result<(), String> {
    if env_flag("HAKO_BRIDGE_INJECT_SINGLETON") || env_flag("NYASH_BRIDGE_INJECT_SINGLETON") {
        return Err(
            "[freeze:contract][mir-json-bridge/singleton-injection-retired] singleton compatibility reissuer is retired"
                .to_owned(),
        );
    }
    Ok(())
}

fn env_flag(name: &str) -> bool {
    env::var(name)
        .ok()
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn with_env<F: FnOnce() -> R, R>(key: &str, val: &str, f: F) -> R {
        let prev = env::var(key).ok();
        env::set_var(key, val);
        let result = f();
        if let Some(prev_val) = prev {
            env::set_var(key, prev_val);
        } else {
            env::remove_var(key);
        }
        result
    }

    #[test]
    fn singleton_injection_disabled_noop() {
        env::remove_var("HAKO_BRIDGE_INJECT_SINGLETON");
        env::remove_var("NYASH_BRIDGE_INJECT_SINGLETON");
        env::remove_var("HAKO_BRIDGE_METHODIZE");
        env::remove_var("NYASH_BRIDGE_METHODIZE");
        let input = r#"{"functions":[{"blocks":[{"instructions":[{"op":"mir_call","mir_call":{"callee":{"type":"ModuleFunction","name":"LLVMPhiInstructionBox.lower_phi"},"args":[1,2]}}]}]}]}"#;
        let output = canonicalize_module_json(input).expect("canonicalize");
        assert_eq!(output, input);

        let error = with_env("HAKO_BRIDGE_INJECT_SINGLETON", "1", || {
            canonicalize_module_json(input).expect_err("retired singleton must stop")
        });
        assert!(error.contains("[freeze:contract][mir-json-bridge/singleton-injection-retired]"));
    }

    #[test]
    fn singleton_injection_enabled_rewrites_static_box() {
        let input = r#"{"functions":[{"blocks":[{"instructions":[{"op":"mir_call","mir_call":{"callee":{"type":"ModuleFunction","name":"LLVMPhiInstructionBox.lower_phi"},"args":[1,2]}}]}]}]}"#;
        let error = with_env("NYASH_BRIDGE_INJECT_SINGLETON", "1", || {
            canonicalize_module_json(input).expect_err("retired singleton alias must stop")
        });
        assert!(error.contains("[freeze:contract][mir-json-bridge/singleton-injection-retired]"));
    }
}
