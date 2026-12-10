/*!
 * Phase-1 compatibility CLI bridge — delegate to the Hako phase-1 stub when explicitly enabled.
 *
 * - Entry: NYASH_USE_STAGE1_CLI=1 (default OFF).
 * - Toggle guard for child recursion: NYASH_STAGE1_CLI_CHILD=1 (set by bridge).
 * - Entry path override: STAGE1_CLI_ENTRY or HAKORUNE_STAGE1_ENTRY (optional).
 * - Mode toggles:
 *     - Use --emit-program-json-v0 for native Program(JSON) output.
 *     - STAGE1_EMIT_MIR_JSON=1     : emit mir-json (<source.hako> or STAGE1_PROGRAM_JSON)
 *     - STAGE1_BACKEND={vm|llvm} hint for legacy override paths only (default: CLI backend)
 *
 * Notes
 * - This bridge aims to keep the Rust bootstrap side thin: it only invokes the phase-1 stub
 *   (lang/src/runner/stage1_cli.hako) with script args and exits with the stub's code.
 * - Exact execution plan selection lives in `plan.rs`.
 * - Bridge entry child/enable guard + trace logging live in `entry_guard.rs`.
 * - Stub capture-vs-delegate execution contract lives in `args.rs::Stage1StubExecPlan`.
 * - Route execution facade lives in `route_exec.rs`.
 * - Binary-only direct route execution + exit-code mapping live in `route_exec/direct.rs`.
 * - Phase-1 stub route facade lives in `route_exec/stub.rs`.
 * - Binary-only direct-route facade/compile/emit helpers live in `direct_route/`.
 * - Bridge-local emit output-path policy lives in `emit_paths.rs`.
 * - Phase-1 stub entry resolution + child command/env assembly + prepare-failure mapping live in `stub_child.rs`.
 * - Phase-1 stub plain delegate-status execution + child-spawn-failure mapping live in `stub_delegate.rs`.
 * - Stub emit facade/parse/writeback helpers live in `stub_emit.rs` + `stub_emit/`.
 * - Child env section policy lives behind `env.rs` and the `env/` helper modules.
 * - Phase-1 stub emit stdout parse / validation / writeback live behind `stub_emit.rs` + `stub_emit/`.
 * - Bridge-local Program(JSON v0) file I/O lives in `program_json/orchestrator.rs`.
 * - Bridge-local Program(JSON v0) entry facade/request helpers live in `program_json_entry/`.
 * - When toggles are unset or this is a child invocation, the bridge is a no-op.
 */

mod args;
mod direct_route;
mod emit_paths;
mod entry_guard;
mod env;
mod modules;
mod plan;
mod program_json;
pub(super) mod program_json_entry;
mod route_exec;
mod stub_child;
mod stub_delegate;
mod stub_emit;
#[cfg(test)]
mod test_support;

use super::NyashRunner;
use crate::cli::CliGroups;

impl NyashRunner {
    /// If enabled, run the phase-1 CLI stub as a child process and return its exit code.
    /// Returns None when the bridge is not engaged.
    pub(crate) fn maybe_run_stage1_cli_stub(&self, groups: &CliGroups) -> Option<i32> {
        if !entry_guard::should_engage() {
            return None;
        }

        if groups.emit.dump_physical_program.is_some() {
            eprintln!("❌ --dump-physical-program requires the Rust source EXE route");
            return Some(2);
        }

        if crate::config::env::stage1::emit_program_json() {
            eprintln!("[freeze:contract][stage1-route/hako-cli] use --emit-program-json-v0 for Program JSON");
            return Some(98);
        }

        // Build args
        let args_result = args::build_stage1_args(groups);
        Some(route_exec::execute(
            self,
            groups,
            &args_result,
            plan::decide(&args_result),
        ))
    }
}
