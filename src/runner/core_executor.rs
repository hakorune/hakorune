/*!
 * CoreExecutor — the saved-seed entry.
 *
 * Responsibility
 * - Read saved MIR JSON seed bytes, verify them with the strict reader
 *   (`decode_string_seed`) and physicalize the very root it verified.
 * - Nothing here executes a MIR module in process; the loose MIR JSON and
 *   `NYASH_VERIFY_JSON` routes are retired.
 */

/// Seed ingress for the existing MIR JSON file plus EXE output selection.
pub(crate) fn emit_mir_json_seed(
    text: &str,
    output: &str,
    runtime: &crate::host_providers::llvm_codegen::RuntimeDirectoryV1,
    tools: &crate::host_providers::llvm_codegen::HostToolsV1,
    libs: Option<&str>,
    file_time: std::time::Duration,
) -> Result<(), String> {
    let start = std::time::Instant::now();
    let document = super::json_v1_bridge::parse_wire_json(text)?;
    let json_time = start.elapsed();
    let start = std::time::Instant::now();
    let root = super::json_v1_bridge::decode_string_seed(&document)?;
    let verification_time = start.elapsed();
    drop(document);
    let (physical_time, link_time) =
        crate::host_providers::llvm_codegen::emit_portable_string_exe(&root, output, runtime, tools, libs)?;
    if hakorune_runtime::config::env::cli_verbose_enabled() {
        eprintln!(
            "MIR seed timing ms: read={:.3} parse={:.3} verify={:.3} physical_codegen={:.3} link={:.3}",
            file_time.as_secs_f64() * 1000.0,
            json_time.as_secs_f64() * 1000.0,
            verification_time.as_secs_f64() * 1000.0,
            physical_time.as_secs_f64() * 1000.0,
            link_time.as_secs_f64() * 1000.0,
        );
    }
    Ok(())
}
