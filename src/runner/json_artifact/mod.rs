/*!
 * JSON artifact loaders — classify JSON artifacts and lower them to `MirModule`.
 *
 * Responsibility
 * - Mainline `MIR(JSON)` intake.
 * - Shared convergence: `load artifact -> MirModule`.
 */

mod mir_loader;


pub(crate) fn load_json_artifact_to_module(
    json: &str,
) -> Result<crate::mir::MirModule, String> {
    crate::runner::modes::common_util::core_bridge::ensure_methodize_disabled()?;
    crate::runner::modes::common_util::core_bridge::ensure_singleton_injection_disabled()?;
    // MIR(JSON) artifact intake for the historical verification command.
    // Callers that already hold direct MIR(JSON) should stay on the core-executor seam instead.
    let mut payload = json.to_string();

    if crate::config::env::nyvm_v1_downconvert() {
        if let Ok(canonicalized) =
            crate::runner::modes::common_util::core_bridge::canonicalize_module_json(&payload)
        {
            payload = canonicalized;
        }
    }

    if let Some(module) = mir_loader::load_mir_json_to_module(&payload)? {
        return Ok(module);
    }

    if let Ok(canonicalized) =
        crate::runner::modes::common_util::core_bridge::canonicalize_module_json(&payload)
    {
        payload = canonicalized;
        if let Some(module) = mir_loader::load_mir_json_to_module(&payload)? {
            return Ok(module);
        }
    }

    mir_loader::parse_direct_mir_json_text(&payload, "NYASH_VERIFY_JSON")
}

pub(crate) fn parse_direct_mir_json_text(
    text: &str,
    path: &str,
) -> Result<crate::mir::MirModule, String> {
    mir_loader::parse_direct_mir_json_text(text, path)
}
