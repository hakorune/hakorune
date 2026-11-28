---
Status: SSOT
Decision: current
Date: 2026-06-10
Scope: exact-AOT link option contract and startup attribution ladder for PERF-USERBOX rows.
Related:
  - docs/development/current/main/CURRENT_STATE.toml
  - docs/development/current/main/phases/phase-296x/296x-651-HAKO-MIMALLOC-TYPED-OBJECT-EXACT-SLOT-ABI-SPLIT.md
  - docs/development/current/main/design/optimization-tag-flow-ssot.md
  - docs/development/current/main/design/perf-owner-first-optimization-ssot.md
  - docs/reference/environment-variables.md
  - docs/tools/check-scripts-index.md
  - tools/perf/lib/aot_helpers.sh
  - tools/ny_mir_builder.sh
  - lang/c-abi/shims/hako_aot_shared_impl.inc
  - crates/nyash_kernel/src/entry.rs
  - tools/hako_check/README.md
---

# PERF-USERBOX Link / Startup Attribution SSOT

## Goal

Keep the exact-AOT link / startup probe lane readable in one page.

This lane is not a `hako_check` optimization surface. `hako_check` stays
read-only and source/MIR oriented; link / startup attribution lives in
`tools/perf`, `tools/allocator`, and `tools/checks`.

## Contract Surface

These are the only knobs this lane treats as first-class:

| Knob | Default | Reading |
| --- | --- | --- |
| `HAKO_AOT_LDFLAGS` | unset | Compat append ldflags. Use for explicit `-static-libgcc` or other caller-owned additions. |
| `NYASH_LLVM_LINK_SYSTEM_LIBS` | `full` | `full` keeps the historical `-ldl -lpthread -lm` surface; `minimal` drops `-lm` for diagnostic probes only. |
| `HAKO_NYRT_PLUGIN_HOST` | `auto` | `auto` keeps normal NyRT plugin-host init; `off` skips plugin-host init for no-plugin floor probes. |
| `NYASH_NYRT_RUNTIME_HOOKS` | `auto` | `auto` publishes runtime hooks into the global safepoint bridge; `off` skips the runtime-hooks publication step for diagnostic startup-floor probes. |
| `NYASH_NYRT_RUNTIME_BUILD` | `auto` | `auto` builds the normal minimal runtime; `off` skips `NyashRuntimeBuilder` / GC controller construction for diagnostic startup-floor probes and requires `NYASH_NYRT_RUNTIME_HOOKS=off`. |
| `NYASH_NYRT_ENTRY_PATH_PREP` | `auto` | `auto` keeps the executable-path preparation step (`current_exe`, PATH / PYTHONHOME shaping); `off` skips that prep for diagnostic startup-floor probes and requires `HAKO_NYRT_PLUGIN_HOST=off`. |
| `NYASH_NYRT_RING0_INIT` | `auto` | `auto` keeps the ring0 bootstrap step; `off` skips `Ring0Context` initialization for diagnostic startup-floor probes and requires `HAKO_NYRT_PLUGIN_HOST=off`, `NYASH_NYRT_RUNTIME_HOOKS=off`, `NYASH_NYRT_RUNTIME_BUILD=off`, and `NYASH_NYRT_ENTRY_PATH_PREP=off`. |
| `NYASH_NYRT_SILENT_RESULT` | off | Suppresses the standard `Result: <code>` line so startup probes can keep stdout clean. |

Rules:

- default link mode stays compatibility-first
- `minimal` is a probe mode, not a new public ABI
- `off` is a diagnostic plugin-host mode, not a runtime policy change
- if a program needs math symbols, it must opt back in explicitly
- do not move this lane into `hako_check`; the surface is evidence packaging, not route ownership

## One-Page Ladder

| Row | Focus | Guard | What changed | What stayed closed |
| --- | --- | --- | --- | --- |
| `PERF-USERBOX-001` | direct-helper floor attribution | — | floor run becomes measurable and valid | `.hako`, MIRBuilder, route planning, exact helper lowering, runtime object representation |
| `PERF-USERBOX-002` | startup / loader owner split | — | ret0 startup top symbols are classified | source, MIRBuilder, route planner, exact helper lowering, runtime object representation |
| `PERF-USERBOX-003` | `-static-libgcc` probe | — | dynamic `libgcc_s` drops on ret0 | default link mode, full static linking |
| `PERF-USERBOX-004` | minimal system libs probe | — | dynamic `libm` also drops on ret0 | default link mode, full static linking |
| `PERF-USERBOX-005` | NyRT plugin-host-off probe | — | plugin-host init is skipped for the floor seed | normal NyRT plugin support, default runtime behavior |
| `PERF-USERBOX-006` | NyRT runtime-hooks-off probe | — | runtime-hooks publication is skipped for the floor seed | normal runtime hooks, default runtime behavior |
| `PERF-USERBOX-007` | NyRT minimal-startup probe | — | default registry startup is bypassed for the floor seed | normal runtime registry behavior |
| `PERF-USERBOX-008` | loader / libc floor summary probe | — | `-static-libgcc` plus `NYASH_LLVM_LINK_SYSTEM_LIBS=minimal` package the loader/libc floor without changing default link mode | default link mode, full static linking |
| `PERF-USERBOX-009` | loader owner split summary probe | — | the startup owner split and loader/libc floor summary are joined into one evidence row with `dynamic_loader` as the primary startup owner family | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-010` | ld-linux / libc loader split probe | — | the startup loader split is now checked for both `ld-linux` and `libc` top rows while the loader/libc floor summary stays closed | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-011` | ld-linux / libc loader percent split probe | — | the startup loader split now exposes ld-linux versus libc percent sums so the loader floor can be split more precisely while the closed floor summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-012` | ld-linux / libc loader symbol split probe | — | the startup loader split now exposes the leading ld-linux and libc symbols so the loader floor can be split at symbol granularity while the closed floor summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-013` | startup executable split probe | — | the startup report now exposes the ret0.exe executable contribution so the startup executable can be split from the loader floor while the closed loader/libc summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-014` | startup executable symbol split probe | — | the startup report now exposes the leading ret0.exe symbol so the executable contribution can be split at symbol granularity while the closed loader/libc summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-015` | startup executable ret0 stack split probe | — | the startup report now exposes the leading ret0.exe symbol stack so the executable contribution can be split as a small ret0 stack while the closed loader/libc summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-016` | startup executable ret0 family split probe | — | the startup report now exposes the ret0.exe family buckets so the executable contribution can be split by family while the closed loader/libc summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-017` | startup executable ret0 bucket split probe | — | the startup report now exposes the ret0.exe bucket counts so the executable contribution can be split by env/path/ffi/alloc/once/string buckets while the closed loader/libc summary stays in place | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-018` | startup executable ret0 bucket variability probe | — | the startup report now packages repeated ret0 bucket trials so the executable contribution can be read as a distribution before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-019` | startup executable ret0 bucket symbol variability probe | — | the startup report now packages repeated ret0 bucket representative symbols so the executable contribution can be read as stable owner signals before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-020` | startup executable ret0 bucket subkind variability probe | — | the startup report now packages repeated ret0 bucket representative subkinds so the executable contribution can be split into getenv / pathprep / futex / components / registry signals before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-021` | startup executable ret0 bucket top-symbol variability probe | — | the startup report now packages repeated ret0 bucket exact top symbols so the executable contribution can be split into exact top-symbol owners before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-022` | startup executable ret0 env top-symbol family variability probe | — | the startup report now packages repeated env top-symbol family counts so env can be split into var_os / getenv / current_exe / current_dir signals before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-023` | startup executable ret0 env exact top-symbol variability probe | — | the startup report now packages repeated env exact top symbols so env can be split into current_exe / minimal_startup_enabled_from_env / gc_mode signals before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-024` | startup executable ret0 path exact top-symbol variability probe | — | the startup report now packages repeated path exact top symbols so path can be split into components / current_dir / current_exe / related exact symbols before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-025` | startup executable ret0 nyash_kernel_runtime exact top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime exact top symbols so registry / runtime / once / other exact symbols can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-026` | startup executable ret0 nyash_kernel_runtime registry exact top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry exact top symbols so registry exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-027` | startup executable ret0 nyash_kernel_runtime runtime exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime runtime exact top symbols so runtime exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-028` | startup executable ret0 nyash_kernel_runtime build exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime build exact top symbols so build exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-029` | startup executable ret0 nyash_kernel_runtime build-registry exact-top-symbol variability probe | — | superseded by `PERF-USERBOX-030`; the startup report's repeated build-registry exact top symbols were folded into the registry exact probe | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-030` | startup executable ret0 nyash_kernel_runtime registry exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry exact top symbols so registry exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-031` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols so rebuild-cache exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-032` | startup executable ret0 nyash_kernel_runtime registry register-many exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry register-many exact top symbols so register-many exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-033` | startup executable ret0 nyash_kernel_runtime registry create-default-registry exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry create-default-registry exact top symbols so create-default-registry exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-034` | startup executable ret0 nyash_kernel_runtime registry create-default-registry rebuild-cache exact-top-symbol variability probe | — | superseded by `PERF-USERBOX-035`; scope and naming were generalized to the rebuild-cache subkind probe | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-035` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache subkind variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache subkind counts so rebuild-cache exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-036` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache build exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus build evidence so build exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-037` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache gc_mode exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus gc_mode evidence so gc_mode exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-038` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache gc_mode_parse exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus gc_mode_parse evidence so gc_mode_parse exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-039` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache tagged_checkpoint exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus rss_observe tagged_checkpoint evidence so tagged_checkpoint exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-040` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache scheduler exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus scheduler evidence so scheduler exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-041` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache register-many exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols plus register-many evidence so register-many exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-042` | startup executable ret0 nyash_kernel_runtime box_factory exact-top-symbol variability probe | — | the startup report now packages repeated nyash_kernel_runtime box_factory exact top symbols so box_factory exact owner signals can be split before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-043` | startup executable ret0 nyash_kernel_runtime box_factory plugin/factory_type presence probe | — | the startup report now packages repeated nyash_kernel_runtime box_factory plugin/factory_type observations so the probe can record whether a stable box_factory plugin/factory_type focus is present before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-044` | startup executable ret0 nyash_kernel_runtime registry focus presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry observations so the probe can record whether registry focus is present after box_factory stays absent | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-045` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/register-many exact-top-symbol dominance probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/register-many exact top symbols so the probe can decide whether rebuild-cache or register-many is the next registry owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-046` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache dominance probe with runner-up signal preservation | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache dominance evidence so the probe can keep rebuild-cache as the dominant registry owner while preserving the runner-up signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-047` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/scheduler presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/scheduler evidence so the probe can keep rebuild-cache dominant while recording the scheduler presence signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-048` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/register-many presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/register-many evidence so the probe can keep rebuild-cache dominant while recording the register-many presence signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-049` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/create-default-registry presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/create-default-registry evidence so the probe can keep rebuild-cache dominant while recording the create-default-registry presence signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-050` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/ring0 presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/ring0 evidence so the probe can keep rebuild-cache dominant while recording the ring0 presence signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-051` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/global_hooks presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/global_hooks evidence so the probe can keep rebuild-cache dominant while recording the global_hooks presence signals | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-052` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/global_hooks set_from_runtime exact-top-symbol presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/global_hooks exact top symbols so the probe can keep rebuild-cache dominant while confirming the exact `global_hooks::set_from_runtime` signal | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-053` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/ring0 build_with_fs exact-top-symbol presence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache/ring0 exact top symbols so the probe can keep rebuild-cache dominant while confirming the exact `Ring0Registry::build_with_fs` signal | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-054` | startup executable ret0 nyash_kernel_runtime registry rebuild-cache/get_factory_order_by_policy exact-top-symbol absence probe | — | the startup report now packages repeated nyash_kernel_runtime registry rebuild-cache exact top symbols so the probe can keep rebuild-cache dominant while confirming that `get_factory_order_by_policy` stays absent as an exact top symbol | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-056` | startup executable ret0 libc_process exact-top-symbol variability probe | — | the startup report now packages repeated libc_process exact top symbols so the libc_process owner family can be read as a variability distribution instead of a single snapshot | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-057` | startup executable ret0 libc_process malloc/getenv exact-top-symbol split probe | — | the startup report now packages repeated libc_process malloc/getenv exact top symbols so the libc_process owner family can be split into malloc versus getenv evidence before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-058` | startup executable ret0 libc_process malloc dominance probe | — | the startup report now packages repeated libc_process malloc exact top symbols so the libc_process owner family can be read with `_int_malloc` as the dominant owner before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-059` | startup executable ret0 libc_process malloc-family dominance probe | — | the startup report now packages repeated libc_process malloc-family exact top symbols so `_int_malloc` can be read as the dominant allocator-family owner while getenv remains the runner-up | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-060` | startup executable ret0 libc_process malloc/getenv internal split probe | — | the startup report now packages libc_process allocator and getenv buckets so `_int_malloc`, malloc, libc string helpers, and getenv can be read together before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-061` | startup executable ret0 libc_process allocator/getenv/string distribution probe | — | the startup report now packages libc_process allocator, getenv, and libc string buckets so string-helper dominance can be read before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-062` | startup executable ret0 libc_process env-string scan distribution probe | — | the startup report now packages getenv, strlen/strncmp, and allocator buckets so env-string scanning can be read beside allocator cost before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-063` | startup executable ret0 libc_process env ladder probe | — | the startup report now compares inherited, required-only, and many-dummy env variants so env sensitivity can be read before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `PERF-USERBOX-064` | startup executable ret0 libc_process callgraph attribution probe | — | the startup report now classifies getenv, string-scan, memmove, and malloc caller owners as NyRT entry, C-ABI shim, loader/libc, or unknown before choosing the next owner | default link mode, exact-AOT runtime surface, exact helper lowering |
| `NYRT-STARTUP-FLOOR-001` | bare-entry floor A/B probe | — | one ret0 `ny_main` object is linked through current minimal NyRT entry and bare libc `main` | default entry, `.hako`, MIRBuilder, route planner, exact helper lowering |
| `NYRT-STARTUP-FLOOR-002` | runtime-build-off probe | — | `NyashRuntimeBuilder` / GC controller construction is skipped inside the current minimal NyRT entry | default runtime build, runtime hooks, GC metrics semantics |
| `NYRT-STARTUP-FLOOR-003` | entry-path-prep-off probe | — | `current_exe` / PATH / PYTHONHOME preparation is skipped inside the current minimal NyRT entry | default plugin-host path prep, default entry path discovery |
| `NYRT-STARTUP-FLOOR-004` | ring0-init-off probe | — | Ring0Context initialization is skipped inside the current minimal NyRT entry | default ring0 bootstrap, default ring0-dependent startup services |

## Reading Order

1. `docs/development/current/main/CURRENT_STATE.toml`
2. this SSOT
3. `docs/development/current/main/phases/phase-296x/296x-651-HAKO-MIMALLOC-TYPED-OBJECT-EXACT-SLOT-ABI-SPLIT.md`
4. `docs/reference/environment-variables.md`
5. `tools/checks/current_state_pointer_guard.sh`

## Stop Line

- do not change the default link mode while evaluating the probe rows
- do not introduce a new public ABI for this lane
- do not turn `hako_check` into the owner of link/startup attribution
- do not split env / stdio / registry into separate optimization owners until the bare-entry A/B delta is available
- do not silently fallback from `minimal` to `full`
- do not silently ignore invalid knob values

## Next Seam

The current floor is now below loader, libgcc, libm, plugin-host init,
runtime-hooks publication, default registry startup, and the first ret0.exe
executable contribution row.
The path exact top-symbol distribution flatlined in `PERF-USERBOX-024`, then
`PERF-USERBOX-025` showed the nyash_kernel_runtime exact top symbols,
`PERF-USERBOX-026` split the registry exact top symbols inside that owner,
`PERF-USERBOX-027` split the runtime exact top symbols inside that owner,
`PERF-USERBOX-028` split the build exact top symbols inside that owner, and
`PERF-USERBOX-029` split the build-registry exact top symbols inside that
owner, `PERF-USERBOX-030` split the registry exact top symbols inside that
owner, `PERF-USERBOX-031` split the registry rebuild-cache exact top symbols
inside that owner, `PERF-USERBOX-032` split the registry register-many exact
top symbols inside that owner, `PERF-USERBOX-033` split the registry
create-default-registry exact top symbols inside that owner,
`PERF-USERBOX-034` split the registry create-default-registry rebuild-cache
exact top symbols inside that owner, `PERF-USERBOX-035` now captures the
registry rebuild-cache subkind counts inside that owner, `PERF-USERBOX-036`
now captures the registry rebuild-cache build exact top symbols inside that
owner, `PERF-USERBOX-037` now captures the registry rebuild-cache gc_mode exact
top symbols inside that owner, `PERF-USERBOX-038` now captures the registry
rebuild-cache gc_mode_parse exact top symbols inside that owner,
`PERF-USERBOX-039` now captures the registry rebuild-cache tagged_checkpoint
exact top symbols inside that owner, `PERF-USERBOX-040` now captures the
registry rebuild-cache scheduler exact top symbols inside that owner, and
`PERF-USERBOX-041` now captures the registry rebuild-cache register-many exact
top symbols inside that owner. The current raw `ret0.exe` attribution now also
shows `PluginBoxFactory::box_types` / `BoxFactory::factory_type` ahead of the
registry lookup inside `nyash_kernel_runtime`, so `PERF-USERBOX-042` splits
the box_factory exact top symbols next, `PERF-USERBOX-043` records whether the
box_factory plugin/factory_type focus is actually present, and `PERF-USERBOX-044`
records whether registry focus is still present after box_factory stays absent.
Keep the nyash_kernel_runtime lane closed from env / stdio / path; when the raw
report shifts to box_factory, pivot the next owner there instead of forcing
registry-only reads. After box_factory stays absent, the registry rebuild-cache
vs register-many dominance row can choose the next registry owner, and the
current runs favor rebuild-cache. `PERF-USERBOX-046` keeps rebuild-cache as
the dominant registry owner while preserving the runner-up signals so the next
registry sub-owner can be read without reopening the env / stdio / path floor.
`PERF-USERBOX-047` then records whether scheduler remains present under the
rebuild-cache-dominant report before choosing the next registry sub-owner.
`PERF-USERBOX-048` then records whether register-many remains present under the
rebuild-cache-dominant report before choosing the next registry sub-owner.
`PERF-USERBOX-049` then records whether create-default-registry remains present
under the rebuild-cache-dominant report before choosing the next registry
sub-owner.
`PERF-USERBOX-050` then records whether ring0 remains present under the
rebuild-cache-dominant report before choosing the next registry sub-owner.
`PERF-USERBOX-051` then records whether `global_hooks::set_from_runtime` remains
present under the rebuild-cache-dominant report before choosing the next
registry sub-owner.
`PERF-USERBOX-052` then records whether `global_hooks::set_from_runtime`
remains present as its own exact top-symbol signal under the rebuild-cache-
dominant report before choosing the next registry sub-owner.
`PERF-USERBOX-053` then records whether `Ring0Registry::build_with_fs`
remains present as its own exact top-symbol signal under the rebuild-cache-
dominant report before choosing the next registry sub-owner.
`PERF-USERBOX-054` then records whether `get_factory_order_by_policy` remains
absent as its own exact top-symbol signal under the rebuild-cache-dominant
report before choosing the next registry sub-owner.
`PERF-USERBOX-056` then records the libc_process exact-top-symbol variability
distribution under the exact-AOT startup report before choosing the next
owner. `PERF-USERBOX-057` then records the libc_process malloc/getenv split
under the exact-AOT startup report before choosing the next owner.
`PERF-USERBOX-058` then records the libc_process malloc dominance under the
exact-AOT startup report, `PERF-USERBOX-059` records the libc_process
malloc-family dominance, `PERF-USERBOX-060` records the malloc/getenv internal
split, `PERF-USERBOX-061` records the allocator/getenv/string distribution, and
`PERF-USERBOX-062` records the env-string scan distribution, `PERF-USERBOX-063`
records the env ladder sensitivity, and `PERF-USERBOX-064` records callgraph
attribution before choosing the next owner. The next owner after 064 is
`NYRT-ENV-001`, which inventories the NyRT startup env reads and path probes
before any env cache or snapshot design is considered. `NYRT-ENV-002` then
orders that inventory into a centralization priority table, with the
output-only `NYASH_NYRT_SILENT_RESULT` seam first and the path-shaping knobs
last. `NYRT-ENV-003` lands the first implementation slice by centralizing that
P0 seam through `src/config/env/stage1.rs`, so the NyRT entry tail and the
Stage-1 bridge runtime defaults share the same helper. `NYRT-ENV-004` then
lands the shared metrics-cluster helper slice, so the post-`ny_main` JSON/text
metrics and GC threshold reads are centralized before the next startup-floor
seam.
