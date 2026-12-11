# Portable Loop Recipe Contract

[The MirBuilder blueprint](../../../docs/development/current/main/design/mirbuilder-blueprint.md)
defines the source-to-MIR pipeline. [The V2 contract](../../../docs/reference/mir/loop-recipe-contract.md)
describes the portable wire.

1. Resolve's `source_value_flow.rs` determines the reaching value on each
   branch and loop edge. `home_prefix_source_loop_ports.rs` seals the original
   producers, Header and After predecessor sets, and their source identities.
2. `source_loop_v2.rs` projects those carriers and the checked source into a
   typed Recipe. `typed_schema_v2.rs` verifies the wire; `source_loop_schedule.rs`
   checks its correspondence with the original expressions, branch arms, exits,
   and child loop products.
3. The lowerer reads the sealed source rows to emit the physical control flow
   and PHIs. Function verification checks actual predecessors and dominance.
   The physical publication check matches the emitted edge values and ownership
   obligations to the original source. The C backend independently validates
   the published MIR it consumes.
