use crate::runner::NyashRunner;

use super::using::collect_using_and_strip;

/// Profile-aware prelude resolution wrapper (single entrypoint).
/// - Delegates to `collect_using_and_strip` for the first pass.
/// - Resolves nested preludes via DFS for the default text-merge route and the
///   optional AST compatibility route, then injects OperatorBox preludes when
///   available (stringify/compare/add).
/// - Compatibility/VM callers retain observer injection; normal callers use the
///   explicit-dependency wrapper below, sharing the same resolution logic.
pub fn resolve_prelude_paths_profiled(
    runner: &NyashRunner,
    code: &str,
    filename: &str,
) -> Result<(String, Vec<String>), String> {
    resolve_prelude_paths(runner, code, filename, true)
}

/// Selected normal source consists only of user input and explicit dependencies.
pub fn resolve_normal_prelude_paths_profiled(
    runner: &NyashRunner,
    code: &str,
    filename: &str,
) -> Result<(String, Vec<String>), String> {
    resolve_prelude_paths(runner, code, filename, false)
}

fn resolve_prelude_paths(
    runner: &NyashRunner,
    code: &str,
    filename: &str,
    include_operator_observers: bool,
) -> Result<(String, Vec<String>), String> {
    // First pass: strip using from the main source and collect direct prelude paths
    let (cleaned, direct, _imports) = collect_using_and_strip(runner, code, filename)?;
    // Recursively collect nested preludes (DFS) for the default text-merge
    // route and the optional AST compatibility route.
    // Rationale: even when we merge via text, nested `using` inside preludes
    // must be discovered so that their definitions are present at runtime
    // (e.g., runner_min -> lower_* boxes). Previously this only ran when
    // NYASH_USING_AST=1, which caused unresolved calls in inline flows.
    let _ast_on = crate::config::env::using_ast_requested();
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for p in direct.iter() {
        dfs(runner, p, &mut out, &mut seen)?;
    }
    if !include_operator_observers {
        return Ok((cleaned, out));
    }
    // Operator Boxes prelude injection（観測“常時ON”のため）
    // stringify/compare/add は常に注入（存在時）。その他（bitwise等）は ALL 指定時のみ。
    let opbox_all = hakorune_runtime::config::env::env_bool("NYASH_OPERATOR_BOX_ALL");

    if let Some(root) =
        crate::runner::modes::common_util::resolve::root::resolve_repo_root(Some(filename))
    {
        let must_have = [
            "apps/lib/std/operators/stringify.hako",
            "apps/lib/std/operators/compare.hako",
            "apps/lib/std/operators/add.hako",
        ];
        for rel in must_have.iter() {
            let p = root.join(rel);
            if p.exists() {
                let path = p.to_string_lossy().to_string();
                if !out.iter().any(|x| x == &path) {
                    out.push(path);
                }
            }
        }
    }
    // Inject remaining arithmetic/bitwise/unary operator modules when ALL is requested
    if opbox_all {
        if let Some(root) =
            crate::runner::modes::common_util::resolve::root::resolve_repo_root(Some(filename))
        {
            let rels = vec![
                "apps/lib/std/operators/sub.hako",
                "apps/lib/std/operators/mul.hako",
                "apps/lib/std/operators/div.hako",
                "apps/lib/std/operators/mod.hako",
                // Shifts / bitwise (parser tokens now supported)
                "apps/lib/std/operators/shl.hako",
                "apps/lib/std/operators/shr.hako",
                "apps/lib/std/operators/bitand.hako",
                "apps/lib/std/operators/bitor.hako",
                "apps/lib/std/operators/bitxor.hako",
                "apps/lib/std/operators/neg.hako",
                "apps/lib/std/operators/not.hako",
                "apps/lib/std/operators/bitnot.hako",
            ];
            for rel in rels {
                let p = root.join(rel);
                if p.exists() {
                    let path = p.to_string_lossy().to_string();
                    if !out.iter().any(|x| x == &path) {
                        out.push(path);
                    }
                }
            }
        }
    }
    // Even when the AST compatibility path is disabled, still return the
    // discovered nested prelude list so that the text merger can inline all
    // dependencies. This keeps behavior consistent across strategies and fixes
    // nested `using` resolution.
    Ok((cleaned, out))
}

fn normalize_path(path: &str) -> (String, String) {
    use std::path::PathBuf;
    match PathBuf::from(path).canonicalize() {
        Ok(canon) => {
            let s = canon.to_string_lossy().to_string();
            (s.clone(), s)
        }
        Err(_) => {
            // Fall back to the original path representation.
            (path.to_string(), path.to_string())
        }
    }
}

fn dfs(
    runner: &NyashRunner,
    path: &str,
    out: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
) -> Result<(), String> {
    let (key, real_path) = normalize_path(path);
    if !seen.insert(key.clone()) {
        return Ok(());
    }
    // Phase 90-A: fs 系移行
    let ring0 = hakorune_runtime::runtime::ring0::get_global_ring0();
    let src = ring0
        .fs
        .read_to_string(std::path::Path::new(&real_path))
        .map_err(|e| format!("using: failed to read '{}': {}", real_path, e))?;
    let (_cleaned, nested, _nested_imports) = collect_using_and_strip(runner, &src, &real_path)?;
    for n in nested.iter() {
        dfs(runner, n, out, seen)?;
    }
    out.push(real_path);
    Ok(())
}
