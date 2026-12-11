//! Using Resolution Box - 綺麗綺麗なusing文解決専門家！📦
//!
//! 巨大な `collect_using_and_strip` 関数を箱に分解して、
//! 責務を明確にしてテストしやすくするにゃ！

use crate::runner::NyashRunner;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 📦 UsingResolutionBox - using文解決の専門家！
///
/// 3層alias splitの Layer 1 を担当する箱だよ。
/// hako.toml の manifest（nyash.toml は互換fallback）を前提に、
/// using文の解析、パス解決、重複チェックを一手に引き受けるにゃ。
pub struct UsingResolutionBox<'a> {
    runner: &'a NyashRunner,
    config: UsingConfig,
    ctx_dir: Option<PathBuf>,
    inside_pkg: bool,
    seen_paths: HashMap<String, (String, usize)>, // canon_path -> (alias/label, first_line)
    seen_aliases: HashMap<String, (String, usize)>, // alias -> (canon_path, first_line)
}

/// ⚙️ UsingConfig - using解決の設定！
#[derive(Debug)]
pub struct UsingConfig {
    pub prod: bool,
    pub strict: bool,
    pub verbose: bool,
    pub allow_file_using: bool,
}

impl<'a> UsingResolutionBox<'a> {
    /// 🌟 新しいUsingResolutionBoxを作るにゃ！
    pub fn new(runner: &'a NyashRunner, filename: &str) -> Result<Self, String> {
        let using_ctx = runner.init_using_context();
        let config = UsingConfig {
            prod: crate::config::env::using_is_prod(),
            strict: crate::config::env::using_strict(),
            verbose: hakorune_runtime::config::env::cli_verbose() || crate::config::env::resolve_trace(),
            allow_file_using: crate::config::env::allow_using_file(),
        };

        let ctx_dir = Path::new(filename).parent().map(|p| p.to_path_buf());

        // ファイルがパッケージ内にあるかチェック
        let filename_canon = std::fs::canonicalize(filename).ok();
        let mut inside_pkg = false;
        if let Some(ref fc) = filename_canon {
            for (_name, pkg) in &using_ctx.packages {
                let base = Path::new(&pkg.path);
                if let Ok(root) = std::fs::canonicalize(base) {
                    if fc.starts_with(&root) {
                        inside_pkg = true;
                        break;
                    }
                }
            }
        }

        Ok(Self {
            runner,
            config,
            ctx_dir,
            inside_pkg,
            seen_paths: HashMap::new(),
            seen_aliases: HashMap::new(),
        })
    }

    /// 📊 設定を取得するにゃ！
    pub fn config(&self) -> &UsingConfig {
        &self.config
    }
}
