# Smokes — How‑To（前提→手順→検証）

目的
- 代表スモークを素早く回して、回帰を検知する。

前提
- リリースビルド済み: `cargo build --release`(runner は `target/release` の compiler を使う)

手順
1) クイック確認
   - `tools/smokes/v2/run.sh --profile quick`
2) プラグイン検証
   - `tools/smokes/v2/run.sh --profile plugins`
   - フィクスチャ .so は自動ビルド・配置を試行（無ければ SKIP）
3) 統合確認（suite を指定する）
   - `tools/smokes/v2/run.sh --profile integration --suite presubmit`
   - suite の一覧は `tools/smokes/v2/suites/integration/` にある
4) 実行せずに対象だけを見る
   - `tools/smokes/v2/run.sh --profile quick --dry-run`

注意
- `--profile integration` だけ（suite 無し）は、集約 manifest が空なので止まる。`--suite` を付ける。
- `--profile strict` は `--help` に出るが、テストの置き場が無いので止まる。
- `--profile archive` は手で再生する古いテスト。日常では使わない。
- `vm-hako` の経路は退役した。名前に `vm` が残るテストもある。
- wasm の確認は `tools/checks/dev_gate.sh wasm-demo-g2`。保守していない実験で、製品の証拠にはしない。

便利フラグ
- `NYASH_USING_DYLIB_AUTOLOAD=1`: using kind="dylib" の自動ロードを有効化（dev 向け・既定OFF）
- `--skip-preflight`: preflight を省略（反復実行向け、例: `tools/smokes/v2/run.sh --profile quick --skip-preflight`）

フレーク切り分け（SMOKES_REPRO）
- `SMOKES_REPRO=N` を付けて `tools/smokes/v2/run.sh` を実行すると、失敗したテストを最大 N 回だけ同条件で再実行する（フレーク検知用）。
- 例: `SMOKES_REPRO=20 tools/smokes/v2/run.sh --profile quick`
- 失敗ログは `/tmp/hakorune_smoke_*.log` と `/tmp/hakorune_smoke_retry_*.log` に残る。
- run.sh 本体も FAIL 時に重要 env を 1 行ダンプ（profile/config/plugin_mode/adopt/tolerate/trace）する。

検証
- 0 で成功、非 0 で失敗（CI 連携可）
