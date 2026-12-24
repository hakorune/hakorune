# Developer Tools Quick Entry

Status: Active
Scope: 開発中に使うツールの単一導線（検査 / MIR の観測 / smokes / 計測）
Related:
- tools/mir_tools/README.md
- docs/how-to/smokes.md
- docs/tools/check-scripts-index.md
- docs/tools/script-index.md

## 目的別の入口

### 0. 再起動直後の最短再開

単一入口:

- [CURRENT_STATE.toml](../development/current/main/CURRENT_STATE.toml) とその `latest_card_path`

最短コマンド:

```bash
cd <repo>
git status -sb
bash tools/checks/dev_gate.sh quick
```

このgateは子Cargoのjob数を最大4に制限する。同じcheckoutで別terminalの
Cargoを同時に起動せず、前のCargoが終了してから次を実行する。

### 0.1 ローカルCargoの安全な反復

agentや複数terminalから同じcheckoutのCargoを同時実行しない。focused testは
不要なintegration test binaryをlinkしないよう、原則として次を使う:

```bash
CARGO_BUILD_JOBS=4 cargo test --profile quick --lib <filter>
```

`--release`、`--exact`、`--nocapture`、`RUSTFLAGS`切替の条件、およびOOM時の
停止線は
[`agent-current-entry-contract-ssot.md`](../development/current/main/design/agent-current-entry-contract-ssot.md#local-cargo-resource-safety-contract)
を唯一の運用policyとして参照する。

`Waiting for background terminal` は成功表示ではない。強制終了や中断からの再開は、
残存 `cargo`/`rustc` がないことを確認してから一つずつ行う。focused test の
`0 passed` / `0 tests` は filter miss であり、成功証拠として記録しない。

### 1. バグ起点の切り分け（履歴）

旧 `bug_origin_triage.sh` は VM の経路を比べる script で、VM と一緒に削除した。
当時の読み方だけを残す: `phase1-route=fail` で Rust 側が通る時は `.hako` compiler 側、
その逆は Rust 側、両方 fail は frontend / core 契約側を先に調べた。

## 2. MIR の観測

`bash tools/mir_tools.sh --help` で検査・集計の入口を表示する。
旧 .hako lint の意味と例は [Hako check rules](hako-check-rules.md) に記録した。

## 3. スモーク実行（回帰確認）

日常 quick:

```bash
tools/smokes/v2/run.sh --profile quick
```

integration:

```bash
tools/smokes/v2/run.sh --profile integration --suite presubmit
tools/smokes/v2/run.sh --profile integration --suite collection-core
```

詳細は `docs/how-to/smokes.md` を参照。

補足:
- `--profile` は coarse lane selector として維持
- `--suite` は `tools/smokes/v2/suites/<profile>/<suite>.txt` を読む curated allowlist
- `archive/lib/tmp/fixtures` は live discovery から除外済み

## 4. CLI オプション確認

CLI の現行オプションは `hakorune --help` を見る。定義は `src/cli/args.rs`。

## 5. Module Registry Hygiene

SSOT:
- `docs/development/current/main/phases/phase-29y/84-MODULE-REGISTRY-HYGIENE-SSOT.md`

## 6. Ring1 Provider Scope Guard

ring1 core provider の境界（`file/array/map/path/console=accepted`）確認:

```bash
bash tools/checks/ring1_core_scope_guard.sh
```

SSOT:
- `docs/development/current/main/design/ring1-core-provider-scope-ssot.md`
- `docs/development/current/main/design/ring1-core-provider-promotion-template-ssot.md`
- `tools/checks/ring1_domains.tsv`（accepted/provisional の判定源）

## 7. Program→MIR Route Wrapper（SSOT）

日常の入口（smoke/check/perf/dev/cache 含む）は `emit_mir_route.sh` を使う:

```bash
tools/smokes/v2/lib/emit_mir_route.sh --route direct --timeout-secs 30 --out /tmp/out.mir.json --input program.hako
tools/smokes/v2/lib/emit_mir_route.sh --route hako-mainline --timeout-secs 30 --out /tmp/out.mir.json --input program.hako
tools/smokes/v2/lib/emit_mir_route.sh --route hako-helper --timeout-secs 30 --out /tmp/out.mir.json --input program.hako
```

route の意味:
- `direct`: `hakorune --emit-mir-json` 直経路
- `hako-mainline`: selfhost-first + no-delegate + mainline-only（fail-fast）
- `hako-helper`: helper 既定経路（selfhost-first、provider fallback まで。raw CLI delegate は使わない）

補足:
- 新規の smoke/check/perf/dev script は `emit_mir_route.sh` を使う。
- `tools/hakorune_emit_mir_mainline.sh` / `tools/hakorune_emit_mir_compat.sh` は薄い互換ラッパとして維持。
- `tools/hakorune_emit_mir.sh` は内部実装であり、新規スクリプトからの直呼びは行わない。

実行権限の契約:
- 直接起動する公開入口は `tools/selfhost/run.sh`、
  `tools/selfhost/selfhost_build.sh`、`tools/smokes/v2/run.sh`、
  `tools/smokes/v2/lib/emit_mir_route.sh` の4本だけで、追跡モードは
  `100755` に固定する。
- その他の noncanonical shell helper/testは意図的に `0644` のままにし、
  `bash <path>` で起動する。リポジトリ全体への `chmod` は行わない。
- この境界は `tools/checks/hakorune_emit_mir_direct_caller_guard.sh` が
  git indexとcheckoutの両方を検査する。

## 8. Perf Gate Preset Runner (Phase 21.5)

phase21.5 perf gate の optional toggles をまとめて実行:

```bash
tools/perf/run_phase21_5_perf_gate_bundle.sh quick
tools/perf/run_phase21_5_perf_gate_bundle.sh hotpath
tools/perf/run_phase21_5_perf_gate_bundle.sh apps
tools/perf/run_phase21_5_perf_gate_bundle.sh full
```

補足:
- `quick`: core-only（既存 gate と同じ）
- `hotpath`: LLVM/AOT hotspot 契約
- `apps`: app entry/mode 契約
- `full`: hotpath + apps + regression helper 契約

## 8.5. Kilo Perf Ladders

leaf proof / micro / meso の入口:

```bash
bash tools/perf/run_kilo_leaf_proof_ladder.sh 1 3
bash tools/perf/run_kilo_micro_machine_ladder.sh 1 3
bash tools/perf/run_kilo_meso_machine_ladder.sh 1 3
```

補足:
- `micro` は leaf 密度を見る
- pure Rust reference compare は `tools/perf/bench_rust_vs_hako_stat.sh kilo_micro_substring_views_only 1 3`
- C-like Rust reference compare は `tools/perf/bench_rust_vs_hako_stat.sh kilo_micro_substring_views_only 1 3 clike`
- `meso` は `len -> array_set -> loopcarry` で `micro` と `kilo_kernel_small_hk` の gap を分離して読む
- C/AOT 比較は `tools/perf/bench_micro_c_vs_aot_stat.sh <bench_key> 1 3` を使う

## 8.6. Array Lane Debug Helpers

Array optimization wave の観測・比較用の薄い導線:

```bash
tools/perf/save_micro_bundle.sh kilo_micro_array_getset
tools/perf/diff_micro_c_vs_aot_asm.sh kilo_micro_array_getset
tools/perf/run_micro_llc_flags_matrix.sh kilo_micro_array_getset --warmup 0 --repeat 1
```

役割:
- `save_micro_bundle.sh`: `lowered.ll` / `objdump.txt` / perf bundle を benchmark key ごとに保存する
- `diff_micro_c_vs_aot_asm.sh`: C baseline と Nyash AOT の asm 差分をその場で見る
- `run_micro_llc_flags_matrix.sh`: `NYASH_NY_LLVM_LLC_FLAGS` の小さな A/B matrix を回す

## 9. Dev Gate Bundle (3-tier)

日常の「多すぎるコマンド」を 1 本にまとめた導線:

```bash
bash tools/checks/dev_gate.sh --list
bash tools/checks/dev_gate.sh --list-steps  # detailed quick-step listing
bash tools/checks/dev_gate.sh quick
bash tools/checks/dev_gate.sh hotpath
bash tools/checks/dev_gate.sh portability
bash tools/checks/dev_gate.sh milestone
bash tools/checks/dev_gate.sh milestone-runtime
bash tools/checks/dev_gate.sh milestone-perf
```

プロファイル:
- `quick`: 毎コミット前の軽量セット。`--list` は10群の導線、`--list-steps` は同じ66 stepの詳細を表示する（実行順・failure signalは不変）。
- `hotpath`: `quick` + `phase21.5 perf gate bundle (hotpath)`
- `portability`: `windows_wsl_cmd_smoke`（既定は preflight）+ `macos_portability_guard`
- `milestone-runtime`: `hotpath` + `phase29y_no_compat_mainline_vm`
- `milestone-perf`: `hotpath` + `phase21.5 perf gate bundle (full)`
- `milestone`: `milestone-runtime` + `milestone-perf`（後方互換）

補足:
- 既定で `NYASH_LLVM_SKIP_BUILD=1` を使う（必要なら上書き可能）。
- 既存の個別コマンド実行も継続して利用可能（このスクリプトは導線整理用）。

## 10. Cross-Platform Maintenance Checks

Windows（WSL→Windows CMD smoke）:

```bash
# Preflight only
bash tools/checks/windows_wsl_cmd_smoke.sh

# Weekly recommended: build + cmd smoke
bash tools/checks/windows_wsl_cmd_smoke.sh --build --cmd-smoke
```

macOS（hardware がない間の契約ガード）:

```bash
bash tools/checks/macos_portability_guard.sh
```

## 11. Smoke の実行対象を確認

既存の suite は `tools/smokes/v2/run.sh` の `--dry-run` で実行対象を確認できる。

```bash
bash tools/smokes/v2/run.sh --profile integration --suite real-apps-exe-boundary --dry-run
```

## 12. Checks Script Index

`tools/checks/*.sh` の用途一覧（ENV棚卸し含む）:

```bash
cat docs/tools/check-scripts-index.md
```

## 13. Script Index (導線まとまり)

全 `.sh` 導線を SSOT で見たい場合は、まずこのインデックスに当たる:

```bash
cat docs/tools/script-index.md
tools/checks/route_env_probe.sh --route hako-mainline --source apps/tests/phase29bq_hako_mirbuilder_phase1_literal_return_min.hako
tools/checks/route_env_probe.sh --route direct --require-no-fallback
tools/checks/route_no_fallback_guard.sh
```

`route_env_probe` は、`emit_mir_route.sh` 実行前の
fallback トグルを1回で確認する短絡入口。

## 推奨デバッグ順

1. 失敗 fixture を1つに固定
2. `--dump-mir` と `--verify` で MIR を見る
3. 関係する検査とテストを回す
4. 修正後に `tools/smokes/v2/run.sh --profile quick` で再確認
