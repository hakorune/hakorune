# Macro Profiles — Simple, Practical Defaults

Profiles simplify CLI/ENV by choosing sensible defaults for macro execution.

User macros do not compile to an executable today: the compiler stops with an
error when a user macro is registered.

CLI
- `--macro-profile dev`, `--macro-profile ci-fast` and `--macro-profile strict`
  do the same thing. They set `NYASH_MACRO_ENABLE=1`, `NYASH_MACRO_STRICT=1`
  and `NYASH_MACRO_SELFHOST_PRE_EXPAND=auto`.
- Any other name is ignored without a message.
- To turn macros off, set `NYASH_MACRO_DISABLE=1`.
- `--profile` is a different option: it names the Cargo profile for `--build`.

Recommended ENV (minimal)
- `NYASH_MACRO_ENABLE=1`
- `NYASH_MACRO_PATHS=...`
- `NYASH_MACRO_STRICT=1`
- `NYASH_MACRO_TRACE=0|1`

Deprecated ENV (kept for compatibility for now)
- `NYASH_MACRO_BOX_NY=1` + `NYASH_MACRO_BOX_NY_PATHS=...` → use `NYASH_MACRO_PATHS`
- `NYASH_MACRO_BOX_CHILD_RUNNER` → no longer needed
- `NYASH_MACRO_TOPLEVEL_ALLOW` and `--macro-top-level-allow` → removed
  - Write the macro as `static box MacroBoxSpec { expand(json, ctx) { ... } }`
    ([ADR-006](../development/adr/adr-006-static-box-holds-only-static-methods.md), maintainer decision 2026-11-26).
