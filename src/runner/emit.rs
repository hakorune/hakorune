use super::NyashRunner;
use crate::cli::CliGroups;
use crate::runner::stage1_bridge::program_json_entry;

impl NyashRunner {
    pub(super) fn maybe_emit_and_exit(&self, groups: &CliGroups) -> bool {
        require_source_file_for_emit_routes(groups);

        // RVP-0-min1:
        // hako-prefixed routes are stage1-only; rust emit path must not absorb them implicitly.
        if groups.emit.hako_emit_mir_json || groups.emit.hako_run {
            eprintln!(
                "[freeze:contract][stage1-route/hako-cli] expected=stage1-stub got=rust-emit"
            );
            std::process::exit(1);
        }

        if let Some(path) = groups.emit.emit_mir_json_minimal.as_ref() {
            let Some(file) = groups.input.file.as_ref() else {
                eprintln!("❌ --emit-mir-json-minimal requires an input file");
                std::process::exit(1);
            };
            self.execute_mir_json_minimal(file, path);
        }

        // Emit Program(JSON v0) via the explicit compat-only Stage-1 bridge flag and exit.
        if program_json_entry::emit_program_json_v0_requested(groups) {
            hakorune_runtime::runtime::deprecations::warn_stage1_bridge_program_json_route_once();
            program_json_entry::emit_program_json_v0_and_exit(groups);
        }

        // Emit AST JSON and exit (direct Rust parser route).
        if let Some(path) = groups.emit.emit_parser_evidence_ast_json.as_ref() {
            let Some(file) = groups.input.file.as_ref() else {
                eprintln!("❌ --emit-parser-evidence-ast-json requires an input file");
                std::process::exit(1);
            };
            let code = match std::fs::read_to_string(file) {
                Ok(code) => code,
                Err(error) => {
                    eprintln!("❌ Error reading file {}: {}", file, error);
                    std::process::exit(1);
                }
            };
            let build_config = crate::parser::ParserBuildConfig {
                grammar_profile: groups.parser.grammar_profile,
                ..crate::parser::ParserBuildConfig::default()
            };
            let ast = match crate::parser::NyashParser::parse_grammar_evidence_from_string_with_build_config(
                code.as_str(),
                build_config,
            ) {
                Ok(ast) => ast,
                Err(error) => {
                    crate::runner::modes::common_util::diag::print_parse_error_with_context(
                        file, &code, &error,
                    );
                    std::process::exit(1);
                }
            };
            let payload = crate::r#macro::ast_json::ast_to_json_roundtrip(&ast);
            if let Err(error) = std::fs::write(path, payload.to_string()) {
                eprintln!("❌ parser evidence AST JSON write error: {}", error);
                std::process::exit(1);
            }
            std::process::exit(0);
        }

        // Emit AST JSON and exit (direct Rust parser route).
        if let Some(path) = groups.emit.emit_ast_json.as_ref() {
            let Some(file) = groups.input.file.as_ref() else {
                eprintln!("❌ --emit-ast-json requires an input file");
                std::process::exit(1);
            };

            // Phase 90-A: fs 系移行
            let ring0 = hakorune_runtime::runtime::ring0::get_global_ring0();
            let code = match ring0.fs.read_to_string(std::path::Path::new(file)) {
                Ok(code) => code,
                Err(e) => {
                    eprintln!("❌ Error reading file {}: {}", file, e);
                    std::process::exit(1);
                }
            };

            let ast = match self.parse_source(&code) {
                Ok(ast) => ast,
                Err(e) => {
                    crate::runner::modes::common_util::diag::print_parse_error_with_context(
                        file, &code, &e,
                    );
                    std::process::exit(1);
                }
            };

            let prog = crate::r#macro::ast_json::ast_to_json_roundtrip(&ast);
            let out_path = std::path::Path::new(path);
            if let Err(e) = std::fs::write(out_path, prog.to_string()) {
                eprintln!("❌ emit-ast-json write error: {}", e);
                std::process::exit(1);
            }
            println!("AST JSON written: {}", out_path.display());
            std::process::exit(0);
        }

        false
    }
}

fn require_source_file_for_emit_routes(groups: &CliGroups) {
    if groups.input.file.is_some() {
        return;
    }

    let Some(route) = source_file_required_emit_route(groups) else {
        return;
    };

    eprintln!("❌ {route} requires an input .hako file");
    eprintln!("   usage: hakorune {route} <output> <input.hako>");
    std::process::exit(2);
}

fn source_file_required_emit_route(groups: &CliGroups) -> Option<&'static str> {
    if groups.emit.emit_mir_json.is_some() {
        Some("--emit-mir-json")
    } else if groups.emit.emit_exe.is_some() {
        Some("--emit-exe")
    } else {
        None
    }
}
