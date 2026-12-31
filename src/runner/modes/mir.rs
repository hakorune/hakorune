use super::super::NyashRunner;
use nyash_rust::mir::{MirCompiler, MirPrinter, NormalCompileRequestV1};
use std::{fs, process};

#[derive(Clone, Copy)]
enum ClosedArtifact<'path> {
    Exe,
    PhysicalProgram(&'path str),
}

/// Where a MIR-mode run puts its executable. There is one way to build it.
enum ExeDestination<'run> {
    /// `--emit-exe PATH`: written there and reported; the run ends.
    Named(&'run str),
    /// `--backend llvm`: written into a directory of this process alone, made
    /// when emission starts, and handed back to be run.
    Run(&'run mut Option<tempfile::TempDir>),
}

impl ExeDestination<'_> {
    /// Emit into this destination. A failed emission leaves no run directory.
    fn write(&mut self, emit: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
        match self {
            Self::Named(path) => emit(path),
            Self::Run(built) => {
                let directory = tempfile::Builder::new()
                    .prefix("hakorune-run-")
                    .tempdir()
                    .map_err(|error| format!("run directory error: {error}"))?;
                let program = run_program_path(directory.path());
                emit(program.to_str().ok_or("run directory error: path is not UTF-8")?)?;
                **built = Some(directory);
                Ok(())
            }
        }
    }

    /// The executable is there: `--emit-exe` reports it and ends the run; a
    /// run destination returns, and its caller starts it.
    fn written(self) {
        if let Self::Named(path) = self {
            println!("EXE written: {path}");
            process::exit(0);
        }
    }
}

/// The executable inside a run directory.
pub(crate) fn run_program_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join(format!("program{}", std::env::consts::EXE_SUFFIX))
}

fn report_physical_program(kind: &str, path: &str) {
    eprintln!("[physical-program] route={kind}");
    println!("Physical program written: {path}");
}

impl NyashRunner {
    /// Execute MIR compilation and processing mode (split)
    pub(crate) fn execute_mir_mode(&self, filename: &str) {
        self.execute_mir_outputs(filename, None);
    }

    /// The executable `--emit-exe` builds, in a directory of this process.
    /// Every refusal ends the run exactly as it does for `--emit-exe`.
    pub(crate) fn build_run_executable(&self, filename: &str) -> tempfile::TempDir {
        let mut built = None;
        self.execute_mir_outputs(filename, Some(&mut built));
        built.expect("a run destination returns only with its executable")
    }

    fn execute_mir_outputs(&self, filename: &str, run: Option<&mut Option<tempfile::TempDir>>) {
        let code = match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("❌ Error reading file {}: {}", filename, e);
                process::exit(1);
            }
        };

        let prepared =
            match crate::runner::modes::common_util::source_hint::prepare_normal_source_with_imports(
                self, filename, &code,
            ) {
                Ok(prepared) => prepared,
                Err(e) => {
                    eprintln!("❌ {}", e);
                    process::exit(1);
                }
            };
        let crate::runner::modes::common_util::source_hint::PreparedSourceWithImports {
            code: prepared_code,
            imports: prepared_imports,
            lineage: prepared_lineage,
        } = prepared;

        let transformed = match crate::runner::modes::common_util::normal_callable::
            materialize_normal_callable_program_with_identity_and_lineage_v1(
                &prepared_code,
                self.parser_build_config(),
                filename,
                prepared_lineage,
            )
        {
            Ok(transformed) => transformed,
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::Parse(e),
            ) => {
                crate::runner::modes::common_util::diag::print_parse_error_with_context(
                    filename,
                    &prepared_code,
                    &e,
                );
                process::exit(1);
            }
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::Transform(rejected),
            ) => {
                eprintln!("❌ MIR source transform error: {:?}", rejected);
                process::exit(1);
            }
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::SourceLineage(rejected),
            ) => {
                eprintln!("❌ MIR source lineage error: {:?}", rejected);
                process::exit(1);
            }
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::SourceAdmission(rejected),
            ) => {
                eprintln!("❌ MIR source admission error: {:?}", rejected);
                process::exit(1);
            }
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::CompatibilityOrigin(rejected),
            ) => {
                eprintln!("❌ MIR compatibility origin error: {}", rejected);
                process::exit(1);
            }
        };
        let source_backed = matches!(
            transformed,
            crate::runner::modes::common_util::normal_callable::
                NormalCallableMaterializationOutcomeV1::SourceBacked(_)
        );
        let request = match transformed {
            crate::runner::modes::common_util::normal_callable::
                NormalCallableMaterializationOutcomeV1::SourceBacked(source) => {
                NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    Some(filename),
                    prepared_imports,
                )
            }
            crate::runner::modes::common_util::normal_callable::
                NormalCallableMaterializationOutcomeV1::Compatibility(origin) =>
                NormalCompileRequestV1::for_mir_mode_compatibility(
                    origin,
                    Some(filename),
                    prepared_imports,
                ),
        };
        let mut mir_compiler = MirCompiler::with_options(!self.config.no_optimize);
        let groups = self.config.as_groups();
        // A run asks for the executable alone: it takes no output name from
        // the command line, and its build keeps standard output for the program.
        let (emit_mir_json, dump_physical_program, mut exe, tools) = match run {
            Some(built) => (None, None, Some(ExeDestination::Run(built)), self.host_tools.reporting_on_stderr()),
            None => (
                groups.emit.emit_mir_json.as_deref(),
                groups.emit.dump_physical_program.as_deref(),
                groups.emit.emit_exe.as_deref().map(ExeDestination::Named),
                self.host_tools.clone(),
            ),
        };
        let closed_artifact = exe.is_some().then_some(ClosedArtifact::Exe)
            .or_else(|| dump_physical_program.map(ClosedArtifact::PhysicalProgram))
            // JSON keeps its precedence: with it, no closed artifact is built.
            .filter(|_| emit_mir_json.is_none());
        // The compile condition follows the CLI combination once; every
        // output below only consumes the module compiled under it. A closed
        // artifact compiles the closed application under the runtime's
        // typed object store; the other combinations compile all source.
        let request = if closed_artifact.is_some() {
            request
                .for_closed_app_executable()
                .with_runtime_object_storage()
        } else {
            request
        };
        // Whether the compile lane already presented its finished module.
        let mut presented = false;
        // A proven ownership violation ends the run; this presenter is the
        // only reader of that module, and prints its body at most once.
        let mut failed = |module: &crate::mir::MirModule, errors: &[crate::mir::VerificationError]| {
            present_failed_mir(&groups, filename, module, errors)
        };
        // Preserve JSON's explicit precedence when both artifact options exist.
        let compilation = if let Some(json_out) = emit_mir_json.filter(|_| source_backed) {
            // Source-backed MIR JSON emit is a document publication: the
            // artifact contract discharges named-array obligations through
            // the retained handoff; backend-cohort admission stays off this
            // lane.  A compatibility-classified module falls back to the
            // harness writer below, unchanged.
            let emitted = mir_compiler.compile_normal_for_mir_json(request, Some(&mut failed), |view, verification| {
                if let Err(errors) = verification {
                    let details = errors.iter().map(ToString::to_string).collect::<Vec<_>>();
                    return Err(crate::runner::modes::common_util::verifier_gate::build_direct_emit_verify_lines(
                        "mir", "emit-mir-json/direct-verify", &details,
                    ).join("\n"));
                }
                present_mir(&groups, filename, view.module(), verification, view.ownership_coverage());
                crate::runner::mir_json_emit::emit_mir_json_for_published_view(
                    view,
                    std::path::Path::new(json_out),
                )
            });
            match emitted {
                Ok(crate::mir::NormalPublishedCompileOutcome::Consumed(())) => {
                    println!("MIR JSON written: {}", json_out);
                    process::exit(0);
                }
                Ok(crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(result)) => {
                    Ok(result)
                }
                Err(error) => Err(error),
            }
        } else if let Some(artifact) = closed_artifact {
            let emitted = mir_compiler.compile_normal_with_published_presenting(
                request,
                Some(&mut failed),
                |view, verification| {
                    if let Err(errors) = verification {
                        let details = errors.iter().map(ToString::to_string).collect::<Vec<_>>();
                        return Err(crate::runner::modes::common_util::verifier_gate::build_direct_emit_verify_lines(
                            "mir", "emit-exe/direct-verify", &details,
                        ).join("\n"));
                    }
                    present_mir(&groups, filename, view.module(), verification, view.ownership_coverage());
                    let runtime = &self.runtime_directory;
                    match artifact {
                        ClosedArtifact::Exe => {
                            exe.as_mut().expect("an EXE artifact has its destination").write(|out| {
                                if !crate::host_providers::llvm_codegen::emit_published_view_exe(
                                    view, out, runtime, &tools, groups.emit.emit_exe_libs.as_deref(),
                                )? {
                                    return Err("[freeze:contract][published-mir-backend-object] selected EXE lost typed route".to_owned());
                                }
                                Ok(())
                            })?;
                        }
                        ClosedArtifact::PhysicalProgram(out) => {
                            let kind = crate::host_providers::llvm_codegen::dump_published_view_exe_program(
                                view, std::path::Path::new(out), runtime,
                            )?.ok_or("[freeze:contract][published-mir-backend-object] selected EXE lost typed route")?;
                            report_physical_program(kind, out);
                        }
                    }
                    Ok(())
                },
            );
            match emitted {
                Ok(crate::mir::NormalPublishedCompileOutcome::Consumed(())) => match exe {
                    Some(exe) => return exe.written(),
                    None => process::exit(0),
                },
                Ok(crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(result)) => {
                    Ok(result)
                }
                Err(error) => Err(error),
            }
        } else {
            // The dump reads the finished module inside the compile borrow,
            // from the same verification and coverage the result carries.
            presented = true;
            let mut present = |verified: &crate::mir::verification::final_verification::FinalVerificationV1<'_>,
                               coverage: &crate::mir::verification::ownership_coverage::OwnershipCoverageV1| {
                present_mir(&groups, filename, verified.module(), verified.result(), Some(coverage));
            };
            // A source dump with no later output returns no module: its
            // original witnesses stay with the root it was proved under.
            if source_backed && emit_mir_json.is_none()
                && (groups.debug.dump_mir || groups.debug.verify_mir)
            {
                if let Err(e) = mir_compiler.compile_normal_diagnostic(request, Some(&mut failed), &mut present) {
                    eprintln!("❌ MIR compilation error: {}", e);
                    process::exit(1);
                }
                return;
            }
            mir_compiler.compile_normal_presenting(request, Some(&mut failed), Some(&mut present))
        };
        let compile_result = match compilation {
            Ok(result) => result,
            Err(e) => {
                eprintln!("❌ MIR compilation error: {}", e);
                process::exit(1);
            }
        };

        if !presented {
            present_mir(&groups, filename, &compile_result.module, &compile_result.verification_result,
                Some(&compile_result.ownership_coverage));
        }

        crate::runner::modes::common_util::emit_direct::maybe_emit_mir_json_and_exit(
            emit_mir_json,
            &compile_result.verification_result,
            "mir",
            false,
            |out_path| {
                crate::runner::mir_json_emit::emit_mir_json_for_harness(
                    &compile_result.module,
                    out_path,
                )
            },
        );

        if let Some(out) = dump_physical_program {
            use crate::runner::modes::common_util::verifier_gate;
            verifier_gate::enforce_direct_emit_verify_or_exit(
                &compile_result.verification_result,
                "mir",
                verifier_gate::VM_DIRECT_EMIT_EXE_VERIFY_TAG,
            );
            let dumped = crate::runner::modes::common_util::exec::dump_exe_program(
                &compile_result.module,
                &compile_result.proven_null_comparisons,
                std::path::Path::new(out),
            );
            match dumped {
                Ok(kind) => {
                    report_physical_program(kind, out);
                    process::exit(0);
                }
                Err(error) => {
                    eprintln!("❌ {error}");
                    process::exit(1);
                }
            }
        }

        // Only the preselected, non-admitted compatibility result reaches this
        // emitter. A selected callback error never comes back through here.
        if let Some(mut exe) = exe {
            crate::runner::modes::common_util::verifier_gate::enforce_direct_emit_verify_or_exit(
                &compile_result.verification_result,
                "mir",
                crate::runner::modes::common_util::verifier_gate::VM_DIRECT_EMIT_EXE_VERIFY_TAG,
            );
            let emitted = exe.write(|exe_out| {
                // The compatibility executable links the legacy archive of the
                // runner's one resolution; a default without it asks for an
                // explicit directory.
                let runtime = self.runtime_directory.directory_with(
                    crate::host_providers::llvm_codegen::LEGACY_RUNTIME_ARCHIVE,
                    crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1,
                )?;
                crate::runner::modes::common_util::exec::ny_llvmc_emit_proven_exe_lib(
                    &compile_result.module,
                    &compile_result.proven_null_comparisons,
                    exe_out,
                    Some(&runtime),
                    &tools,
                    groups.emit.emit_exe_libs.as_deref(),
                )
            });
            if let Err(error) = emitted {
                eprintln!("❌ {}", error);
                process::exit(1);
            }
            return exe.written();
        }

        // Normal `backend=mir` execution should run the compiled MIR module.
        // The emit/diagnostic routes above exit early, so only the plain
        // interpreter path reaches here.
        if !groups.debug.dump_mir && !groups.debug.verify_mir {
            std::process::exit(self.execute_mir_module_quiet_exit(&compile_result.module));
        }
    }

    /// Minimal MIR emit mode for perf-sensitive startup measurements.
    ///
    /// This path intentionally skips using/prelude resolution and plugin init.
    /// It keeps the lightweight parser-side normalization needed by current
    /// benchmark fixtures, then compiles and writes MIR JSON directly.
    pub(crate) fn execute_mir_json_minimal(&self, filename: &str, out_path: &str) {
        let code = match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(e) => {
                eprintln!("❌ Error reading file {}: {}", filename, e);
                process::exit(1);
            }
        };

        let prepared = match crate::runner::modes::common_util::source_hint::prepare_source_minimal(
            &code, filename,
        ) {
            Ok(prepared) => prepared,
            Err(e) => {
                eprintln!("❌ {}", e);
                process::exit(1);
            }
        };

        let ast = match self.parse_source(&prepared) {
            Ok(ast) => ast,
            Err(e) => {
                crate::runner::modes::common_util::diag::print_parse_error_with_context(
                    filename, &prepared, &e,
                );
                process::exit(1);
            }
        };

        let ast = if crate::r#macro::enabled() {
            crate::r#macro::maybe_expand_and_dump(&ast, false)
        } else {
            ast
        };

        let request = match NormalCompileRequestV1::for_minimal_mir_json(ast, Some(filename)) {
            Ok(request) => request,
            Err(rejected) => {
                eprintln!("❌ MIR compilation error: {}", rejected);
                process::exit(1);
            }
        };
        let mut mir_compiler = MirCompiler::with_options(!self.config.no_optimize);
        let compile_result = match mir_compiler.compile_normal(request) {
            Ok(result) => result,
            Err(e) => {
                eprintln!("❌ MIR compilation error: {}", e);
                process::exit(1);
            }
        };

        let out = std::path::Path::new(out_path);
        if let Err(e) =
            crate::runner::mir_json_emit::emit_mir_json_for_harness_bin(&compile_result.module, out)
        {
            eprintln!("❌ MIR JSON emit error: {}", e);
            process::exit(1);
        }
        println!("MIR JSON written: {}", out.display());
        process::exit(0);
    }
}

/// The one presentation of a compiled module and its final verification:
/// `--verify` reports it, `--dump-mir` prints the module. A failed
/// verification ends the run, so a dump never presents it as a success.
fn present_mir(
    groups: &crate::cli::CliGroups,
    filename: &str,
    module: &crate::mir::MirModule,
    verification: &Result<(), Vec<crate::mir::VerificationError>>,
    coverage: Option<&crate::mir::verification::ownership_coverage::OwnershipCoverageV1>,
) {
    if groups.debug.verify_mir {
        println!("🔍 Verifying MIR...");
        match (verification, coverage) {
            (Err(errors), _) => exit_verification_failed(errors),
            (Ok(()), Some(coverage)) if coverage.is_complete() => println!("✅ MIR verification passed!"),
            // The checks that ran found no error, but they did not reach the
            // ownership of every exit: this is not presented as a pass.
            (Ok(()), coverage) => {
                println!("⚠️ MIR verification: no errors in the checks that ran; ownership of every exit is unconfirmed");
                for row in coverage.map_or(&[][..], |coverage| coverage.unconfirmed()) {
                    println!(
                        "  • unconfirmed: function={} exit={} reason={}",
                        if row.function.is_empty() { "-" } else { &row.function },
                        row.exit.as_deref().unwrap_or("-"),
                        row.reason
                    );
                }
            }
        }
    }
    if groups.debug.dump_mir {
        print_mir_body(groups, filename, module);
        if let Err(errors) = verification {
            exit_verification_failed(errors);
        }
    }
}

/// A proven ownership violation: `--verify` and `--dump-mir` state the
/// failure, the dump prints the same module once, and the run ends nonzero.
/// Without either, the compile error reports it.
fn present_failed_mir(
    groups: &crate::cli::CliGroups,
    filename: &str,
    module: &crate::mir::MirModule,
    errors: &[crate::mir::VerificationError],
) {
    if !groups.debug.verify_mir && !groups.debug.dump_mir {
        return;
    }
    if groups.debug.verify_mir {
        println!("🔍 Verifying MIR...");
    }
    eprintln!("❌ MIR verification failed:");
    for error in errors {
        eprintln!("  • {}", error);
    }
    if groups.debug.dump_mir {
        print_mir_body(groups, filename, module);
    }
    process::exit(1);
}

fn print_mir_body(groups: &crate::cli::CliGroups, filename: &str, module: &crate::mir::MirModule) {
    let mut printer = if groups.debug.mir_verbose { MirPrinter::verbose() } else { MirPrinter::new() };
    printer.set_show_effects_inline(groups.debug.mir_verbose_effects);
    println!("🚀 MIR Output for {}:", filename);
    println!("{}", printer.print_module(module));
}

/// The one way a failed final verification ends a MIR-mode run.
fn exit_verification_failed(errors: &[crate::mir::VerificationError]) -> ! {
    eprintln!("❌ MIR verification failed:");
    for error in errors {
        eprintln!("  • {}", error);
    }
    process::exit(1);
}
