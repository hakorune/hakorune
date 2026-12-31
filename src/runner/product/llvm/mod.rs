//! `--backend llvm`: build the executable `--emit-exe` builds, run it, and end
//! with its exit code. `NYASH_LLVM_OBJ_OUT` asks for an object file instead.

use super::super::NyashRunner;
use std::fs;

// Modularized boxes for LLVM mode
mod compile_options;
mod error;
mod exit_reporter;
mod mir_compiler;
mod pipeline_plan;
mod pipeline_report;
mod plugin_init;
mod report;

// Re-export error types for convenience
use self::error::LlvmRunError;
use self::pipeline_plan::LlvmPipelinePlan;
use self::pipeline_report::{LlvmPipelineReport, PipelineReportBox};

impl NyashRunner {
    /// Execute LLVM mode (split)
    pub(crate) fn execute_llvm_mode(&self, filename: &str) {
        match requested_object_output_path() {
            Some(out_path) => self.emit_llvm_object(filename, out_path),
            None => self.run_llvm_program(filename),
        }
    }

    /// The program inherits this process's standard streams and receives the
    /// arguments after `--`. A program ended by a signal ends this run with 1.
    fn run_llvm_program(&self, filename: &str) -> ! {
        let directory = self.build_run_executable(filename);
        let started = std::process::Command::new(crate::runner::modes::mir::run_program_path(
            directory.path(),
        ))
        .args(&self.config.script_args)
        .spawn();
        // A running program outlives its file name, so the directory is removed
        // now: a signal that ends this process then leaves nothing behind.
        // Where a running file cannot be removed, it goes after the run.
        let directory = (!cfg!(unix)).then_some(directory);
        let status = started.and_then(|mut program| program.wait());
        drop(directory);
        match status {
            Ok(status) => exit_reporter::ExitReporterBox::emit_and_exit(status.code().unwrap_or(1)),
            Err(error) => report::emit_error_and_exit(LlvmRunError::fatal(format!(
                "run executable error: {error}"
            ))),
        }
    }

    fn emit_llvm_object(&self, filename: &str, out_path: String) {
        // Step 1: Plugin initialization
        if let Err(e) = plugin_init::PluginInitBox::init() {
            report::emit_error_and_exit(LlvmRunError::fatal(format!("Plugin init error: {}", e)));
        }

        // Read the file
        let code = match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(e) => {
                report::emit_error_and_exit(LlvmRunError::fatal(format!(
                    "Error reading file {}: {}",
                    filename, e
                )));
            }
        };

        // Step 3: use the same source preparation contract as MIR emit mode.
        let prepared =
            match crate::runner::modes::common_util::source_hint::prepare_normal_source_with_imports(
                self, filename, &code,
            ) {
                Ok(prepared) => prepared,
                Err(e) => {
                    report::emit_error_and_exit(LlvmRunError::fatal(format!("{}", e)));
                }
            };
        let crate::runner::modes::common_util::source_hint::PreparedSourceWithImports {
            code: prepared_code,
            imports: prepared_imports,
            lineage: prepared_lineage,
        } = prepared;

        let materialized = match crate::runner::modes::common_util::normal_callable::
            materialize_normal_callable_program_with_identity_and_lineage_v1(
                &prepared_code,
                self.parser_build_config(),
                filename,
                prepared_lineage,
            )
        {
            Ok(materialized) => materialized,
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::Parse(e),
            ) => {
                crate::runner::modes::common_util::diag::print_parse_error_with_context(
                    filename,
                    &prepared_code,
                    &e,
                );
                report::emit_error_and_exit(LlvmRunError::fatal(format!("Parse error: {}", e)));
            }
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::Transform(rejected),
            ) => report::emit_error_and_exit(LlvmRunError::fatal(format!(
                "Normal callable source transform error: {:?}",
                rejected
            ))),
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::SourceLineage(rejected),
            ) => report::emit_error_and_exit(LlvmRunError::fatal(format!(
                "Normal callable source lineage error: {:?}",
                rejected
            ))),
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::SourceAdmission(rejected),
            ) => report::emit_error_and_exit(LlvmRunError::fatal(format!(
                "Normal callable source admission error: {:?}",
                rejected
            ))),
            Err(
                crate::runner::modes::common_util::normal_callable::
                    NormalCallableMaterializationErrorV1::CompatibilityOrigin(rejected),
            ) => report::emit_error_and_exit(LlvmRunError::fatal(format!(
                "Normal callable compatibility origin error: {}",
                rejected
            ))),
        };

        let pipeline_plan = LlvmPipelinePlan::current_default();
        let mut pipeline_report = LlvmPipelineReport::new(&pipeline_plan);
        // Compile to MIR
        let compilation = if cfg!(feature = "llvm-boundary") {
            match compile_options::CompileOptionsBox::compile_normal_callable_with_published(
                materialized,
                Some(filename),
                prepared_imports,
                pipeline_plan.compile_options,
                |view, _verification| {
                    if crate::runner::modes::common_util::exec::selected_dynamic_aot_metadata_present(view.module())? {
                        return Err("selected Dynamic object emission is not a live Boundary artifact route; request --emit-exe".to_owned());
                    }
                    if crate::host_providers::llvm_codegen::try_compile_published_view_object(
                        view,
                        &out_path,
                        &self.runtime_directory,
                        &self.host_tools,
                    )? {
                        Ok(())
                    } else {
                        Err("[freeze:contract][published-mir-backend-object] selected OBJ lost typed route".to_owned())
                    }
                },
            ) {
                Ok(crate::mir::NormalPublishedCompileOutcome::Consumed(())) => {
                    pipeline_report.execution_backend = "obj_out";
                    PipelineReportBox::emit_if_requested(&pipeline_report);
                    return;
                }
                Ok(crate::mir::NormalPublishedCompileOutcome::ExplicitCompatibility(result)) => {
                    Ok(result)
                }
                Err(error) => Err(error),
            }
        } else {
            compile_options::CompileOptionsBox::compile_normal_callable(
                materialized,
                Some(filename),
                prepared_imports,
                pipeline_plan.compile_options,
            )
        };
        let compile_result = match compilation {
            Ok(result) => result,
            Err(e) => {
                report::emit_error_and_exit(LlvmRunError::fatal(format!("{}", e)));
            }
        };

        let selected_dynamic =
            match crate::runner::modes::common_util::exec::selected_dynamic_aot_metadata_present(
                &compile_result.module,
            ) {
                Ok(selected) => selected,
                Err(error) => report::emit_error_and_exit(LlvmRunError::fatal(error)),
            };

        if selected_dynamic {
            if let Err(error) = crate::runner::modes::common_util::selected_dynamic_identity::
                validate_selected_dynamic_launch_helper_identity(&compile_result.module)
            {
                report::emit_error_and_exit(LlvmRunError::fatal(error));
            }
        }

        let module = if selected_dynamic {
            compile_result
                .into_verified_module()
                .unwrap_or_else(|error| {
                    report::emit_error_and_exit(LlvmRunError::fatal(format!(
                        "selected MIR verification failed: {error}"
                    )))
                })
        } else {
            // Ordinary compatibility retains its historical result handling;
            // the selected lane is the only route that consumes the strict
            // verification fence here.
            compile_result.module
        };

        pipeline_report.execution_backend = "obj_out";
        PipelineReportBox::emit_if_requested(&pipeline_report);
        emit_requested_object_or_exit(
            &module,
            &out_path,
            selected_dynamic,
            &self.runtime_directory,
            &self.host_tools,
        );
    }
}

fn requested_object_output_path() -> Option<String> {
    std::env::var("NYASH_LLVM_OBJ_OUT").ok()
}

fn emit_requested_object_or_exit(
    _module: &nyash_rust::mir::MirModule,
    _out_path: &str,
    selected_dynamic: bool,
    _runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
    _tools: &crate::host_providers::llvm_codegen::HostToolsV1,
) {
    if selected_dynamic {
        report::emit_error_and_exit(LlvmRunError::fatal(
            "selected Dynamic object emission is not a live Boundary artifact route; request --emit-exe",
        ));
    }
    #[cfg(feature = "llvm-boundary")]
    {
        if let Err(e) =
            crate::runner::modes::common_util::exec::ny_llvmc_emit_obj_lib(
                _module, _out_path, _runtime, _tools,
            )
        {
            report::emit_error_and_exit(LlvmRunError::fatal(format!("{}", e)));
        }
        return;
    }
    #[cfg(not(feature = "llvm-boundary"))]
    {
        report::emit_error_and_exit(LlvmRunError::fatal(
            "LLVM backend not available (object emit)",
        ));
    }
}
