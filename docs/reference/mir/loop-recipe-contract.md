# Loop Recipe V2 contract

The compiler uses Loop Recipe V2 to describe a loop's typed operations and
logical control flow. The contract is defined in [the V2 schema](../../../src/mir/loop_recipe_contract/schema_v2.rs)
and checked by [`LoopRecipeVerifierV2`](../../../src/mir/loop_recipe_contract/typed_schema_v2.rs).
The Loop Recipe V1 wire and its parity fixtures are retired.

## Artifact and recipe

The artifact has four fields.

| Field | Contents |
|---|---|
| `schema_version` | Version 2 in the fixed wire fixture. |
| `provenance` | The producer identifier. |
| `source_binding` | Structural claims linking recipe keys to source coordinates. |
| `recipe` | The typed logical loop representation. |

The recipe identifies a `root_loop` and holds arrays for `loops`, `blocks`,
`items`, `bindings`, `values`, `inputs`, `carriers`, `read_only_inputs`,
and `exits`. An omitted `read_only_inputs` means an empty list. The schema
rejects unknown fields on its records and tagged variants. Logical keys
are scoped to their own domain, and keys in the keyed arrays must be
contiguous in array order starting at zero. The root loop has key zero.

A loop names a body block and has either an always-true condition or a
predicate with a block and a Bool value. Blocks belong to a loop and
sequence operation, branch, nested loop, and exit items. Operation
variants specify their operand and result classes. An input supplies a
value to the recipe. A carrier relates a binding to the values that can
flow across loop boundaries. A read-only input relates an immutable
binding to its input value and is excluded from the carrier roles.

## Verification

`verify` checks the logical recipe and returns a `VerifiedLoopRecipeV2` or
a typed rejection. It checks these relations.

- Keys and references resolve in their declared domains. Inputs and
  definitions are unique, and value uses must have available definitions
  of the required class.
- Operations respect the operand and result rules for their variants.
  Predicates are Bool, and branch result selection follows the two Normal
  arms of its source branch.
- Carrier bindings and entry values agree with the declared classes and
  scope. Read-only input relations agree with the binding and input tables.
- Block, item, loop, and exit ownership agree. Nested loop parentage and
  exit targets follow the control structure, and unreachable items are
  rejected. [Control structure checks](../../../src/mir/loop_recipe_contract/typed_schema_v2_structure.rs)

[The fixed Hako fixture](../../../lang/src/mir/builder/loop_recipe/emit_m8c_scans_wire.hako)
prints a V2 artifact with its `source_binding`. Production has no entry
point that verifies or accepts an external artifact.

The compiler builds V2 recipes from resolved source and calls
`LoopRecipeVerifierV2::verify` on the recipe. The source-loop producer checks
the original incoming edges, source facts, and execution schedule against
that verified recipe. Later compiler stages own physical placement, MIR
generation, and verification before publication.
[Source-loop producer](../../../src/mir/loop_recipe_contract/source_loop_v2.rs)
[Schedule verification](../../../src/mir/loop_recipe_contract/source_loop_schedule_verify.rs)
