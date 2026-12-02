use super::build_shared::hakorune_cli_bin_path;
use std::path::Path;

pub(super) fn build_product_artifact(
    cwd: &Path,
    profile: &str,
    app: &str,
    out: &Path,
    runtime: &Path,
) -> Result<(), String> {
    println!("[emit] LLVM executable → {}", out.display());
    let status = std::process::Command::new(hakorune_cli_bin_path(cwd, profile))
        .args(["--backend", "mir", "--verify", "--emit-exe"])
        .arg(out)
        .arg("--emit-exe-nyrt")
        .arg(runtime)
        .arg(app)
        .status()
        .map_err(|e| format!("spawn hakorune LLVM EXE emit: {e}"))?;
    if !status.success() {
        return Err(format!("LLVM EXE emit failed: {status}"));
    }
    if !out.is_file() {
        return Err(format!("LLVM EXE output missing: {}", out.display()));
    }
    Ok(())
}
