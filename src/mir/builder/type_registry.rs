//! TypeRegistryBox - 型情報管理の一元化
//!
//! 🎯 責務: 全ての ValueId の型情報・起源情報を一元管理
//! 🔧 境界: 型情報へのアクセスはこの箱経由のみ
//! 🔄 戻せる: NYASH_TYPE_REGISTRY_TRACE=1 で詳細ログ

use crate::mir::{MirType, ValueId};
use hakorune_runtime::runtime::get_global_ring0;
use std::collections::HashMap;

/// 型情報追跡エントリ（デバッグ用）
#[derive(Debug, Clone)]
pub struct TraceEntry {
    pub vid: ValueId,
    pub source: String, // "newbox:MapBox", "param:args", "propagate:from_%123"
    pub timestamp: usize,
}

/// 型情報レジストリ - 全ての ValueId の型・起源を管理
#[derive(Debug, Clone, Default)]
pub struct TypeRegistry {
    /// NewBox起源（new MapBox() → "MapBox"）
    origins: HashMap<ValueId, String>,

    /// 型注釈（パラメータ、推論など）
    types: HashMap<ValueId, MirType>,

    /// デバッグ用追跡ログ
    trace_log: Vec<TraceEntry>,

    /// トレース有効化フラグ（環境変数キャッシュ）
    trace_enabled: bool,
}

impl TypeRegistry {
    /// 新しいレジストリを作成
    pub fn new() -> Self {
        let trace_enabled = crate::config::env::builder_type_registry_trace();

        Self {
            origins: HashMap::new(),
            types: HashMap::new(),
            trace_log: Vec::new(),
            trace_enabled,
        }
    }

    // ============================================================
    // 📝 記録系メソッド（明示的な型情報設定）
    // ============================================================

    /// NewBox起源を記録
    pub fn record_newbox(&mut self, vid: ValueId, class: String) {
        self.origins.insert(vid, class.clone());

        if self.trace_enabled {
            let entry = TraceEntry {
                vid,
                source: format!("newbox:{}", class),
                timestamp: self.trace_log.len(),
            };
            self.trace_log.push(entry.clone());
            get_global_ring0()
                .log
                .debug(&format!("[type-registry] {} {:?}", entry.source, vid));
        }
    }

    /// 型注釈を明示的に設定
    pub fn record_type(&mut self, vid: ValueId, ty: MirType) {
        self.types.insert(vid, ty.clone());

        if self.trace_enabled {
            let entry = TraceEntry {
                vid,
                source: format!("type:{:?}", ty),
                timestamp: self.trace_log.len(),
            };
            self.trace_log.push(entry.clone());
            get_global_ring0()
                .log
                .debug(&format!("[type-registry] {} {:?}", entry.source, vid));
        }
    }

    /// 起源を明示的に設定（推論結果など）
    pub fn record_origin(&mut self, vid: ValueId, origin: String, reason: &str) {
        self.origins.insert(vid, origin.clone());

        if self.trace_enabled {
            let entry = TraceEntry {
                vid,
                source: format!("{}:{}", reason, origin),
                timestamp: self.trace_log.len(),
            };
            self.trace_log.push(entry.clone());
            get_global_ring0()
                .log
                .debug(&format!("[type-registry] {} {:?}", entry.source, vid));
        }
    }

    // ============================================================
    // 🔄 伝播系メソッド（メタデータの伝播）
    // ============================================================

    /// メタデータを src から dst へ伝播
    pub fn propagate(&mut self, src: ValueId, dst: ValueId) {
        let mut propagated = false;

        if let Some(cls) = self.origins.get(&src).cloned() {
            self.origins.insert(dst, cls.clone());
            propagated = true;

            if self.trace_enabled {
                let entry = TraceEntry {
                    vid: dst,
                    source: format!("propagate:from_%{}→{}", src.0, cls),
                    timestamp: self.trace_log.len(),
                };
                self.trace_log.push(entry.clone());
                get_global_ring0()
                    .log
                    .debug(&format!("[type-registry] {} {:?}", entry.source, dst));
            }
        }

        if let Some(ty) = self.types.get(&src).cloned() {
            self.types.insert(dst, ty.clone());

            if self.trace_enabled && !propagated {
                let entry = TraceEntry {
                    vid: dst,
                    source: format!("propagate:from_%{}→{:?}", src.0, ty),
                    timestamp: self.trace_log.len(),
                };
                self.trace_log.push(entry.clone());
                get_global_ring0()
                    .log
                    .debug(&format!("[type-registry] {} {:?}", entry.source, dst));
            }
        }
    }

    // ============================================================
    // 🔍 取得系メソッド（型情報の読み取り）
    // ============================================================

    #[cfg(test)]
    /// 起源クラス名を取得
    pub fn get_origin(&self, vid: ValueId) -> Option<&String> {
        self.origins.get(&vid)
    }
}
