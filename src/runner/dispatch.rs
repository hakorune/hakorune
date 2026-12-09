/*!
 * Runner dispatch helpers — execute MIR module and report result
 */

use super::*;
use std::{fs, process};

/// Thin file dispatcher: select backend and delegate to mode executors
pub(crate) fn execute_file_with_backend(runner: &NyashRunner, filename: &str) {
    // Note: hv1 direct route is now handled at main.rs entry point (before NyashRunner creation).
    // This function is only called after plugins and runner initialization have already occurred.

    // Selfhost pipeline (Ny -> JSON v0) — consolidated env toggle
    // Primary: NYASH_USE_NY_COMPILER=0|1; legacy disables accepted with deprecation warning
    if crate::config::env::use_ny_compiler() {
        if runner.try_run_selfhost_pipeline(filename) {
            return;
        } else {
            crate::cli_v!(
                "[ny-compiler] fallback to default path (MVP unavailable for this input)"
            );
        }
    }

    // Direct MIR(JSON) is handled by runner/mod.rs before this dispatcher.
    let groups = runner.config.as_groups();
    // AST dump mode
    if groups.debug.dump_ast {
        println!("🧠 Hakorune AST Dump - Processing file: {}", filename);
        let code = match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("❌ Error reading file {}: {}", filename, e);
                process::exit(1);
            }
        };
        let ast = match runner.parse_source(&code) {
            Ok(ast) => ast,
            Err(e) => {
                crate::runner::modes::common_util::diag::print_parse_error_with_context(
                    filename, &code, &e,
                );
                process::exit(1);
            }
        };
        // Optional macro expansion dump (no-op expansion for now)
        let ast2 = if crate::r#macro::enabled() {
            let a = crate::r#macro::maybe_expand_and_dump(&ast, true);
            crate::runner::modes::macro_child::normalize_core_pass(&a)
        } else {
            ast.clone()
        };
        crate::r#macro::require_file_functions(&ast2);
        println!("{:#?}", ast2);
        return;
    }

    // Dump expanded AST as JSON v0 and exit
    if runner.config.dump_expanded_ast_json {
        let code = match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("❌ Error reading file {}: {}", filename, e);
                process::exit(1);
            }
        };
        let ast = match runner.parse_source(&code) {
            Ok(ast) => ast,
            Err(e) => {
                crate::runner::modes::common_util::diag::print_parse_error_with_context(
                    filename, &code, &e,
                );
                process::exit(1);
            }
        };
        let expanded = if crate::r#macro::enabled() {
            let a = crate::r#macro::maybe_expand_and_dump(&ast, false);
            crate::runner::modes::macro_child::normalize_core_pass(&a)
        } else {
            ast
        };
        crate::r#macro::require_file_functions(&expanded);
        let j = crate::r#macro::ast_json::ast_to_json_roundtrip(&expanded);
        println!("{}", j.to_string());
        return;
    }

    // MIR dump/verify
    if groups.debug.dump_mir || groups.debug.verify_mir {
        crate::cli_v!(
            "🚀 Hakorune MIR Compiler - Processing file: {} 🚀",
            filename
        );
        runner.execute_mir_mode(filename);
        return;
    }

    if groups.emit.emit_wat.is_some() {
        #[cfg(feature = "wasm-backend")]
        {
            let output_path = groups
                .emit
                .emit_wat
                .as_ref()
                .expect("emit_wat presence checked");
            runner.execute_emit_wat_mode(filename, output_path);
            return;
        }
        #[cfg(not(feature = "wasm-backend"))]
        {
            eprintln!("❌ WAT emit not available. Please rebuild with: cargo build --features wasm-backend");
            process::exit(1);
        }
    }

    // WASM / AOT (feature-gated)
    if groups.compile_wasm {
        #[cfg(feature = "wasm-backend")]
        {
            runner.execute_wasm_mode(filename);
            return;
        }
        #[cfg(not(feature = "wasm-backend"))]
        {
            eprintln!("❌ WASM backend not available. Please rebuild with: cargo build --features wasm-backend");
            process::exit(1);
        }
    }

    // Backend selection
    if crate::config::env::emit_mir_trace() {
        eprintln!(
            "[dispatch] backend={} file={} path=backend-select",
            groups.backend.backend, filename
        );
    }
    match groups.backend.backend.as_str() {
        "mir" => {
            crate::cli_v!(
                "🚀 Hakorune MIR Compiler - Processing file: {} 🚀",
                filename
            );
            runner.execute_mir_mode(filename);
        }
        "llvm" => {
            crate::cli_v!("⚡ Hakorune LLVM Backend - Executing file: {} ⚡", filename);
            runner.execute_llvm_mode(filename);
        }
        other => {
            eprintln!(
                "❌ Unknown backend: {}. Use mir or llvm.",
                other
            );
            std::process::exit(2);
        }
    }
}

impl NyashRunner {
    /// Execute a MIR module quietly and return an OS exit code derived from the
    /// program's return value (Integer/Bool/Float). Strings and other values map to 0.
    /// - Integer: value as i64, truncated to 0..=255 (two's complement wrap)
    /// - Bool:    true=1, false=0
    /// - Float:   floor toward zero (as i64), truncated to 0..=255
    pub(crate) fn execute_mir_module_quiet_exit(&self, _module: &crate::mir::MirModule) -> i32 {
        eprintln!(
            "❌ MIR VM reference execution is not available in this build. Use an explicit EXE/AOT emit route."
        );
        2
    }

    pub(crate) fn execute_mir_module(&self, module: &crate::mir::MirModule) {
        // If CLI requested MIR JSON emit, write to file and exit immediately.
        let groups = self.config.as_groups();
        if let Some(path) = groups.emit.emit_mir_json.as_ref() {
            let p = std::path::Path::new(path);
            if let Err(e) = crate::runner::mir_json_emit::emit_mir_json_for_harness_bin(module, p) {
                eprintln!("❌ MIR JSON emit error: {}", e);
                std::process::exit(1);
            }
            println!("MIR JSON written: {}", p.display());
            std::process::exit(0);
        }
        // If CLI requested EXE emit, generate JSON then invoke ny-llvmc to link NyRT and exit.
        if let Some(exe_out) = groups.emit.emit_exe.as_ref() {
            if let Err(e) = crate::runner::modes::common_util::exec::ny_llvmc_emit_exe_bin(
                module,
                exe_out,
                groups.emit.emit_exe_nyrt.as_deref(),
                groups.emit.emit_exe_libs.as_deref(),
            ) {
                eprintln!("❌ {}", e);
                std::process::exit(1);
            }
            println!("EXE written: {}", exe_out);
            std::process::exit(0);
        }

        eprintln!(
            "❌ MIR VM reference execution is not available in this build. Use --emit-exe / --emit-mir-json."
        );
        std::process::exit(2);
    }
}
