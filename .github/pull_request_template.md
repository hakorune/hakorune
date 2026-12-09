### Box-First Check
- [ ] 境界は1箇所に集約（変換はここだけ）
- [ ] 設定は JitConfigBox 経由（env直読みなし）
- [ ] 観測追加（stats.jsonl / CFG dot）

### DoD（完了条件）
- [ ] ゴールデン3件（成功/失敗/境界）更新
- [ ] 回帰CI green（env直読み検出なし）
- [ ] stats: fallback率・理由が記録される

### Selfhosting‑dev Gate（このブランチ向け）
- [ ] `NYASH_DISABLE_PLUGINS=1 tools/selfhost/run.sh --runtime --input apps/selfhost-minimal/main.hako` が PASS
- [ ] `docs/development/engineering/merge-strategy.md` の境界方針を満たす（Cranelift実装差分は専用ブランチ）
- 影響範囲: runner / interpreter / vm / tools / docs
- Feature gates（該当時）: `llvm-boundary`, その他（記述）
