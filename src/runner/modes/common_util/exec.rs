use std::path::Path;

/// Resolve ny-llvmc executable path with env/PATH fallbacks
fn resolve_ny_llvmc() -> std::path::PathBuf {
    std::env::var("NYASH_NY_LLVM_COMPILER")
        .ok()
        .and_then(|s| {
            if !s.is_empty() {
                Some(std::path::PathBuf::from(s))
            } else {
                None
            }
        })
        .or_else(|| which::which("ny-llvmc").ok())
        .unwrap_or_else(|| std::path::PathBuf::from("target/release/ny-llvmc"))
}

fn hint_ny_llvmc_missing(path: &std::path::Path) -> String {
    format!(
        "ny-llvmc not found (tried: {}).\nHints:\n  - Build it: cargo build -p nyash-llvm-compiler --release\n  - Use the built binary: target/release/ny-llvmc\n  - Or set env NYASH_NY_LLVM_COMPILER=/full/path/to/ny-llvmc\n  - Or add it to PATH\n",
        path.display()
    )
}

fn hint_nyrt_missing(dir: &str) -> String {
    let lib = Path::new(dir).join("libnyash_kernel.a");
    format!(
        "nyrt runtime not found (missing: {}).\nHints:\n  - Build it: cargo build -p nyash_kernel --release\n  - Or set env NYASH_EMIT_EXE_NYRT=/path/to/nyash_kernel/target/release\n",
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

fn default_nyrt_dir() -> String {
    crate::config::env::emit_exe_nyrt_env()
        .ok()
        .or_else(|| hakorune_runtime::config::env::hako_root().map(|r| format!("{}/target/release", r)))
        .unwrap_or_else(|| "target/release".to_string())
}

/// Resolve and verify the runtime archive directory for the selected Boundary
/// lane.  Unlike ordinary compatibility execution, this path must always
/// pass an explicit `--nyrt` value to `ny-llvmc`; the harness environment must
/// not suppress the link input.
#[cfg(feature = "llvm-boundary")]
pub(crate) fn selected_dynamic_nyrt_dir() -> Result<String, String> {
    let dir = default_nyrt_dir();
    verify_nyrt_dir(&dir)?;
    Ok(dir)
}

fn apply_nyrt_arg(
    cmd: &mut std::process::Command,
    nyrt_dir: Option<&str>,
    skip_precheck: bool,
) -> Result<(), String> {
    let default_nyrt = default_nyrt_dir();
    let nyrt_dir_final = nyrt_dir.unwrap_or(&default_nyrt);
    if !skip_precheck {
        verify_nyrt_dir(nyrt_dir_final)?;
        cmd.arg("--nyrt").arg(nyrt_dir_final);
    } else if let Some(explicit_nyrt) = nyrt_dir {
        cmd.arg("--nyrt").arg(explicit_nyrt);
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
            "ny-llvmc failed with status: {:?}.\nTry adding --emit-exe-libs (e.g. \"-ldl -lpthread -lm\") or set --emit-exe-nyrt to NyRT dir (e.g. target/release).",
            status.code()
        ));
    }
    Ok(())
}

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
) -> Result<(), String> {
    let ny_llvmc = resolve_ny_llvmc();
    if !ny_llvmc.exists() {
        return Err(hint_ny_llvmc_missing(&ny_llvmc));
    }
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
    spawn_ny_llvmc_emit_exe_command(&ny_llvmc, &mut cmd)
}

fn run_ny_llvmc_emit_obj(json_path: &std::path::Path, obj_out: &str) -> Result<(), String> {
    let ny_llvmc = resolve_ny_llvmc();
    if !ny_llvmc.exists() {
        return Err(hint_ny_llvmc_missing(&ny_llvmc));
    }
    if let Some(parent) = Path::new(obj_out).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("[llvmemit/ny-llvmc/out-parent-failed] {}", e))?;
    }
    let mut cmd = build_ny_llvmc_emit_obj_command(&ny_llvmc, json_path, obj_out)?;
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
) -> Result<(), String> {
    emit_json_and_run_ny_llvmc_emit_exe_with_receipt(
        emit_json,
        exe_out,
        nyrt_dir,
        extra_libs,
        receipt_json,
        explicit_skip_precheck,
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
) -> Result<crate::runner::modes::common_util::static_artifact_receipt::VerifiedStaticArtifactBundleLaunchFenceV1, String>{
    let json_path = prepare_ny_llvmc_emit_json_path();
    emit_json(&json_path)?;
    let result = run_ny_llvmc_emit_exe_with_bundle(&json_path, bundle_path, nyrt_dir, extra_libs);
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
) -> Result<(), String> {
    let ny_llvmc = resolve_ny_llvmc();
    if !ny_llvmc.exists() {
        return Err(hint_ny_llvmc_missing(&ny_llvmc));
    }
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
    spawn_ny_llvmc_emit_exe_command(&ny_llvmc, &mut cmd)
}

/// Emit native executable via ny-llvmc (lib-side MIR)
pub fn ny_llvmc_emit_exe_lib(
    module: &nyash_rust::mir::MirModule,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<(), String> {
    ny_llvmc_emit_exe_lib_with_nyrt_policy(module, &Default::default(), exe_out, nyrt_dir, extra_libs, None)
}

/// The compatibility result's EXE: the writer transcribes the compiler's
/// proven null comparisons of that same module. The artifact lane already
/// selected compatibility for it, so the module is not classified again.
pub(crate) fn ny_llvmc_emit_proven_exe_lib(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<(), String> {
    emit_legacy_exe(module, proven, exe_out, nyrt_dir, extra_libs, None)
}

/// Emit through the ordinary compatibility harness with an already-captured
/// child NyRT-precheck policy.
#[cfg(feature = "llvmlite-compat")]
pub(crate) fn ny_llvmc_emit_exe_lib_with_harness_policy(
    module: &nyash_rust::mir::MirModule,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    skip_precheck: bool,
) -> Result<(), String> {
    ny_llvmc_emit_exe_lib_with_nyrt_policy(
        module,
        &Default::default(),
        exe_out,
        nyrt_dir,
        extra_libs,
        Some(skip_precheck),
    )
}

fn ny_llvmc_emit_exe_lib_with_nyrt_policy(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    explicit_skip_precheck: Option<bool>,
) -> Result<(), String> {
    if crate::host_providers::llvm_codegen::emit_published_static_method_exe(
        module, exe_out, nyrt_dir, extra_libs,
    )? {
        return Ok(());
    }
    emit_legacy_exe(module, proven, exe_out, nyrt_dir, extra_libs, explicit_skip_precheck)
}

fn emit_legacy_exe(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
    explicit_skip_precheck: Option<bool>,
) -> Result<(), String> {
    let backend_ready = prepare_legacy_exe_program(module)?;
    emit_json_and_run_ny_llvmc_emit_exe(
        |json_path| write_legacy_exe_program(&backend_ready, proven, json_path),
        exe_out,
        nyrt_dir,
        extra_libs,
        None,
        explicit_skip_precheck,
    )
}

/// Prepare, once, the compatibility executable's input for a program the Fit
/// made Ready while the caller named no runtime: every contract is validated
/// (broken), the old route's backend capability and the generic transport
/// decide what it cannot execute (outside), and the root is built.
pub(crate) fn prepare_compat_exe_root(
    module: &nyash_rust::mir::MirModule,
    proven: &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
) -> (crate::mir::CompatPreparationV1, Option<serde_json::Value>) {
    use crate::mir::backend_capability::CompatCapabilityV1;
    use crate::mir::CompatPreparationV1 as Preparation;
    use crate::runner::mir_json_emit::CompatExeRootV1 as Root;
    let mut backend_ready = module.clone();
    if let Err(error) = crate::mir::semantic_refresh::refresh_module_semantic_metadata(&mut backend_ready) {
        return (Preparation::Broken(error), None);
    }
    match crate::mir::backend_capability::compat_capability_v1(&backend_ready, "ny-llvmc-exe") {
        Err(error) => return (Preparation::Broken(error), None),
        Ok(CompatCapabilityV1::Outside) => return (Preparation::Outside, None),
        Ok(CompatCapabilityV1::Ready) => {}
    }
    match crate::runner::mir_json_emit::compat_exe_root(&backend_ready, proven) {
        Root::Ready(root) => (Preparation::Prepared, Some(root)),
        Root::Unsupported => (Preparation::Outside, None),
        Root::Broken(error) => (Preparation::Broken(error), None),
    }
}

/// Emit the compatibility executable from its prepared root.
pub(crate) fn emit_compat_exe_from_root(
    root: &serde_json::Value,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<(), String> {
    emit_json_and_run_ny_llvmc_emit_exe(
        |json_path| crate::runner::mir_json_emit::write_compat_exe_root(root, json_path)
            .map_err(|error| format!("MIR JSON emit error: {error}")),
        exe_out,
        nyrt_dir,
        extra_libs,
        None,
        None,
    )
}

/// Write the compatibility physical program from its prepared root.
pub(crate) fn dump_compat_exe_root(root: &serde_json::Value, out: &Path) -> Result<&'static str, String> {
    crate::runner::mir_json_emit::write_compat_exe_root(root, out)
        .map_err(|error| format!("MIR JSON emit error: {error}"))?;
    Ok("compat-process")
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

/// Deprecated compatibility alias for older internal call sites.
pub fn ny_llvmc_emit_obj_lib(
    module: &nyash_rust::mir::MirModule,
    obj_out: &str,
) -> Result<(), String> {
    if crate::host_providers::llvm_codegen::try_compile_published_static_method_object(
        module, obj_out,
    )? {
        return Ok(());
    }
    crate::mir::backend_capability::enforce_mir_backend_supported(module, "ny-llvmc-obj")?;
    let json_path = prepare_ny_llvmc_emit_json_path();
    crate::runner::mir_json_emit::emit_mir_json_for_legacy_obj(module, &json_path)
        .map_err(|e| format!("MIR JSON emit error: {}", e))?;
    let result = run_ny_llvmc_emit_obj(&json_path, obj_out);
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
