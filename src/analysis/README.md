# Analysis Layer

Status: Active
Scope: read-only, representation-neutral analysis artifacts.

This layer may define immutable observations, bounded traversal contracts, and
diagnostic outcomes. It must not parse source text, mutate AST/JSON, resolve
symbols, infer source types, emit MIR, allocate MIR IDs, select routes or
plans, lower backends, or execute runtime behavior.

The active [Hako ProgramV0 body reader](../../lang/src/compiler/analysis/bounded_body_snapshot/reader_v0.hako)
observes the accepted wire representation. The Rust layer keeps the brand
program declaration catalog used by Stage1 and MIR resolution.
