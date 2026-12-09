---
Status: Active
Decision: provisional
Date: 2026-03-30
Scope: `kernel-mainline`（`.hako` kernel）authority migration の fixed order と collection owner growth rule を 1 枚で固定する（中途半端な境界いじりを止める）。
Related:
  - CURRENT_TASK.md
  - lang/src/runtime/kernel/README.md
  - docs/development/current/main/design/de-rust-kernel-authority-cutover-ssot.md
  - docs/development/current/main/design/de-rust-stage-and-owner-axis-ssot.md
  - docs/development/current/main/design/collection-raw-substrate-contract-ssot.md
  - docs/development/current/main/design/substrate-capability-ladder-ssot.md
  - docs/development/current/main/design/value-repr-and-abi-manifest-ssot.md
  - docs/development/current/main/phases/phase-29ct/README.md
  - docs/development/current/main/design/de-rust-zero-buildability-contract-ssot.md
  - docs/development/current/main/design/de-rust-backend-zero-fixed-order-and-buildability-ssot.md
  - docs/development/current/main/design/array-map-owner-and-ring-cutover-ssot.md
  - docs/development/current/main/design/build-lane-separation-ssot.md
  - docs/development/current/main/design/rep-mir-string-lowering-ssot.md
  - docs/development/current/main/phases/phase-29ck/README.md
---

# Phase 29cm: Kernel Authority Migration (kernel-mainline)

## Goal

- kernel の「意味/contract/policy/control structure」の owner を `.hako` / docs 側へ寄せる。
- Rust/C は substrate（allocation / handle registry / GC / ABI / raw leaf）に固定し、meaning owner に戻さない。
- `0rust` は Rust meaning owner zero を意味するが、Rust ベースの build/bootstrap route を消すことではない。
- “境界だけいじって進まない” 状態を防ぐため、collection owner cutover の fixed order を SSOT 化する。

## Axis Lock

- `stage0/stage1/stage2-mainline/stage2+` と `owner/substrate` は別軸で読む。
- current matrix SSOT:
  - `docs/development/current/main/design/de-rust-stage-and-owner-axis-ssot.md`
- this phase owns only the kernel owner axis.
- `done-enough stop line` here means phase-local owner progress, not end-state completion for stage2-mainline daily mainline.

## Non-Goals

- Rust substrate の wholesale delete はしない（authority migration と混ぜない）。
- Rust ベースの buildability を壊す slice は、この phase の mainline に入れない。
- raw substrate の perf/asm optimization を主線にしない（collection owner cutover stop-line の次は capability ladder docs/task lock）。
- silent fallback を許可しない（`NYASH_VM_USE_FALLBACK=0` を前提）。
- `runtime_data` を collection owner に育てない（protocol / facade に固定）。

## Fixed Order (Migration)

1. `string`
   - landed: `lang.runtime.kernel.string.search` (`find_index/contains/starts_with/ends_with/split_once_index`)
   - rule: further widening is paused until a new exact blocker appears; if none appears, stop the lane and move to inventory or the next fixed order

2. `array`
   - first active owner cutover
   - target: `.hako` ring1 collection core owns `ArrayBox.{get,set,push,len/length/size}`, bounds policy, index normalization, visible fallback/error contract
   - Rust side shrinks to raw storage/cache/load/store/downcast/layout substrate only
   - perf acceptance for this phase is the same-artifact `kilo_micro_array_getset` compare against the current Rust array baseline before Map phase opens
   - syntax audit: canonical metadata surface is `@rune`; legacy `@hint/@contract/@intrinsic_candidate` remain compat aliases during the Rune v1 window; current `.hako` array code does not depend on this lane
   - surfaced v1 syntax gap remains the selfhost compiler `{ ident: expr }` / BlockExpr migration note; it is outside this collection owner lane

3. `map`
   - second active owner cutover
   - target: `.hako` ring1 collection core owns `MapBox.{get,set,has,len/length/size}`, key normalization, visible fallback/error contract
   - Rust side shrinks to raw hash/probe/rehash/layout substrate only

4. `runtime_data cleanup`
   - keep `RuntimeDataBox` as protocol / facade only
   - it may route to array/map owners, but must not become a collection-semantics god-box

5. `numeric`
   - landed: `MatI64.mul_naive` loop/body owner split (`lang/src/runtime/kernel/numeric/`)
   - rule: collection owner cutover が落ち着くまで parked; new narrow ops only reopen on a new exact blocker

## Migration Checklist

- [x] `string` lane reached the stop line
  - further widening is paused until a new exact blocker appears
- [x] `array` owner cutover reached the current stop line
  - first slice landed: `ArrayCoreBox` owns ArrayBox push/get/set/size fallback routing and `mir_call_v1_handler.hako` no longer carries Array-specific size/push branches
  - second slice landed: Rust `array` helper ownership is split into raw `slot_load` / `slot_store` modules while legacy method-shaped helper names remain thin wrappers
  - third slice landed: `ArrayCoreBox.get_i64/set_i64` retarget to raw `slot_load/slot_store` exports while legacy `get_hi/set_hii` stay compat-only
- [x] `map` owner cutover reached the current stop line
  - first slice landed: `MapCoreBox` is now the single visible owner frontier for handler-side `MapBox.{set,get,has,size/len/length}` routing and `mir_call_v1_handler.hako` no longer carries inline MapBox set fallback logic
  - second slice landed: Rust `map` helper ownership is split into raw `slot_load` / `slot_store` / `probe` modules while legacy `nyash.map.{get,set,has}_*` exports remain thin wrappers
  - third slice landed: `map_state_core_box.hako` now owns vm-hako-visible `MapBox.{set,get,has,getField,setField,delete,keys,clear}` stateful routing and `mir_vm_s0_boxcall_builtin.hako` only delegates
  - adjacent lane C blocker sweep is now fully ported through `RVP-C28`; no current `.hako VM` blocker remains for MapBox bad-key field routes
- [x] `runtime_data` cleanup keeps protocol/facade-only shape
  - first slice landed: `crates/nyash_kernel/src/plugin/runtime_data.rs` is now a dispatch shell over `runtime_data_array_dispatch.rs` / `runtime_data_map_dispatch.rs`
  - second slice landed: `runtime_data_core_box.hako` owns arg-decode/ABI-dispatch helpers and `mir_call_v1_handler.hako` now sees `RuntimeDataBox` as one delegated branch
  - `RuntimeDataBox` still does not own array/map semantics; it only routes to them
- [x] `numeric` inventory was rechecked and remains parked as a narrow pilot

## Latest Inventory (2026-03-20)

- `array`
  - `lang/src/runtime/collections/array_core_box.hako` / `array_state_core_box.hako` / `crates/nyash_kernel/src/plugin/array*.rs` are already split at the natural seams.
  - `array_core_box.hako` already owns method-shaped aliases/orchestration; this is now treated as the natural owner-growth frontier, not a reason to keep deferring.
  - `array_state_core_box.hako` remains ring1 state bookkeeping; it should support the `.hako` owner, not replace it with Rust-side semantics.
  - Rust `array` plugin/helpers currently still own method-shaped leaves on the hot path; this is the reason to cut over now rather than continue micro-optimizing them in place.
- `map`
  - `map_core_box.hako` already owns key normalization plus method-shaped aliases/orchestration.
  - first owner-lock slice is to keep `mir_call_v1_handler.hako` orchestration-only and route MapBox visible semantics through `MapCoreBox.try_handle(...)`.
  - `map_state_core_box.hako` is now the vm-hako-visible stateful helper frontier for `set/get/has/getField/setField/delete/keys/clear`.
  - `MapBox` follows `array`; do not treat it as forever-defer just because it lives under `collections/`.
  - Rust `map` plugin/helpers should end at raw hash-table substrate, not method-shaped semantics.
- `runtime_data`
  - `runtime_data_core_box.hako` is narrow dispatch today and should stay that way.
  - first Rust-side cleanup landed: `runtime_data.rs` is now a dispatch shell over dedicated array/map route modules.
  - do not move array/map semantics into `RuntimeDataBox`; use it as protocol / facade / routing only.
- `numeric`
  - `lang/src/runtime/kernel/numeric/matrix_i64.hako` plus `lang/src/runtime/numeric/{mat_i64_box.hako,intarray_core_box.hako}` are already thin enough.
  - `MatI64.mul_naive` remains the only credible kernel pilot; no second narrow op is justified by the current inventory.
  - stop here until a new exact blocker appears after collection owner cutover settles.

## Current Reading

- collection owner shift is done-enough for this phase, not end-state complete.
- `.hako` ring1 owns visible collection semantics, while Rust still owns the raw substrate/plugin ABI path.
- `array -> map -> runtime_data cleanup` is parked unless a new exact collection blocker appears; `string` is parked at stop line and `numeric` is parked as a narrow pilot.
- raw substrate perf reopen (`P1`) is parked behind the capability ladder / ABI-value manifest lock.
- do not read the green acceptance set as “kernel migration finished”; it only proves the current owner frontier is stable enough to move to `B1`.
- the last accepted `P1` keep is the `array` read-seam slice at `ny_aot_ms=43`.
- immediate rejected probes (reverted):
  - dedicated i64 write helper (`43 -> 47 ms`)
  - `ArrayBox::try_set_index_i64_integer()` cold-split (`43 -> 48 ms`)
  - `with_array_box` cache-hit inline probe (fresh recheck stayed at `46 ms`; asm top remained `array_slot_store_i64` closure + `LocalKey::with`)
- `B1a` landed: the daily `.hako` array observer path now uses `nyash.array.slot_len_h`, while `nyash.array.len_h` remains compat-only.
- `B1b` landed: the daily `.hako` array append path and arrayish runtime-data mono-route now use `nyash.array.slot_append_hh`, while `nyash.array.push_hh` remains compat-only.
- `B1k` landed: adapter defaults and historical pure `ArrayBox.push -> len` lowering now use `nyash.array.slot_append_hh`, while `nyash.array.push_h` remains compat-only.
- `B1m` landed: adapter defaults and historical pure `ArrayBox.get` lowering now use `nyash.array.slot_load_hi`, while `nyash.array.get_h` remains compat-only.
- `B1n` landed: `.hako ll emit` and pure-first no-replay now agree on the active array route:
  - `get -> nyash.array.slot_load_hi`
  - `push -> nyash.array.slot_append_hh`
  - `has -> nyash.runtime_data.has_hh`
  - `set -> nyash.array.slot_store_hih / nyash.array.slot_store_hii`
  - `nyash.array.set_hih` / `nyash.array.set_hii` moved off the active daily path and now stay compat-only
  - `nyash.array.get_hi` / `nyash.array.has_hi` / `nyash.array.push_h*` stay compat-only
  - `phase21_5_perf_kilo_runtime_data_array_route_contract_vm.sh` is green again
- `B1l` landed: adapter defaults and historical pure `MapBox.{get,set,has}` lowering now use `nyash.map.slot_load_hh` / `nyash.map.slot_store_hhh` / `nyash.map.probe_hh`, while `nyash.map.{get_h,set_h,has_h}` remain compat-only.
- post-stop-line next lane is `phase-29ct`:
  - `substrate-capability-ladder-ssot.md`
  - `value-repr-and-abi-manifest-ssot.md`
  - capability docs/task lock lands before deeper `RawArray` / `RawMap` or allocator policy work
- `B1c` landed: the daily `.hako` map observer path now uses `nyash.map.entry_count_i64`, while `nyash.map.entry_count_h` / `nyash.map.size_h` remain compat-only.
- `B1d1` landed: `nyash.array.slot_append_hh` now executes through `ArrayBox.slot_append_box_raw(...)`, and compat append routes no longer call the visible `push()` method below the raw name.
- `B1d2` landed: `nyash.array.slot_store_hii` and runtime-data array set now execute through `ArrayBox.slot_store_*_raw(...)`, while preserving the current append-at-end/rebox behavior.
- `B1e` landed: `nyash.map.slot_* / probe_*` and `nyash.map.entry_count_i64` now execute through `MapBox.{get_opt_key_str,insert_key_str,contains_key_str,entry_count_i64}(...)` instead of visible `get_opt/set/has/size`.
- worker stop-line inventory says the new `MapBox` raw key-string helpers are acceptable as the kernel-side raw seam for this slice.
- `B1h` landed: `runtime_data_map_dispatch.rs` now reuses accepted map raw seam helpers instead of visible `MapBox.get_opt/set/has`.
- but the overall collection boundary is still not closed on the active daily path:
  - active lowering no longer uses array non-i64 `get/has` or non-i64 `set` exports on the daily path; those now go through `nyash.runtime_data.*`
  - the proven i64-key array set path is now under `nyash.array.slot_store_hih / slot_store_hii`, so the active daily path no longer depends on method-shaped array set exports
- next exact boundary-deepen task is:
  1. `B1f` landed: `collections_hot.hako` now retargets array `get/push` and map `get/set/has` to raw seams; `array set` stays on the current route until a raw non-i64-safe write seam is accepted
  2. `B1g` landed: llvm-py lowering now uses raw seams where they already exist (`array push`, `array i64 get`, `map get/set/has`); the remaining array keep was deferred to `B1i/B1j`
  3. `B1h` landed: runtime-data map hidden residue now delegates to accepted `map_slot_*` / `map_probe_*` helpers
  4. `B1i` first slice landed: demote array non-i64 lowering residue to the `RuntimeDataBox` facade while preserving the proven i64-key fast paths
  5. `B1j` landed and was further deepened in the current slice: the proven i64-key set path now uses `nyash.array.slot_store_hih` / `nyash.array.slot_store_hii`, while `set_hih` / `set_hii` remain compat-only
- acceptance pin for `B1f`:
  - `bash tools/smokes/v2/profiles/integration/apps/phase29cm_collections_hot_raw_route_contract_vm.sh`
- acceptance pins for `B1g`:
  - `python3 -m unittest src.llvm_py.tests.test_collection_method_call src.llvm_py.tests.test_runtime_data_dispatch_policy src.llvm_py.tests.test_mir_call_auto_specialize src.llvm_py.tests.test_boxcall_plugin_invoke_args src.llvm_py.tests.test_strlen_fast`
  - `bash tools/smokes/v2/profiles/integration/apps/phase29x_runtime_data_dispatch_llvm_e2e_vm.sh`
  - `bash tools/smokes/v2/profiles/integration/phase21_5/perf/kilo/phase21_5_perf_kilo_runtime_data_array_route_contract_vm.sh`
- build-freshness note:
  - new kernel exports on the AOT boundary path require fresh release artifacts before link/pure smokes
  - stale pure-link failures must fail fast on missing staticlib symbols instead of relying on manual rebuild memory
- `RuntimeDataBox` remains facade-only while the boundary deepens, and it has no active code task now.
- `crates/nyash_kernel/src/plugin/array_index_dispatch.rs` / `array_write_dispatch.rs` are now thin wrappers and should not be treated as the primary boundary owner.

## Buildability Lock

- any migration slice:
  - Rust からの build/bootstrap route は常に再実行可能であること
  - owner cutover と buildability cutover を同じ slice で壊さないこと
  - `.hako` へ寄せる順番と Rust buildability の保持順番を混ぜないこと

## Owner Growth Rule (array/map)

`array` / `map` の cutover は calendar-based ではなく、owner-shape based で判断する。

Move now と読む理由:
- method-shaped user-visible verbs (`get/set/push/len/has/normalize`) がすでに `.hako` ring1 frontier と Rust plugin の両方に跨っている
- current hot path still lands on Rust method-shaped helpers, which means meaning owner is not cut over yet
- adapter fixtures / provider smokes already express the contract at the `.hako` boundary, so the next clean step is owner growth, not more defer

Keep in Rust:
- allocation / handle cache / downcast / encoded value codec
- slot load/store / growth / probe / rehash / object layout / GC barrier

Move to `.hako`:
- bounds / normalization / visible fallback
- method aliases (`len/length/size`)
- user-visible get/set/push/has contract
- smoke-facing semantics and error contract

## Acceptance (minimum)

- gate:
  - `bash tools/smokes/v2/profiles/integration/apps/phase29cc_runtime_v0_adapter_fixtures_vm.sh`
  - `bash tools/checks/phase29cc_runtime_v0_abi_slice_guard.sh`
- quick available now:
  - `apps/tests/corpus/vm-smoke/quick/array_length_vm.hako`（期待は `apps/tests/corpus/manifest.json`）
- quick available now:
  - `apps/tests/corpus/vm-smoke/quick/map_basic_get_set_vm.hako`（期待は `apps/tests/corpus/manifest.json`）
  - `apps/tests/corpus/vm-smoke/quick/map_len_size_vm.hako`（期待は `apps/tests/corpus/manifest.json`）
- integration:
  - `apps/tests/ring1_array_provider/array_size_push_min.hako`（期待は `apps/tests/corpus/manifest.json`）
  - `apps/tests/ring1_map_provider/map_get_set_min.hako`（期待は `apps/tests/corpus/manifest.json`）
  - `bash tools/smokes/v2/profiles/integration/apps/phase29x_runtime_data_dispatch_llvm_e2e_vm.sh`
- parked pilots:
  - string: `bash tools/smokes/v2/profiles/integration/apps/phase29ck_string_kernel_search_min.sh`
  - numeric: `bash tools/smokes/v2/profiles/integration/apps/phase29ck_numeric_mat_i64_mul_naive_min.sh`

## First Implementation Order

1. `A1: Array semantics lock`
   - make `array_core_box.hako` / `array_state_core_box.hako` the visible owner for `ArrayBox.{get,set,push,len/length/size}`
   - bounds / normalization / visible fallback contract move here first
2. `A2: Array raw substrate contract`
   - `collection-raw-substrate-contract-ssot.md` is the naming/ownership SSOT
   - Rust array helpers must shrink to raw verbs only
3. `A3: Array retarget`
   - `.hako` array owner calls raw substrate verbs
   - method-shaped Rust ownership leaves the daily path
4. `M1: Map repeat`
   - `MapBox` follows the same owner/substrate split
5. `R1: RuntimeData cleanup`
   - `RuntimeDataBox` remains protocol / facade only
   - first landed slice: `runtime_data.rs` delegates array/map behavior to dedicated Rust route helpers instead of owning inline collection logic
   - second landed slice: `runtime_data_core_box.hako` centralizes unary/binary arg decode + ABI dispatch helpers and `mir_call_v1_handler.hako` only delegates
6. `B1: Deeper collection boundary before perf`
   - `B1a`: landed; daily `.hako` array observer path now uses `nyash.array.slot_len_h`
   - `B1b`: landed; daily `.hako` array append path and arrayish runtime-data mono-route now use `nyash.array.slot_append_hh`
   - `B1k`: landed; adapter defaults and historical pure `ArrayBox.push -> len` lowering now use `nyash.array.slot_append_hh`
   - `B1m`: landed; adapter defaults and historical pure `ArrayBox.get` lowering now use `nyash.array.slot_load_hi`
   - `B1l`: landed; adapter defaults and historical pure `MapBox.{get,set,has}` lowering now use `nyash.map.slot_load_hh` / `nyash.map.slot_store_hhh` / `nyash.map.probe_hh`
   - `B1c`: landed; daily `.hako` map observer path now uses `nyash.map.entry_count_i64`
   - `B1d`: deepen hidden array write residue under `nyash.array.slot_append_hh` / `nyash.array.slot_store_hii`
   - `B1e`: landed; map raw helpers now call `MapBox` key-string/raw observer helpers instead of visible `get_opt/set/has/size`
   - `B1f`: landed; `collections_hot.hako` now uses raw seams for array `get/push` and map `get/set/has`
   - `B1g`: landed; llvm-py lowering now uses raw seams where they already exist in `collection_method_call.py` / `boxcall_runtime_data.py` / `runtime_data_dispatch.py`
   - `B1h`: landed; `runtime_data_map_dispatch.rs` now delegates map behavior through accepted `map_slot_load_any` / `map_slot_store_any` / `map_probe_contains_any`
   - `B1i`: landed first slice; active lowering now uses `nyash.runtime_data.get_hh/has_hh/set_hhh` for array non-i64 shapes while keeping `slot_load_hi` / `set_hih` / `set_hii` for the proven i64-key routes
   - `B1j`: current daily route now uses `nyash.array.slot_store_hii` for i64/i64 and `nyash.array.slot_store_hih` for i64-key + any-value
   - `B1n`: adapter defaults and historical pure `ArrayBox.set` lowering now use `nyash.array.slot_store_hih`
   - `B1r`: keep `RuntimeDataBox` facade-only; docs/task lock only unless an exact protocol/dispatch bug appears
   - the active daily path now has no unclassified collection residue; future keeps must either leave the daily path or be explicitly accepted before this phase is called finished
7. `P1: Raw substrate perf reopen`
   - may reopen now because the last daily keep is explicitly accepted for this slice
   - the last accepted keep is the `array` read-seam slice (`ny_aot_ms=43`)
   - next exact seam is the write/TLS pair in `array_slot_store_i64` and `with_array_box`

## Done Shape (phase closeout)

- `CURRENT_TASK.md` の fixed order が破れず、次の 1 手が常に 1 commit 単位で切れる
- `string`/`numeric` の landed pilots が smoke で固定されている
- `array` の user-visible semantics owner frontier が `.hako` ring1 collection core にある
- `map` の user-visible semantics owner frontier が `.hako` ring1 collection core にある
- `runtime_data` は protocol / facade だけを持ち、array/map semantics owner ではない
- Rust collection code is reduced to raw substrate verbs, but raw substrate ownership still remains in Rust until the deeper boundary is complete

## Stop-Line Confirmation (2026-03-21)

- minimum acceptance is green:
  - `phase29cc_runtime_v0_adapter_fixtures_vm`
  - `phase29cc_runtime_v0_abi_slice_guard`
  - `array_length_vm`
  - `map_basic_get_set_vm`
  - `map_len_size_vm`
  - `ring1_array_provider_vm`
  - `ring1_map_provider_vm`
  - `phase29x_runtime_data_dispatch_llvm_e2e_vm`
- current reading:
  - `array`, `map`, and `runtime_data` are done-enough for this phase
  - this is not the same as end-state completion
  - reopen only on a new exact collection blocker or boundary-deepen slice
  - next fixed order is `phase-29ct: substrate capability ladder docs/task lock`

## Backend-Zero Handoff

- この phase は collection owner cutover stop line までを owner にする。
- backend-zero の active order と buildability gate は `docs/development/current/main/design/de-rust-backend-zero-fixed-order-and-buildability-ssot.md` を正本に渡す。
- raw substrate perf wave は、この phase が done shape に届いてから reopen する。
