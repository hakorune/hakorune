use super::NyashRunner;
use std::path::PathBuf;

#[path = "build_product.rs"]
mod build_product;
#[path = "build_shared.rs"]
mod build_shared;
use build_shared::{
    apply_env_overrides, build_core, build_plugins, load_build_doc, resolve_app_entry,
};

pub(super) fn run_build_mvp_impl(runner: &NyashRunner, cfg_path: &str) -> Result<(), String> {
    match runner.config.build_aot.as_deref().unwrap_or("llvm") {
        "llvm" => {}
        "cranelift" => {
            return Err("[build/aot-backend-retired] cranelift has been retired. Use llvm.".into());
        }
        other => {
            return Err(format!(
                "[build/aot-backend-unsupported] unknown backend {other:?}. Use llvm."
            ));
        }
    }

    let cwd = std::env::current_dir().map_err(|e| format!("read build directory: {e}"))?;
    let doc = load_build_doc(&cwd, cfg_path)?;
    apply_env_overrides(&doc);
    let profile = runner.config.build_profile.as_deref().unwrap_or("release");
    let target = runner.config.build_target.as_deref();
    let app = resolve_app_entry(&cwd, &doc, runner.config.build_app.clone())?;
    let out = runner.config.build_out.as_deref().map_or_else(
        || cwd.join(if cfg!(windows) { "app.exe" } else { "app" }),
        PathBuf::from,
    );
    let runtime = runner.config.emit_exe_nyrt.as_deref().map_or_else(
        || cwd.join("target").join("release"),
        PathBuf::from,
    );
    build_plugins(&cwd, &doc, profile, target)?;
    build_core(profile, target)?;
    build_product::build_product_artifact(&cwd, profile, &app, &out, &runtime)?;

    println!("✅ Success: {}", out.display());
    Ok(())
}
