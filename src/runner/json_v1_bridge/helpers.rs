use serde_json::Value;

pub(super) fn require_u64(node: &Value, key: &str, context: &str) -> Result<u64, String> {
    node.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{} missing field '{}'", context, key))
}

pub(super) fn parse_binop(op: &str) -> Result<crate::mir::types::BinaryOp, String> {
    use crate::mir::types::BinaryOp;
    BinaryOp::from_legacy_wire_word(op)
        .or_else(|| BinaryOp::from_wire_symbol(op).filter(|op| !matches!(op, BinaryOp::Shl | BinaryOp::Shr)))
        .ok_or_else(|| format!("unsupported binop '{}'", op))
}

pub(super) fn parse_compare(op: &str) -> Result<crate::mir::types::CompareOp, String> {
    use crate::mir::types::CompareOp;
    CompareOp::from_wire_symbol(op).ok_or_else(|| format!("unsupported compare op '{}'", op))
}
