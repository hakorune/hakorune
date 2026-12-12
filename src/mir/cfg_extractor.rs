/*!
 * MIR CFG Extractor - Extract Control Flow Graph information for analysis
 *
 * Phase 154: Provides CFG data to hako_check for dead block detection
 */

use super::contracts::backend_core_ops::instruction_tag;
use super::{MirFunction, MirModule};
use serde_json::{json, Value};

/// Extract CFG information from MIR module as JSON
///
/// Output format:
/// ```json
/// {
///   "functions": [
///     {
///       "name": "Main.main/0",
///       "entry_block": 0,
///       "blocks": [
///         {
///           "id": 0,
///           "reachable": true,
///           "successors": [1, 2],
///           "terminator": "Branch"
///         }
///       ]
///     }
///   ]
/// }
/// ```
pub fn extract_cfg_info(module: &MirModule) -> Value {
    let mut functions = Vec::new();

    for (_func_id, function) in &module.functions {
        functions.push(extract_function_cfg(function));
    }

    json!({
        "functions": functions
    })
}

/// Extract CFG info for a single function
fn extract_function_cfg(function: &MirFunction) -> Value {
    let mut blocks = Vec::new();

    for (block_id, block) in &function.blocks {
        // Extract successor IDs
        let successors: Vec<u32> = block.successors.iter().map(|id| id.0).collect();

        let terminator_name = block.terminator.as_ref().map_or("None", instruction_tag);

        blocks.push(json!({
            "id": block_id.0,
            "reachable": block.reachable,
            "successors": successors,
            "terminator": terminator_name
        }));
    }

    // Sort blocks by ID for deterministic output
    blocks.sort_by_key(|b| b["id"].as_u64().unwrap_or(0));

    json!({
        "name": function.signature.name,
        "entry_block": function.entry_block.0,
        "blocks": blocks
    })
}
