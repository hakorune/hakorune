/*!
 * Phase-1 compatibility bridge child env - parser and mode-B compatibility toggles section.
 *
 * Keeps parser feature propagation separate from runtime defaults and phase-1
 * compatibility alias promotion. mode-B module payload apply stays owned by
 * `modules.rs`.
 */

use super::Stage1ChildEnvConfig;
use crate::config::env;
use std::process::Command;

pub(super) fn apply(cmd: &mut Command, config: &Stage1ChildEnvConfig<'_>) {
    let apply_usings =
        crate::config::env::stage1::apply_usings_hint().unwrap_or_else(|| "0".to_string());
    if crate::config::env::stage1_apply_usings_env().is_err() {
        cmd.env("HAKO_STAGE1_APPLY_USINGS", &apply_usings);
    }
    if crate::config::env::stageb_apply_usings_env().is_err() {
        cmd.env("HAKO_STAGEB_APPLY_USINGS", &apply_usings);
    }

    if crate::config::env::nyash_enable_using_env().is_err() {
        cmd.env(
            "NYASH_ENABLE_USING",
            if env::enable_using() { "1" } else { "0" },
        );
    }
    if crate::config::env::hako_enable_using_env().is_err() {
        cmd.env(
            "HAKO_ENABLE_USING",
            if env::enable_using() { "1" } else { "0" },
        );
    }

    let stage3_enabled = env::parser_stage3_enabled();
    match crate::config::env::parser_features_env() {
        Ok(current) => {
            if stage3_enabled {
                cmd.env("NYASH_FEATURES", merge_feature(&current, "stage3"));
            } else {
                cmd.env("NYASH_FEATURES", current);
            }
        }
        Err(_) if stage3_enabled => {
            cmd.env("NYASH_FEATURES", "stage3");
        }
        Err(_) => {}
    }

    if let Ok(value) = crate::config::env::nyash_parser_stage3_env() {
        cmd.env("NYASH_PARSER_STAGE3", value);
    }
    if let Ok(value) = crate::config::env::hako_parser_stage3_env() {
        cmd.env("HAKO_PARSER_STAGE3", value);
    }
    config.module_env_lists.apply_to_command_if_missing(cmd);
}

fn merge_feature(current: &str, feature: &str) -> String {
    let mut list: Vec<String> = current
        .split(',')
        .filter_map(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
        .collect();
    let normalized_feature = feature.replace(['-', '_'], "");
    let contains = list.iter().any(|existing| {
        let normalized = existing.to_ascii_lowercase().replace(['-', '_'], "");
        normalized == normalized_feature
    });
    if !contains {
        list.push(feature.to_string());
    }
    list.join(",")
}
