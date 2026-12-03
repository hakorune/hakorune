# 3207 - MIRBUILDER-PROGRAMJSON-RECIPEBODIES-LOOP-BODY-MULTI-BODY-ARENA-RUST-ASTNODE-PROJECTOR-RETIRE-CANDIDATE-001

Status: landed

## Scope

Mark the covered `ProgramJsonRecipeBodiesLoopBodyArenaBuilderV1` row as a
scoped Rust ASTNode projector retire-candidate.

Covered row:

```text
local_loop_body_assignment_return
```

This means the ProgramJSON route can build and summarize a map-backed
Loop-body multi-body arena DTO for this row:

```text
body0 = [Stmt:Local, LoopRef(body=1), Stmt:Return]
body1 = [Stmt:Assignment]
```

It does not mean runtime route switching, runtime `RecipeBodies` publication,
or full Rust projector removal.

## Evidence

注記(CD-1): `tools/checks/rust_lifecycle_mirbuilder_programjson_recipebodies_loop_body_multi_body_arena_parity_gate.sh`(`89ab0e5a73`)・`tools/checks/rust_lifecycle_mirbuilder_programjson_recipebodies_loop_body_multi_body_arena_retire_rust_astnode_projector_candidate_guard.sh`(`89ab0e5a73`) は退役済み。

Expected result:

```text
retire_candidate_recorded=1
rust_projector_runtime_dependency_removed=0
full_astnode_projector_retired=0
body_count=2
recipe_bodies_materialization=0
runtime_route_switch=0
source_selfhost_claim=0
```

## Non-Claims

```text
runtime dependency removal
full Rust ASTNode projector retirement
runtime RecipeBodies arena
RecipeBodies::bodies access
full RecipeMatcher execution
verifier policy reimplementation
route selection
MIR lowering
MIR mutation
ID allocation
DirectAbi route publication
runtime route switch
ProgramJSON full parser
new backend route
new ABI
Source Selfhost
```

## Next

```text
MIRBUILDER-PROGRAMJSON-RECIPEBODIES-AFTER-LOOP-BODY-ARENA-NEXT-CONTRACT-SELECTION-001
```
