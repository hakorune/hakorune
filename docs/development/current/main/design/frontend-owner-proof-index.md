# Frontend Owner Proof Index

Status: SSOT  
Scope: frontend / bootstrap owner buckets and the smallest canonical proofs that reopen them.

Related:
- [CURRENT_TASK.md](../../../../../CURRENT_TASK.md)
- [selfhost-bootstrap-route-ssot.md](selfhost-bootstrap-route-ssot.md)
- [src/host_providers/mir_builder/README.md](../../../../../src/host_providers/mir_builder/README.md)
- [lang/src/runner/README.md](../../../../../lang/src/runner/README.md)

## Purpose

- Keep `owner -> fixture/probe -> acceptance` readable from one page.
- Reopen the smallest proof first instead of growing broad regression packs.
- Make frontend cleanliness work choose the right seam before touching code.

## 1. MIR Builder Owner

Owner:
- [src/host_providers/mir_builder.rs](../../../../../src/host_providers/mir_builder.rs)

Responsibilities:
- strict source -> Program(JSON)
- Program(JSON) -> `MirModule`
- `user_box_decls` shaping
- shared MIR JSON stop-line

Canonical proofs:
- `cargo test mir_builder -- --nocapture`
- `cargo test user_box_decls -- --nocapture`
- `cargo test program_json_to_mir_file -- --nocapture`
- `bash tools/dev/phase29ch_program_json_compat_route_probe.sh`

## 2. Runner Authority Owner

Owners:
- [lang/src/runner/compat/stage1_cli.hako](../../../../../lang/src/runner/compat/stage1_cli.hako)
- [lang/src/runner/stage1_cli.hako](../../../../../lang/src/runner/stage1_cli.hako)
- [lang/src/runner/launcher.hako](../../../../../lang/src/runner/launcher.hako)

Responsibilities:
- source/program-json input shaping
- emit-program / emit-mir checked authority
- compat keep quarantine
- launcher raw/subcmd dispatch

Canonical proofs:
- `bash tools/dev/phase29ch_program_json_compat_route_probe.sh`
- `bash tools/hakorune_emit_mir_mainline.sh lang/src/runner/stage1_cli_env.hako /tmp/stage1_cli_env_probe.mir.json`
- `bash tools/hakorune_emit_mir_mainline.sh lang/src/runner/compat/stage1_cli.hako /tmp/stage1_cli_probe.mir.json`
- `bash tools/hakorune_emit_mir.sh lang/src/runner/launcher_native_entry.hako /tmp/launcher_probe.mir.json`

## 3. Shell Contract Owner

Owners:
- [tools/selfhost/lib/stage1_contract.sh](../../../../../tools/selfhost/lib/stage1_contract.sh)
- [tools/selfhost/lib/identity_routes.sh](../../../../../tools/selfhost/lib/identity_routes.sh)
- [tools/selfhost/mainline/build_stage1.sh](../../../../../tools/selfhost/mainline/build_stage1.sh)

Responsibilities:
- exact env-mode transport
- payload marker validation
- route identity
- selfhost bootstrap wrapper contract

Canonical proofs:
- `bash -n tools/selfhost/lib/stage1_contract.sh tools/selfhost/lib/identity_routes.sh tools/selfhost/mainline/build_stage1.sh`
- `bash tools/smokes/v2/profiles/integration/selfhost/phase29ci_stage1_cli_exact_emit_contract_vm.sh`
- `bash tools/selfhost/run_lane_a_daily.sh`

## 4. Backend Boundary Owner

Owners:
- [lang/src/shared/backend/llvm_backend_box.hako](../../../../../lang/src/shared/backend/llvm_backend_box.hako)
- [src/host_providers/llvm_codegen.rs](../../../../../src/host_providers/llvm_codegen.rs)
- [lang/c-abi/shims/hako_aot_shared_impl.inc](../../../../../lang/c-abi/shims/hako_aot_shared_impl.inc)
- [lang/c-abi/shims/hako_llvmc_ffi.c](../../../../../lang/c-abi/shims/hako_llvmc_ffi.c)

Responsibilities:
- boundary-first object/exe route
- pure-first compile coverage
- explicit compat keep replay

Canonical proofs:
- `bash tools/smokes/v2/profiles/integration/apps/phase29ck_vmhako_llvm_backend_runtime_proof.sh`
- `bash tools/smokes/v2/profiles/integration/apps/phase29ck_llvm_backend_box_capi_link_min.sh`
- `bash tools/smokes/v2/profiles/integration/apps/phase29ck_native_llvm_cabi_link_min.sh`

Seed matrix / historical packs:
- current widening matrix lives in [phase-29ck/README.md](../phases/phase-29ck/README.md)
- compat-only historical pure pack lives in [P5-COMPAT-PURE-PACK-LOCK.md](../phases/phase-29ck/P5-COMPAT-PURE-PACK-LOCK.md)

## Reopen Rule

1. Pick the owner bucket first.
2. Reopen the smallest proof listed for that bucket.
3. Promote only after the smallest proof is green.
4. Do not mix frontend-owner cleanup with unrelated backend coverage expansion in the same commit series unless the proof bucket is shared.
