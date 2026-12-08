//! Passive record layout metadata.

use crate::typed_field_storage::TypedObjectFieldStorage;

/// Backend-readable slot layout for one field in an identity-free record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLayoutFieldPlan {
    pub name: String,
    pub slot: u32,
    pub declared_type_name: Option<String>,
    pub storage: TypedObjectFieldStorage,
}

/// MIR-owned record layout truth derived from `record_decls`.
///
/// This is intentionally separate from typed object plans: records have value
/// aggregate semantics and must not acquire ordinary user-box identity by
/// sharing the user-box layout lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLayoutPlan {
    pub record_name: String,
    pub layout_id: u32,
    pub layout_kind: String,
    pub field_count: u32,
    pub fields: Vec<RecordLayoutFieldPlan>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_layout_plan_keeps_identity_free_storage_metadata() {
        let plan = RecordLayoutPlan {
            record_name: "Meta".to_string(),
            layout_id: 3,
            layout_kind: "record_value_aggregate_v0".to_string(),
            field_count: 2,
            fields: vec![
                RecordLayoutFieldPlan {
                    name: "ptr".to_string(),
                    slot: 0,
                    declared_type_name: Some("i64".to_string()),
                    storage: TypedObjectFieldStorage::I64,
                },
                RecordLayoutFieldPlan {
                    name: "size".to_string(),
                    slot: 1,
                    declared_type_name: Some("usize".to_string()),
                    storage: TypedObjectFieldStorage::USize,
                },
            ],
        };

        assert_eq!(plan.record_name, "Meta");
        assert_eq!(plan.fields[0].storage.as_str(), "i64");
        assert_eq!(plan.fields[1].storage.as_str(), "usize");
    }


}
