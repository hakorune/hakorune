# 🌐 Hakorune WASM ガイド

WebAssembly は保守していない実験です。製品の経路は実行ファイル(EXE)です。

Hakorune WebAssembly（WASM）実行に関するガイドです。現在の operational entry は `projects/nyash-wasm/README.md` と `projects/nyash-wasm/build.sh` で、このディレクトリ配下には current quick start と historical/reference notes が混在します。

## ✅ 現行の運用入口（G2固定）

- build: `bash projects/nyash-wasm/build.sh`
- min1 gate: `bash tools/smokes/v2/profiles/integration/phase29cc_wsm/g2_browser/phase29cc_wsm_g2_min1_bridge_build_vm.sh`
- min2 gate: `bash tools/smokes/v2/profiles/integration/phase29cc_wsm/g2_browser/phase29cc_wsm_g2_browser_run_vm.sh`
- 日常まとめ実行: `tools/checks/dev_gate.sh wasm-demo-g2`
- G3最小実行: `tools/checks/dev_gate.sh wasm-demo-g3-core`
- G3フル実行: `tools/checks/dev_gate.sh wasm-demo-g3-full`（`wasm-demo-g3` は互換alias）
- SSOT:
  - `docs/development/current/main/design/wasm-hako-only-output-roadmap-ssot.md`

Role note:
- experimental / monitor-only browser lane
- not product main (`llvm/exe`)
- use this guide family for local demos, browser fixtures, and smoke-locked playground contracts

## 📖 ドキュメント一覧

### ガイド
- **[クイックスタート](wasm_quick_start.md)** - 先頭の節だけが現行。残りは履歴

### デモの作業記録
- **[WSM-P4-min1 設計ロック](../../development/current/main/phases/phase-29cc/29cc-154-wsm-p4-min1-binary-writer-doc-lock-ssot.md)** - wasm binary writer（section/LEB128）最小契約を docs-first で固定した記録。
- **[WSM-P4-min3 設計ロック](../../development/current/main/phases/phase-29cc/29cc-156-wsm-p4-min3-hako-writer-entry-parity-doc-lock-ssot.md)** - `.hako` writer 入口（最小 fixture）と bytes parity gate の契約を docs-first で固定した記録。
- **[WSM-P5-min1 設計ロック](../../development/current/main/phases/phase-29cc/29cc-160-wsm-p5-min1-default-cutover-doc-lock-ssot.md)** - default cutover（既定 route 切替）の境界・互換・gate を docs-first で固定した記録。
- **[WSM-P5-min2 実装ロック](../../development/current/main/phases/phase-29cc/29cc-161-wsm-p5-min2-route-policy-lock-ssot.md)** - `NYASH_WASM_ROUTE_POLICY` による default/legacy route policy SSOT と fail-fast 境界を固定した記録。
- **[WSM-P5-min3 実装ロック](../../development/current/main/phases/phase-29cc/29cc-162-wsm-p5-min3-default-hako-lane-lock-ssot.md)** - `default` route を hako-lane 名義（bridge実装）へ切替し、legacy との差分 parity gate を固定した記録。
- **[WSM-P5-min4 実装ロック](../../development/current/main/phases/phase-29cc/29cc-163-wsm-p5-min4-hako-lane-bridge-shrink-lock-ssot.md)** - default(hako-lane) の native/bridge 計画境界（`NativePilotShape`/`BridgeRustBackend`）を固定した記録。
- **[WSM-P5-min5 実装ロック](../../development/current/main/phases/phase-29cc/29cc-164-wsm-p5-min5-native-helper-lock-ssot.md)** - default(hako-lane) pilot 1shape の native helper 実体路（bridge非依存）を固定した記録。
- **[WSM-P5-min6 実装ロック](../../development/current/main/phases/phase-29cc/29cc-165-wsm-p5-min6-shape-expand-lock-ssot.md)** - native shape-table を `const->copy->return` まで拡張し、default(hako-lane) の fallback 範囲を縮退した記録。
- **[WSM-P5-min7 実装ロック](../../development/current/main/phases/phase-29cc/29cc-166-wsm-p5-min7-shape-trace-lock-ssot.md)** - route trace に shape_id を固定出力し、default/legacy 判定の観測契約を lock した記録。

## コマンドラインから出力する

`--compile-wasm` と `--emit-wat` は、`wasm-backend` feature を付けてビルドした compiler だけで使えます。
既定のビルドでは、名前付きのエラーで止まります。

```bash
cargo build --release --features wasm-backend
```
