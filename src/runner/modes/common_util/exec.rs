use std::path::Path;

use crate::host_providers::llvm_codegen::HostToolsV1;

fn hint_ny_llvmc_missing(path: &std::path::Path) -> String {
    format!(
        "ny-llvmc not found (tried: {}).\nHints:\n  - Build it: cargo build -p nyash-llvm-compiler --release\n  - Place it next to the running hakorune\n  - Or name it with NYASH_NY_LLVM_COMPILER=/full/path/to/ny-llvmc\n",
        path.display()
    )
}

/// A child `ny-llvmc` opens the FFI library this run resolved, given as an
/// absolute path, so parent and child never use different libraries.
fn pin_ffi_library(cmd: &mut std::process::Command, tools: &HostToolsV1) -> Result<(), String> {
    cmd.env("HAKO_AOT_FFI_LIB", tools.ffi_library()?);
    Ok(())
}

fn hint_nyrt_missing(dir: &str) -> String {
    let lib = Path::new(dir).join("libnyash_kernel.a");
    format!(
        "nyrt runtime not found (missing: {}).\nHints:\n  - Build it: cargo build -p nyash_kernel --release\n  - Name the runtime directory with --emit-exe-nyrt DIR; without it, the directory of the running hakorune is used\n",
        lib.display()
    )
}

fn verify_nyrt_dir(dir: &str) -> Result<(), String> {
    let lib = Path::new(dir).join("libnyash_kernel.a");
    if lib.exists() {
        return Ok(());
    }
    Err(hint_nyrt_missing(dir))
}

#[inline(always)]
fn ambient_skip_nyrt_precheck() -> bool {
    // Keep default behavior unchanged. Harness/dev route can opt out of
    // runner-side precheck and let ny-llvmc decide its own runtime path.
    crate::config::env::llvm_harness_child_nyrt_precheck_bypass()
}

/// `nyrt_dir` is the runner's one resolution of the runtime directory
/// (`--emit-exe-nyrt`, else the directory of the running hakorune). No
/// directory is refused here; nothing falls back to the environment, a
/// project root or the working directory.
fn apply_nyrt_arg(
    cmd: &mut std::process::Command,
    nyrt_dir: Option<&str>,
    skip_precheck: bool,
) -> Result<(), String> {
    match nyrt_dir {
        Some(dir) => {
            if !skip_precheck {
                verify_nyrt_dir(dir)?;
            }
            cmd.arg("--nyrt").arg(dir);
        }
        None if !skip_precheck => {
            return Err(crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1.to_owned());
        }
        None => {}
    }
    Ok(())
}

fn ny_llvmc_driver_arg_from_backend(backend: Option<&str>) -> Result<Option<&'static str>, String> {
    match backend.map(str::trim).filter(|value| !value.is_empty()) {
        Some("native") => Err(
            "NYASH_LLVM_BACKEND=native is canary-only now; invoke ny-llvmc --driver native directly instead of routing it through hakorune".to_string(),
        ),
        _ => Ok(None),
    }
}

fn apply_ny_llvmc_driver_arg(cmd: &mut std::process::Command) -> Result<(), String> {
    if let Some(driver) =
        ny_llvmc_driver_arg_from_backend(std::env::var("NYASH_LLVM_BACKEND").ok().as_deref())?
    {
        cmd.arg("--driver").arg(driver);
    }
    Ok(())
}

fn append_ny_llvmc_extra_libs_arg(cmd: &mut std::process::Command, extra_libs: Option<&str>) {
    if let Some(flags) = extra_libs {
        if !flags.trim().is_empty() {
            cmd.arg("--libs").arg(flags);
        }
    }
}

fn prepare_ny_llvmc_emit_json_path() -> std::path::PathBuf {
    let tmp_dir = std::path::Path::new("tmp");
    let _ = std::fs::create_dir_all(tmp_dir);
    tmp_dir.join(format!("nyash_cli_emit_{}.json", std::process::id()))
}

/// Census the already-sealed selected Dynamic metadata pair on a candidate
/// module.  This is a physical route query, not a second semantic issuer:
/// the package adapter/session already issued both slots.  A partial pair or
/// more than one pair is rejected before any backend process is spawned.
pub(crate) fn selected_dynamic_aot_metadata_present(
    module: &crate::mir::MirModule,
) -> Result<bool, String> {
    use crate::mir::function::DynamicV2MetadataPairObservation;

    let mut selected = 0usize;
    for (name, function) in &module.functions {
        match function.metadata.selected_dynamic_metadata_observation() {
            DynamicV2MetadataPairObservation::Ordinary => {}
            DynamicV2MetadataPairObservation::Selected { .. } => {
                selected += 1;
            }
            DynamicV2MetadataPairObservation::Scrubbed => {
                return Err(format!(
                    "selected Dynamic metadata pair is scrubbed for function {name}"
                ));
            }
            DynamicV2MetadataPairObservation::Partial => {
                return Err(format!(
                    "selected Dynamic metadata pair is partial for function {name}"
                ));
            }
        }
    }
    match selected {
        0 => Ok(false),
        1 => Ok(true),
        count => Err(format!(
            "selected Dynamic metadata pair count={count} expected=1"
        )),
    }
}

fn validate_selected_dynamic_boundary_route_values(
    compile_recipe: Option<&str>,
    compat_replay: Option<&str>,
    emit_provider: Option<&str>,
    legacy_capi_pure: Option<&str>,
) -> Result<(), String> {
    if let Some(recipe) = compile_recipe {
        if recipe != "pure-first" {
            return Err(format!(
                "selected Dynamic Boundary rejects HAKO_BACKEND_COMPILE_RECIPE={recipe:?}; expected pure-first or unset"
            ));
        }
    }
    if let Some(replay) = compat_replay {
        if replay != "none" {
            return Err(format!(
                "selected Dynamic Boundary rejects HAKO_BACKEND_COMPAT_REPLAY={replay:?}; expected none or unset"
            ));
        }
    }
    if let Some(provider) = emit_provider {
        return Err(format!(
            "selected Dynamic Boundary rejects explicit HAKO_LLVM_EMIT_PROVIDER={provider:?}"
        ));
    }
    if matches!(legacy_capi_pure, Some("1" | "on" | "true" | "yes")) {
        return Err(
            "selected Dynamic Boundary rejects deprecated HAKO_CAPI_PURE; use the fixed pure-first route"
                .to_owned(),
        );
    }
    Ok(())
}

#[cfg(feature = "llvm-boundary")]
pub(crate) fn validate_selected_dynamic_boundary_route_request() -> Result<(), String> {
    validate_selected_dynamic_boundary_route_values(
        crate::config::env::backend_compile_recipe_env()
            .ok()
            .as_deref(),
        crate::config::env::backend_compat_replay_env()
            .ok()
            .as_deref(),
        std::env::var("HAKO_LLVM_EMIT_PROVIDER").ok().as_deref(),
        crate::config::env::capi_pure_env().ok().as_deref(),
    )
}

#[cfg(feature = "llvm-boundary")]
fn build_ny_llvmc_emit_obj_command(
    ny_llvmc: &std::path::Path,
    json_path: &std::path::Path,
    obj_out: &str,
) -> Result<std::process::Command, String> {
    let mut cmd = std::process::Command::new(ny_llvmc);
    cmd.arg("--in")
        .arg(json_path)
        .arg("--emit")
        .arg("obj")
        .arg("--out")
        .arg(obj_out);
    apply_ny_llvmc_driver_arg(&mut cmd)?;
    Ok(cmd)
}

fn build_ny_llvmc_emit_exe_command(
    ny_llvmc: &std::path::Path,
    json_path: &std::path::Path,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    receipt_json: Option<&std::path::Path>,
    artifact_bundle: Option<&std::path::Path>,
    skip_precheck: bool,
) -> Result<std::process::Command, String> {
    let mut cmd = std::process::Command::new(ny_llvmc);
    cmd.arg("--in")
        .arg(json_path)
        .arg("--emit")
        .arg("exe")
        .arg("--out")
        .arg(exe_out);
    apply_ny_llvmc_driver_arg(&mut cmd)?;
    apply_nyrt_arg(&mut cmd, nyrt_dir, skip_precheck)?;
    append_ny_llvmc_extra_libs_arg(&mut cmd, extra_libs);
    if let Some(receipt_json) = receipt_json {
        cmd.arg("--receipt-json").arg(receipt_json);
    }
    if let Some(artifact_bundle) = artifact_bundle {
        cmd.arg("--artifact-bundle").arg(artifact_bundle);
    }
    Ok(cmd)
}

fn spawn_ny_llvmc_emit_exe_command(
    ny_llvmc: &std::path::Path,
    cmd: &mut std::process::Command,
) -> Result<(), String> {
    let status = cmd.status().map_err(|e| {
        format!(
            "failed to spawn ny-llvmc: {}\n{}",
            e,
            hint_ny_llvmc_missing(ny_llvmc)
        )
    })?;
    if !status.success() {
        return Err(format!(
            "ny-llvmc failed with status: {:?}.\nTry adding --emit-exe-libs (e.g. \"-ldl -lpthread -lm\") or name the NyRT directory with --emit-exe-nyrt DIR.",
            status.code()
        ));
    }
    Ok(())
}

#[cfg(feature = "llvm-boundary")]
fn spawn_ny_llvmc_emit_obj_command(
    ny_llvmc: &std::path::Path,
    cmd: &mut std::process::Command,
    obj_out: &str,
) -> Result<(), String> {
    let status = cmd.status().map_err(|e| {
        format!(
            "failed to spawn ny-llvmc: {}\n{}",
            e,
            hint_ny_llvmc_missing(ny_llvmc)
        )
    })?;
    if !status.success() {
        return Err(format!(
            "ny-llvmc object emit failed with status: {:?} (out={})",
            status.code(),
            obj_out
        ));
    }
    let metadata = std::fs::metadata(obj_out)
        .map_err(|e| format!("ny-llvmc object not found after emit: {} ({})", obj_out, e))?;
    if metadata.len() == 0 {
        return Err(format!("ny-llvmc object is empty: {}", obj_out));
    }
    Ok(())
}

fn run_ny_llvmc_emit_exe(
    json_path: &std::path::Path,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    receipt_json: Option<&std::path::Path>,
    explicit_skip_precheck: Option<bool>,
    tools: &HostToolsV1,
) -> Result<(), String> {
    let ny_llvmc = tools.ny_llvmc()?;
    let mut cmd = build_ny_llvmc_emit_exe_command(
        &ny_llvmc,
        json_path,
        exe_out,
        nyrt_dir,
        extra_libs,
        receipt_json,
        None,
        explicit_skip_precheck.unwrap_or_else(ambient_skip_nyrt_precheck),
    )?;
    pin_ffi_library(&mut cmd, tools)?;
    spawn_ny_llvmc_emit_exe_command(&ny_llvmc, &mut cmd)
}

#[cfg(feature = "llvm-boundary")]
fn run_ny_llvmc_emit_obj(
    json_path: &std::path::Path,
    obj_out: &str,
    tools: &HostToolsV1,
) -> Result<(), String> {
    let ny_llvmc = tools.ny_llvmc()?;
    if let Some(parent) = Path::new(obj_out).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("[llvmemit/ny-llvmc/out-parent-failed] {}", e))?;
    }
    let mut cmd = build_ny_llvmc_emit_obj_command(&ny_llvmc, json_path, obj_out)?;
    pin_ffi_library(&mut cmd, tools)?;
    spawn_ny_llvmc_emit_obj_command(&ny_llvmc, &mut cmd, obj_out)
}

fn with_retained_mir_path(err: String, json_path: &std::path::Path) -> String {
    format!("{}\nretained_mir={}", err, json_path.display())
}

fn emit_json_and_run_ny_llvmc_emit_exe(
    emit_json: impl FnOnce(&std::path::Path) -> Result<(), String>,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    receipt_json: Option<&std::path::Path>,
    explicit_skip_precheck: Option<bool>,
    tools: &HostToolsV1,
) -> Result<(), String> {
    emit_json_and_run_ny_llvmc_emit_exe_with_receipt(
        emit_json,
        exe_out,
        nyrt_dir,
        extra_libs,
        receipt_json,
        explicit_skip_precheck,
        tools,
    )
    .map(|_| ())
}

/// Execute one Boundary artifact attempt and return its consumed receipt fence
/// when the caller supplied a receipt path.  The selected Dynamic runner keeps
/// that fence alive through process execution; ordinary callers intentionally
/// discard the optional transport fence at this compatibility boundary.
fn emit_json_and_run_ny_llvmc_emit_exe_with_receipt(
    emit_json: impl FnOnce(&std::path::Path) -> Result<(), String>,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    receipt_json: Option<&std::path::Path>,
    explicit_skip_precheck: Option<bool>,
    tools: &HostToolsV1,
) -> Result<Option<crate::mir::StaticArtifactReceiptConsumedFenceV1>, String> {
    let json_path = prepare_ny_llvmc_emit_json_path();
    emit_json(&json_path)?;
    let result = run_ny_llvmc_emit_exe(
        &json_path,
        exe_out,
        nyrt_dir,
        extra_libs,
        receipt_json,
        explicit_skip_precheck,
        tools,
    );
    match result {
        Ok(()) => {
            let consumed_receipt = if let Some(receipt_json) = receipt_json {
                Some(crate::runner::modes::common_util::static_artifact_receipt::consume_static_artifact_receipt(
                    receipt_json,
                    &json_path,
                    Some(Path::new(exe_out)),
                ).map_err(|err| with_retained_mir_path(err, &json_path))?)
            } else {
                None
            };
            let _ = std::fs::remove_file(&json_path);
            Ok(consumed_receipt)
        }
        Err(err) => Err(with_retained_mir_path(err, &json_path)),
    }
}

#[cfg(feature = "llvm-boundary")]
pub(crate) fn emit_json_and_run_ny_llvmc_emit_exe_with_bundle(
    emit_json: impl FnOnce(&std::path::Path) -> Result<(), String>,
    bundle_path: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    tools: &HostToolsV1,
) -> Result<crate::runner::modes::common_util::static_artifact_receipt::VerifiedStaticArtifactBundleLaunchFenceV1, String>{
    let json_path = prepare_ny_llvmc_emit_json_path();
    emit_json(&json_path)?;
    let result = run_ny_llvmc_emit_exe_with_bundle(&json_path, bundle_path, nyrt_dir, extra_libs, tools);
    match result {
        Ok(()) => {
            let fence = crate::runner::modes::common_util::static_artifact_receipt::consume_static_artifact_bundle(
                std::path::Path::new(bundle_path),
                &json_path,
            )
            .map_err(|err| with_retained_mir_path(err, &json_path));
            let _ = std::fs::remove_file(&json_path);
            fence
        }
        Err(err) => Err(with_retained_mir_path(err, &json_path)),
    }
}

#[cfg(feature = "llvm-boundary")]
fn run_ny_llvmc_emit_exe_with_bundle(
    json_path: &std::path::Path,
    bundle_path: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    tools: &HostToolsV1,
) -> Result<(), String> {
    let ny_llvmc = tools.ny_llvmc()?;
    let mut cmd = build_ny_llvmc_emit_exe_command(
        &ny_llvmc,
        json_path,
        bundle_path,
        nyrt_dir,
        extra_libs,
        None,
        Some(std::path::Path::new(bundle_path)),
        ambient_skip_nyrt_precheck(),
    )?;
    pin_ffi_library(&mut cmd, tools)?;
    spawn_ny_llvmc_emit_exe_command(&ny_llvmc, &mut cmd)
}

/// The compatibility result's EXE: the writer transcribes the compiler's
/// proven null comparisons of that same module. The artifact lane already
/// selected compatibility for it, so the module is not classified again.
pub(crate) fn ny_llvmc_emit_proven_exe_lib(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    tools: &HostToolsV1,
    extra_libs: Option<&str>,
) -> Result<(), String> {
    emit_legacy_exe(module, proven, exe_out, nyrt_dir, extra_libs, None, tools)
}

/// Emit through the ordinary compatibility harness with an already-captured
/// child NyRT-precheck policy. `runtime` is the runner's one resolution: the
/// published route takes it as resolved, and the legacy child takes the
/// directory of its legacy archive, or none when the precheck is bypassed.
#[cfg(feature = "llvmlite-compat")]
pub(crate) fn ny_llvmc_emit_exe_lib_with_harness_policy(
    module: &nyash_rust::mir::MirModule,
    exe_out: &str,
    runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
    tools: &HostToolsV1,
    extra_libs: Option<&str>,
    skip_precheck: bool,
) -> Result<(), String> {
    if crate::host_providers::llvm_codegen::emit_published_static_method_exe(
        module, exe_out, runtime, tools, extra_libs,
    )? {
        return Ok(());
    }
    let nyrt_dir = match runtime.directory_with(
        crate::host_providers::llvm_codegen::LEGACY_RUNTIME_ARCHIVE,
        crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1,
    ) {
        Ok(directory) => Some(directory),
        Err(_) if skip_precheck => None,
        Err(error) => return Err(error),
    };
    emit_legacy_exe(module, &Default::default(), exe_out, nyrt_dir.as_deref(), extra_libs, Some(skip_precheck), tools)
}

fn emit_legacy_exe(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    explicit_skip_precheck: Option<bool>,
    tools: &HostToolsV1,
) -> Result<(), String> {
    let backend_ready = prepare_legacy_exe_program(module)?;
    emit_json_and_run_ny_llvmc_emit_exe(
        |json_path| write_legacy_exe_program(&backend_ready, proven, json_path),
        exe_out,
        nyrt_dir,
        extra_libs,
        None,
        explicit_skip_precheck,
        tools,
    )
}

/// The compatibility result's physical program. The artifact lane already
/// selected compatibility for it, so the module is not classified again.
pub(crate) fn dump_exe_program(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    out: &Path,
) -> Result<&'static str, String> {
    let backend_ready = prepare_legacy_exe_program(module)?;
    write_legacy_exe_program(&backend_ready, proven, out)?;
    Ok("compat-process")
}

fn prepare_legacy_exe_program(
    module: &nyash_rust::mir::MirModule,
) -> Result<nyash_rust::mir::MirModule, String> {
    let mut backend_ready = module.clone();
    crate::mir::semantic_refresh::refresh_module_semantic_metadata(&mut backend_ready)?;
    crate::mir::backend_capability::enforce_mir_backend_supported(&backend_ready, "ny-llvmc-exe")?;
    Ok(backend_ready)
}

fn write_legacy_exe_program(
    backend_ready: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    path: &Path,
) -> Result<(), String> {
    crate::runner::mir_json_emit::emit_mir_json_for_legacy_exe(backend_ready, proven, path)
        .map_err(|error| format!("MIR JSON emit error: {error}"))
}

/// The compatibility result's object. `runtime` is the runner's one
/// resolution, which a published lifecycle row would read.
#[cfg(feature = "llvm-boundary")]
pub(crate) fn ny_llvmc_emit_obj_lib(
    module: &nyash_rust::mir::MirModule,
    obj_out: &str,
    runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
    tools: &HostToolsV1,
) -> Result<(), String> {
    if crate::host_providers::llvm_codegen::try_compile_published_static_method_object(
        module, obj_out, runtime, tools,
    )? {
        return Ok(());
    }
    crate::mir::backend_capability::enforce_mir_backend_supported(module, "ny-llvmc-obj")?;
    let json_path = prepare_ny_llvmc_emit_json_path();
    crate::runner::mir_json_emit::emit_mir_json_for_legacy_obj(module, &json_path)
        .map_err(|e| format!("MIR JSON emit error: {}", e))?;
    let result = run_ny_llvmc_emit_obj(&json_path, obj_out, tools);
    let _ = std::fs::remove_file(&json_path);
    result
}

/// Run an executable with arguments and a timeout.
/// Returns (exit_code, timed_out, stdout_text).
pub fn run_executable(
    exe_path: &str,
    args: &[&str],
    timeout_ms: u64,
) -> Result<(i32, bool, String), String> {
    let mut cmd = std::process::Command::new(exe_path);
    for a in args {
        cmd.arg(a);
    }
    let out =
        super::io::spawn_with_timeout(cmd, timeout_ms).map_err(|e| format!("spawn exe: {}", e))?;
    let code = out.exit_code.unwrap_or(1);
    let stdout_text = String::from_utf8_lossy(&out.stdout).into_owned();
    Ok((code, out.timed_out, stdout_text))
}

#[cfg(test)]
#[path = "exec_tests.rs"]
mod tests;
