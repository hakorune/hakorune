# hakorune_mir_defs

Shared declaration vocabulary used by MIR and declaration catalogs. This crate has
no dependencies.

- `callable_key.rs` defines canonical same-module call keys.
- `global_target.rs` defines canonical global target coordinates.
- `object_ref.rs` defines module-local object and declaration-order field coordinates.

The physical call vocabulary lives in [hakorune_mir_ir](../hakorune_mir_ir/README.md).

`CanonicalObjectIdV1` and `CanonicalFieldRefV1` do not prove source membership.
The existing semantic batch assigns IDs once and retains the exact source
correspondence; publication must validate the module brand, definition and field
range. Equal numeric IDs across modules are unrelated. Runtime type IDs are a
separate physical layout projection, never a source identity substitute.
