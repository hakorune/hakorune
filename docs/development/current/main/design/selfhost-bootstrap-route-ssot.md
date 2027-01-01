# Selfhost Bootstrap Route (SSOT)

> **昔の記録。** VM と JoinIR を通る前の経路の説明で、どちらも撤去した。今の順と始める条件は[作業カード](../investigations/mirbuilder-blueprint-work-2026-11-17.md#種の前)。

Status: SSOT  
Scope: selfhost を「.hako コンパイラ → JoinIR → JSON v0 → VM」まで戻す最小経路の契約。

Related:
- CURRENT_TASK.md
- docs/development/current/main/design/selfhost-authority-facade-compat-inventory-ssot.md
- docs/development/current/main/design/execution-lanes-and-axis-separation-ssot.md
- docs/development/current/main/design/selfhost-compiler-structure-ssot.md
- docs/development/current/main/design/archive/selfhost-bootstrap-route-evidence-and-legacy-lanes.md
- docs/development/current/main/10-Now.md
- docs/development/current/main/phases/phase-29bq/README.md
- docs/development/current/main/design/compiler-expressivity-first-policy.md
- docs/development/current/main/design/ai-handoff-and-debug-contract.md
- docs/development/current/main/design/selfhost-language-v1-freeze-ssot.md
- docs/development/current/main/design/hako-mirbuilder-migration-phase0-entry-contract-ssot.md
- docs/development/current/main/design/selfhost-parser-mirbuilder-migration-order-ssot.md
- docs/development/current/main/phases/archive/phase-29cf/README.md
- docs/development/current/main/phases/archive/phase-29ch/README.md
- docs/development/current/main/phases/archive/phase-29ci/README.md
- docs/development/current/main/phases/phase-29ch/29ch-20-route-evidence-and-probes.md
- docs/development/current/main/design/concurrency-async-pre-selfhost-ssot.md
- docs/development/current/main/design/archive/pyvm-retreat-ssot.md

## Goal

selfhost を目的化せず、compiler-first の方針を守りつつ、
「.hako コンパイラが自己コンパイル可能な状態」へ戻すための最小経路を定義する。

End-state note:
- bootstrap route の最終目標は `.hako` compiler mainline が compiler meaning を持ち、
  plugin behavior も `.hako` 側へ寄り、Rust は host/runtime/backend の最小面だけを残すこと
- operationally, `stage0` Rust bootstrap is allowed to remain as the first-build / recovery lane, while `stage2-mainline` is the first `0rust` selfhost mainline and `stage2+` remains the umbrella / end-state reading
- `Program(JSON v0)` / stage1 wrapper / surrogate provider はその途中にある bootstrap-only boundary で、authority ではなく最終 retire target だと扱う
- stage1 proof line の accept reading is not only `artifact can build artifact`; it also means the remaining Rust compiler residue is being pushed toward OS/kernel/substrate/bootstrap seams instead of staying as broad compiler meaning
- stage/artifact/lane の共有語彙は parent SSOT `execution-lanes-and-axis-separation-ssot.md` を正本にし、この文書は stage1 bootstrap route authority だけを扱う
- build conduit note:
  - current explicit build/invoke conduits are `tools/selfhost/mainline/build_stage1.sh` and `tools/selfhost/compat/run_stage1_cli.sh` for the stage1 line
  - `tools/selfhost/mainline/build_stage1.sh` artifact entries are thin stubs (`lang/src/runner/launcher_native_entry.hako`, `lang/src/runner/stage1_cli_env_entry.hako`); logical CLI owners stay in `launcher.hako` / `stage1_cli_env.hako`
  - this SSOT does not define a standalone `stage2-mainline` build script family
  - `Stage3` here is a compare/sanity label only (`tools/selfhost/stage3_same_result_check.sh`), not a primary build conduit

Retirement reading:
- `Program(JSON v0)` は current reduced authority からは退いているが、repo-wide で retire 完了したわけではない。
- 現在は bootstrap-only / compat-only keep であり、repo-wide external/bootstrap boundary の正本ではない。
- repo-wide external/bootstrap boundary の正本は `MIR(JSON v0)` と読む。
- boundary 自体の retire/delete は separate phase `phase-29ci` の owner であり、この SSOT だけで「撤退済み」と読まない。

File-level responsibility note:
- `BuildBox.emit_program_json_v0(...)` is the current `source -> Program(JSON v0)` authority
- `compiler_stageb.hako` remains a Stage-B emit/adapter lane, not a second authority owner
- `launcher.hako` is a stage1 CLI facade/orchestration keep, not a bootstrap authority route
- exact file-level keep/shrink/facade policy is owned by
  `selfhost-authority-facade-compat-inventory-ssot.md`

## Reading Order

Restart / handoff では次の順で読む。

1. `CURRENT_TASK.md`
   - current blocker / next owner / latest accepted branch point
2. `docs/development/current/main/design/selfhost-parser-mirbuilder-migration-order-ssot.md`
   - final goal and migration order
3. `docs/development/current/main/design/selfhost-bootstrap-route-ssot.md`
   - current route authority and compatibility boundaries
4. `docs/development/current/main/design/selfhost-compiler-structure-ssot.md`
   - `.hako` / Rust ownership map and mainline structure
5. `docs/development/current/main/phases/archive/phase-29ch/README.md`
   - current authority lock / closeout-ready MIR-direct bootstrap unification slice
6. `docs/development/current/main/phases/archive/phase-29ci/README.md`
   - separate future-wave JSON v0 retirement pointer
7. `docs/development/current/main/phases/archive/phase-29cg/README.md`
   - solved reduced slice that must stay closed

## Policy (Steady State)

`Current blocker: none` の間は failure-driven 運用を維持する。
新規fixture追加や受理拡張は、freeze/reject・回帰・Decision変更が出た時だけ行い、
日常は軽量 gate で健康診断を回す。

Current blocker (2026-03-11):
- reduced `stage1-cli` authority itself remains green
- the `launcher-exe` widening slice is now green as well: `stage1` surrogate `BuildBox.emit_program_json_v0` materializes `HakoCli` defs/imports for `launcher.hako`, and the `stage1` surrogate `MirBuilderBox.emit_from_program_json_v0` injects `user_box_decls=[HakoCli, Main]`
- G1 full is now raw-exact green again on the same authority contract for both `Program(JSON v0)` and `MIR JSON v0`
- therefore there is no active reduced-case blocker on the authority route itself; next work is to choose the first true bootstrap reduction slice without changing the current authority contract

Bootstrap closure note (2026-03-17):
- `launcher-exe` remains non-authority for G1 identity, but it is now an accepted bootstrap-capable artifact for `tools/selfhost/mainline/build_stage1.sh`
- success on that lane is defined by emitted payload/file materialization on the bootstrap route
  - the reduced `stage1-cli` artifact is treated as runnable bootstrap output
  - accepted proof is `HAKORUNE_BOOTSTRAP_OUT=<tmp>` (or build output path) becoming non-empty with the expected payload shape on the stage0/bootstrap route
- compiled launcher helper defs still contain file-I/O helpers, so the native lowering keep remains a narrow llvm-py by-name fallback for `FileBox.{open,read,readBytes,write,writeBytes,close}` only
- the current proven alternating closure is:
  - `stage3 launcher -> stage4 stage1-cli -> stage5 launcher -> stage6 stage1-cli -> stage7 launcher`

Stage1 owner-reduction rule:

- Final proof is the queued **Final self-compile acceptance** in
  `stage2plus-entry-and-first-optimization-wave-task-pack-ssot.md`: pinned
  compiler closure -> non-delegating Stage1 compilation -> runnable Stage2.
  G1 output equality and reduced CLI liveness alone do not discharge it.

- stage1 bootstrap success alone is not sufficient
- stage1 should actively shrink Rust-side compiler residue toward:
  - OS / process / file / env boundaries
  - backend / ABI / alloc / GC / kernel substrate
  - explicit compat/bootstrap keep
- parser meaning / mirbuilder meaning / canonical MIR policy / route policy must not remain broad Rust owners merely because the bridge artifact is already runnable
- if a stage1 route still needs broad Rust compiler meaning, read it as temporary bootstrap debt rather than as stage2-mainline readiness

Stage0 size guard:

- stage0 may own generic MIR(JSON)->object/exe bootstrap, recovery, linking,
  diagnostics, and explicit runtime helper plumbing
- stage0 must not clone Stage1/selfhost parser, mirbuilder, normalizer, route,
  or canonical policy semantics
- source-execution unblock work should prefer MIR-owned facts, uniform ABI, and
  shared MIR function emission over new body-shape classifiers or C-side
  rediscovery of `.hako` compiler body meaning
- if a new Stage0/body classifier is unavoidable, the card must document why it
  is a temporary validator capsule and what condition lets it collapse into the
  uniform MIR function emitter
- detailed shape status/removal table:
  `docs/development/current/main/design/stage0-llvm-line-shape-inventory-ssot.md`

Verified seed and minimum bootstrap version (2026-12-08、ユーザーの決定。方針だけ。実際の印・ハッシュ・対応 target は最初の合格の時に manifest に記録する):

- selfhost の後、.hako のコンパイラをビルドするのは、1 つ前の検証済みの .hako コンパイラ(種)。Rust の frontend(parser・MirBuilder など)は、最新の .hako コンパイラのソースを追わない。
- 普段は種を使う(A)。種の正本は、コンパイラ自身の公開 MIR(JSON)。それを EXE にする backend・runtime・linker の版と手順を一緒に固定し、対応する OS 用の EXE を添える。
- 復旧と種の監査には、版を順にたどる(B)。最初の固定 Rust 版から、次のコンパイラのソースを読める節目の印だけをたどる。各印には、それをビルドできる直前の種を書く。
- Rust が最新の構文と意味を追い続ける形(C)は採らない。意味を 2 か所で保守しないため。
- 新しい構文・型・所有の規則は 2 段で解禁する。
  - v1: v0 が読める書き方で、新しい規則を読む力を足す。v0 で v1 を作り、正例・拒否例と自己ビルドを通して v1 を種に昇格する。
  - v2: ここで初めて、コンパイラ自身のソースが新しい規則を使う。必要な最小の種を v1 と書く。
  - 公開 MIR・runtime ABI が変わる時も、旧種を起動できる組と、新しい形を読める backend・runtime を先に用意してから出力を切り替える。
- 種の昇格の条件(自己ホスト成立の条件は `stage2plus-entry-and-first-optimization-wave-task-pack-ssot.md` の自己コンパイル成立条件を読む):
  - 生成した Stage2 自身で Stage3 を作り、Stage2 と Stage3 を作った公開 MIR がバイト一致する。許す差があるなら、意味の無い差だけを規則に書く。
  - 同じ固定コーパスを両世代に渡し、正例の出力・終了値、Fault、拒否例の診断が期待値と合う。
  - 空の作業場所で、ハッシュを照合した種から次の版を作り直せる。
  - 回帰の確かめ(昇格の条件ではない、2026-12-18): `tools/checks/manifests/seed_v2_manifest.toml` が、保存した v2 の種(`apps/tests/corpus/seed-v2/`)の版・長さ・SHA-256 と期待値を持ち、`tools/checks/seed_v2_check.sh` がそれを照合してから、既存の種の道(`--mir-json-file … --emit-exe`)で空の作業場所に EXE を作って比べる。Stage2/3 の一致と次の版の作り直しは、selfhost の後のまま。
- 置き場所: Git にはソース・作り直し方・小さな manifest(前の種、commit、entry、全 import と設定、MIR・runtime ABI の版、backend・LLVM・linker・runtime の版、target とビルド引数、成果物のハッシュ)・固定コーパスと期待値を置く。大きな MIR と OS ごとの EXE は、印の付いた GitHub Release に置く。
  - Rust の frontend を固める印には、Rust の toolchain の版(`rust-toolchain.toml`)と `Cargo.lock` も入れる。何年か後でも同じ Rust の版で作り直せるようにするため。依存 crate の取得が将来できなくなる心配があれば、その印の時に crate の控え(vendor)も Release に置く(2026-12-08 に、版の固定が無い事を見つけた)。
- 公開 MIR と C 用の物理 JSON(2026-12-09、ユーザーの決定):
  - 種の正本は、OS に依存しない、版を固定した公開 MIR(JSON)。manifest には通称でなく、実際の schema と transport の版を書く。
  - C 用の物理 JSON(`hako.published-lifecycle-physical-program.v2`)は、公開 MIR と選んだ target・runtime から作る backend の入力として残す。種にはしない(Linux x86-64 の配置に結びつくため)。
  - 目指す道: 保存した公開 MIR のバイト → 版に対応した reader で独立に検証 → backend の入力 → 物理化 → EXE。source からのコンパイルも、種の読み込みも、検証の後の同じ物理化を使う。
  - 2026-12-09 の時点で、公開 MIR の transport が運べる `Invoke` は、同じ module の static box method の i64 の結果だけ。文字列の操作も運べない。広げる単位は「実際の入力で使う操作と、その結果・所有・失敗」の組。順は、文字列の Add・Print・End → Stage1 が使う操作 → Array・Map・Box・入出力。
  - C の物理形式にすでにある操作を、同じ意味のまま公開 MIR に足す時は Claude が決め、名前を後で報告する。新しい意味の操作・ABI は、毎回ユーザーが決める。
  - Fault の枠(2026-12-15、ユーザーの決定): 失敗しうる操作が無い関数は、`fault.frame.enter` を持たない。その形の公開 MIR も種の正しい形として認め、transport の版は変えない。プロセス終了の検査に要る枠は、backend の物理化が入口で用意し、公開 MIR には書かない。順は、先に V4 が枠の無い root を受ける形にしてから、コンパイラの出力を切り替える(上の「新しい形を読める backend を先に」のとおり)。
- 種のバイトの書き方(2026-12-09、ユーザーの質問への Astra の答え。実測あり):
  - 正本は、読みやすい key を保った、空白の無い UTF-8 の JSON。BOM 無し、末尾に LF を 1 つ。field の順、可変 key の順、整数の十進表記、エスケープの綴りを固定し、文字列の Unicode 正規化はしない。1 つの writer から file とハッシュへ同じバイトを流す。
  - 種の ID は、圧縮前の正規のバイトの SHA-256。Stage2 と Stage3 は、それぞれが直接書いたバイトで比べる(後から整形して差を消さない)。
  - 配布は `.json.zst`(辞書無し、レベル 3、1 thread から始める)。配布物にも別の SHA-256 と長さを付ける。manifest には、schema・transport・正規表記の版、生と圧縮後の長さと SHA-256、圧縮器の版と option を書く。
  - 短い key や文字列の表は、今は採らない。試料の実測で、zstd の後の差はほぼ無いか、表を同梱すると逆に大きくなった。空白を省く事だけが効いた。
  - zstd の辞書(2026-12-09 に Claude が測った。束 13 の公開 MIR 207 本・生 4.58 MB、zstd 1.4.8): 1 本ずつ圧縮すると、辞書無しで合計 586 KB、64 KB の辞書を使うと 177 KB(辞書を足して 242 KB)。全部を 1 file にすると、レベル 3 で 156 KB、辞書ありで 152 KB、レベル 19 で 78 KB。種は 1 file なので辞書は使わない(辞書は種の一部になり、無くすと読めなくなる)。辞書は、小さな MIR を沢山置く物(module ごとの cache、corpus の期待値など)を作る時に考える。配布の圧縮のレベルは、本物の種で 3 と 19 を測って決める。
  - 単語を番号にする形(同じ 207 本を 1 file にし、key と文字列の値を出てくる順の番号にして、文字列の表 4,434 個を先頭に置いた): 生は 4.58 MB → 2.16 MB(半分)、zstd レベル 3 は 156 KB → 135 KB(−13%)、レベル 19 は 78 KB → 78 KB(差なし)。圧縮した配布物にはほぼ効かず、人が読めなくなるので採らない。本物の種で、JSON を読む時のメモリや時間が問題になった時に、もう一度考える。
- 名前の番号化(symbol)とコンパイラのメモリ(2026-12-09、ユーザーの案への Astra の答え):
  - 番号を付けるのは、名前を最初に持つ段。同じ綴りに同じ `Symbol` を返し、Resolve が選んだ宣言の ID を Lower に渡す。辞書付きの JSON を先に作る工程は要らない。綴りは表の都合で正規化しない。
  - 番号にするのは、関数・Box・method・field・型・引数・local の名前。宣言は宣言の表に 1 回だけ置き、以後は ID で渡す。文字列の定数は最初の対象外。source の位置は file ごとに path を 1 つ持ち、`FileId` と範囲で表す。型の hash-consing は、構造型の重なりが測って大きい時だけ。
  - Rust 側は、種の前は測るだけ。測って名前の複製がピークの主因なら、最初の狭い入口は通常経路の関数宣言カタログ(`src/mir/builder/callable_declaration_catalog/source_backed.rs`。key の owner/name を宣言行・索引・選択結果に複製している)。
  - .hako のコンパイラには、種の後に入れる。コンパイル 1 回を持つ Box が `Map<Text, Integer>`(綴り → 番号)と `Array<Text>`(番号 → 綴り)を持つ。出力の順は既存の正準の key で決め、writer で綴りに戻して、採番の順が出力に漏れないようにする。
  - 読みながら名前を番号にする reader と、辞書付きの JSON を読む reader は、読み終えた後の常駐量はほぼ同じ(推定)。辞書付きの得は読む途中の一時の割り当てと時間だけ。
  - バイナリの形は、最初の selfhost の後に、本物の種で大きさ・読む時間・ピーク RSS が問題になった時だけ考える。最初の候補は、使う型を絞った deterministic CBOR(RFC 8949 4.2 節)。その時も、意味の定義(schema)と独立の検証は 1 つにし、「正規 JSON → 型付きデータ → バイナリ → 型付きデータ → 正規 JSON」の元のバイトの一致を合格の条件にする。
  - selfhost の後の .hako の writer は、型で選ぶ出力(文字列 `"1"` と整数 `1`、文字列 `"true"` と Bool を区別)、U+0000〜001F と非 ASCII のエスケープ、i64 の両端の正確な表記、まとめ書きできる出力先が要る。今の `lang/src/shared/json/stringify.hako` は綴りから型を推測するので、種の writer には使えない。
- Rust の frontend と、最初の種に至る入力ソースは、最初の種が上の条件を通った時に印で固める。固めた後に保守するのは、公開 MIR を読む backend、OS・CPU 対応、linker、runtime・kernel ABI、復旧の手順。安全の欠陥や再生成を妨げる誤コンパイルは、差を限った保守版として別の印・ハッシュで出し、種とコーパスを再検証する。
- 今の作業(最初の Stage1 を作るための Rust 側の不足の追加)は、最初の Stage1 の固定ソースが実際に当たった不足だけを、短い通常プログラムに切り出して直す。最初の種の後でコンパイラが使いたいだけの機能は、.hako 側の v1→v2 の手順で足す。
- 種を全部失った時の復旧(B の手順): 固めた Rust の印から最初の種 v0 を作り、各節目の印のソースを 1 つ前の種でビルドして、最新まで順にたどる。各節目の印には、使う Rust のツールチェーン・LLVM の版と、ビルドに使う直前の種を manifest に書いておく。節目の印は、公開してよい commit を指す新しい印だけにする(古いローカルの印は公開しない)。印の公開は、その都度ユーザーが決める。
- 予定(2026-12-08、ユーザーの決定): 最初の種は Linux で合格させる。Mac・Windows は、使いたくなった時に、その OS で「公開 MIR → EXE」の道(backend・linker・runtime)を通し(クロスビルドも可)、通ったらその OS 用の EXE を Release に添える。.hako のコンパイラのソースは OS ごとに分けない。

SSOT:
- `docs/development/current/main/design/recipe-tree-and-parts-ssot.md`

## Current Active Contract Snapshot (2026-03-09)

- mainline selfhost route は `stage1` / semantic wrapper / no-fallback を正本とする
- `phase-29cf` が `VM fallback compat lane` と `bootstrap boundary reduction` を accepted monitor-only で独立管理する
- `phase-29cg` が `stage1-cli` 時の Stage2 default-bootstrap dependency reduction を docs-first で管理する
- `phase-29ch` は `phase-29cg` の solved reduced case を入力に、MIR-direct bootstrap unification を別 phase で扱う
- `phase-29ch` is now closeout-ready; separate JSON v0 retirement work is cut as `phase-29ci`
- `phase-29cg` の current contract は `raw NYASH_BIN replacement` ではなく `stage1-bridge helper contract を Stage2 build に持ち込む reduction` である
- `compat-fallback` は explicit compat keep であり、current caller authority は `phase29x_vm_route_non_strict_compat_boundary_vm.sh` / `phase29x_vm_route_observability_vm.sh` / `phase29x_vm_route_strict_dev_priority_vm.sh` に限定する
- 上の3本はさらに `route observability keep` / `strict-dev priority keep` / `non-strict compat boundary keep` に分けて扱い、generic monitor-only probe と混同しない
- de-rust done-sync の旧 VM route smoke は DZ-8b2 で退役。`route_env_probe.sh` は current diagnostics keep、plugin route-resolver test は plugin test keep として別 bucket で管理する
- binary-only `--hako-emit-mir-json` / `--hako-run` は ported contract として monitor-only 運用する
- G1 identity (`tools/selfhost_identity_check.sh --mode full`) は現行 bootstrap contract の正本として維持する
- reduced `stage1-cli` authority の current accepted truth は次で固定する:
  - authority / compat boundaries / route ids:
    - `docs/development/current/main/design/selfhost-bootstrap-route-ssot.md`
  - `.hako` / Rust ownership map:
    - `docs/development/current/main/design/selfhost-compiler-structure-ssot.md`
  - active phase truth:
    - `docs/development/current/main/phases/archive/phase-29ch/README.md`
  - detailed evidence / diagnostics probes:
    - `docs/development/current/main/phases/phase-29ch/29ch-20-route-evidence-and-probes.md`
  - legacy lane / binary-only / blocker capture supplement:
    - `docs/development/current/main/design/archive/selfhost-bootstrap-route-evidence-and-legacy-lanes.md`
- `tools/selfhost_identity_check.sh` は reduced case として artifact-kind=`stage1-cli` smoke lane で `NYASH_BIN=<stage1-cli>` bridge-first bootstrap を使う。raw direct `stage1-cli` replacement ではなく、helper-driven Stage1 bridge contract を Stage2 build に昇格した narrow reduction として扱う
- archived exact probe では `target/selfhost/hakorune.stage1_cli` の raw direct contract (`emit ...` / `--emit-mir-json`) は `97` を返す。`tools/archive/legacy-selfhost/engineering/phase29ch_raw_direct_stage1_cli_probe.sh` はその diagnostics-only evidence であり、live authority route ではない。`tools/selfhost/compat/run_stage1_cli.sh` は raw `emit program-json` / `emit mir-json` surface を env contract に変換する compatibility wrapper であり、新しい authority route ではない
- `tools/selfhost/mainline/build_stage1.sh` の `stage1-cli bridge-first` bootstrap path は current reduced source (`lang/src/runner/stage1_cli_env.hako`) を single-step source→MIR へ通し、`tools/ny_mir_builder.sh` には MIR(JSON) だけを渡す。reduced artifact 自体は runnable bootstrap output として扱い、payload proof は stage0 bootstrap route に置く
- `stage1_cli_env.hako::Stage1InputContractBox` isolates the shared env/source resolution contract so authority/compat boxes do not need to duplicate input shaping
- `stage1_cli_env.hako::Stage1SourceProgramAuthorityBox` now owns the exact source-only `emit-program` authority handoff: source text coercion and the checked `BuildBox.emit_program_json_v0(...)` call stay there, output validation stays in `Stage1ProgramResultValidationBox`, and `using` import ownership stays in the Stage1 Program(JSON v0) Rust authority (`imports` map) rather than a same-file prefix merge
- `stage1_cli_env.hako::Stage1ProgramJsonMirCallerBox` isolates the checked `MirBuilderBox.emit_from_program_json_v0(...)` handoff leaf; explicit Program(JSON) compat performs caller-local input guard/coercion before entering that leaf, and `Stage1ProgramAuthorityBox` is historical and no longer part of the current contract
- `MirBuilderBox` now treats root Program(JSON) and fragment lowering as separate contracts: non-empty `defs` marks a full-program input, defs lowering stays on the func-def gate, and registry/fallback lowers only inspect extracted `Program.body`
- materialized Program(JSON) validation is isolated in `stage1_cli_env.hako::Stage1ProgramResultValidationBox`, keeping emit-program on the same thin-dispatch pattern
- source-only authority case では `stage1_cli_env.hako::Stage1SourceMirAuthorityBox` が `MirBuilderBox.emit_from_source_v0(...)` を担当し、explicit supplied Program(JSON) text-only input がある時だけ `Stage1EmitMirDispatchBox.run_emit_mir_program_json_compat_mode/1` が guard 後に `Stage1ProgramJsonMirCallerBox` handoff leaf を再利用する
- `stage1_cli_env.hako::Stage1ProgramJsonTextGuardBox` keeps the shared Program(JSON) text predicate/coercion in front of both Program(JSON) paths; missing-input null returns stay caller-local so Stage0 does not need a shared `String|Void` guard body
- materialized MIR(JSON) validation / debug surface is isolated in `stage1_cli_env.hako::Stage1MirResultValidationBox`, keeping `Main` as a thin dispatcher
- that explicit compatibility gate/call is now quarantined in `Stage1ProgramJsonCompatBox` inside `lang/src/runner/stage1_cli_env.hako`
- `nyash.plugin.invoke_by_name_i64` is kept as a compat-only plugin dispatch export for module-string bootstrap evidence; it is not the authority route
- explicit compatibility input shape は exact-only `emit-mir-program` mode でのみ許可し、live text transport は `STAGE1_SOURCE_TEXT` を再利用する
- current caller inventory for that explicit compat helper is probe/helper-owned only; it is outside reduced authority evidence
- plain `emit-mir` は mixed-in `STAGE1_PROGRAM_JSON_TEXT` を fail-fast する
- legacy alias forms for that explicit mode are not part of the active contract
- raw `stage1-cli` artifact の helper execution lane はまだ `rc=97` のため、explicit Program(JSON) compat dispatch は Stage1-side keep のままにする
- `phase-29ch` compare policy is split on purpose: authority and route identity stay exact, but G1 MIR comparison may start with a narrow semantic canonical compare while raw MIR exact diff remains tightening evidence
- exact env-mainline route ids and their fail-fast hints are centralized in `tools/selfhost/lib/identity_routes.sh`
- G1 full-mode route guard も current authority に同期しており、`tools/selfhost_identity_check.sh --mode full` は `program-json=stage1-env-program` と `mir-json=stage1-env-mir-source` の exact route 以外では pass しない
- supplied Program(JSON) compat text transport の shell-side SSOT は `tools/selfhost/lib/stage1_contract.sh` -> `tools/selfhost/compat/run_stage1_cli.sh` -> `tools/selfhost/lib/identity_routes.sh` で固定し、live transport は `STAGE1_SOURCE_TEXT` を再利用する
- exact-only compat helper / mode / sentinel entry (`stage1_contract_exec_program_json_compat()` / `emit-mir-program` / `__stage1_program_json__`) も `tools/selfhost/lib/stage1_contract.sh` を単一正本にする
- `STAGE1_PROGRAM_JSON_TEXT` is outside the live shell contract and exists only for fail-fast / diagnostics probes
- retired path transport is not part of the live shell contract anymore; live shell compat is exact-helper only
- `tools/selfhost/mainline/build_stage1.sh --artifact-kind stage1-cli` の post-build capability probe は stage0 bootstrap route の payload proof と reduced artifact の runnable liveness を分けて読む
- post-build capability probe は `stage0 bootstrap proof + reduced artifact runnable liveness` のみを保証し、reduced artifact 自身の exact `stage1-env-program` / `stage1-env-mir-source` shell contract green までは保証しない
- reduced artifact 自身の exact emit contract は `tools/selfhost/compat/run_stage1_cli.sh --bin <stage1-cli> emit {program-json|mir-json} <entry>` と `tools/smokes/v2/profiles/integration/selfhost/phase29ci_stage1_cli_exact_emit_contract_vm.sh` で別に監視する
- `tools/selfhost/mainline/build_stage1.sh` の stage1-cli bridge-first bootstrap 本体は direct helper route で MIR(JSON) を materialize するが、出力 artifact 自体は runnable bootstrap output として扱う

## Stage1 MIR Route Vocabulary (2026-04-30)

`--hako-emit-mir-json` は Program(JSON) compat public alias ではなく、current Stage-1 source -> MIR authority route へ入る launcher CLI entry と読む。

| Surface | Route class | Status | Delete posture |
| --- | --- | --- | --- |
| `stage1-env-mir-source` | current authority route id | source -> MIR(JSON) env route | keep |
| `--hako-emit-mir-json <out> <src>` | launcher CLI entry | enters `stage1-env-mir-source` | keep; help/docs must name the route id |
| `--emit-mir-json <out> <src>` | Rust direct emit | direct MIR emit/debug route | keep; not selfhost authority evidence |
| raw `stage1-cli emit mir-json` / binary-only direct | monitor-only legacy | ported contract evidence | retire only after evidence lanes close |
| `stage1-env-mir-program` | explicit Program(JSON) compat route | exact probe/helper only | keep quarantined; not authority |
| `--emit-program-json-v0` | raw Program(JSON v0) compat emit | public compat/deprecated | keep until smoke/tool caller inventory reaches zero; current shell syntax is owned by `tools/lib/program_json_v0_compat.sh` |
| `--program-json-to-mir` | raw Program(JSON v0) -> MIR convert | retired public compat surface | removed in P16; use `env.mirbuilder.emit` / helper bridge |
| `--hako-emit-program-json` | hako-prefixed Program(JSON) alias | retired duplicate public compat alias | removed in P6; do not reintroduce |

Deletion rule:
- remove duplicate public aliases before raw compat flags
- keep `--hako-emit-mir-json` out of Program(JSON) retirement buckets
- raw Program(JSON)->MIR CLI conversion is retired; do not reintroduce it for
  shell helper convenience
- hard-delete of `src/stage1/program_json_v0*` or `src/runner/stage1_bridge/program_json*` requires a fresh zero-caller inventory

## Non-goals

- 大規模な仕様拡張
- AST rewrite による短絡的な通過
- fallback での隠れた成功

## Route IDs (SSOT)

selfhost の入口は複数あっても、契約はこの表を SSOT として固定する。
（入口を減らす前に、まず route ごとの責務と入出力を固定して drift を防ぐ）

| Route ID | Purpose | Entry | Input | Output | Acceptance |
| --- | --- | --- | --- | --- | --- |
| `SH-GATE-STAGEB` | explicit proof/debug gate の Stage-B コンパイル | `tools/selfhost/proof/run_stageb_compiler_vm.sh --source-file <fixture>` | fixture source (`HAKO_SRC`) | Program(JSON v0) line on stdout | `tools/selfhost/run.sh --gate --planner-required 1` |
| `SH-RUNTIME-SELFHOST` | ランナー経由 selfhost pipeline（opt-in） | `tools/selfhost/run.sh --runtime --runtime-route <compat|mainline>` | `.ny/.nyash` source file | Program(JSON v0) -> MIR/VM execution | runtime execution + fast gate |
| `SH-DIRECT-MIR-RUN` | selfhost_build normal run route | `tools/selfhost/selfhost_build.sh --in <src.hako> --run` | Hako source | closed EXE exit code | quick selfhost return/binop smokes |
| `SH-JSONRUN` | JSON payload 実行 | `<nyash> --json-file <json>` | Program(JSON v0) or MIR(JSON) | VM exit code / stdout | gate stage2-mainline run step |

運用ルール:
- route は stderr に安定タグで観測する（stdout は比較対象を汚さない）。
- route 追加/変更時は parity smoke も同コミットで更新する。
- `--runtime-mode exe|stage-a-compat` と `stage-a` は compatibility alias として残すが、current SSOT は `--runtime-route mainline|compat` を使う。

Unified entry (ops):
- 日常運用の入口は `tools/selfhost/run.sh` を優先する（`--steady-state|--gate|--runtime|--direct`）。
- `--steady-state --quiet` を日常既定とし、詳細ログは `/tmp/phase29bq_selfhost_steady_state_*` で確認する。
- `run.sh` は薄い dispatcher とし、各 route の本体ロジックは既存スクリプト/ランナー側に残す。
- route smoke でも `run.sh` を wrapper 入口として使い、運用入口と検証入口を一致させる。

Emit route wrappers（Program→MIR）:
- SSOT entry:
  - `tools/smokes/v2/lib/emit_mir_route.sh --route {direct|hako-mainline|hako-helper} --out <mir.json> --input <src.hako>`
- legacy thin wrappers（互換用途）:
  - `tools/hakorune_emit_mir_mainline.sh <input.hako> <out.json>`
  - `tools/hakorune_emit_mir_compat.sh <input.hako> <out.json>`
- these wrappers are top-level thin route-preset compatibility wrappers, not family-home rehome targets
- helper 実装:
  - `tools/hakorune_emit_mir.sh`
- `HAKO_EMIT_MIR_MAINLINE_ONLY=1` のとき、Stage-B 失敗/invalid payload で direct fallback せず fail-fast する。
- selfhost-first promotion requires canonical MIR root shape; collapsed keeps such as `functions_0` and boxed textual residues are rejected before helper wrappers may report success.
- current closeout truth:
  - `stage1_cli_env` helper/default route now stays on selfhost-first and the strict stage1 probe is green
  - `MirSchemaBox.module(...)` now keeps only canonical `functions[]`, so generic stringify paths cannot leak `functions_0`
  - explicit `HAKO_MIR_BUILDER_FUNCS=1` now lowers helper defs as a flat canonical `functions[]` splice

route contract note（fixed）:
- helper 撤退は route/wrapper の集約を意味し、JSON v0 bridge contract の削除は含まない。
- Program(JSON v0) を生成して Canonical MIR に橋渡しする契約は本SSOTで維持する。
- VM はその canonical MIR/Program(JSON v0) keep を読む reference/debug consumer であり、daily mainline の必須経路ではない。
- したがって `hako-helper` は縮退対象でも、`json_v0` は保持対象である。
- ここでいう `Program(JSON v0)` retire は「current authority から外す / compat/bootstrap keep へ押し込む」を先に意味し、repo-wide caller inventory が 0 になる前の hard delete は含まない。

## Concurrency / Async Policy (SSOT)

selfhost 復帰の議論で混線しやすい点を、ここで固定する。

1) selfhost compiler の目的は「同じ JSON を吐く」ことであり、**compiler 自身の並列化は不要**（単一スレッドでよい）。

2) `nowait` / `await` は **既存の言語構文**であり、selfhost の都合で “消す/無視する” はしない。
   - 「並行性不要」≠「構文削除してOK」。
   - ただし selfhost compiler（`lang/src/compiler/**`）が現時点で依存していないなら、Phase-0/1 の範囲で “使わない” のは許可（依存はしない）。

3) `nowait` / `await` の **意味論と VM+LLVM の整合**は selfhost の外側で pin する（pre-selfhost stabilization）。
   - SSOT: `docs/development/current/main/design/concurrency-async-pre-selfhost-ssot.md`

4) `.hako mirbuilder` 移植の Phase-0 で async 構文に遭遇した場合は、回避せず **原因側で fail-fast** する（silent fallback 禁止）。
   - 先頭タグは Phase-0 契約に従い `[freeze:contract][hako_mirbuilder] ...` を用いる。

## Route Overview (SSOT)

1) **Parser parity (Rust ↔ .hako)**
   - AST の形と意味論を一致させる
   - span/error の契約を崩さない

2) **Resolver/using/macro contract**
   - using 解決・静的 box の defs 生成を安定させる
   - Stage-B の入口で欠けた defs は fail-fast
   - **Phase 29bq+**: `module_roots` を SSOT にして、Stage‑B に `HAKO_STAGEB_MODULE_ROOTS_LIST` を渡す
     - `hako.toml` の `[module_roots]` で最長 prefix 解決
     - `[modules]` は exact override（完全一致優先）
     - 0件/多重は `[freeze:contract][module_roots]` で fail-fast
     - 形式（SSOT）: `prefix=path` を `|||` で連結（末尾 `|||` なし）
     - SSOT: `docs/reference/language/using.md` → `module_roots` セクション
     - Drift check:
       - `rg -n "HAKO_STAGEB_MODULE_ROOTS_LIST" src/runner/stage1_bridge`

3) **.hako MirBuilder + JoinIR generation**
   - Facts → Recipe → CorePlan の契約を維持
   - planner_required の入口を維持する

4) **JSON v0 bridge contract**
   - Program.defs を必ず出力する
   - static_methods の解決を橋渡しで保証する
   - Stage‑3 exceptions（try/throw/catch/cleanup）は Bridge の Result‑mode lowering に pin する
     - gate/selfhost では `NYASH_TRY_RESULT_MODE=1` を固定する（legacy MIR Throw/Catch 経路は使わない）
     - Rust VM `Catch`/`Throw` 命令の実行実装は post-selfhost deferred。現行 lane は throw-free surface + JSON v0 Result-mode canary で契約監視する。
     - SSOT: `docs/guides/exceptions-stage3.md` / `docs/reference/architecture/parser_mvp_stage3.md`
   - `imports` は **Program.body で参照された alias のみ** compile/merge する（未参照は読み込まない）
     - 依存 compile は **強制で strict + planner_required** で実行する（環境揺れ防止）

5) **Runner/VM execution**
   - JSON v0 を Rust VM で実行し、期待出力を満たす
   - JoinIR VM bridge は退役済み。通常VMが唯一のMIR実行ownerであり、
     `NYASH_JOINIR_EXPERIMENT` はVM実行を切り替えない。旧LowerOnly
     observation routeも退役済みで、Stage1/StageB lowererは直接証拠として残す。

## Bootstrap Stages (SSOT)

最短で後戻りを減らすための段階固定（compiler-first の自己ホスト）。

- **Stage0**: Rust コンパイラ（既存の hakorune）で `.hako` compiler をビルド
- **Stage1**: Stage0 で生成された `.hako` compiler。proof / handoff artifact として扱う
- **Stage2**: Stage1 で同一ソースを再ビルドした `.hako` compiler。最初の `0rust` mainline artifact として扱う
- **Stage3 (optional)**: known-good full seed からの payload same-result 確認（`tools/selfhost/stage3_same_result_check.sh --build-seed`）

Reading note:
- this section defines proof-stage vocabulary, not script families
- current stage1 build artifact kinds remain `launcher-exe` / `stage1-cli`
- `stage2-mainline` is the daily mainline/distribution reading; `stage2+` stays the target umbrella/distribution reading, not a current artifact-kind or wrapper family

Directory note:
- `Stage1` / `Stage2` here are artifact/proof stages, not Rust directory owners.
- Keep Rust physical layout split by responsibility:
  - `src/stage1/**` for the narrow Rust bootstrap authority boundary
  - `src/runner/stage1_bridge/**` for the future-retire bridge lane
- Do not create a mirrored `src/stage2/` tree just to reflect artifact names.

**Acceptance (SSOT)**:
- Stage1 と Stage2 の出力が一致すること（Program JSON v0 / MIR JSON v0 の比較で固定）
- Stage2-mainline が daily selfhost mainline として読めること。Stage0 Rust bootstrap は acceptance failure ではなく keep lane として扱う
- 差分が出たらその stage で停止（自動で次へ進まない）

**Gate (G1)**:
- `tools/selfhost_identity_check.sh --mode full` — G1 done criteria（compiler_stageb.hako）
- `tools/selfhost_identity_check.sh --mode smoke` — 動作確認用（hello_simple_llvm.hako）
- `tools/selfhost/stage3_same_result_check.sh --build-seed` — Stage3 same-result sanity check（build lane は full `stage1_cli_env.hako` payload seed を materialize してから Program/MIR payload snapshots の再エミット compare + `.artifact_kind` compare / `--skip-build` は explicit prebuilt pair compare）
- 入力 SSOT (full): `lang/src/compiler/entry/compiler_stageb.hako`
- 入力 SSOT (smoke): `apps/tests/hello_simple_llvm.hako`
- PASS = 両方一致、FAIL = どちらか不一致
- Binary contract (重要):
  - full mode は **Stage1 CLI emit capability** を持つ binary を前提とする
  - `launcher-exe`（`tools/selfhost/mainline/build_stage1.sh` default artifact）は run 用であり、G1 emit identity の前提を満たさない
  - artifact kind は `tools/selfhost/mainline/build_stage1.sh --artifact-kind ...` と `<out>.artifact_kind` で明示する
- Build options:
  - デフォルト: Stage1/Stage2 をビルド（~35GB+ RAM 必要）
  - `--skip-build`: prebuilt binaries を使用（比較のみ、メモリ制約環境向け）
  - `--bin-stage1 <path>`, `--bin-stage2 <path>`: prebuilt binary のパス指定
- Note: ビルドが OOM する場合は `--skip-build` + 外部マシンでビルドした binaries を使用
- Latest evidence (2026-03-23):
- `tools/selfhost_identity_check.sh --mode smoke` PASS
- `tools/selfhost_identity_check.sh --mode full --skip-build --bin-stage1 target/selfhost/hakorune.stage1_cli --bin-stage2 target/selfhost/hakorune.stage1_cli.stage2` PASS (`Program JSON v0` raw match; `MIR JSON v0` raw match)
- `tools/selfhost/stage3_same_result_check.sh --build-seed` PASS (payload snapshot same-result sanity check)
- `tools/selfhost/stage3_same_result_check.sh --skip-build --stage2-bin target/selfhost/hakorune.stage1_cli.stage2 --stage3-bin <explicit-prebuilt-pair>` PASS (explicit pair compare)

Detailed evidence / monitor-only lane packs:
- `docs/development/current/main/design/archive/selfhost-bootstrap-route-evidence-and-legacy-lanes.md`

## Boundary shrink order (SSOT)

移植順の最短ルート（後戻り防止）:

1) **Stage1/Stage2 同一性テストを先に固定**
2) **module_roots / using 解決を `.hako` 側へ移す**
3) **AST JSON v0 を境界として固定し、parser は最後に回す**

single-developer の運用順は次を参照する:
- `docs/development/current/main/design/selfhost-parser-mirbuilder-migration-order-ssot.md`

## Subset expansion order (SSOT)

fixture の拡張は “境界条件を1つだけ” で増やす（混ぜない）。

1) 線形（stmt-only）
2) If（joinなし → joinあり）
3) Loop（break/continueなし → continueのみ → breakあり）
4) nested loop + if（segmenter で割る前提）

## Entry Points (code)

- Stage-B entry: `lang/src/compiler/entry/compiler_stageb.hako`
- Func scanner: `lang/src/compiler/entry/func_scanner.hako`
- JSON v0 bridge: `src/runner/json_v0_bridge/ast.rs`, `src/runner/json_v0_bridge/lowering.rs`
- Selfhost gate: `tools/selfhost/run.sh --gate --planner-required 1`

## Acceptance / Gates

- Fast gate: `./tools/smokes/v2/profiles/integration/joinir/phase29bq_fast_gate_vm.sh`
- Selfhost canary (opt-in):
  `./tools/selfhost/run.sh --gate --planner-required 1 --timeout-secs 120`
  - 実行時は `HAKO_JOINIR_STRICT=1` / `HAKO_JOINIR_PLANNER_REQUIRED=1` を **Stage‑B と --json-file の両方で同じ条件に固定**
  - PASS判定は `HAKO_JOINIR_DEBUG=0` を推奨（stdout 比較の揺れを避ける）
  - 並列実行は `SMOKES_SELFHOST_JOBS`（または `run.sh --gate --jobs <n>`）で制御し、既定は `4`（必要時は `1` で直列）
  - latest evidence (2026-02-08): `RUN_TIMEOUT_SECS=120 SMOKES_ENABLE_SELFHOST=1 HAKO_JOINIR_PLANNER_REQUIRED=1 bash tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_planner_required_dev_gate_vm.sh` PASS（`187/187`, `total_secs=798`, `avg_case_secs=4.27`）
- Route parity smoke (Stage-B entry drift check):
  `bash ./tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_stageb_route_parity_smoke_vm.sh`
  - `SH-GATE-STAGEB`（wrapper）と direct route の Program(JSON v0) が一致することを確認する
- Runtime route smoke (route-tag contract check):
  `bash ./tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_runtime_route_smoke_vm.sh`
  - `SH-RUNTIME-SELFHOST` の route tag（`pipeline-entry` + `stage-a` / `exe`）が stderr に出ることを固定する
  - stage-a は explicit compat fallback の成功路として扱い、route tags と rc=0 を固定する
  - EXE route 確認時は `bash ./tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_runtime_route_smoke_vm.sh <fixture> exe`
- Runtime route reject smoke (strict+planner_required contract check):
  `bash ./tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_runtime_route_program_reject_smoke_vm.sh`
  - stage-a が Program(JSON v0) を受けた場合、`[contract][runtime-route][expected=mir-json]` + `rc=1` で fail-fast することを固定する
- Runtime mode parity smoke (stage-a/exe semantic parity):
  `bash ./tools/smokes/v2/profiles/integration/selfhost/phase29bq_selfhost_runtime_mode_parity_smoke_vm.sh`
  - 同一 `.ny` 入力で `stage-a` と `exe` の semantic result が一致することを固定する
- 追加受理形は必ず fixture + fast gate で固定する

## Resume conditions (minimal)

selfhost の “復帰作業” を再開する条件:

- Loop acceptance-by-composability（RecipeBlock contract）へ十分寄っている（Loop RecipeBlockization v0）:
  - SSOT: `docs/development/current/main/design/recipe-tree-and-parts-ssot.md`
- RecipeVerifier (dev/strict) が有効で、契約違反が `[freeze:contract][recipe]` で止まる
- `.hako mirbuilder` migration の pin smokes が green（Phase-0 以降の導線が固定されている）
  - SSOT: `docs/development/current/main/design/hako-mirbuilder-migration-phase0-entry-contract-ssot.md`
- selfhost language v1 freeze が固定され、selfhost compiler の surface が v1 に揃っている
  - SSOT: `docs/development/current/main/design/selfhost-language-v1-freeze-ssot.md`
- fast gate が継続して green（退行なし）

## Invariants (Fail-Fast)

- AST rewrite 禁止（CondCanon/UpdateCanon などの analysis-only view を使う）
- fallback 禁止（[freeze:contract] で明示的に落とす）
- Facts は Recipe を返し、Lower は Recipe のみを見る

## Return-to-selfhost checklist (minimal)

- Stage-B が Program.defs を含む JSON v0 を出力できる
- planner_required のタグが欠落しない
- JSON v0 bridge が static box 呼び出しを解決できる
- fast gate と selfhost canary の両方が green

## After Selfhost (later work)

- hako_check の作り直し(2026-12-08、ユーザーの決定)。
  - 古い .hako lint は VM に依存し、古い `method ` の書き方を前提にしていたため退役した。
  - 規則 HC011〜HC032 の意味と例は [Hako check rules](../../../../tools/hako-check-rules.md) に記録した。
  - selfhost の後に、本物の .hako の parser の AST を読む、閉じた EXE の道具として .hako で作り直す。
  - .hako のソースを見る新しい道具は .hako で書き、Python の道具は増やさない。
