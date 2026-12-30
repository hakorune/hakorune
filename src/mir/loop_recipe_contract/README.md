# Portable Loop Recipe Contract

[The MirBuilder blueprint](../../../docs/development/current/main/design/mirbuilder-blueprint.md)
defines the source-to-MIR pipeline. [The V2 contract](../../../docs/reference/mir/loop-recipe-contract.md)
describes the portable wire.

1. Resolve's `source_value_flow.rs` determines the reaching value on each
   branch and loop edge. `home_prefix_source_loop_ports.rs` seals the original
   producers, Header and After predecessor sets, and their source identities.
2. `source_loop_v2.rs` retains the checked source proof for the loop boundary.
   `typed_schema_v2.rs` verifies the standalone portable wire described in the
   V2 contract.
3. The loop driver uses the sealed source rows for edges and PHIs. The ordinary
   statement driver lowers the body. Function verification checks actual
   predecessors and dominance.
   The physical publication check matches the emitted edge values and ownership
   obligations to the original source. The C backend independently validates
   the published MIR it consumes.
