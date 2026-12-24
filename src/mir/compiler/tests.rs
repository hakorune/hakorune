use super::{
    finish_schedule_for_normal_module,
    MirCompiler, MirFinishScheduleV1,
};
use crate::mir::exact_numeric_value_facts::ExactNumericValueFactSource;
use crate::mir::string_corridor::StringCorridorOp;
use crate::mir::test_support::ast::main_program;
use crate::mir::test_support::callable_source_request;
use crate::mir::string_corridor_placement::StringCorridorCandidateKind;
use crate::mir::{
    BasicBlockId, EffectMask, FunctionSignature, MirFunction, MirInstruction, MirModule,
    MirPrinter, MirType,
};
use crate::parser::NyashParser;

#[path = "tests/await_lowering.rs"]
mod await_lowering;
#[path = "tests/basic_lowering.rs"]
mod basic_lowering;
#[path = "tests/finish_schedule.rs"]
mod finish_schedule;
#[path = "tests/numeric_contracts.rs"]
mod numeric_contracts;
#[path = "tests/string_corridor.rs"]
mod string_corridor;

fn verify_callable_source(source: &str, path: &str) {
    MirCompiler::with_options(false)
        .compile_normal(callable_source_request(source, path))
        .expect("compile callable source")
        .into_verified_module()
        .expect("verify callable source");
}

/// The runtime directory the ignored EXE tests link: the repository's
/// release runtime archives, named as the CLI's `--emit-exe-nyrt` would be.
const NATIVE_RUNTIME_FIXTURE_DIR: &str = "target/release";

fn run_callable_source_exe(
    source: &str,
    fixture: &str,
    executable: &std::path::Path,
    runtime: &str,
) -> std::process::Output {
    let path = executable.to_str().expect("UTF-8 executable path");
    let request = callable_source_request(source, fixture).for_closed_app_executable();
    let result = MirCompiler::with_options(true)
        .compile_normal_with_published(request, |view, verification| {
            verification.as_ref().expect("verified MIR");
            assert!(crate::host_providers::llvm_codegen::emit_published_view_exe(
                view, path, &crate::host_providers::llvm_codegen::RuntimeDirectoryV1::for_test(Some(runtime)),
&crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test(), None,
            )?);
            Ok(())
        })
        .unwrap_or_else(|error| panic!("{fixture}: {error}"));
    assert!(matches!(result, crate::mir::NormalPublishedCompileOutcome::Consumed(())));
    std::process::Command::new(executable)
        .env("NYASH_NYRT_SILENT_RESULT", "1")
        .output()
        .expect("run executable")
}
