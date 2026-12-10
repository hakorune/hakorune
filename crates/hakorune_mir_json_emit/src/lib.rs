//! MIR JSON DTO serializer boundary.
//!
//! This crate owns serialization for JSON-ready MIR export DTOs. It must not
//! depend on `MirModule`, MIR instructions, AST, runtime boxes, or the runner.

use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirJsonExportSchema {
    LegacyV0,
    V1,
}

impl MirJsonExportSchema {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LegacyV0 => "legacy_v0",
            Self::V1 => "v1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirJsonExportRootKind {
    FunctionsOnly,
    SchemaVersioned,
}

impl MirJsonExportRootKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FunctionsOnly => "functions_only",
            Self::SchemaVersioned => "schema_versioned",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirJsonExportSurface {
    pub key: String,
    pub value: Value,
}

impl MirJsonExportSurface {
    pub fn new(key: impl Into<String>, value: Value) -> Self {
        Self {
            key: key.into(),
            value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirJsonExportInstruction {
    pub payload: Value,
}

impl MirJsonExportInstruction {
    pub fn new(payload: Value) -> Self {
        Self { payload }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirJsonExportBlock {
    pub id: u32,
    pub instructions: Vec<MirJsonExportInstruction>,
}

impl MirJsonExportBlock {
    pub fn new(id: u32, instructions: Vec<MirJsonExportInstruction>) -> Self {
        Self { id, instructions }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirJsonExportFunction {
    pub name: String,
    pub params: Vec<u32>,
    pub blocks: Vec<MirJsonExportBlock>,
    pub metadata: Vec<MirJsonExportSurface>,
    pub attrs: Value,
}

impl MirJsonExportFunction {
    pub fn new(
        name: impl Into<String>,
        params: Vec<u32>,
        blocks: Vec<MirJsonExportBlock>,
        metadata: Vec<MirJsonExportSurface>,
        attrs: Value,
    ) -> Self {
        Self {
            name: name.into(),
            params,
            blocks,
            metadata,
            attrs,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirJsonExportDocument {
    pub schema: MirJsonExportSchema,
    pub root_kind: MirJsonExportRootKind,
    pub root_metadata: Vec<MirJsonExportSurface>,
    pub functions: Vec<MirJsonExportFunction>,
}

impl MirJsonExportDocument {
    pub fn new(
        schema: MirJsonExportSchema,
        root_kind: MirJsonExportRootKind,
        root_metadata: Vec<MirJsonExportSurface>,
        functions: Vec<MirJsonExportFunction>,
    ) -> Self {
        Self {
            schema,
            root_kind,
            root_metadata,
            functions,
        }
    }
}

pub fn serialize_document(document: &MirJsonExportDocument) -> Value {
    let functions: Vec<_> = document
        .functions
        .iter()
        .map(|function| {
            json!({
                "name": function.name.clone(),
                "params": function.params.clone(),
                "blocks": function
                    .blocks
                    .iter()
                    .map(|block| {
                        json!({
                            "id": block.id,
                            "instructions": block
                                .instructions
                                .iter()
                                .map(|instruction| instruction.payload.clone())
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect::<Vec<_>>(),
                "metadata": surfaces_to_object(&function.metadata),
                "attrs": function.attrs.clone()
            })
        })
        .collect();

    let mut root = match document.root_kind {
        MirJsonExportRootKind::FunctionsOnly => json!({ "functions": functions }),
        MirJsonExportRootKind::SchemaVersioned => json!({
            "schema_version": "1.0",
            "capabilities": [
                "unified_call",
                "phi",
                "effects",
                "callee_typing"
            ],
            "metadata": {
                "generator": "nyash-rust",
                "phase": "15.5",
                "build_time": "Phase 15.5 Development",
                "features": ["mir_call_unification", "json_v1_schema"]
            },
            "functions": functions
        }),
    };

    if let Some(obj) = root.as_object_mut() {
        for surface in &document.root_metadata {
            obj.insert(surface.key.clone(), surface.value.clone());
        }
    }

    root
}

fn surfaces_to_object(surfaces: &[MirJsonExportSurface]) -> Value {
    let mut object = serde_json::Map::new();
    for surface in surfaces {
        object.insert(surface.key.clone(), surface.value.clone());
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_schema_names_are_stable() {
        assert_eq!(MirJsonExportSchema::LegacyV0.as_str(), "legacy_v0");
        assert_eq!(MirJsonExportSchema::V1.as_str(), "v1");
        assert_eq!(
            MirJsonExportRootKind::FunctionsOnly.as_str(),
            "functions_only"
        );
        assert_eq!(
            MirJsonExportRootKind::SchemaVersioned.as_str(),
            "schema_versioned"
        );
    }

    #[test]
    fn export_document_dto_keeps_json_ready_payloads_without_mir_types() {
        let instruction = MirJsonExportInstruction::new(json!({
            "op": "const",
            "dst": 1,
            "value": {"type": "i64", "value": 42}
        }));
        let block = MirJsonExportBlock::new(0, vec![instruction]);
        let function = MirJsonExportFunction::new(
            "main",
            vec![0],
            vec![block],
            vec![MirJsonExportSurface::new("lowering_plan", json!([]))],
            json!({"runes": []}),
        );
        let document = MirJsonExportDocument::new(
            MirJsonExportSchema::V1,
            MirJsonExportRootKind::SchemaVersioned,
            vec![MirJsonExportSurface::new("cfg", json!({"blocks": []}))],
            vec![function],
        );

        assert_eq!(document.schema, MirJsonExportSchema::V1);
        assert_eq!(document.root_metadata[0].key, "cfg");
        assert_eq!(document.functions[0].name, "main");
        assert_eq!(
            document.functions[0].blocks[0].instructions[0].payload["op"],
            "const"
        );
    }

    #[test]
    fn serialize_document_matches_legacy_root_shape() {
        let document = MirJsonExportDocument::new(
            MirJsonExportSchema::LegacyV0,
            MirJsonExportRootKind::FunctionsOnly,
            vec![MirJsonExportSurface::new("cfg", json!({"blocks": []}))],
            vec![MirJsonExportFunction::new(
                "main",
                vec![0],
                vec![MirJsonExportBlock::new(
                    0,
                    vec![MirJsonExportInstruction::new(json!({"op": "ret"}))],
                )],
                vec![MirJsonExportSurface::new("lowering_plan", json!([]))],
                json!({"runes": []}),
            )],
        );

        let root = serialize_document(&document);

        assert!(root.get("schema_version").is_none());
        assert_eq!(root["cfg"], json!({"blocks": []}));
        assert_eq!(root["functions"][0]["name"], "main");
        assert_eq!(root["functions"][0]["metadata"]["lowering_plan"], json!([]));
    }

    #[test]
    fn serialize_document_matches_v1_root_shape() {
        let document = MirJsonExportDocument::new(
            MirJsonExportSchema::V1,
            MirJsonExportRootKind::SchemaVersioned,
            vec![],
            vec![],
        );

        let root = serialize_document(&document);

        assert_eq!(root["schema_version"], "1.0");
        assert_eq!(
            root["capabilities"],
            json!(["unified_call", "phi", "effects", "callee_typing"])
        );
        assert_eq!(root["metadata"]["generator"], "nyash-rust");
        assert_eq!(root["functions"], json!([]));
    }
}
