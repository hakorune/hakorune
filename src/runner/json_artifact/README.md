# MIR JSON Artifact Loader

`mir_loader.rs` reads the MIR wire formats. The parsed top-level
`schema_version` selects v1, including escaped JSON key spellings. The v0
reader is selected only when the key is absent. A declared v1 error is terminal.

`--mir-json-file` uses the direct MIR loader. Its EXE form verifies the wire
before linking. The historical MIR verification environment entry also uses
the MIR loader. Program JSON has its own explicit emit option and .hako reader.

The route table lives in
[JSON artifact routes](../../../docs/development/current/main/design/json-v0-route-map-ssot.md).
