# JSON Artifact Route Map SSOT

Status: current
Scope: `Program(JSON v0)` compat routes and `MIR(JSON)` mainline routes
Related:
- docs/development/current/main/design/selfhost-authority-facade-compat-inventory-ssot.md

## Artifact Families and CLI

| Route | Owner and result |
| --- | --- |
| `--emit-mir-json` / `--emit-exe` | Source enters the normal MirCompiler and produces public MIR or a closed executable. |
| `--mir-json-file` | Direct MIR artifact intake. The reader selects v1 when the schema is declared and v0 when it is absent. |
| `--emit-program-json-v0` | The Rust source authority emits Program(JSON v0) for the phase-1 build contract. The kernel BuildBox export shares this authority. |
| Program(JSON v0) → MIR in .hako | `lang/src/mir/builder/MirBuilderBox.hako` owns the internal route. |
| Rust Program(JSON v0) intake | Retired with `--json-file`, `--ny-parser-pipe`, the legacy selfhost pipeline and its two phase-1 MIR exports. |

The .hako delegate remains in its own compatibility scope. Diagnostic and fixture scripts that emit Program(JSON v0) can use the existing direct emit flag.

## Stage1 Contract Caller Ownership Split

`tools/selfhost/lib/stage1_contract.sh` is a live shell contract owner, not a
dead Program(JSON v0) helper. It remains a delete-last blocker while the caller
classes below are active.

| Caller class | Examples | Reading |
| --- | --- | --- |
| build/bootstrap | `tools/selfhost/mainline/build_stage1.sh` | capability probes and direct emit checks |
| identity/proof | `tools/selfhost/lib/identity_routes.sh`, `tools/selfhost_identity_check.sh` | exact route validation |
| compatibility wrapper | `tools/selfhost/compat/run_stage1_cli.sh`, `tools/selfhost/run_stage1_cli.sh` | wrapper/shim around the Stage1 shell contract |
| dev/probe | phase29ch probes | diagnostics; still direct contract callers |
| smoke | `phase29bq_selfhost_stage1_contract_smoke_vm.sh` | contract pin requiring a prebuilt stage1-cli artifact |

`tools/selfhost/run_stage1_cli.sh` is only a top-level shim to the compat
wrapper. Count it under `tools/selfhost/compat/run_stage1_cli.sh`, not as a
separate Program(JSON v0) keeper.

## Fixture Caller Ownership Split

`tools/smokes/v2/lib/stageb_helpers.sh` is broader than the phase29bq
MirBuilder fixture pins. It owns Stage-B compiler fixture helpers for current
smoke lanes and therefore keeps Program(JSON v0) fixture support live.

| Helper surface | Current callers | Reading |
| --- | --- | --- |
| `stageb_emit_program_json_v0_fixture()` | `phase29bq_hako_program_json_contract_pin_vm.sh`, `phase29bq_hako_mirbuilder_*` | direct Stage-0 Program(JSON v0) fixture emit for .hako MirBuilder pins |
| `stageb_compile_to_json*()` | `integration/stageb/*`, `integration/core_direct/*`, budget/core quick fixture smokes | Stage-B compiler stdout -> Program(JSON v0) fixture capture |
| `stageb_json_nonempty()` / `stageb_gatec_expect_rc()` | Stage-B fixture execution smokes | Program(JSON v0) fixture assertions |
| `stageb_export_vm_compile_env()` | bundle/require negative smokes | shared Stage-B compiler env contract |

P65 pruned the unused Rust MIR fallback helper from `stageb_helpers.sh`; do not
reintroduce a fallback route there without an active caller and a named owner.

## Program(JSON v0) fixture transport

`HAKO_PROGRAM_JSON_FILE` is pinned to `HAKO_PROGRAM_JSON` by `src/main.rs` for .hako fixtures. The phase-1 source authority retains its existing source anchors. Published MIR and closed EXE checks continue on their own entry points.
