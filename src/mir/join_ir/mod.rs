//! Legacy JoinIR identifiers and construction tests.

#[cfg(test)]
use std::collections::BTreeMap;

#[cfg(test)]
use crate::mir::{MirInstruction, ValueId};

/// JoinIR 関数ID（MIR 関数とは別 ID でもよい）
///
/// ```
/// use nyash_rust::mir::join_ir::{JoinContId, JoinFuncId};
/// let func_id = JoinFuncId::new(42);
/// let continuation = JoinContId::new(func_id.0);
/// assert_eq!(continuation.0, func_id.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JoinFuncId(pub u32);

impl JoinFuncId {
    pub fn new(id: u32) -> Self {
        JoinFuncId(id)
    }
}

/// 継続（join / ループ step / exit continuation）を識別するID
///
/// ```
/// use nyash_rust::mir::join_ir::{JoinContId, JoinFuncId};
/// let continuation = JoinContId::new(42);
/// let func_id = JoinFuncId::new(continuation.0);
/// assert_eq!(func_id.0, continuation.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JoinContId(pub u32);

impl JoinContId {
    pub fn new(id: u32) -> Self {
        JoinContId(id)
    }
}

/// JoinIR フェーズメタデータ。
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinIrPhase {
    /// Lowering 直後の構造化 JoinIR（semantic loop routes / CarrierInfo / Boundary / ExitLine）
    Structured,
}

/// JoinIR 関数
#[cfg(test)]
#[derive(Debug, Clone)]
pub struct JoinFunction {
    /// 関数ID
    pub id: JoinFuncId,

    /// 関数名（デバッグ用）
    pub name: String,

    /// 引数（φ に相当）
    pub params: Vec<ValueId>,

    /// 命令列（現在は直列、将来的にはブロック構造も可）
    pub body: Vec<MirInstruction>,

    /// 呼び出し元に返す継続（ルートは None）
    pub exit_cont: Option<JoinContId>,
}

#[cfg(test)]
impl JoinFunction {
    pub fn new(id: JoinFuncId, name: String, params: Vec<ValueId>) -> Self {
        Self {
            id,
            name,
            params,
            body: Vec::new(),
            exit_cont: None,
        }
    }
}

/// 比較演算種別
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

/// JoinIR モジュール（複数の関数を保持）
#[cfg(test)]
#[derive(Debug, Clone)]
pub struct JoinModule {
    /// 関数マップ
    pub functions: BTreeMap<JoinFuncId, JoinFunction>,

    /// JoinIR のフェーズ（構造化 / 正規化）
    pub phase: JoinIrPhase,
}

#[cfg(test)]
impl JoinModule {
    pub fn new() -> Self {
        Self {
            functions: BTreeMap::new(),
            phase: JoinIrPhase::Structured,
        }
    }

    pub fn add_function(&mut self, func: JoinFunction) {
        self.functions.insert(func.id, func);
    }

    pub fn is_structured(&self) -> bool {
        self.phase == JoinIrPhase::Structured
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_join_function_creation() {
        let func_id = JoinFuncId::new(0);
        let func = JoinFunction::new(
            func_id,
            "test_func".to_string(),
            vec![ValueId(1), ValueId(2)],
        );

        assert_eq!(func.id, func_id);
        assert_eq!(func.name, "test_func");
        assert_eq!(func.params.len(), 2);
        assert_eq!(func.body.len(), 0);
        assert_eq!(func.exit_cont, None);
    }

    #[test]
    fn test_join_module() {
        let mut module = JoinModule::new();
        let func = JoinFunction::new(JoinFuncId::new(0), "main".to_string(), vec![]);
        module.add_function(func);

        assert_eq!(module.functions.len(), 1);
        assert!(module.functions.contains_key(&JoinFuncId::new(0)));
        assert_eq!(module.phase, JoinIrPhase::Structured);
        assert!(module.is_structured());
    }
}
