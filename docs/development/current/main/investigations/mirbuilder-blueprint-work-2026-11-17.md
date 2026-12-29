Status: Active
Date: 2026-11-17
Scope: 設計図に合わせて MirBuilder を整理する作業の、今の順・回ごとの数・文書の整理の記録。
Related:
- `docs/development/current/main/design/mirbuilder-blueprint.md`(設計図。設計はここ)
- `docs/development/current/main/investigations/mirbuilder-cleanup-2026-11-15.md`(お掃除 1〜9 の記録)
- `docs/development/adr/adr-003-counted-box-default.md`

# MirBuilder: 設計図からの作業(2026-11-17〜)

設計は、設計図に書く。ここには、順と、回ごとの数と、起きた事だけを書く。

## なぜ、進め方を変えたか

- MirBuilder は、今の code の中で少しずつ入れ替える形で、約 8 か月、作り直しを続けてきた。きれいにならなかった。
- お掃除 7〜9(2026-11-16〜17)で、値の出所の読み方を正しい向きへ直した。3 回とも、差 0 で入った。しかし本体は +1,292 行になった。**周りの層が同じままなので、部品を 1 つ直すたびに、その層へ合わせる中継が増えた。**
- 原因は 4 つ重なっていた:
  1. 設計の文書に、式・呼び出し・値の層の説明が無かった(設計の文書 876 本の中に 0 件)。図に無い所を、作る側が、その場で決めた。
  2. 作る AI は、前の回を覚えていない。決め方が、回ごとに違った。
  3. 文書が多く、ほとんどが `Status: SSOT` と名乗っていた(851 本のうち 480 本)。前の決め方を、確かめられなかった。
  4. 1 回の作業が「この形を 1 つ通す」だった。専用の部品を足すのが、いつも一番安全で早かった。
- 問題そのものは、難しくない。source の木を、再帰で下ろすだけである。形を先に見分けて、形ごとに道を作った事が、大きさの原因である(設計図 21 節)。

## 順(設計図 14 節)

**2026-11-17 に、進め方を変えた(メンテナ決定)。** 別の入口の新しい builder(`src/mir/blueprint_builder/`)は、撤去した。今ある MirBuilder を、責務ごとにまとめて、古い処理を消す(設計図 14 節)。

いきさつ:

- メンテナが望んでいたのは、最初から、「今ある code を責務に分けて、消しながら、小さく綺麗にする」だった。
- 監査の AI が、相談の答えにあった「別の入口で縦に作って比べる」を、設計図の決定の 1 行として通した。「今ある物を直す」と「新しく書く」を、選べる形で並べて、聞かなかった。
- 新しい builder は、数と Bool の範囲で、約 2,600 行で EXE まで通った(下の表と監査)。しかし builder が 2 つ並び、古い code は 1 行も減らなかった。Box の所有を入れる回では、作りながら、決まっていない事(持ち分の +1 の MIR の操作、field の上書き、`birth` の途中の Fault の片付けの順、Box を返す時の出所)が 4 つ出て、行数が約 2 倍になった所で、止めた。
- selfhost の source(`lang/src`、1,192 file)を数えたら、仮引数の 95%、戻り値の 87%、`local` の 99.5% に、型の注釈が無かった。新しい builder は型の注釈を必須にしていたので、通るのは 1 file だった。設計図を書く時に、これを数えていなかった。

撤去して、残した物:

- code は、統合を取り消した(git の履歴にある)。共有の C backend への変更も、一緒に戻した。
- 分かった事: 数と Bool の範囲は、形ごとの道を作らずに、1 つの再帰と 1 つの作業場で書けた。式・呼び出し・loop の入口は各 1 つ、形を 1 つ足す費用は 3 file・3 関数だった。これは、今の MirBuilder を寄せて行く先の形の、根拠になる。
- `birth` の途中の Fault の片付けの順(式の一時値 → `birth` の中の `local` → 初期化の済んだ field を宣言の逆順 → 呼んだ側が外側を回収)は、メンテナが承認した。reference への反映は、所有の回でやる。

## 今の散らばり（測る回1b、2026-11-17）

compilerの動くcodeは変更していない。coverage CLIは前回の同じbinaryを再利用し、A全5386入力で保持した通常CLIのMIR・拒否と一致（timeout0）。A5386/B1192とも全件profileあり・途中trace0。testも完走し、8375 PASS・155 FAIL・52 ignored、FAIL名は既存155本と一致した。

| 対象 | 計測artifactの本体行 | Aが通る | Bのみ | testのみ | いずれも通らない |
|---|---:|---:|---:|---:|---:|
| src/mir 全体 | 402826 | 247208 | 2543 | 90935 | 62140 |
| builder | 120539 | 62773 | 966 | 29267 | 27533 |
| semantic_package | 113487 | 94104 | 753 | 7713 | 10917 |
| compiler | 34917 | 13333 | 0 | 17006 | 4578 |
| そのほか | 133883 | 76998 | 824 | 36949 | 19112 |

行の母集団は、CLIと完走したtest artifactの実行可能source行の和集合から明示cfg(test)行を除いたもの。物理本体603802行（コメント等込み）と単位を分ける。uninstrumented行を実測0に含めない。構文分類に限界のある8fileと、generated関数の定義LOCは未確定のまま。これは未使用・削除可能性の判定ではない。

| 測定 | 実測できた範囲 | 未測定・限界 |
|---|---|---|
| M-1 | A5386/B1192全件。CLI収録の名前付き関数7631が両集合で未通過。watchlist138定義中53が両集合通過0 | generated descriptorを名前付き関数へ推測でまとめない。default CLI未収録はsourceの実測0と分ける |
| 入力結果 | A: 所定dump/EXE生成段の成功2473・拒否2797・parser拒否116。B: dump成功222・拒否901・parser拒否69。timeout0 | EXE実行は測定範囲外。source固定literal catalogue1805名中未出現1762、未解決template131件のため全source拒否名の未出現総数は未測定 |
| M-2 compiler警告（前回取得） | 定義識別子へ照合3230項目、通常警告に無い項目13 | 未照合348span、LOC不明27。直接caller数0とは違う |
| M-3 | 全lib test coverage取得。A/B未通過の名前付き関数のうち5983をtestが通過。test通過・CLI未収録の名前付き関数104は別集計 | 未対応generated symbolのcross-artifact同一性は未確定。test-onlyを削除候補とは判定しない |
| M-4 HIR（前回取得・下限） | 解決済み参照260967本からnamespace63286本を分離し項目参照197681本。輪1、最大252群 | 未照合336830参照（外部crate等含む）。typed method等未取得。新しいHIR/THIR dumpなし |

式9/call12/loop12/if6の旧一覧はwrapperと定義の束を含んでいた。実在定義のwatchlist138個（expression22/call78/loop22/if16）のA/B入力本数を記録し、全138定義を定義位置で照合した。独立lowererの数ではない。

地図は`src/mir/README.md`の上位60群。全群・全関数・入力結果・未出現固定literalは`tools/mir_map/out/`（ignored）へ出す。入口は`python3 tools/mir_map/run.py --help`。取得済み記録の再生成は`python3 tools/mir_map/run.py --work <work> --reuse <reuse> --stage render --write-docs`。資源見張りは入力/LLVM/Cargo/testの起動前から有効、停止0回・最大子孫RSS16529964KiB。前回のTHIR OOM記録は残し、この回の監視で防いだとは主張しない。

## タスクの一覧(上から順。1 つ終わるたびに、消した行数を書く)

決まり(設計図 14 節、`RULES.md` 8 節): 機能を保つ。足さない。まとめた古い処理と、その test は、同じ回で消す。合計が減らない回は、統合しない。

### 最初に: 測って、地図を作る(メンテナ指示 2026-11-17「推測で開発しない。MirBuilder が、どうなっているかを、完全に分かる状態にする」)

上の「今の散らばり」は測る回1bの実測値。未測定と下限はそのまま区別し、段0/段1の内容はこの回では変えない。

| # | 測る物 | 測り方 | 出る物 |
|---|---|---|---|
| M-1 | 実際に通るcode | coverage CLIでA5386/B1192の全件を入力別記録 | **済み**。247208 A行・2543 Bのみ行。watchlist138中53定義が両集合通過0。全source拒否名の総数は未測定 |
| M-2 | compilerのdead/unused警告 | sourceを変えずforce-warn取得 | **警告取得済み・照合部分完了**。3230項目／未照合348span、LOC不明27。直接caller数0の一覧ではない |
| M-3 | testだけが通るcode | 監視下jobs2でbuild、thread1で全lib test | **済み**。testのみ90935行、155 FAIL名一致。generated symbolの同一性未確定は別欄 |
| M-4 | 群の依存 | compiler HIRのres/PerNSをstream解析 | **HIR部分取得**。項目参照197681、輪1・最大252群。THIR失敗、typed method等は未測定、全M-4完了ではない |

- 地図は、script で作り直せる形にする。回が 1 つ終わるたびに作り直して、数の変化を記録する。
- `src/mir/README.md` を、「directory → 責務 → 通る入力の本数」の表だけにする(D-2 と一緒)。
- 「通らない」「test だけ」と測れた物から、消す。読んだ判断だけで、消さない。
- お掃除 10 で分かった事: **静的に使い手が 0 の本体は、ほとんど無い(関数 14 個)。** 全部が、どこかにつながっている。だから、消せる物を見つけるには、M-1(実際に通るか)と M-4(依存の輪)が要る。

### 段 0: 消すだけ(動く code を変えない)

| # | 消す物 | 見込み | 状態 |
|---|---|---:|---|
| 0-1 | ずっと赤い test のうち、もう無い道の形だけを見ている 122 本。その test だけが使っていた code。使い手が 0 の code **−3,134 行**(整形後。本体 −1,102、test −2,032。足した行は 5) | 済み(2026-11-17)。122 本のうち、消せたのは 50 本。72 本は、所有・Fault・借りの検査を含むと判断して残した。使い手が 0 の本体は、関数 14 個だけだった |
| 0-2 | 本体から呼ばれない入口と、その先: `compile_resolved` と 3 つの cutover、`raw_*` の 17 module、`control_flow/plan/parts` の raw 系、`normal_module_transaction` の test だけの入口 | 約 1.1 万行 + その test | 0-1 の報告と突き合わせてから |
| 0-3 | test だけの module と、内部の型だけを見ている test(`compiler` に 67 module・約 1.7 万行、`builder` に約 3.6 万行)。**緑の test を消すので、先に、同じ動きが固定の入力(`.hako` と期待の出力)で守られている事を確かめる** | 数万行 | 0-2 の後 |

### 段 1: まとめて、消す(1 つの置き換えを、設計・置き換え・監査の 3 回で閉じる)

危なくない順。上の物が閉じてから、次へ進む。

| # | まとめる責務 | 今 → 目標 | 消える見込み | 危なさ |
|---|---|---|---:|---|
| 1-1 | 呼び出しを書く所の重複(同じ名前の包みが 3 層、同じ関数の定義が 4〜5 か所) | 1 か所 | 数千行 | 低い |
| 1-2 | 意味の包みの中で、外から使われる所が少ない群: `map_*`、`borrowed_compare`/`mul`、`loop_static`、`borrowed_object`/`instance`/`guarded`/`nullable`、`borrowed_static` | 共通の規則 1 つ | 約 3 万行 | 低い〜中 |
| 1-3 | `if` | 入口 6 → 1、PHI の書き手 4 → 1 | 未測定 | 中 |
| 1-4 | 式 | 入口 9 → 1(`raw_expression_dispatch` を持ち主にする) | 未測定 | 中 |
| 1-5 | 呼び出し | 入口 12 → 1(receiver は役割) | 約 2 万行のうち | 中 |
| 1-6 | Script の root の道(callable の道と同じ仕事) | 1 本 | 約 2 万行のうち | 中〜高 |
| 1-7 | module と root の取引・receipt(normal と raw の 2 本の鎖) | 1 本 | 約 3.2 万行のうち | 中〜高 |
| 1-8 | loop(家族ごとの pipeline、`compiler` の家族ごとの投影、`loop_recipe_contract`) | 入口 12 → 1 | 約 12 万行のうち | 高い。最後 |
| 1-9 | source を断る所を、Resolve に寄せる。正本は設計図 23 節(拒否の表: compile error 50 行、未実装 38 行)。表に無い名前は、移さずに道と一緒に消す。最後にまとめてやらず、1-2〜1-8 の各回の中でやる。名前の数の check(増えたら通さない)を、測る回の後に入れる | 約 2,200 種類 → 表の行だけ | 1-2〜1-8 と一緒に減る | — |

- 1-2 より下は、言語の決め事(型の注釈の無い source の扱い、決定 8〜11)が要る所が出る。出た所で、メンテナに聞く。
- 所有の規則(`ordinary_new_admission` の中)は、「選ばれた `new`」の形からしか届かない。1-5 の後で、1 つの持ち主に寄せる。

### loop 段 5（設計図 24.2c、2026-11-19）

- SizeClassBox.bin_size の移行を試し、元アプリの検証付き EXE は一致。後続の print 3 例と単純な return 6 例で拒否から成功へ変わったため試作を破棄した。
- plan の loop 入口 4 → 4。MIR 本体・test の行増減は各 0。bc、複合、直の loop-break、loop-true の退役はこの境界が決まってから進める。

### loop 段 6・7(2026-11-19〜20)

- 段 6(`890896d144`): 検査済みの loop を、古い planner の家族なしで、残した source から下ろす。家族の再照合 9 → 0、本体 −886 行。拒否 → 成功 40 本は全部、期待の値と一致(決定 22)。`--dump-mir` だけで失敗の種類が変わった 65 本は、メンテナが承認。
- 段 7(`beeb34e635`): 使い手 0 の直の loop-break と LoopTrue の plan の書き手を消した。plan の loop 入口 4 → 2、本体 568,945 → 567,325、拒否の名前 1,644 → 1,602。成功 → 拒否 0、失敗の種類の変化 0(廃止した `fn(...) {...}` の拒否が、Text の backend の前の検査より先に出る順へ戻した)。
- 残る入口 2 つ(bc、複合)の使い手と理由:
  - `HakoAllocPage.seedBlocks` の借りた field への `push`: 既存の field append の loan が、完成した RootFlow / Completion を要求し、その完成にはこの文の効果が先に要る(循環)。
  - 型の注釈の無い値との比較(`Stage1UsingResolver` の `loop(i < n)`、`release_source` の `!= 1`): 決定 14 の実行時の検査が、まだ無い。
  - 複合の拒否の使い手(`parser_literal_box`、`json_cur`、`json_loader` など): loop を下ろした後の、別の所で断られる。
- 決定 14 の下調べ(実装していない): loop の外でも、型の注釈の無い値と整数を、確かめずに比べる MIR がある(固定入力 66 か所、selfhost 15 か所。順序 36 / 6、等値 30 / 9)。既存の `DynamicCarrierInteger` の Invoke と検査付き整数の ABI は、登録済みの token を検査する物。注釈の無い仮引数の型の印と値を使う所まで運び、正常 / TypeError / 後始末を表す輸送が足りない。新しい命令が要るかは未確定。**メンテナの判断が要る。**
- 2026-11-23 の下調べ(main `cfe6a4d387`、読む中心): 上の 3 つの理由は古くなった。型の無い値との比較の検査は決定 24・30 で入り、新しい命令は要らなかった。今の拒否の多くは loop の前にある(`release_source` は最初の `if` の呼び出しの準備、`parser_literal_box` は `PrefixNotCovered`)。Stage1 の `loop(i < n)` は、loop の header の条件の検査で拒否される。`json_cur` の `i < s.length()` は、型の無い呼び出しの結果との大小で、まだ範囲の外。field の `push` の循環は残る。道 c(variable_accum)は、成功する使い手が 0 本(step 7 の前の coverage)。
- 廃止した書き方の拒否は、今は 2 か所で決めている(raw dispatcher と、Text の backend の前の検査)。設計図 23 節のとおり、Resolve へ寄せる時に 1 つにする。

### 正規化(設計図の決定 23、25 節。2026-11-20〜)

| # | やる事 | 状態 |
|---|---|---|
| N-1 | `local x = e` の入口を 1 つにする | 済(`ca7c2b9ab5`、束 22 で統合予定): `spec/runtime/fault_abi_v1.toml` から Rust・C を生成(値 46 個一致)、reason 約14→1・tag 8→1・op の記号 7→1・終了値 約20→1、直書きの guard 2 つ。区分 C は v1 の `<<`・`>>`。`src` 本体 −56 |
| N-2 | 2 つの台帳を 1 つの `SourceLedgerV1` にし、文と式の選択を `source_node.rs` の 1 か所にする | 済(`c3dde77d01`、束 22 で統合予定): Completion を結果の種類の唯一の発行元に、enum 2→1、`map_result_owner` 削除、型付きの値を次の呼び出しへ(区分 C 8 本)、ratchet `callee_result_kind_owners 1`。残った照らし合わせ(`bind`・`corroborated_invoke_result`)は DL-6 で。`src` 本体 +580 |
| N-3 | `if` の書き手を `if_form.rs` へ寄せる | 済み(`38be6ea11d`)。外の書き手 5 → 3(古い plan、static recipe、recursive recipe。理由は道案内) |

### Dynamic の比較(設計図の決定 24。2026-11-20〜)

| # | やる事 | 状態 |
|---|---|---|
| DC-1 | `run(x) { x < 3 }`(注釈なし仮引数)を検査つきの比較にする | 済(`0724d671e5`)。Invoke の入力形 `DynamicBorrowedInteger` と kernel 関数 1 つ(決定 24 の追記)。`Dynamic < I64`・`Dynamic > I64`・`I64 < Dynamic`。非整数は TypeError 302 を比較の site に。持ち主は route guide の比較の行。全 5,936 入力で新しい拒否 0、MIR 差 14(実行同じ 13、TypeError 1) |
| NR-4 | 逆向きの参照の安い段と、事実の表を 1 つにする | 済(`532a221407`..`a563271eda`、統合 `dfd4407a8b`): 値の種類・借用の anchor・Array の持ち手・loop の product を意味の持ち主へ移し、Resolve から N/ への参照 146 → 112。Map の begin の門を 1 つに、仮引数の契約の表を発行の時に 1 度。差 0、test の削除 0。本体 → 513,089、合計 −432 行 |
| DC-2 | test だけの道と、作るが捨てる物を退役する | 済(`6d0552956e`..`5b400d002b`、統合 `63a38ab27c`): test からしか届かない再帰の callable module の道、S6C、DynamicFullBody の recipe と coseal を退役(completion を直接運び、2 つの拒否は admission に残した)。`mir_json_routes` は公開の直接 MIR から届くので保持。差 0。test 243 本の削除はメンテナの OK。本体 → 493,473、合計 −32,247 行 |
| LP-1 | 古い loop の planner を退役する | 済(`1588af9063`..`97055b3abe`、統合 `95c50ffa98`): planner と拒否専用の LoopBreak package を退役。V2 の成果物が無い loop は `checked-source-route-unavailable` で断る(メンテナの決定、NS-6 の案 b)。名前が変わったのは OK 済みの名簿 4 本だけ。test 232 本の削除はメンテナの OK。本体 → 470,285、合計 −31,980 行 |
| NR-5 | N/ で 1 度だけ選ぶ・1 度だけ作る・家族の仕上げを 1 つにする | 済(`21cf855c42`..`ebaadce255`、統合 `c379b80b82`): static の route を co-seal で 1 度選び、配列は install 済みの recipe を借り、Text と Dynamic の住まいの packet を prefix 1 か所に、lexical の 4 家族の仕上げを共通に。差 0(名簿 2 本の先頭の拒否名は、基点でも Verify の出す順が揺れる)。test の削除 0。本体 → 470,071 |
| VD-1 | 同じ入力から毎回同じ結果を出す | 済(`7ab951cff6`..`88023695ad`、統合 `0c93294e4e`): Verify の Invoke の拒否を block 番号の順に、scalar source coverage の不一致は最小の block を示す。名簿の 2 回の差 36 → 0、監査 0 → 0。先頭の拒否名が揺れていた 9 本は前に出ていた名前の 1 つに固定(メンテナ OK)。test 追加 1、削除 0。本体 → 470,077 |
| NR-6 | N/ で同じ記録の照合を 1 回にする | 済(`1976f1429e`..`5910c4d8fe`、統合 `ba62d4fcf7`): 元の prefix の group を完成した関数で 1 度だけ照合し、Print・OwnedArrayAppend・BoolCondition の組み立てでの照らし直しと、Map の operation の引き直しを外した。Copy 件数の確かめは group を作る入口に残す。差 0。test の削除 0。本体 → 470,053 |
| TR-1a | ずっと赤い test のうち、書き直せば意味が残る物を今の形に合わせる | 済(`7a317b044e`..`c88e678eca`、統合 `30455fc58a`): RT-8 の (a)(c) と (b) の 3 本、51 本のうち 44 本を今の拒否の名前・命令・入口に合わせた。全 lib の赤 140 → 96。本体と CLI は同じ。残る 7 本(52・71・96・98・101・105・106)は元の契約が今は成り立たないので本文を保持。test の削除 0 |
| TR-3 | 同じ形の test を表の 1 本にまとめる | 済(`c46b4278a5`..`012d19d7f7`、統合 `c382e0eb77`): 144 群を照合し、92 群の旧 test 217 本を表 92 本へ(1 行 = 旧 test 1 本、行の印は旧名。各表で期待を 1 つ反転して赤を確認)。32 群は fixture を共有、20 群は維持。本体と CLI は同じ。test 267,694 → 263,855。一覧はメンテナが確認(2026-11-27 OK) |
| PH-0 | 最適化の pass と plan が今の MIR で働いているかを数える | 済(試しの branch `pass-hit-probe-0`、統合しない): 6,290 入力で書き換えるのは主に `simplify_cfg` と `dce`。約 75 の plan は印 0(`LegacyCallV0` 専用か、benchmark の決まった形専用)。PC-10 で他の入口も 0 を確認。退役 R1・R2 はメンテナ OK(2026-11-28)。extern と user box route は後で |
| FX-1 | D5(literal と計算の混ざる static 呼び)と D3(型付き数の local)を直し、退役 test 10 本を消す | 済(`0cb9d3f707`..`d9baed120d`、統合 `ac5e541350`): 道を callee ごとに 1 回決める。型付き local の Init/Reassign を完了の記録に残す。名簿で変わるのは `langv1_local_exact_numeric_contract_min.hako` の 1 本(dump が通り、EXE の拒否名が変わる。2026-11-28 OK) |
| FX-2 | 型付き数の local の再代入後と if の後の loop を Verify まで通す | 済(`4e74658858`、統合 `ac5e541350`): 名簿の差 0。EXE は C 側に確かめ付きの公開行と Fault の記録の形が要るので保留(新しい ABI。Astra に相談) |
| FX-3 | 型を書かない field の読み書きを Verify まで通す(D2) | 済(`ef1a78072d`..`3717eea928`、統合 `3961483adf`): 元の source と Birth の記録を今ある seal で Verify へ渡す。新しい MIR・ABI は無し。名簿で 128 本が通り、50 本は先にある今の名前へ変わる。成功→拒否は 0(2026-11-28 OK) |
| R1 | どの入口からも働いていない小さな pass と plan を消す | 済(`6222b39990`..`d06821b196`、統合 `fc77f2bcbc`): 組 A(空の pass と既定の RC wrapper)と組 C(LegacyCallV0 専用の plan、publication、constructor、OrderedMapBox)。callsite の 2 つは古い JSON 入口で差が出るので残す。名簿・監査・4 app・selfhost の差 0。本体 −1,057、test −627 |
| BM-13 | 速さを測る写しと期待値の表を置き、release の runtime で測る | 済(`6f2421efb2`、統合 `3711487650`): `benchmarks/variants/` に 21 本と表(名簿の外)。release の runtime は fat LTO が 10G に入らず、`lto="off"` で build。文字列は quick の約 5〜6 倍速いが、まだ runtime の呼び出しが支配的。LLVM は O0 のまま |
| FX-5 | 型の無い引数の借用を Verify まで運ぶ(D1)、Return の呼びを閉じる(D4・D7) | 済(`637f51cef5`..`33ad3c4284`、統合 `fa21e0d43b`): 元の呼びの証拠を `seal_root_handoff` で渡す。literal `null` → 非 nullable は A51。回帰 14 本を集めて直した。名簿・監査で 116 本が通り、4 本が EXE まで、約 35 本が今の後の名前へ。成功→拒否は承認の A51 の 1 本だけ(2026-11-28 OK) |
| FX-4 | 型付き数の local を、証明できた書き込みだけ EXE まで通す | 済(`272a5556b2`..`543b94e244`、統合 `4beaa49f86`): Verify が書き込みごとに右辺の i64 を証明した時だけ、EXE の物理の行で今の `Copy` にする(仕様の「証明」)。新しい MIR・ABI は無し。FX-1 の型付き 6 本と名簿の 1 本が実行まで通る。ほかの差 0 |
| FF-1 | tagged の整数の確かめで、TypeError を記録してから Fault の出口へ | 済(`21b3a36253`、統合 `f8bf104d7e`): C の 6 か所が 1 つの emitter で 302(site 0)を記録する。cleanup の義務が残る行と `take` の混ざる呼びは保留(段 3 で builder の確かめの形にそろえる)。名簿・監査の差 0 |
| R2 | benchmark の決まった形だけを当てる seed を、C の道ごと退役 | 済(`48ac27712d`..`82339caba4`、統合 `006b94a27d`): 組 B の seed と JSON の key 11 個、C の emitter、作り済み fixture 20 本、formatter 12 本と gate を消す。直接入力 21 本だけが拒否に変わる(メンテナ OK)。名簿 5,987・監査・selfhost の差 0。本体 −6,658・test −3,946 |
| CU-1 | 掃除の段 1: 同じ事を 2 か所でする所を 1 つに、使われない物を消す | 済(`44cc840ffc`..`1e6bb10b9e`、統合 `c4b8871082`): 仮引数の読み元・定数の記録・代入の左辺・Box 型の伝播・数の比較を各 1 か所に。caller-zero 26 個を消す(残り 25 個は公開 API・guard の錨)。未登録 test 7 本は保持。名簿・監査・selfhost・全 lib の差 0。本体 −422 |
| AC-27d | 返却の照合の持ち主を 1 つにし、#27 の受理を調べる | 一部済(`60a75ce55d`、統合 `bdfd8cf174`): Return ごとの比較の探し直し(`with_borrowed_ordinary_compares_v1`)を外し、実引数側の `compare_sites` 索引を引く。仮引数・Copy の対応付けも 1 つに(振る舞い不変、全体の確かめ二巡差 0、本体 −14)。受理の候補は線内(453,350)だが、#27・#11・f4 が `static-packet/callee-result-unavailable` で止まり、Bool の公開 MIR JSON も変わったので止めた。 |
| CU-2 | C の名前決め打ち C3〜C5 を外す | 済(`25b63fb3fa`..`edd007e8cb`、統合 `fbceec13ba`): `recordSuccess` の本体差し替え(C3)・slot 番号の要求(C4)・呼ぶ側の展開(C5)を外し、普通の method 発行へ。古い C3 は 3 引数の export を 2 引数で呼んでいたので、exact env の時だけカウンタが method 本体どおりに直る(ユーザー OK 2026-11-30)。C shim 50,236→49,921。専用 guard 2 本を退役(ユーザー OK)。全体の確かめ二巡差 0。 |
| CU-3 | C の名前決め打ち C6 と R1 を外す | 済(`1a4167ea2b`..`efcfeb4cc5`、統合 `147baa3313`): 入れ子 field を平らにする C6・R1 の plan 生産・Python の双子を一緒に外し、普通の field と method 発行へ。`object_storage_plans` は `[]` で残す。古い C6 が拒否していた R1 付き保存 MIR は成功へ(ユーザー OK 2026-12-01)。C shim 49,921→49,432、Python −513。専用 guard 9 本・script 13 本・呼び手 0 の export 3 つを退役(ユーザー OK)。全体の確かめ二巡差 0。 |
| CU-4 | C の名前決め打ち C8 と Rust の reset 行を外す | 済(`daad38c7f2`..`f2601ce1fc`、統合 `bf6c456809`): field 名 4 つと値 `[-1,-1,0,0]` を決め打ちした reset の一括書き込み(Rust の認識・JSON 行・C の set4 発行)を外し、普通の 4 回の set へ。汎用の typed field RMW は残す。既定の `safe_mutex` で古い一括書き込みが trap していた保存 MIR は成功へ(ユーザー OK 2026-12-01)。専用 guard 1 本・呼び手 0 の set4 export を退役(ユーザー OK)。全体の確かめ二巡差 0。 |
| S3-1 | 段 3 の最初: Box の宣言した戻り値 `T` / `T?` の照合を 1 規則に | 済(`de07d4c26e`、統合 `b546997dce`): Resolve の `DeclaredFunctionResultContractV1` が宣言と出口の要約の照合を持ち、結果表と package は各自の出口の証拠を渡す。package の宣言表の探し直しを削除。最終結果を 1 回だけ配る形は証拠の順が違うので見送り(Astra)。17 入力・試し 133・全体の確かめ二巡差 0。本体 −5。 |
| AG-1b | C1 の file を 699 行以下に、authority guard を今の code に | 済(`869065b9d7`・`9662935114`、統合 `35b30b090c`): C1 の発行器を同じ file のまま 709→697 行(動きは変えない片付け)。authority guard は退役した DraftSeal・collector の検査を外し、改名・移動に追随、llvm-nm-18 を使う。guard の exit 1→0。全体の確かめ二巡差 0。「通す」105 本は消す 12・直す 93 の一覧を作成(消すのは名前を見てから)。本体 0。 |
| G-1 | 赤い「通す」guard のうち、メンテナが決めた 71 本と、それだけが使う道具の退役 | 済(`2d2e14a856`・`266ce6a72f`・`9c338e51b6`、統合 `cde61bd56d`、sonnet5_5): AG-1b の一覧の「消す」12 本と「測定」59 本、`tools/allocator` の測定の道具 35 本を消し、索引と現役のカード 22 枚から名前を外す。106 file・11,079 行。「正しさ」34 本は残し、後の G-fix で直す。src/mir 0。 |
| DZ-1 | 呼び手 0 の本体 code をまとめて消す(条件はメンテナが先に決定) | 済(`d45e9f7006`・`16001e157e`、統合 `60ed77f99c`): どの入口・feature・登録表からも呼ばれず、test・guard を消さずに済む 47 項目を削除。feature ごとの check は基点と同じ(元から壊れた 3 feature は別に退役を決定)。warning 692→661。全体の確かめ二巡差 0。test だけが使う 437 項目(本体 3,122)は一覧のみ。本体 −283。 |
| AY-2 | Text か null の結果を段 1 で証明して Array へ(束 11 の 1 回目) | 済(`33b363dcd5`、統合 `44ed16269b`): 全部の出口が厳密な Text か明示の null の無注釈 static 関数を段 1 で NullableText と証明し、Core と holder が同じ call row を読む。Stage1 の閉じた EXE は `jsonfrag_normalizer_box.hako:78`・`:82` を越え、次は `mir_root_hydrator_box.hako:89`。19 入力は後ろの拒否へ(B)。本体 +260 |
| DZ-2 | LegacyCallV0 と edge_verifier を消す(束 11 の 2 回目) | 済(`d3da754c05`〜`51d2b12e65`、統合 `44ed16269b`): 呼び手 0 の配列書き込みの投影、旧 Call の腕、旧 edge verifier を引退。8 種類の壊れ方は製品の Verify で見つける。旧形だけの test 118 本を退役、28 本を正規 Call へ移行。振る舞いの差 0。本体 −2,739・test −11,017 |
| RO-1 | scalar の借用の二重の検査を 1 つ外す(束 11 の 3 回目) | 済(`d07899446e`、統合 `44ed16269b`): 外側の loan の照合を外し、貸し出し口の 1 回だけにした。拒否の名前・site は同じ。全件 6,446×2 で成功→拒否 0。本体 −6 |
| DZ-3 | RC 挿入・packed の試行表・眠った planner を消す(束 12 の 1 回目) | 済(`9f8e3de963`〜`f2ec261148`、統合 `7aab6a1e10`): opt-in の RC 挿入、公開 JSON の packed の試行表 8 キー、使われない planner の走査を退役。exact_slot の ABI を正規名 `nyash.object.exact_slot_*` に揃えた。record の配置の検証は残す。全件で成功→拒否 0。本体 −3,083 |
| DZ-4 | field の読み書きの関数を 1 か所で決める(束 12 の 2 回目) | 済(`fdfc0d0dcc`、統合 `7aab6a1e10`): Rust の exact field route の行を、C の 2 か所・Python・報告の道具が読むだけにした(判定 5 → 1)。`direct_state_plans` と env `HAKO_TYPED_OBJECT_EXACT_SLOT_HELPER` を退役。EXE 2,570 本の差 0。本体 −70 |
| AY-3 | 閉じた EXE で省く関数を root からの到達で決める(束 12 の 3 回目) | 済(`87f42dfc89`〜`26fd7707e2`、統合 `7aab6a1e10`): 呼び手 0 の繰り返しを、root から届く最小の不動点の補集合に変えた。省いた呼び手の call は、入口の引数の行を作る所で一度だけ外す(下の段の filter を退役)。Stage1 の閉じた EXE は `mir_root_hydrator_box.hako:89` を越え、次は `using_collector_box.hako:129`。(B) 6 本、(C) 1 本。本体 −48 |
| DZ-5 | 古い hako_check を退役し、MIR の道具を移す(束 12 の 4 回目) | 済(`a49942cb6d`・`efd056954e`、統合 `7aab6a1e10`): 動かない .hako の lint と `tools/hako_parser` など 107 file を退役し、規則は `docs/tools/hako-check-rules.md` に残した。Python の道具 394 file を `tools/mir_tools/`(入口 `tools/mir_tools.sh`)へ移した。selfhost の後に .hako で作り直す。src/mir の差 0、全体 −10,271 行 |
| PF-1 | 宣言の照合を Stage1 ごとに 1 回にする(束 13 の 1 回目) | 済(`85fafa860f`、統合 `d331000af6`): lowering は検証済みの最終の callable slot から宣言を読む。照合 136,472 → 4 回。Stage1 455 → 17 秒、全コーパス 2,172 → 884 秒。全 6,442 本で差 0 |
| DZ-6 | 届かない .hako・tmux-driver を消し、壊れた guard 2 本を直す(束 13 の 2 回目) | 済(`3cbfe4a4af`、統合 `d331000af6`): .hako 86 本・7,438 行と `tools/codex-tmux-driver/` 86 file を削除。Phase 29y・RC/GC G3 の guard を直して quick-static に登録。前から落ちる lib test 67 → 63(4 本修正)。コーパス 6,442 → 6,356 |
| DZ-7 | 名前があるだけ・読まれているだけの .hako も消す(束 13 の 3 回目) | 済(`bf0e8932e4`、統合 `d331000af6`): 生きた参照を 8 入口・Rust・登録された runner に限り、.hako 372 本・36,230 行、未登録の tool 4 本、旧 LLVM の単独 test 8 本を削除。lib test 7 本退役・1 本修正(赤 55)。docs 32 file を更新。コーパス 6,356 → 5,984 |
| AY-4b | 結果の証明が入れ子の block を読む(束 13 の 4 回目。AY-4 は調査で止まり commit 0) | 済(`d70c044b8c`、統合 `d331000af6`): `function_proof` が resolver の束縛と scope の出口を読む。Stage1 の閉じた EXE の拒否は `using_collector_box.hako` 129 → 38 行目(B)。次は `trim` の仮引数の String の証明。本体 +305 |
| DEP-1 | dependabot の更新 12 本を取り込み、Rust を固定(束 13 の 5 回目) | 済(`72b846c9eb`・`70c809fbbc`、統合 `d331000af6`): wasmtime 36.0.19・PyO3 0.29 ほか。`parking_lot` 0.13 のため Rust 1.100.1 を `rust-toolchain.toml` と CI に固定(ユーザーの OK)。束 13 の全件: 成功 → 拒否 0、全件 743 秒 |
| ON-1 | 物の End の子の選び方を 1 か所に(束 14 の 1 回目) | 済(`0b04986a74`、統合 `6e4c02a72a`): 差 0、持ち主 2 → 1、本体 −2 |
| PX-1 | plugin の型付きの宣言を `BoxCallableRegistry` に載せる(段 1) | 済(`06703ac2ca`、統合 `6e4c02a72a`): 同じ loadset の type ID の重複を読み込みで拒否 |
| ON-2 | field の Array Push の Fault 出口を v2 から読む | 済(`6e8171b535`、統合 `6e4c02a72a`): v1 の外からの直呼び 1 → 0、差 0、本体 −12 |
| PM-1 | 公開 MIR に文字列の Add・Print・End(種の正本の最初の組) | 済(`6dca3333a8`、統合 `6e4c02a72a`): transport の版 2、`string_add`・`string_print`・`string_end`。新しい公開 JSON 16 本は保存した JSON だけから EXE、ソース版と一致(C)。既存 413 本はバイト一致 |
| ON-2b | `prior_home_unwind`・`emission_prepare` を v2 から読む | 済(`e961476d11`、統合 `6e4c02a72a`): 差 0、本体 −52。End を v2 なしで決める所 約 19 → 約 17 |
| PX-1b | CounterBox を閉じた EXE で(段 2〜5、kernel の入口) | 済(`9edf34e569`、統合 `6e4c02a72a`): `PluginInvoke`・`plugin_invoke`・`nyrt_plugin_invoke_checked_v1`(名前はユーザーが確定)。`counter=1`、fini 1 回、status 0〜8。本体 +976 |
| AS-1〜1f | 後から代入する `c = new X()` を共通の書き込みで受ける | 済(`a94756f408`・`cdb941e1d3`、統合 `6e4c02a72a`): New の対象表を batch を作る所で 1 回。move で手放した束縛への再代入は古い値なし。区分 C: CounterBox 2 本、`m10.hako`(EXE 7)。本体 +691 |
| ON-3 | 呼び先の結果と受け手の借りを catalog・site の行から読む | 済(`0ea1ee4cef`、統合 `6e4c02a72a`): 再判定 7 → 1・6 → 2、差 0、本体 +35。`resolve` crate への移動は依存が残るので見送り |
| CX-1b | `phase29y_handle_abi.hako` の壁(束 14 の締めで見つかった) | 済(`f43c26cae3`、統合 `6e4c02a72a`): fixture の `IntegerBox` を `types.md:110` の通り `i64` へ(ユーザーの決定: 戻さず壁を越える)。コンパイラの変更 0、EXE は `ok: ...`。束 14 の全件: 成功 → 拒否 0、全件 806 秒、dev gate quick 1,185 秒 |
| ON-4 | 実引数の元を caller・site・引数の番号ごとに 1 回決める | 済(`e2ee7d5516`、ON-4・4b、統合 `24f78bc63a`): 同じ入力の再 prepare 7 → 0。独立した宣言の確かめは残した(4b で戻した)。差 0。本体 +102 |
| DZ-8a | Rust の VM の退役(ユーザーの決定 2026-12-09) | 済(`5c92f3c71d`、DZ-8a〜8a4、統合 `24f78bc63a`): VM・REPL・feature `vm-reference`・CLI の `--backend vm`/`vm-hako`/`--repl`/`--vm-stats`・plugin の VM pilot 19 本・Make の target 8 個を退役。Language v1 FULL gate の Hako 観測の段も外した(ユーザーの決定)。`src` 本体 −17,788・test −12,467。lib の名簿 6,043 → 5,898(既知失敗 55 は同じ)。site graph 524 → 370 evidence・55 → 46 site |
| DZ-8b | VM の言語の smoke を期待付きで corpus へ移し、script を退役 | 済(`06afccd543`、DZ-8b・8b2、統合 `24f78bc63a`): corpus 5,587 → 5,764 行、期待あり 52 → 206(閉じた EXE で一致 82・拒否 121・出力の差 3 は SM-1 へ)。script 256 本・10,984 行を退役、`tools` 3,625 → 3,339 file。束 15 の全件: 成功 → 拒否 0、公開 JSON 444 本バイト一致、EXE 2,461 本差 0。dev gate quick 903 秒 |
| GT-1 | dev gate quick を短くする | 済(`a51a4a5e3d`・`7d9ec49b7e`、統合 `19dd6bd313`): K2 の guard が、lib の known-red の段と RawArray の段の quick の test 実体を使い回す。段ごとの test の名前・合否は同じ。dev gate quick 800 → 612 秒(static const decl 111 → 0.6 秒、RawMap 77 → 0.5 秒)。test・guard の削除 0。VM を呼ぶまま残った profile(hotpath・milestone・allocator-wide)は DZ-8c へ |
| DZ-8c | 消えた VM をまだ呼ぶ script・dev gate の profile の片付け | 済(`a740e97406`、統合 `59a68e42cc`): script 493 本・28,769 行を退役、`hv1_inline` と VM の環境変数の読み取りを削除。言語の振る舞いは期待付きで corpus へ(期待あり 206 → 788 行、corpus 5,764 → 5,839 行)。`tools` 3,339 → 2,811 file。hotpath・milestone は直接 MIR の拒否(selfhost の壁)、wasm-boundary-lite は VM の退役の前から失敗 |
| SM-1 | Script の結果を決まりどおりに(末尾の文は Unit、出力の順) | 済(`d6b269c3e3`・`7adad0abc9`、SM-1〜1c、統合 `59a68e42cc`): 末尾は gate の選択後の、宣言を除いた実行される項目で 1 回決める(式・文・なしの 3 つ、Claude の判断)。末尾の文は Unit・exit 0、`Result:` の前に C の出力を flush、indexOf の期待 70。束 16 の全件: 成功 → 拒否 0、公開 JSON 456/459 一致(差 3 本は決まりどおり)、dev gate quick 628 秒。本体 +105 |
| PX-1c | plugin の呼び出しを全部の道で 1 回だけ解決し、公開 MIR に写す | 済(`70dca788b7`、統合 `a810c6e9a7`): 解決を出力の前の 1 か所へ(dump・公開 JSON・EXE)。公開 MIR v2 に `plugin_invoke` と `plugin_declarations`。保存した JSON だけから EXE で `counter=1`、fini 1 回。`.so` は今の `hako.toml` で選び、リンクの時に SHA-256 を固定(Claude の判断)。`src` 本体 +289 |
| DL-1 | 消すだけの回 | 済(`e58e558f36`、統合 `a810c6e9a7`): 呼び手 0 の code と回りくどい中継を 24 commit で削除。`src` 本体 −530(`src/mir` −329)。動いている検査を守る候補 7 件は残した |
| SM-2 | 整数でない entry の結果 | `72876f2d14`(統合 `a810c6e9a7`)は Map の期待を決まり(Fault 114・exit 70)へ直しただけ。本体は Fault の reason の追加が要るので停止。ユーザーの決定(2026-12-10): `UnsupportedProcessResult` を足して直す(SM-2b)。束 17 の全件: 成功 → 拒否 0、公開 JSON 459 本バイト一致、期待の差 0 |
| SM-2c | entry の結果の残り(範囲外の整数・Bool・Float) | 済(`7e6cd4f552`、統合 `de1ab36c3b`): 範囲外の整数は Fault 102、Bool・Float は新しい reason 116 `UnsupportedProcessResult`(details 1 Bool・2 Float、ユーザーの決定)。exit は 70。束 18 の全件で決まりどおりに変わったのは 3 本(1→70 が 1 本、44→70 が 2 本)。String・Array・Box は物理 ABI の root の設計が要るので後 |
| LIB-1 | Stage1 が使う文字列の操作を閉じた EXE と公開 MIR へ | 済(`10dbc5d328`、LIB-1・1b、統合 `de1ab36c3b`): CP 単位の 7 操作。kernel の入口 `nyash.string.code_point_index_of_from_v1`・`..._last_index_of_from_v1`(Claude の判断の範囲)。`split_lines` を削除。束 18 の全件で公開 JSON の新しい成功 201 本、閉じた EXE 25 本、成功 → 拒否 0。期待付き 788 行は一致 170 → 176。`src` 本体 +496 |
| DL-2(束 18) | 消すだけの回(SM-2c・LIB-1b の後) | 済(`474a611464`、統合 `de1ab36c3b`): 18 commit。呼び手 0 の Rust の StringBox・BoolBox など、文字列の JSON の書き方と kernel の読み取りの重なりを削除。`src` 本体 −952(`src/mir` −460)、224 本で差 0。束 18 の 3 回の合計は `src` 本体 −372。dev gate quick 631 秒 |
| LIB-2 | Stage1 の共有ライブラリを通る形に | 済(`8ffac28a3f`、LIB-2・2b、統合 `957de25615`): 再帰の数字読みを loop に、検索の写し 442 か所を組み込みへ・468 か所を共有 helper へ、転送の wrapper を削除。形 A の 30 本が `get_int` を越えた。実ソースを読む test 6 件は fixture へ(assert 差 0)。`lang/src` −4 行 |
| W-1 | 静的な実引数の到達元を Resolve で 1 回決める(形 F) | 済(`c8558cc1d9`、統合 `957de25615`): 20 本が前進、到達元を求める所 3 → 1。`src` 本体 +25。D・A の後ろ・B・C は Astra に相談し W-2〜W-4 へ |
| DL-3 | 消すだけの回(W-1 の後) | 済(`7eea8da976`、統合 `957de25615`): 12 commit、`src` 本体 −191。束 19 の全件 6,237 本: 成功 → 拒否 0、実行の差 0、公開 JSON 660 本バイト一致、期待 177/612/0。拒否 → 拒否の位置の移動 185 本は受けた(汎用の名前へは 0) |
| W-2 | `"" + x` を既存の `Add(String, Dynamic)` で閉じる | 済(`1730bb4925`、W-2・2b、統合 `512964c864`): 決定 A の 4 種類(I64 `5`・Bool `true`・Text・null は Fault 302)。Float は拒否のまま。入口の先頭は dump・公開 JSON が配列の要素、直接 EXE が `string_helpers.hako:202`。`src` 本体 +98 |
| W-4a | 演算の結果の一時値を呼び手が持って static 呼び出しへ貸す | 済(`d202b25cfc`、W-4a・4a2、統合 `512964c864`): core の method の Text・checked Sub の結果。End は各経路で逆順に 1 回。自分の回帰 4 本は候補で直した。入口の根は型の無い `ctx.to_int(...)`(形 E → LIB-3)。`src` 本体 +148 |
| DL-4 | 消すだけの回(W-2b・W-4a の後) | 済(`e8eaf08d5e`、統合 `512964c864`): `src` 本体 −742。束 20 の全件 6,247 本: 成功 → 拒否 0、実行の差 0、公開 JSON 662 本バイト一致、期待 187/612/0。`tb.hako` の汎用の拒否は元の call・引数の位置を付けて直した(close-20b)。束 20 で `src` 本体 −480 |
| LIB-3 | parser の `ctx` に本当の型 `ParserBox` を書く(形 E) | 済(`04b9048945`、統合 `d56e3082ef`): 64 個と転送 6 個に注釈、null の分岐 1 つと呼び手 0 の転送 9 個を削除(`lang/src` −52)。入口 3 本の直接 EXE が `string_helpers.hako:202` を越えた。成功 → 拒否 0 |
| W-3 | 分岐の出口の一時 Text と転送 Return | 済(`fa8e978411`、統合 `d56e3082ef`): 枝に閉じる Text は既存の字句スコープ終了で枝の出口に End、外へ残す Text は届く predecessor で照合。転送 Return は元 Call の観測を static packet の順の照合へ。旧 Home 積集合の補助 1→0。`src` 本体 +216 |
| DL-5 | 消すだけの回(W-3 の後、持ち主を減らす) | 済(`972921d9f5`、統合 `d56e3082ef`): `src` 本体 −566。公開 JSON 外枠 2→1、比較語彙 2→1、診断 helper 19→8、Return の根 2→1。束 21 の全件 6,252 本を 1 周(止めずに): 公開 JSON 661 本バイト一致、実行 2,512 本一致、期待 192/612/0。成功→拒否 1 本(`local_stmt.hako` の単体、ユーザー OK) |
| N-1(束 22) | 番号と記号の正本を 1 つに | 済(`ca7c2b9ab5`、統合 `e1b1c5e878`): `spec/runtime/fault_abi_v1.toml` から Rust・C を生成(値 46 一致)。reason 約14→1・tag 8→1・op の記号 7→1・終了値 70 約20→1。直書きを落とす guard 2 つ。区分 C は v1 の `<<`・`>>` |
| N-2(束 22) | 呼び先の結果の種類を 1 か所で | 済(`c3dde77d01`、統合 `e1b1c5e878`): Completion を唯一の発行元に、enum 2→1、ratchet `callee_result_kind_owners 1`。型付きの戻り値・local・`ExactText` の仮引数を次の呼び出しへ、Dynamic は実行時に確かめる(区分 C 8 本)。`src` 本体 +580 |
| DL-6 | 消すだけの回(JB-1・N-2 の残り) | 済(`d034c84ca1`・close-22b `90ecc9e565`、統合 `e1b1c5e878`): 2 つ目の入口 `json_v0_bridge` と旧 CLI・環境変数・kernel の 2 export を退役(ユーザー OK)、`bind` の重なりを削除。`src` 本体 −10,316・test −3,086。C の test のリンク 12 → 0.36 秒、dev gate 632 → 327 秒。束 22 の全件 6,260 本: 公開 JSON 661 本一致、期待 200/612/0。汎用の拒否 2 本に位置を付けた |
| N-3(束 23) | call の実引数の出所を 1 か所で | 済(`5866fd27ad`、N-3〜3c、統合 `64de952774`): 実引数の出所の 5 つの持ち主を各 1(ratchet 5 行)。Stage1 の 3 本は Resolve に「読み取り専用 loop の合流でも同じ値」を足して基点へ(下の段の枝 0)。`src` 本体 +6 |
| VT-3 | 確かめを速く | 済(`3d466d9d27`、統合 `64de952774`): runtime の archive を開くのを 3→1、開発用の `--dump-physical-program FILE`(ユーザー OK)、`corpus_sweep.py` の使い回し(300 本 1:22 → 0:17)。束 23 の全件の sweep は 14:39(前は約 35 分) |
| DL-7 | 消すだけの回(束 23) | 済(`66dc405ffe`、統合 `64de952774`): `src` 本体 −1,905・test −2,208、分岐の書き手 3→1、EdgeCFG 16 file 退役、fault frame の helper、test の lock の順。束 23 の全件 6,260 本: 止まる差 0、実行 2,565 本一致、公開 JSON 661 本一致、期待 200/612/0 |
| G-1(12 月) | 「この形を見つけたら赤」の guard を 1 つずつ足す(GLM の助言 2026-12-10)。① production の code が app・file・test の入力の名前で分岐する(許す一覧つき)② 形だけを見る分岐(文の数・形全体の slice パターン)の数の ratchet ③ N の各回で 1 にした意味を `mir_owner_count_baseline.tsv` の行に足す。RULES.md §8 の「ハードコードを足さない」を guard の名前で指す | 済(sonnet `98c4439ff6`、統合 `fd75a7db00`): `input_name_branch_guard.py`(名前の分岐、基準 1・許す一覧 1)と、`mir_owner_census` の形の ratchet 4 つ(`len()==N` 256・`match len()` 3・slice 250・`matches!` 104)。わざと足すと赤 |
| N-4(12 月) | 束縛の今の値と if・loop の合流を `ssa/binding` 1 つに(置き場 3 → 1) | 済(`b525bd571b`、N-4・4b、統合 `1406fbb096`、束 24): 合流値の持ち主 3→1、if・短絡の入口 2→1、関数 SSA の作業場 2→1、root の全体 PHI 修復 2→1。両腕が return する合流は前駆にしない。1,171 本で止まる差 0。`src` 本体 −279 |
| RT-0 | runtime の中の compiler の古い道をきれいに消す(ユーザー 2026-12-11、互換の箱は残さない) | 済(`9326571a07`、統合 `1406fbb096`、束 24): `BuildBox`→Rust helper の決まり、名前で compiler を呼ぶ枝、loader の compat codegen、公開の `nyash.stage1.emit_program_json_v0_h`、`.hako` の delegate を消した。740 本で差 0。`src` 本体 −1,588・test −1,077、退役 test 51 本 |
| RT-1 | runtime の archive から compiler を外す(ユーザー OK 2026-12-11) | 済(`b457c08d42`、統合 `1406fbb096`、束 24): `crates/hakorune_runtime` へ移し kernel→compiler 1→0、archive 560→57MB、EXE 生成 1.63→0.27 秒。束 24 の全件: 止まる差は公開 JSON の byte 3(保存 JSON からの実行は一致か両側同じ拒否)、実行 2,565 本一致、期待 200/612/0、全件 14:39→5:45。site graph は `54c39a1f81` で runtime を走査 |
| DL-8 | RT-1b の後片付け(同じ物の 2 つ目の名前を消す) | 済(`0eb99fdb3f`、統合 `1df2630d7a`): `src` の `pub use hakorune_runtime` 36→0、ratchet に 0 の行(足すと赤)。読み手 0 の宣言表の注入と旧 `InstanceBox::new` を退役。672 本で MIR・公開 JSON・physical program・実行の差 0。本体 −145・test +100。責務ごとに 5 commit |
| STR-1 | 文字列の長さ・substring・indexOf を code point 1 つに(ユーザー OK 2026-12-10) | 済(`e03819c5a7`、統合 `27f9f56515`): 長さ 9→1、clamp 3→1、検索 4→1 組、`NYASH_STR_CP` の読み手 4→0、転送 hook 退役、ratchet 4 行。逆の範囲は空。kernel の concat→substring の不具合を直し known red 3→0。既存 2,712 本の出力差 0、成功→拒否 0。共有 `trim` は空白だけ。19 commit |
| MR-0 | user Box の `local b = a` を数える Box 1 つで(公開の追加 0) | 済(`df16fee024`、統合 `1f21531a38`): 直配置の user Box の束縛コピーを既存の Home から Retain、終わりと上書きで Release(書き手 0→1 ずつ、ratchet)。独立の walker が Normal/Fault で数を照合。新しい 4 本は拒否→成功で End/free 各 1 回。既存 1,073 本で差 0。fini は既存の End で観測。本体 +1,049。束 25(DL-8・STR-1・MR-0)の全件: 止まる差 0、実行 2,567 本一致、期待 208/612/0 |
| MR-1 | Map 本体を 2 つの持ち分で(公開の追加 0) | 済(`2c834712bc`、統合 `c513deb8c3`): 強い数の header と checked Map 本体を 1 回で確保、`local m2 = m`・上書きは MR-0 の Retain/Release。最後の持ち分で Map End・dispose・free 各 1。Map 配置と End の書き手各 1(ratchet)。新 4 本、既存 713 本で差 0。v3 は不要(私有の wire で足りた)。本体 +392 |
| DL-9 | clean-2 の「すぐできる」を消す回 | 済(`5275b54723`、統合 `973db4b491`): 作る道の無い旧 Box 12 file・runtime の足場・BID-1・`type_abi`・旧 interpreter・使い手 0 の item・旧 VM の env 読み手 2 を消し、fallback の判定 5→1(既定は同じ)、古い guard 10 本を直した。本体 −13,435(runtime −11,015)・test −2,309、archive −2.8MB、公開 C 名の差 0、681 本で差 0。TimeBox・RegexBox・HttpClientBox は plugin の登録があり残した |
| DL-10 | plugin の予備の道を数える・置き方の設定の値の表を 1 つに(ユーザー 2026-12-11) | 済(`a8e63c89da`、統合 `180d44f13b`): 既定の設定で予備の道を通る入力 0(corpus 5,873 ほか)、通ったのは env を自分で付ける lib test 14 本だけ。`HAKO_TYPED_OBJECT_STORE`・`HAKO_ARRAY_SLOT_STORE` の名前の持ち主 6→1、panic を名前付きの拒否へ。681 本で差 0 |
| DL-10b | plugin の予備の道を消す(ユーザー 2026-12-11) | 済(`7061031892`、統合 `08eb7b3ca5`): 予備の道と `NYASH_VM_USE_FALLBACK` を消した(判定 1→0、ratchet 2→0)。予備の道だけの test 6 本を退役、退役済みを確かめる 8 本は env 無しで通る。corpus の名簿の SHA 137 本を 16 commit に帰属して更新。681 本で差 0。runtime −252・kernel −266。plugin smoke 2 本は前から赤。束 26 の全件: 止まる差 0、期待 212/612/0、archive −3.0MB、束で +2,259/−18,420 行 |
| MR-2 | 配列の中に共有の Map(profile 値 1 つ) | 済(`ba13d29f96`、統合 `be79e47ba5`): 既存の v1 の 4 入口と descriptor のまま `COUNTED_MAP=3` を 1 つ足し、append で持ち分を 1 つ譲り、`get` の保存で Retain。export・レイアウト・公開 C 名の差 0、旧 archive の新 profile は拒否。2 配列で共有・重複格納・loop・Fault 2 種を corpus 4 本で。直接作る Map の push は元の具体的な拒否のまま(MR-2b で戻した)。765 本で差 0、Stage1 4 本が先の壁へ。本体 +959 |
| DL-11 | 振る舞いの変わらない片付け(sonnet clean-3 の「すぐできる」) | 済(`51b5b7d27a`、統合 `4660cf45d7`): test の署名・AST・MIR・callable fixture の作り手を `src/mir/test_support` へ共有、使い手 0 の test 用 module 2 つ、旧 global Call の形の判定 6 つ(`fe1bc49c0d` 以後いつも false)、旧 Python lowerer を退役。`legacy_block_lower.py` は本体 import があり見送り。769 本で差 0、公開 C 名の差 0。本体 −1,742・test −2,417 |
| MR-3 | Map の中に共有の Map(export 1 本) | 済(`c3e2b5cad0`、統合 `33d57744e8`): `nyash.map.checked_install_residence_v2` を足し、読みは既存の `checked_borrow_indexed_v1` を profile 3 へ広げた(ユーザー 2026-12-12、Astra の A。欠損は profile 1 が 0、3 が Fault 114)。Map の install と旧値 End の発行の持ち主 2→1・3→1。2 親・2 鍵・置換・loop・配列と共有の 7 本と Fault 3 種、Rust 改変 6・C 改変 7 を拒否。769 本で差 0。本体 +871。束 27 の全件: 止まる差 0、期待 223/612/0、区分 C は MR-2・MR-3 の 11 本だけ、公開 C 名 +1 |
| DL-12 | ユーザーが決めた退役(2026-12-12、sonnet clean-3) | 済(`ec2257e30c`、統合 `f7392f71ed`): いつも空の MIR メタデータ(user box method route・observer の契約・route decision の定数)と読み手、PyVM(既定の選択 0)、Rust の ProgramV0 観測を退役。A' i64 receipt は保存 JSON の検証が使うので維持。`NYASH_MIR_UNIFIED_CALL=0`・`NYASH_JSON_SCHEMA_V1=0` は現役の比較 smoke が使うので維持。776 本で差 0、公開 JSON は空の key の削除だけ。物理行 −11,789 |
| JS-1 | JoinSig を消して Resolve の合流 1 つへ | 済(`c3e898283e`、統合 `d4d16f7970`): Recipe は Resolve が封印した carrier と前任辺を読む。loop の合流の持ち主 2→1。JoinSig の検査は 1 行ずつ既存の持ち主へ移し、誰も見ていなかった binding の受け取り関係だけ既存の構造検査に足した。全件 6,283 本で 6,280 本同じ、区分 C 1 本(`1`、exit 0)、2 本は後ろの名前付き拒否へ。止まる差 0、公開 C 名の差 0。本体 −2,546・test −338 |
| ST-1 | static の呼び出しの Dynamic 実引数の source loan を 1 か所から | 済(`198583cc1e`、統合 `1ce8dfad68`): 拒否 128 組を実引数×仮引数で数え、Stage1 の入口が当たる `MethodCall × OpaqueHandle` を選んだ。Resolve の生きた carrier の証拠を既存の `dynamic_carrier` operand へ投影し、loan の発行の持ち主 2→1。区分 C 1 本(`Result: 3`、exit 3)、Stage1 の入口 3 本は `using_collector_box.hako:35`→:38 へ、計 11 本が後ろへ。止まる差 0、公開 C 名・JSON の差 0。本体 +267。束 28 の全件: 止まる差 0、期待 225/611/0、区分 C は JS-1・ST-1 の 2 本、公開 JSON の差は DL-12 の消した key だけ |
| ST-2 | static の呼び出しの実引数の投影を 1 つに | 済(`39966ce86f`、統合 `909fe68094`): 直接 I64 と元の formal の転送の判定 2 か所を 1 つの投影へ(2→1、この commit は全件差 0)。static の結果を受けた local を実引数に渡す形を、Resolve の到達値と既存の完了順で通した。区分 C 1 本(`Result: 3`、exit 3)。`resolve_ssot_box.hako` の 1 本は :150→:175 の名前付き拒否へ。基点でも宣言順を移せば同じ拒否なので順の移動として受けた。止まる差 0、公開 C 名・JSON の差 0。本体 +82 |
| ST-3 | 条件の短絡の右側の呼び出しの実引数を Resolve で照らす | 済(`06b2f004d3`、統合 `0fe9898f9b`): if と Loop の `&&`・`\|\|` の右側の呼び出しの実引数を、元の call site から照らす Resolve の入口 1 つを共有(Loop は確定した Header を使う)。評価と cleanup は既存の BoolCondition のまま。区分 C 2 本(右側を飛ばす・評価する)。拒否の移動 4 本は基点の対照で同じ壁と確かめた。止まる差 0、公開 C 名・JSON の差 0。Stage1 の内側は `string_helpers.hako:187`→:189。本体 +137 |
| ST-4 | Dynamic 値の別名と Loop Header の実引数 | 済(`205a9fc660`、統合 `750aca84ed`): 先に条件の子の到達証明の照会を 2→1(全件差 0)。Resolve の到達値から元の read・live Home・一時結果の期限を確かめ、既存の Carrier operand に投影。下の段の式の種類の枝 0。区分 C 2 本(`1`、exit 0)。止まる差 0、公開 C 名・JSON の差 0。Stage1 の内側は `string_helpers.hako:189` の実引数を越え、同じ行の `j = j - 1`(Loop の path)へ。単体 43 本も同じ。本体 +119。束 29 の全件: 止まる差 0、期待 230/611/0、区分 C は ST-2〜4 の 5 本、ST-1〜4 の本体は計 +605 |
| ST-5 | Loop 本体の Dynamic 値の再代入(`string_helpers.hako:189` の `j = j - 1`) | 済(`2e46854214`、統合 `a85a179ba4`): 先に整理 3 つ(read の索引・if の plan・宣言の索引を各 2→1、全件差 0)。Loop carrier の再代入と持ち分を Text と共通の `source_loop_carrier_state.rs` で発行(Dynamic は 0→1)、計算は既存の `dynamic_carrier_sub_i64`、Branch の生成元 1。区分 C 3 本(0・1・何回か)。止まる差 0、公開 C 名・JSON の差 0。Stage1 の内側 :189 を越えたが外側は同じ。本体 +1,039(大きい) |
| ST-6 | Stage1 単体で一番多い壁(`json_frag.hako:141` の `read_int_from`)と ST-5 の整理 | 済(`e45ec2ec1e`、統合 `75e15e0d62`): 整理 5 つ(各全件差 0、本体 −18)。元の実引数に届く値の証明を source の計算の結果まで広げ、:141 の両引数を String・I64 で確定。区分 C 0、名前付き拒否が後ろへ 19 入力(Stage1 単体 13/68、11 本は :317 の `block0_segment` へ)。止まる差 0、公開 C 名・JSON の差 0。入口の次の壁は `using_collector_box.hako:211` の `trim(s)` の source loan。本体 +58 |
| DL-13 | sonnet の 4 回目の数えの「すぐできる」を片付け(振る舞いを変えない) | 済(`ff95e3b828`、統合 `98c1c10f9d`): 全件・Stage1 68 本・CounterBox・BoxTorrent mini の差 0、公開 JSON・C 名の差 0。`src/mir` 本体 −1,725・test −249、runtime 本体 −436。test の作り手の共通化(314 か所)、Resolve walk の文脈を 1 型に、Loop の元の引数照合 6→1 など。古い Python 下ろし・benchmark・mir_map の無い path 395 行を削除。見込み 1.65 万行は前提違いで大きく外れた(非 PURE の fixture などは残す)。束 30 の締め(`c41d87b5fd`): 止まる差 0、expected 233/611/0(ST-5 +3)、ST-5〜DL-13 で本体 −628。 |
| DL-14 | 古い env の道の退役と、いつも赤い guard(ユーザーの決定 2026-12-12) | 済(`5b9b18fee0`、統合 `ea0e6e989c`): `NYASH_MIR_UNIFIED_CALL=0`・`NYASH_JSON_SCHEMA_V1=0` の V0 書き手と unified-off の発行を退役、Python の旧 `call`・`boxcall` 下ろしも退役(raw −1,515)。source-plan guard は今の 3 file を見る 68 行へ、VM の guard は削除。既定の出力差 0、公開 JSON・C 名の差 0。比べる smoke は基点 1/4 → 4/4。`src` 本体 −520、tools raw −1,163。C の旧読み口 7 か所(約 105〜170 行)は公開 JSON の読む面なので判断待ち。 |
| DL-15 | sonnet の 5 回目の数え(実引数の準備)の「すぐできる」と、食い違いの数え | 済(`5963d5fcbe`、統合 `866ee31d1c`): 全件・Stage1・CounterBox・BoxTorrent mini の差 0、公開 JSON・C 名の差 0。`src/mir` 本体 −367・test −1,019。台帳の直読み 103→51、CallArgument の形 45→7、incoming の site 探し 39→3。食い違いの数え: SUM と旧い Integer の差 D-8 1,362 本・D-1 59 本、別名 D-4 99 本、Instance/Object の再構成 X4 50 本、loan の 2 回目の規則は差 0。寄せるのは判断待ち。 |
| ST-7 | Stage1 入口の次の壁(`using_collector_box.hako:211` の `StringHelpers.trim(s)` の source loan) | 済(`056bac0265`、統合 `6dace46c5e`): 完了した Static result の既存の持ち主に、元の動的呼び出しと lifecycle の照合を足して、:211 の結果を Dynamic で登録(持ち主 1→1、下の段の枝 0)。区分 C 0、止まる差 0、公開 JSON・C 名の差 0。拒否 → 拒否は q06 の 1 本(同じ名前・位置で外包だけ)。入口 3 本の内側の次は :212 の受け手 qualification、外側 :38 は同じ。本体 +2。束 31 の締め(`a1f6044b34`): 止まる差 0、expected 233/611/0、DL-14〜ST-7 で `src` 本体 −885・test −1,442。 |
| UN-1 | 実引数の準備の食い違いを 1 つに(① 到達は SUM、② 作り直しは Instance 側) | 済(`834a1e2395`、統合 `b138376c49`): 1 回目は成功 → 拒否 2 本(BoxTorrent mini・mimalloc の field の証拠)で止め、SUM を強くした。2 回目は宣言のクラスが非 null として読まれて EXE で止め、「クラス」と「非 null(実流入だけ)」を分けた。到達と実引数の証拠選択の持ち主を各 2→1。1,531 本で止まる差 0、physical・公開 JSON の差 0。purge 系 4 本は拒否名だけ移動(基点で同じ式の prefix 欠落を確認)。本体 −397 |
| UN-1d | 同じ loan の 2 回目の決まりを 1 つに(Astra の形) | 済(`6d20795495`、統合 `89358730c9`): Compare・Mul・literal の ValueId の重複判定を owner 別の台帳 1 か所に(持ち主 3→1)。literal の同じ site の再評価は許したまま、Mul の同じ site の拒否は Mul に。渡した後の追加の拒否を全種類に(別 commit)。400 本で止まる差 0、拒否の時・名前・位置の移動 0。本体 +28 |
| ST-8 | Stage1 入口の次の壁(`using_collector_box.hako:212` の受け手 qualification) | 済(`d02c639a44`、統合 `6cc9d388f3`): Dynamic 呼び出しが借りた受け手を initializer が参照の証拠にも入れて拒否していた。既存の active 判定で、呼び出しが引き取った読みを候補から外した(受け手の資格・active 参照の持ち主 各 1)。同じ停止の 12 本が :213 の Loop prefix へ。区分 C 1 本(`Result: 3`)。400 本で止まる差 0。外側 :38 は同じ。本体 ±0。束 32 の締め(`cd780c0d04`): 止まる差 0、expected 234/611/0、UN-1〜ST-8 で本体 −369。 |
| ST-9 | Stage1 入口の次の壁(`using_collector_box.hako:213` の Loop prefix) | 済(`e4ae50854e`、統合 `d3f3885960`): 実際に止まっていたのは :214 の `end = end - 1`(Entry に所有済みの `Stable(end)`)。Resolve の既存 Header basis が Entry の Home を確定し、既存 Phi がその所有を読んで carrier の End に置き換える。**入口 3 本の外側の壁が :38 → :129(`skip_ws`)へ進んだ**(拒否名は同じ)。区分 C 1 本。400 本で止まる差 0。本体 +200 |
| DL-16 | ユーザーの決定(2026-12-13)の 4 つ | 済(`f2303a8cbc`、統合 `d9235d9fb0`): C の旧 v0 `call`・`boxcall` 読み口 7 か所と Python の旧 boxcall 解析を退役(手書き v0 は拒否、承認済み)。別名の辿りを Resolve R2 の 1 つに(2→1、D-4 99 本差 0)。1 回目は lambda で値フローが無い時に `Captured` を見落とす test 1 本で止め、「不明」を捕捉として扱う形で閉じた。cfg の終わりの命令を本当の名前に(`Invoke` 888・`ReturnFault` 587 か所)。1,016 本で他の差 0。本体 −86、C raw −200。束 33(ST-9・DL-16、ST-10 は設計で止まり code 0)の締め(`a5bcf68c26`): 止まる差 0、expected 235/611/0。 |
| ST-10b | Stage1 の :43 の合流(片側は借用、片側は所有の Dynamic)。Astra の案 1 | 済(`7531cab819`、統合 `072664212c`): 通常の局所にも「値と解放の責任を同じ辺で合流」を使う。Resolve の `branch_join` 1 か所、`HomesV1::join_branch_v1` で終わる順。新しい公開名 0、持ち主 各 1→1、cleanup の旧 helper 1→0。区分 C 2 本。400 本で止まる差 0。内側は :44 の `alias`(static Text と Dynamic の合流に共通の Phi が無い)で設計停止、外側 :129 は同じ。本体 +1,069(大きい。Resolve +403・Lower +211・Loop Recipe +169・台帳 +286) |
| DL-17a | clean-6 の答えの差の記録・安全の穴・「すぐできる」 | 済(`ed9e1002a5`、統合 `32e57780cc`): 4 判断と食い違い 35 件を 6,296 本で前後観測、答えの変化 0(割れた入力 370 本は不変)。安全の穴 2 件を別 commit: `return new T(l)` の `take` に `move` が無いのを `TakeActualRequiresMove` で拒否(成功 → 拒否 1 本、明示の `move` は同じ実行)、locator の同じ key の 2 回貸しを `DuplicateSelectedKey`。持ち主 BorrowedFormalIngress 81→2・Map fact 10→1・進行状態の型 3→1・BranchPhi 3→1。825 本で他の差 0。本体 −178・test −190(見込み約 2,900 より大幅に小さい。独立の検査と拒否順を保った) |
| ST-10c | Stage1 :44(`alias`)の static Text と所有の Dynamic の合流。ユーザー承認の案 A | 済(`034cab7062`、統合 `e918e7e64d`): 公開の追加は `dynamic_materialize_borrowed.scalar.kind = "static_text"` 1 件。偽の辺で取得し所有で合流。取得の資格は Resolve の `branch_dynamic_join_v1` の証拠 1 か所(ST-10c-b で誤受理を直した)。区分 C 4 本。内側 :44→:51、外側 :129 は未到達。偽の道 20 万回 137→179 ms。本体 +1,038(大きい)。束 34(ST-10b・DL-17a・ST-10c)の締め(`9bd4fdc081`): expected 241/611/0。止まる差は物理 JSON 1 本(ST-10b が余分な Copy を 1 つ省いた。実行は同じ)で、監査で受けた |
| DL-17b | clean-6 の ④ 静的な実引数と ① Bool 条件の葉を寄せる | 済(`801b06439c`、統合 `c9b92ff861`): ④ 移し方・frame の要否・実引数の順を `prepare_original_static_source_actuals_v1` 1 か所で決める(5→1、62 本の 4 段と実行 9 本で差 0)。① Const・Copy の照合と Copy・named Count の発行を一般式と共有(各 2→1、786 本で葉の答え差 0)、条件側は短絡の範囲と行き先だけ。束 34 の整理 9 件中 5 件。1,290 本で止まる差 0。本体 −36(④ −24、① +46、整理 −58) |
| DL-17c | clean-6 の ③ Map の読みの鎖と ② lexical receiver | ③ 済(`fbaff14b3a`、統合 `cb6ae69813`): 4 経路を `MapHomeFlow` の 1 walker と規則表に(4→1)、14 入力で事実・発行・導入の差 0、567 本で止まる差 0、本体 −191。② は寄せる前に止めた: SUM だけで決めると `json-stream-aggregator` が成功 → 拒否。旧い決め方は名前ではなく MapSlot の借用証拠で正しい(混入 6 probe は全て名前付き拒否)。旧いだけ 6 本(全て EXE)・SUM だけ 35 本(EXE 0)・宛先違い 0。SUM に MapSlot の Return 証拠を渡す接続が足りない |
| DL-17d | clean-6 の ② lexical receiver の class を SUM で決める(Astra の案 D、ユーザー承認) | 済(`4ef70c022e`、統合 `9bb864d486`): 元の値を作った側が証拠を 1 回出し(MapSlot Return・field の全 writer・直接 get・Birth の代入・null を含む結果・宣言された結果)、SUM が確定。受け手 class の持ち主 4→1、広い selector/arity 走査を退役。479×4 段で宛先違い 0、新規確定 18,032 段行、区分 C 5 本。受けた未解決化は Normal 辺の届かない read 2 と未初期化の field 1。Stage1 0.84 倍。本体 +259(証拠 +317、切替えと整理 −58)、test +23 |
| DL-17e | DL-17d の後退の直しと証拠の正規化(close-35、Astra の案 D、残る増分はユーザーが例外で承認) | 済(`18a8ade1ae`、統合 `f657fe029b`): close-35 の 33 入力(成功→拒否 9 を含む)を戻した。「結果を今要求できるか」を元の取得の判定 1 つにし、一律の条件を消した。元 Call の照合 12→1(借用 4 点の型 1)、受け手の read 2→1、Call 結果→SUM の変換 1、完了順 2→1、Map Get の発行は CoSeal ごとに 1。全 Null の static の到達を {Null} に精密化。毎回全コーパスで未承認差 0、Stage1 1.00 倍。本体 +327、test +12(DL-17d と合わせ +586 は「SUM で受け手を決める」機能の例外) |
| DL-17f | DL-17e で残った既存の重複の整理(付録 2026-12-14) | 済(`b96ca777ab`、統合 `3fff1e9e5f`): object 結果の資格の site・key 照合を `object_return_loan.rs` の 1 か所へ(手書きの同時照合 16→4、残りは別種の独立検査)。nullable の 2 か所は元 Call の 4 点を借りる。Map payload の調査は CoSeal ごとに 1 回(観測で 2→1・17→1)。呼ぶ側の拒否名・位置は不変、全コーパス差 0。本体 +93(Map の寿命の引き回し)、test +67。資格は receiver を持たないので 4 点の型へ移さない |
| ST-11 | Stage1 の壁 A(`using_collector_box.hako:51`): 合流後の局所を static の実引数に貸す(Astra 2026-12-14 §2) | 済(`050a449c53`、統合 `25ef928728`): 零使用の `emit_registry_only_arraymap` を退役(dump の壁が B Map → B Text)。局所の到達値の読みを 2→1、Resolve の読取位置・束縛・到達値・支えを既存の static 引数計画へ。元の種類のまま貸し、`:50` から Text は決めない。短絡と後続 Fault の EXE 2 本。全コーパスの差は後の壁への移動だけ。本線の EXE 側の壁は `:51` → `:54` の Binary(W-4b)。本体 +99 |
| ST-12 | 壁 B Text(`func_scanner.hako:626`)の受理 | 止めた(公開 ABI が要る): 普通の ArrayBox を関数の外へ渡す表し方が無い。Astra 2026-12-14 の答え: 12/10 の counted Box に Array を足し、返す・貸して書く・代入で共有を 1 つの参照で通す(公開の変更 A〜F、ユーザーの承認待ち)。code の変更 0 |
| ST-14 | Stage1 `using_collector_box.hako:54–55` の `repeated-walk-drift` | 済(`f3bf24653a`、統合 `78b5466c14`): 短絡の条件と呼び出しの一覧で同じ実引数を 2 回準備していたのを 1 本に(2→1)。`>=` の型の表を既存の checked 比較の契約へ(2→1)。既存の `dynamic_carrier_sub_i64` で公開名 0。縮約 2 本は直接 EXE と再リンクで一致。全コーパスは後の壁への移動だけ、既知の赤 1 本が成功(台帳 55→54)。本線の EXE 側の壁は `:129` の `skip_ws(line, 0)`。本体 +55 |
| ST-15 | Stage1 `using_collector_box.hako:129` loop の後の `skip_ws(line, 0)` | 済(`6bcc7c80fb`、統合 `c0ce69b2f9`): 条件から借りる Phi の分類を発行と検証で 1 か所に(2→1)。縮約 3 本(0 周・空の末尾・後続 Fault)は直接 EXE と再リンクで一致、全コーパス差 0。壁は動かず: 本当の原因は `:62` の分岐の両腕で `name`/`path` を逆の順に取得し、合流で後始末の順が 1 列にならない事(`Body(6)` が閉じない)。設計は Astra へ。本体 +15 |
| ST-16 | Stage1 `using_collector_box.hako:68` 引数の中の一時値(Astra 2026-12-14 第 1 回) | 済(`3b04ba2674`): 引数の Normal 列の組み立てを 2→1。子の End を次の引数より前に置き、Fault の残りは実際に試みた位置から数える(先頭一致の仮定を外した)。縮約 3 本は直接 EXE と再リンクで exit 1・0・0、短絡で右辺 0 回、注入 Fault も一致。`q2` の公開 JSON は全バイト一致。全コーパスは `json_query` 1 本が後の壁(10 行→11 行)へ。本線は `:129` のまま。本体 +95 |
| ST-17 | Stage1 `using_collector_box.hako:64–69` 合流した Dynamic carrier の別名(ST-17〜17g、Astra の SSOT レビュー 3 回) | 済(`be490ac688`、統合 `900a285678`): 合流の値は SSA `merge_branch_bindings` の 1 つ(観測者の書き戻しを削除)。入口で無条件に定義済みの値は同値 PHI を作らない。Dynamic の別名と Home 更新は各 1。C は所有する Text だけで順を見る。縮約 5 本は直接 EXE と再リンクで一致。正例化 4 本(`parse_if` など)。本体 +888(累計、機能として計上) |
| AB-1 | 配列 A・B(ユーザー承認 2026-12-14、AB-1〜1g・PM-Array-1〜2c、Astra の SSOT レビュー 3 回) | 済(`9011945c79`、統合 `3bf3a7e9c6`): 閉じた組だけ Resolve で 1 回決めて direct counted へ(配置の持ち主 2→1)。公開 v2 に `array_new`・`counted_box_release` を足し、失った公開出力 2 本を回復、保存した種だけで同じ EXE。出口で取得済みの counted を落とす時は site 付きで止める(hp2)。counted の証明の要求は最後の Verify 1 つ(3→1)。全件 6,300 は許可の表どおり。`src` 本体 +1,555 |
| AB-1h | AB-1 の後の整理(Astra `ab1-ssot` §2・§3、振る舞いの差 0) | 済(`08abd48913`): 10 項目。本番の witness 集計 3→0(test へ)、成果物の strict 最終 Verify 2→1、invoke の枠 4→1、綴りの文字列渡し 3→0、検査の開始条件・署名の条件・Fault の極性の走査 2→1、投影の判定 4→1、`portable_string`→`public_seed_profile`。全件の差 0。`src` 本体 −53(test への移動を除くと +133)、main `f84ab67618` から +1,502。`Legacy` と witness の test の退役は HMI T0 の fixture の判断待ち |
| ST-17h | ST-17 の後の整理(振る舞いの差 0) | 済(`e377723e63`): 分岐と短絡の合流を `join_branch_bindings_v1` と 1 つの receipt に(書き手 2→1)。C の carrier の保留・保持の問い 5→1、mask の走査 3→1、Phi の判定と根の式 4→1。定義の索引と Phi の照合は ST-17d で済、来歴の 2 つは問いが違うので残す、typed slot は公開 JSON に出るので残す。全件の差 0。`src` 本体 +15、main `f84ab67618` から +1,517。3 行を RN-1 へ |
| PR-1c | compile の条件を出力の選び方から切り離す(Astra `pr-1a` §4、振る舞いの差 0) | 済(`01652d754b`): MIR mode は出力の前に対象の集合(AllSource / ClosedApp)と object store を request に 1 回決める(出力が compile に効く所 2→0)。表示 3→1。flag は足さない。PR-1a で失う 230 件のうち、集合で説明できるのは 1 件、出口などの証明不足 225 件、Bool の結果 ABI 4 件。`src` 本体 +59、main `f84ab67618` から +1,576 |
| VR-1 | `--verify` は、全部の出口の所有を確かめた時だけ合格の印を出す(Astra `pr-1a2` §3・§4、出力の差 0) | 済(`0015bf7b9d`): 出口の検証が owner ごとに「確かめた/未確認(出口・理由)」を残し、仕上げで関数ごとに 1 つの結果にまとめる。表示は読むだけ。未確認は別の文と理由。道具は `verified=false` の区分。合格の印→未確認 1,440/6,300。230 件の実測 V1・U188・C41(V は `d4_ptr`、手で q06・e6 も違反)。`src` 本体 +263、累計 +1,839 |
| XR-1 | EXE の道の選択を、コンパイラの最終確定段の 1 か所にまとめる(Astra `rn-3b` §1–§3、振る舞いの差 0) | 済(`fb8c967b8d`、commit では PX-1): `selected_consumer_v1` が互換 / V4 / static-v2 / 待ち / 無しを 1 回選び、最終段と host は読むだけ。選ぶ所 9→1、印の読み直し 6→0。全 6,300 本で EXE の道は同じ(V4 2,467・互換 125・static-v2 24)。選び方の中身は不変(証拠に結ぶのは RN-3b の載せ直し)。`src` 本体 +50、累計 +1,889 |
| XR-2 | V4 が Fault の枠の無い root を受ける(ユーザー決定 2026-12-15、Astra `rn-3b` §2) | 済(`4f221c61c6`、commit では PX-2): 枠を名指す行も Fault の site も無い root だけを受け、プロセスの入口で枠を 1 回初期化する。重複・欠落・未定義は従来の名前で拒否。保存した枠の無い種 45/45 が基準と一致、終了値 0・255・−1・256 も枠ありと同じ。main と同じ入力は差 0。C +17、Rust 0 |
| XR-3a | null 比較の結果を Resolve が確定し、互換の EXE が転記する(Astra `xr-3` §5 先行 1・2、道は不変) | 済(`3bc3421283`): 相手が確実に null でない I64・Bool の時、`==` は偽・`!=` は真。最終 MIR と照合してから互換の EXE と物理 dump が Bool の定数で書く。公開 JSON・道・種・拒否は不変。仕様どおりに直った 9 件(null-distinct 8・s05)。s06(`local x = false`)は Bool の直値の producer が無く未解決。`src` 本体 +458 |
| XR-3b | 局所書込みの能力の検査の失敗を「互換のまま」と読み替える所を、型の付いた答えにする(Astra `xr-3` §1・§3) | 済(`1076d54d95`): `local_slot_fit_v1` が要求なし / Ready / Outside / Err を 1 か所で答え、検査と view の結び付けが読む。読み替える所 1→0、破損はそのまま返す。corpus の局所契約 7 本は全部 Ready、Err 0。全件差 0。残り: 契約の検査が 2 回回る、結び付けがまだ route を書き換える(次の一本化で)。`src` 本体 +82 |
| XR-3c | 道の確定を `selected_consumer_v1` に集め、各担当は事実だけを返す(Astra `xr-3` §4) | 済(`3776750f62`): view は route を保存せず、行の観測・handoff・`LocalSlotFitV1`・admission の事実だけを持つ。route の途中の代入・上書き 3→0、選択の結果を前提に証拠を読む循環 2→0。局所書込みの検査は 1 回に。互換の早い戻りは残した(外すと互換の 125 本に strict Verify が掛かるので先に測る)。全件差 0。行 ±0 |
| BO-1 | Bool の順序の比較を仕様どおり断る(ユーザーの決定 2026-12-15、`types.md` §4.2) | 済(`99950d1e85`): 判断は `comparison_domain_verdict_v1` の 1 か所。種類が確定した Bool の `< <= > >=`(Bool と他の組も)を、使われるかに関わらず `comparison/operand-domain-unsupported` で断る。成功→拒否 12 本(bool-lt/ge 4、matrix-bool-if 4・-local 4)、他の差 0。残り: root flow の無い関数の局所どうしは未対応。`src` 本体 +203 |
| XR-3e | 条件の算術を演算子の一覧でなく整数の演算の法則で決め、Div・Mod の条件の証拠を発行まで運ぶ | 済(`37de66c650`): 条件の選択と書き手の一覧 2→0、正の除数の証明 2→1(`proven_positive_divisor_v1`、選択・評価・発行が読む)。道は不変、(C) 1(div-condition-selected が V4 で 7)、(E) 0。残り: div-condition に使われない葉の定数が 3 つ増える、`home_expression_operations.rs` の外側の一覧。`src` 本体 +19 |
| XR-4b | null 比較の照合を計算した整数と Bool の直値まで届かせる(XR-3a の退行の直し、Astra `xr-4`) | 済(`20c9d0f7a4`): 計算した整数は、元と派生の照合が貸す行に結び付く時だけ通る。`local x = 5 - 1` の後の `== null` が 2 に戻り、`a - 3` は PX-2 の誤り 1 も 2 に。s06 は 6→5。Bool の直値の producer で `copy` の Bool が仕様どおり接続(c02、exit 1)。左右の観測 2→1、競合は `emission-conflict` の Err。`src` 本体 +113 |
| XR-4a | 互換の早い戻りを配置の後の流れに合流(Astra `xr-4`) | 済(`c7831dd823`): 互換の module も strict Verify・handoff・局所書込みの束ねを 1 回通ってから `ExplicitCompatibility` で出る。互換を決める所 2→1、strict Verify 2→1、同じ module の 2 回目 0。配置の前の候補の問いを退役。差 0、道 V4 2,465 / compat 121 / static-v2 24 不変、互換 131 本の EXE 14.26→14.17 秒。監査で既存の誤りを発見: 条件の中の 0 による Div・Mod が通って未定義の値を返す(PX-2 でも同じ)。`src` 本体 −37 |
| XR-4c | Bool の順序の判定を Resolve の関数ごとの 1 つの記録に(Astra `xr-4`) | 済(`699c93f2bf`): 比較の site ごとの判定を `ComparisonDomainRecordV1` が持つ。拾う所 3→1(近い文・親・直値の走査し直しを退役、guard で数える)。局所の種類をソースから先に読み、root の流れが無い関数の局所どうしの Bool の順序も断る(BO-1 の決定の残り)。全件の差 0、道不変。`a = 3` と再代入した局所の誤った Bool の拒否が消え dump は成功。残り: 呼ばれない static box、記録を関数ごとに 1 回、比較の種類の一覧。`src` 本体 +101 |
| DV-1 | Integer の Div・Mod は除数が正と証明できる時だけ書く(ユーザーの決定 2026-12-15、仕様どおり断る) | 済(`d4310face9`、1・1b・1c): 汎用の道は Resolve の site ごとの除数の証明がある時だけ書き、無ければ `scalar-original/divisor-unproven`。条件の中の `/ 0`・`% 0` の誤った値が消えた。field 書きも同じ証明(`15 % 8` は V4 27)。Float は不変。正かを決める所 3→2。全件: 証明できない除数の dump だけの喪失 11(承認)、名前 5。道不変。監査で `not` の下の正の除数の喪失を見つけ 1c で回復 |
| FL-1 | 小数の誤った EXE を止める(ユーザーの決定 2026-12-15、FL-2 まで EXE は未対応) | 済(`d772acfb84`): 完成 MIR で Float の operand を計算する最初の binary・compare・unary を、artifact の道の strict Verify の直後に `float-execution/unsupported` で断る(operand の型で決めるので Integer と書かれた `a / 2.0` も)。C の compat の prescan も `f64` の定数で断る。運ぶだけの Float は断らない。dump・公開 JSON は不変。main で小数を正しく運ぶ EXE は 0 本。全件の差 0、道不変。監査: 近い形 18 本の dump は同じ、`a < 6.5` など偶然・誤答の EXE だけが拒否に |
| XR-4d | 枠の要らない program では片付けの座標が空でも受ける(Astra `xr-4` §4) | 済(`a852363151`、4d・4d-b): 「命令が枠に属するか」を `MirInstruction::requires_fault_frame_v1` の 1 つにし、Verify と compiled entry が読む(前は compiled entry が座標の有無で代わりに決めていた)。C の `lv4_needs_fault_frame` は物理 JSON の独立の照合として残す。全件: 使われない Box の birth にだけ枠がある `return 1`・`return 0` の 2 本が拒否→V4 で正しい値(私の判断で承認)。他の差 0。道 V4 2,465→2,467。監査: 近い形 7 本で同じ種類だけが成功に(`a / 2 == 3` は 4、`return 300` は仕様どおり 70) |
| XR-4e | program 全体が V4 で作れるかを 1 つの答え Fit で記録(Astra `xr-4` §1) | 済(`2bdc3b54cf`): `FitV1 { Ready, Outside { site, requirement } }` を配置後の同じ module・handoff・strict Verify と既存の物理の投影から作る(2 つ目の投影なし)。admission を選択と契約に分けた。選ぶ道は不変、全件の差 0。V4 2,467 は全部 Ready、compat 121 は Ready 73・Outside 47・Err 1、static-v2 24 は Ready 20・Outside 4。物理 dump +2.5%。未達: Outside の後ろの契約の検証(4f の前に扱う) |
| XR-4f-1 | Fit の検証の整理(Astra `xr-4f` §3・§5)。選ぶ道は不変 | 済(`bba1b4ce58`): 断る持ち主が「型の付いた不足」か「破損」を直接返す(view の可変の印を廃止)。証拠の無い呼出・field は破損。投影は不足を集めて続け、破損ならすぐ Err。admission の契約は Fit の入口で 1 回。全件の差 0、道不変、Ready 数不変。Fit の Err 40→33(7 本は V4 に無い能力として Outside に)。残り: 不足のある Outside の入口・ABI・片付けの検査、admission の root の結果の後ろ(4f の切替の前に扱う) |
| XR-4f | 選ぶ道を Fit の答えと呼び手の runtime の明示で 1 回だけ決める(Astra `xr-4f` §1・§2) | 済(`fd1eb56782`、4f・4f-b): Ready で runtime 明示なら Fit の input で V4(再投影なし)、他は旧の持ち主が自分の契約を確かめる。道 V4 2,467→2,561、compat 121→48、static-v2 24→4。出力・exit は不変。`main_noprefix_unused` が拒否→V4 0(私の判断。全定義の戻りの契約は strict Verify が検証、test あり)。runtime を省いた全件は差 0。4h-a の 1 行は 4g の後。残り: 配置前の読み、view 2 回、`route()` と選択の並び、host の再投影の枝 |
| XR-4g | runtime 省略の選択を枠に頼らない形に(Astra `xr-4g`)+ (a) + 4h-a の 1 行 | 済(`d538b0c631`、4g・4g0・4g0-b): 省略時の Ready は compat の入力を lane で 1 回準備(完成/対象外/破損)、対象外は「runtime の明示が要る」。(a) で I64・Bool に確定する局所の初期化は枠不要(枠 1→0 が 64)。sub-local の Sub 2→1。全件 (E) 0、V4 2,561→2,565。省略時の C(e05・c02 など、明示時と同じ値)と D(明示すれば成功する 3 本)は私の判断で承認。compat の受理を決める所 3→1 |
| RN-1 | 右辺の計画と実引数の準備を 1 回に、(b)、観測先の移し替え(Astra `rn-next` §5 第 1 回) | 済(`80f3162e54`): Local の文で右辺の計画と実引数を 1 回だけ準備し、式全体の側の作り直しと 2 度目の準備を削除(計画を作る所 2→1)。(b) 発行済みの検査付き field 読みの Normal の結果を照合して貸す。旧 test 11 件のうち 7 件を源の在庫の観測へ。局所の初期化の Add を見る 4 件(8・13・15・16)は第 4 回で評価ができてから移す。全件の差 0、道不変 |
| RN-2 | (c) 成功の出口ごとの登録(Astra `rn-next` §5 第 2 回) | 済(`baaba77b90`): 出口ごとの実行済みを R の `executed_prefixes_v1` 1 か所で決め、入れ子の Loop の内部 return は実行済みの子だけ。選ばれた初期化をどの成功の出口も実行しない時は、古い道へ戻さず出口の行の最初の不足(site 付き)で関数を閉じる。比較の法の記録を文ごと→関数ごとに 1 回、拒否は最初の文より前。拒否→成功・成功→拒否 0、名前だけの差(汎用→具体・site 付き)、道不変 |
| RN-3 | 比較の後の仮引数の読みを共通の評価へ(Astra `rn-next` §5 第 3 回) | 済(`31df586956`): 台帳の比較の guard は、使いの全部の経路を囲む列の前にある時だけ支配(前の文の枝・Loop の本体の中は支配しない)。`CheckedAddOperand` は仮引数そのものの束縛だけ(別名 `local y = bin` の `y + 3` は除く、ユーザー承認 2026-12-16、手の 1 本の未確認 dump だけ拒否へ)。台帳が真を答える読みを評価の `Scalar` の葉にし、既存の Entry と Copy で貸す。main では働かず全件の差 0、第 4 回の切替で旧 Loop 9 件が評価に入る見込み |
| RN-4 | 局所の算術を評価 1 か所へ切替(Astra `rn-next` §5 第 4 回、`rn-4d`〜`rn-4f`) | 済(`8d089c5e4a`): 局所の算術の根は式全体の評価が 1 回だけ選び、選んだ後は元の site で閉じる(再試行・旧判定・B29 を削除)。if は親の分岐を腕の前に出す。公開した整数の結果は LocalSSA が作り直さず再利用。計算済みの I64 と null の比較は同じ初期化の packet で照合。負の既定値は整数の出所。承認の差: 成功→拒否 2、拒否→成功 27(値は正しい)、`bin_size` 変種の受理 |
| NR-7 | 完成した値の Copy の鎖の検査を 1 つに(Astra `nr` §5) | 済(`3ed656e011`): 各段の定義・順序・支配・循環の検査は `copy_chain_to_root_at` 1 か所、根の規則(整数の Const、比較の根の命令)だけを使う側に残す。Scalar の派生 Add の許容と公開の時の再絞り込みを削除。RN-4 から差 0、`src/mir` 本体 −35 |
| NR-8 | 式の計画の field の根拠を 1 回で求める(Astra `nr` §3、`nr8`) | 済(`495fad346f`): Homes と移管済みの子は `with_source_field_basis_v1` 1 か所、return は確かめた評価をその呼出にだけ貸す。用途の enum は実測で本体 +81 のため入れず、7 欄と排他の検査 1 を維持。print の委譲を削除。NR-7 から差 0、本体 −14 |
| NR-9 | Resolve の参照の確かめを 1 回に(Astra `nr` §4) | 済(`b1547a6e11`): 初期化・再代入・引数の完成直後の網羅の確かめは各 2→1(評価器、alias-null は生成時に 1 回)。引数の参照位置と束縛の照合 3→1、一時 map 3 つを 1 つの列に(群と node の順を保つ)。`matches_node` は前段に残す。NR-8 から差 0、本体 −8 |
| NR-10 | Lower の発行と Text の根の用意を 1 つに(Astra `nr` §4) | 済(`bdaaafc187`): 引数も共通の `emit_with_text_root_v1` を使い、写し 2→1。束縛の書き込みの引数 frame は slice、使われない `None` の分岐を削除。`inherited` と `prior_home_unwind` は別のまま、site・End・設置・Fault の後始末は親に残す。全経路の解放の順を含め NR-9 から差 0、本体 −21 |
| VR-2a | 証明できた普通の Box の出口違反を共通の最終 Verify の失敗に(Astra `vr-2`・`vr2b` §4) | 済(`28a9d8bbe0`): 既存の Home の検証器を台帳の owner の行で使い、証明できた `MissingDispositionAtExit` だけを V に、足りない時は未確認のまま。調査・物理と EXE・公開 JSON の最後の MIR に接続。`--verify` は非ゼロ、dump は同じ本文を 1 回。ユーザー承認(2026-12-17): `d4_ptr`・`y-nullable` の診断の成功→拒否(比較の後に Box の解放を作らない生成の誤り、直しは別回)。本体 +242 |
| VR-2L | 局所の初期化の根の比較を評価して Bool を置く(Astra `vr2l`) | 済(`d1a465870c`): 直接の Home・保存済み null の読みの証拠を両用途で 1 つ、組の許可を共通の走査で 1 回、Bool は既存の初期化へ。Home の寿命は動かさない。`d4_ptr`・`y-nullable` ほかの解放漏れが消え、各経路で Home は 1 回だけ終わる。成功→拒否 0、`a == null` 等が EXE で成功。EXE の多くは次の段(unsupported-cohort)で未完。本体 +267 |
| VR-2b-1 | Birth の移譲を仕上げ済みの台帳から最終 Verify へ(Astra `vr2c` §4) | 済(`c5c962ec5f`): 移譲の法則と Birth relation の照合を 1 つずつにして物理・seal と共用、表は `finished_birth_takes_v1` で 1 回発行、走査は Birth の Normal でだけ移す。旧 72 本の全部に表が届き、診断 65・成果物 69 本が最後まで確認済み、残りは String の証拠・field 読みの Copy・2 段の Copy。差 0、本体 +158 |
| VR-2b-2 | 2 段の Copy を同じ持ち分として別名の表へ(Astra `vr2c`・`vr2b2`) | 調べで止めて保留: 5 本とも同じ持ち分を示す source の証拠が無い。局所の handle の別名は、Resolve で持ち分と使う区間を扱う回に絞って再開(本体 +135〜300 の見込み)。`k3`(move の後に別名を読む)は境界の例として今の未確定と既存の拒否のまま |
| VR-2b-3 | 通常の take の契約を最終 Verify へ(Astra `vr2b2` §4) | 済(`971ee54de9`): take の表と move の frame を成果物と同じ根拠から 1 回取り、取れない行は None。呼び側は Home の走査、所有の入口を持つ受け側は既存の入口の SSA 検証、NoHomes は合格にしない。裸の take 85 本は成果物の段で呼び側・受け側とも確認済み。差 0、本体 +215。物理 dump の +3% は MF-1 の測りで再現せず(組み立てと走査は合わせて 0.1% 未満、命令の数 −0.19%)、機械の揺れと判断 |
| PR-1b-0 | 文字列の切り出しの最適化が、まだ使う値の定義を消す誤りを直す(Astra `pr1b` §4) | 済(`a76f62a08b`): `InsertMidSubstring` の計画専用の削除の表を外し、外側の使用だけを書き換え、削除は既存の DCE と再集計の整理に任せる。通常のモードで片を後でも使う 3 形が未定義の値の拒否→成功(値は正しい)。常に偽だった test の filter を直す。全件の差 0、本体 −5。モードの分岐は PR-1b で外す |
| PR-1b | MIR の変換が出力のモードを見ない(Astra `pr1b` §1・§3) | 済(`c46a2f22bb`): `simplify_cfg` と文字列の切り出しの emit 専用の分岐を削除し、`src/mir` でモードを読む所 2→0。emit の出力は全入力で通常のコンパイルと同じに(A〜D・H の公開 JSON がそろう、I6 の中継ぎ PHI が消える)。通常のモード・公開 783・種・全部の比べは差 0。入口・env・flag・.hako は変えない。本体 −34 |
| PR-2-0 | 同じ view を選ぶ分岐と封印の手順の写しを消す(Astra `pr2` §2 の 0・§3) | 済(`8c851b8bd9`): `try_new` へ転送するだけの入口と選ぶ分岐 3 を削除(view の生成の入口 2→1)。封印の末尾 `seal → take` 3→1、保持済みの診断と文書の `finish → 出口の行 → seal → take` 2→1、成果物の追加の検査は残す。差 0、PR-1a の対象 169 本のまま、本体 −49 |
| PR-2-1 | 完成後の検証の結果と証明を 1 つの値に(Astra `pr2` §2 の 1) | 済(`f254b2bbce`): `FinalVerificationV1` が完成 module・封印した root・出口の行・結果を持ち、外から作れない。組み立て 3→1、coverage を作る所 5→1、view は自分の module と root の検証だけを受ける。診断の表示は `compile` の借用の中へ。差 0、169 本のまま。本体 +115(見込み −30〜+30 を超えた。型の値の新しい file の分) |
| PR-2-2 | 単独の dump も完成 MIR の証明を借りて表示(PR-1a、Astra `pr2` §2 の 2) | 済(`f8169189fe`): module を返さない dump の道で、台帳の take・名前付き配列の義務・確かめて読む field・保存された受け手を root に残し、root の下で 1 回表示。裸の API の拒否は残す(保持は bool でなく `WitnessRetentionV1`)。169→12 本、157 本は本文・合格の印・未確認の行が EXE と一緒の時と同じ。単独の成功 2,803 本と他の段は差 0。本体 +107 |
| PR-2-3 | 配置の後の最終の view を 1 回だけ作り、host の再投影を消す(XR-4f の残り、Astra `pr2` §2 の 3) | 済(`b1de3c9383`): 最終の view の構築 2→1、Fit は profile と dispatch だけを足す。道が渡す view は全部 Fit の答えを持ち、host の再投影の枝 1→0。道の数・拒否の順・全部の段は差 0、本体 −19。残り: 再投影だけが使った発行の関数 3 つが `#[cfg(test)]`(test を道に移して削除)、Fit が Outside の時の旧い道の片付けの検査は PR-3 の退役まで今のまま |
| PR-2-4 | 公開できるかの判定を文書の入口の 1 か所へ(Astra `pr2` §2 の 4) | 済(`5c23246554`): 選んだ `TransportV1` を root と emitter に渡し root の bool 2 つを削除、`select` の呼出し 3→1。命令の種類・Phi の型・値の型の検査を、行を書く所の 1 回に(散った判断 3 群→1)。先に報告する Invoke の拒否は順を保つ。全入力の公開 JSON の終了値・バイト・stderr と全部の段は差 0、本体 −13 |
| PR-2-5 | writer は選んだ形式の表記で書くだけ(Astra `pr2` §2 の 5) | 済(`67e5a0b464`): writer が JSON の値から種かを読み直すのをやめ、root が文書と `TransportV1` を一緒に返す(writer の判断 1→0)。結果の投影は文書の側へ、完成 module の 2 回目の refresh を削除、表記を作る所 2→1、harness の入口の本体 3→1。全入力の公開 JSON・物理の file・種・全部の段は差 0、本体 −9 |
| PR-2-6 | 箱の定義と作成を一般の公開 MIR へ(Astra `pr26`、ユーザー承認 2026-12-18) | 決定: 箱を使う文書だけ `canonical_transport_v1.version: 3`(外側の schema 1.0 と v1・v2 の文書・種のバイトは不変)。v3 は必須の `object_definitions`(元の宣言番号・名前・`numeric_no_hook`・宣言順の欄 name/type/weak)を持ち、型に `string` と箱の handle を許す。v3 は確かめ・閲覧用で実行の種は v2 のまま。5 つの op は物理と同じ意味。読む側は既存の Home の走査に閉じた箱の入口を足す。順: 6a-1 → 6b-1 → 6a-2 → 6b-2 |
| PR-2-U | 公開 MIR JSON を v3 の 1 つに統一(Astra `v3u`、ユーザー承認 2026-12-18) | 決定: 新しく書く公開形式は外側 1.0・内側 v3 の 1 つ。`object_definitions` は常に必須で、箱が無ければ `[]`(省略と空の 2 通りは作らない)。版は読み方だけ、実行の可否は保存した文書の独立の検証、種への昇格は自己ビルドの確かめで分ける。順: v1 を移す → v2 相当の読みと種の検査の分離 → Generic を契約ごとに(PR-3 と一緒)→ 形式の選択を削除。新しい種を v3 にするのは別に承認(旧 v2 の読みと保存 45 本は残す案)。8〜11 回の見込み |
| SEED-V3 | 新しい種を v3 にする時期(Astra `seedv3`、ユーザー承認 2026-12-21) | 決定: 2 段に分ける。(1) 既定の出力は v2 のまま、実行できるかを版でなく文書の中身で 1 か所で決める(`seed-version` の拒否を外すだけの形は採らない)。(2) AW-2d の後の独立した回で、224 本を v3 で出し直し、直接 EXE・保存 v2・保存 v3 の結果を照合し、説明できない差が無ければ新しい種を v3 に切り替える。A29 と同じ回にしない。v2 の読みと保存 45 本は残す。新しい公開名 0 |
| SEED-V3a | 保存した文書の読みと実行の条件を分け、実行できるかを中身で 1 か所で決める(Astra `seedv3` 案 (d)) | 済(`2ecf260a2d`): 決める所 5 → 持ち主 1 つ(`SeedAdmissionV1`)。文書全体の段(関数 1 つ・`main`・定義 0・v3 の宣言の表が空)、関数の段(相対 path・`supports`・scalar)、確かめた 1 関数の封。関数ごとの root の上書きを消し、余分な関数の文書は文書ごと拒否。v3 の実行は持ち主の版の 1 行で拒否のまま(SEED-V3b で外す)。既定の出力・範囲は同じで、全部の比べの差 0。src 本体 +97・test +62 |
| close-46 | 束 46 の締め⑨(AW-2c・AW-2c2・SEED-V3a)。基点は束 45 の記録を `--check-base` で使い回し(3 つの plan とも適格)、候補も同じ root | 済(候補 `8ef739e4f0`): 止まる種類の差 0。差は受け入れ済みの 23 本と入力ごとに一致し、ほかは契約の `.hako` の anchor のずれ 1 本。経路 V4 2,693 → 2,694・static-v2 6 → 5。expected の match 285 → 297。GR-1 の数は同じ。`--verify` の目録を今回から記録(全コーパス:通った 1,413・所有の確認が未完 1,567・違反 27 入力・前で拒否 3,293)。src 本体 +792・test +489 |
| AW-2d | V4 に移った配列の入力の公開 MIR JSON を、読み取りと表示まで書く(メンテナ承認 2026-12-21:`array_count_read` を足し、配列を持つ公開の出力を v3 へ) | 済(`3f6fc575da`): 範囲の 28 → 1(残る 1 本は Text の値の書き込み)。読み取りの綴りを encoder 1 つに、版ごとの Invoke の受け入れの判定 2 → 1。v3 の文法が確保・解放・書き込み・2 つの読み取り・表示を読む。拒否 → 成功 27、AW-I0 は v1 → v3、具体的な名前どうしの移動 142。種の範囲・物理・EXE は同じ。v1 の配列の行は内部の読み手が使うので残す。src 本体 +142・test +265 |
| SEED-V3b | 224 本の比べの後、plugin なしの種の新しい出力を v3 へ(案 (d) の 2 段目、比べが通った時だけ) | 済(`ac0565a7ea`): 比べは全項目合格(224/224 で直接・保存 v2・保存 v3 の実行が同じ、文書のバイトは再現、旧 backend は v3 を拒否、Fault 12 件)。入口は v2・v3 を中身で決め、v1 は閲覧だけ。書く側の版の結び付き 11 → 0(中身から 1 回決める)。plugin の root と内部の読み手 4 入口は v2 のまま。保存 45 本・69 行は同じ。v3 の fixture 68 行。src 本体 +65・test +23 |
| MC-1 | 形で意味を決め直す所(G-1 の 2 つの数)を、上流の答えを読む形・持ち主 1 つにして下げる(機能は足さない) | 済(`263906e2af`): 長さの比べ 224 → 209、スライスの形 230 → 207(baseline も同じ commit で下げた)。forest の 1 つの root を読み、通らない拒否の枝 22 と variant 2 つを消した。静的な呼び出しは解決済み key の arity を読む(12)。corridor の判定 2 組を持ち主 1 つに。包み直し 0。全コーパスの差 0、単体 OBJ も同じ。残る (d) 407 は名簿(RN-3 で 117)。src/mir 本体 −53・test −10 |
| close-47 | 束 47 の締め⑩(AW-2d・SEED-V3b・MC-1)。基点は束 46 の記録を `--check-base` で使い回し(3 つの plan とも適格)、候補も同じ root | 済(候補 `4238aff645`): 止まる種類の差 0。差 394 本は全部公開 JSON で、AW-2d 170・SEED-V3b 224・MC-1 0 の名簿と入力ごとに一致。物理・EXE・実行・単体 OBJ は同じ。経路 V4 2,694・compat 17・static-v2 5 は同じ。`--verify` の目録は束 46 と同じ。G-1 224・230 → 209・207。src 本体 +154・src/mir +11 |
| SR-2a | Script の root が App Main と同じ walk を通れるよう、lowering の入力を owner の core で持つ(案 A、振る舞いの差 0) | 済(`9f2d49efed`): `ResolvedFunctionLoweringInputV1` → `ResolvedOwnerLoweringInputV1`(欄 `core`)。包みの読み 59 → 1(core に移し `Deref`)、Script の写し 4 → 0、包みを要求する所 40 → 8(残りは callable が意味の所)。全コーパス・単体 OBJ・保存・種の差 0。src/mir 本体 −133・test −39。completion の切り出しと Script の観測は SR-2a3 へ |
| SR-2a3 | Script の root の入力を作り、owner の completion で観測する(振る舞いの差 0) | 済(`58dd13e682`): Script の root の入力・source view を関数と共通の作る所から作る(違いは owner の引き当てだけ)。completion の owner の確かめを semantic owner に。空・2 要素・配列なしの観測は、walk が配列の元の答え無しで未完(解放なしとは読まない)。core の impl を 1 つに。closure の切り出しは batch の行に縛られるので行わず。差 0。src/mir 本体 +32・test +213 |
| SR-2b | Script の root の配列の元と出口を、root に中立な読みと frame の port で受ける(上流だけ、振る舞いの差 0) | 途中まで済(`91698f0071`): 配列の元の選択を `OwnerSourceReadsV1` で読む(callable の view は守りだけ)。本体の直下の順を関数・Script 共通に。forest の owner の比べ 9 → 1。Home の walk が literal の文を覆う。確保・LiteralAppend・末端の出口が owner と `RootExitFramePortV1` を受ける。差 0。src/mir 本体 +50・test +103(SR-2 通し −51)。末尾の値の通し方と parser の box の範囲は次の回 |
| SR-2c | 本体の末端の値を呼び手の意味つきで記録し、parser の box の範囲を Program の source の貸し出しに載せる(振る舞いの差 0) | 途中まで済(`4625c5e739`): 台帳の末端の記録を「返す値の生む命令」と `BodyEndValueV1`(callable は Unit、検査は同じ強さ)に。差 0。src/mir 本体 +27(SR-2 通し −24)。Script の配列 2 本の移行は止めた: `return` の無い本体の末端の出口が公開まで通らない(App Main も同じ。配列なしの `main` も断られる)。SR-2d で App Main、SR-2e で Script |
| SR-2d | `return` の無い App Main を、普通の Unit の callable と同じ末端の出口で公開まで通す | 済(`c9c46e8812`): 整数・print・配列・`new`・空・`main(): void` が EXE で exit 0。値の無い `return` の root も V4 と C が受ける(公開の名前は不変)。`all_exits_ready` → `explicit_exits_only_ready`(末端を含む問いは `root_home_flow_ready_v1`)。拒否 → 成功 4 本(値は期待どおり)、名前の移動 1 本、ほかは差 0。src/mir 本体 +58・test +163。Map を持つ形は断りのまま。Script は SR-2e |
| SR-2e2 | Script の末尾を source の seal で 1 回だけ選び、WorkPlan は実行列へ写すだけにする(差 0) | 済(`78f93bf025`): 選び直しと `executable` の欄を削除。root の観測は証拠の破損を能力の不足と読まない。末尾の固定入力 10 本を追加(全部 static-v2)。src/mir 本体 +28・test +72(SR-2 通し +62)。先に作った移行の候補 SR-2e(`c762a184ad`)は入れていない: 末尾が Bool・Float・null・String の 4 形が成功 → 拒否(全コーパスに無い形)。移行は SR-2e3 で、末尾が I64・Unit の形だけ |
| SR-2f | `return` の無い App Main が、V4 以外の経路で最後の値を exit code にする間違いを直す | 済(`88a2e67e46`): `finish_app_main_result` の 1 か所で、届く末端は Unit。`1 + 2` 3→0、`["p"]` 1→0、`["p"]`+print 3→0 など(一部は SR-2d で拒否 → 間違った値になった物)。固定入力 6 本を追加。成功 → 拒否 0、全コーパスの差は MIR の 1 本だけ。src/mir 本体 +26。残り: 要素が文字列の `get` の print は handle の番号、Script の `print(1.5)` は 0(print の回)。次は本体の共有 SB-1〜4 |
| SB-1 | Script の本体を App Main と共有する列の 1 回目: 実行の文の分類を 1 つ、列を 1 本にする(差 0) | 済(`193d64bcfb`): 分類の写し 1→0、文と区分の列 2→1、行の型 2→1。source を置く手順は 1 か所。読み手の無い観測の名簿を削除。src/mir 本体 −267・test −215、循環の基準 1156→1154。13 区分のうち 3 つ(`RawCompatibility`・`StaticMainCompatibility`・`SyncBoxRejection`)は実行の腕に届く入力が見つからない(後の整理)。次は SB-2(変数の参照・再束縛・extern の索引) |
| SB-2 | 変数の参照・再束縛・extern の索引を、Script と callable が owner の同じ口から 1 回で読む(差 0) | 済(`e353f0c21f`): `OwnerSourceReadsV1::local_use_indexes_v1`。作る所 2→1、Script の線形の探索 3 つを map に。届かない `duplicate-*` の拒否 2 つを削除。src/mir 本体 −13・test +55。lambda の capture と local の行は規則が違うので共有しない。残り: 文字列の要素の配列は、本体を共有しても取得の証明(全要素が整数)を通らない |
| `print` の表示の決定(文書) | `print` は `types.md` の表示の表を使い、値の無い物は `null` と表示する(`function-call-evaluation.md`) | 決定済み(2026-12-22)、実装はまだ: Script の `print(true)` は 1、`print(1.5)` は 0、文字列の要素は handle の番号。値の種類は配列への書き込み・読み出し・表示の 3 か所で失われる。SB-3 で種類を運べるか確かめ、SB-4 の後の print の回で直す。`"v=" + null` の TypeError(今は `v=0`)は、同じ回で差分を分けて直す |
| close-48 | 束 48 の締め⑪(SR-2a〜SR-2f・SB-1・SB-2)。基点は束 47 の候補の CLI で回し直した | 済(候補 `3a854a501b`): 止まる種類の差 0。差は受け入れ済みの物だけ(SR-2d の拒否 → 成功 4・拒否の名前 1、SR-2f の MIR 1、`app-main-end` 6 本の exit 0)。EXE の実行 2,671 本は全部同じ、V4 2,678・compat 17・static-v2 5。expected 一致 311・不一致 0。`--verify` の違反 27 本は不変。src/mir 本体 −192・test +352 |
| P1〜P6 の順(文書) | 配列から読んだ値を種類を保って使う力を先に作り、Script はその後で移す | 決定済み(2026-12-22): P1 `print(a.get(0))`(App Main、`string_print` が carrier を受ける)→ P2 `["p", "q"]` → P3 読んだ値の local → P4 混在・Bool・欠損の表示と `"v=" + null` → P5 Script を V4 へ(SB-3 と SB-4 を 1 回で)→ P6 static-v2 の配列と表示の退役。static-v2 全体の退役は残件を見て別の回 |
| P1 | App Main の `print(a.get(i))`。`Print` が、表示できる候補だけの carrier を借りる | 済(`dd253c16d4`): `[7]` は `7`、`push("p")` は `p`、範囲外は `null`。Home・MIR・C・kernel の 4 か所だけで、形を見る枝と新しい名前は 0。コーパスは拒否 → 成功 2 本、ほかの差 0。src/mir 本体 +14、全体 +34。残り: loop の中・仮引数の配列・`true` の push・`a.get(0) + 1` は拒否のまま。`[7, -8]` は負の literal を整数と見ずに拒否(P2) |
| P2-1 | 書き込みの行を 1 つの生成に、負の要素、捨てる式、有限な 2 つの読みの `==`・`!=`。P2 は 4 つに分けた(P2-2 local の借用と付け替え、P2-3 Dynamic の `+`、P2-4 文字列の literal) | 済(`6679756d46`): 形の道具 `array_shape_matrix.py` 744 本で拒否 → 成功 107・成功 → 拒否 0・値の変化 0、コーパスの差 0。src/mir 本体 +128。残り: 持ち物の無い `1 + "a"` の文は成功のまま(断る決定は済み、P2-3 で `+` の型の判定に入れる) |
| P2-2 | 配列から読んだ値を持つ local を `print` と `==` が借り、文字列か整数への付け替えで旧値を 1 回終了する。この回から回ごとの確かめを軽くし、sweep・object・保存文書・dev gate は締めで流す | 済(`58c2758d62`): 形の道具 999 本で拒否 → 成功 138・成功 → 拒否 0・値の変化 0。src/mir 本体 +125。sweep 類は未実行(次の締め)。残り: `s = a.get(i)`、別名が残る時、分岐・loop の中の付け替えは拒否のまま |
| P2-3 | Dynamic の `+` を 1 つの checked 操作に(MIR `DynamicAdd`、`dynamic_add`、`nyash.dynamic.checked_add_v1`)。旧 `Dynamic + I64` の BinOp と照合は撤去。`1 + "a"` は `addition/operand-domain-unsupported` で断る | 済(`f2e827f0c2`): 形の道具 1203 本で拒否 → 成功 318・値の変化 0、成功 → 拒否は承認済みの `1 + "a"` だけ。src/mir 純増 +42。残り: Script の `1 + "a"`、`1 + 2 + "a"`、`true + 1` は未拒否。sweep 類は次の締め |
| P2-4 | `["p", "q"]` の要素を他の書き込みと同じ行で証明。公開 MIR JSON の 3 本も既存の `static_text` で往復 | 済(`0ea59cc686`): 形の道具 1203 本で拒否 → 成功 109、誤った値 → 正しい値 26。src/mir 純増 +54。成功 → 拒否 7(`return` の無い `main`、3 形は正しい値だった)は後で直す表へ。残り: `set`・添字代入・配列の付け替え・混在・Script は番号を出すまま(P4〜P6)。sweep 類は締め 49 |
| 締め 49 | P1〜P2-4 を束 48 の候補 `3a854a501b` と比較(候補 `0ea59cc686`) | 済: 新しい誤った値・crash 0、全コーパスの実行 2,675 本は同じ、`--verify` の新しい違反 0、dev gate 67/67(metadata の行番号 1 行を直した後)。成功 → 拒否は `discarded-values` の公開 JSON 1 本(seed の範囲の回へ)と、形の道具の 15 形。公開 JSON のバイト差 3 本は P2-4 の V4 への移動。src/mir 本体は 5 回で +444 |
| FX-1 | まとめて直す回 1: 配列から読んだ値を持つ local の付け替え(直線・`if` の中)、保持した値どうしと `+` の結果の比較、Text の residence の比較と長さ | 済(`1dc84fd534`): 形の道具 1203 本で拒否 → 成功 92・成功 → 拒否 0・値の変化 0。src/mir +258/−82(git の行)。残り: 種類の混ざる直線の付け替え、`if` の合流の後の付け替え、合流の片側が整数の形は拒否のまま。sweep 類は次の締め |
| FX-2 | まとめて直す回 2: loop の中の `print(a.get(i))`・`local s = a.get(i)`・`a.get(i) + 1`。`+` の型の誤りを入れ子の式・`"a" + null`・Script でも断る | 済(`3282cbd0ce`): 形の道具で拒否 → 成功 30・値の変化 0、成功 → 拒否は承認の形だけ(コーパスで成功していた入力は 0)。src/mir 本体 +96。残り: loop の中の `if a.get(i) == ..`・`a.get(i)` を読む入れ子の loop、`true + 1`・`null + 1`(断る決定は済み、P4 で) |
| P4-1 | 言語の Array は 1 つ: 整数と文字の混在、`set`・添字代入の文字と読んだ要素、`a.push(a.get(0))`。`true + 1`・`null + 1` などを静的に断る(`31da2dc2cc`) | 済(`175134a38c`): 公開の名前は `checked_set_text_v1`・`checked_set_dynamic_v1` の 2 つ。番号を出していた App Main の文字の配列は、正しい値か拒否になった。src/mir 本体 +117/−32。残り: `a = ["q"]` の付け替え、`["p" + "x", t]`、真偽・小数・null の要素(P4-2)、Script(P5) |
| P4-2 | App Main の表示: `print(true)`・`print(1 == 1)` は `true`、`print(null)` は `null`、`"v=" + true` は `v=true` | 一部済(`3b4f442e52`): 新しい公開の名前は 0。小数、null の local、配列の真偽・null・小数の要素は断る(前は `return` 無しで `1`・`0`)。src/mir 本体 +112/−46。残り: P4-3(配列の真偽・null、null の local)、P4-4(小数)、Script(P5) |
| 締め 50 | FX-1〜P4-2 を束 49 の候補 `0ea59cc686` と比較(候補 `3b4f442e52`) | 済: 新しい誤った値・二重の終了・crash 0、全コーパスの実行 2,679 本と公開 JSON 692 本は同じ、拒否 → 成功 69、`--verify` の新しい違反 0、dev gate 67/67。dump だけの成功 → 拒否 2 本(`c12` の `Bool < Bool`、`c13`)。古い「混在は拒否」を期待する C test 1 本が赤で、P4-3 で直す。src/mir 本体は 4 回で +647 |
| P4-3 | App Main の配列の真偽・null(`[true, null, "p", 1]`、`push`・`set`・添字代入・`==`・`+`・表示)と、`local n = null` の表示。C test を流す `c_abi_python_tests.sh` | 済(`5c97564264`): 公開の名前は承認済みの `bool`・`null` と export 3 つ。src/mir 本体 +173/−69。真偽の配列の `if a.get(0) { .. }` が、`return` 無しでは成功 → 拒否(コーパスで 0 本、`== true` なら通る)。所有の道に真偽の判定が要る。残り: P4-4(小数) |
| P5b-1 | Script の `print` を所有の道へ移す準備: print の文の source を、callable の帳簿でなく owner の読み口で読む | 済(`2b561bdcd9`): 出力の変化 0。src/mir 本体 +13/−12。Script の `print(true)` はまだ `1`。残りは 2 回に分ける: P5b-2(下ろす側の口と帳簿の一周の切り出し。出力の変化 0)、P5b-3(Script の root を帳簿に入れて有効にする) |
| P5b-4 | 持ち物も末尾の値も無い Script を、App Main と同じ帳簿と下ろしで V4 に通す。`print(true)` は `true`、`print(null)` は `null`。数字と文字の出力の順番も直した | 済(`2635ba37c7`): src/mir 本体 +340/−125。形の道具で成功 → 拒否 0。`print` を持つ Script の公開 MIR JSON は書けなくなった(コーパス 8 本。利用者の了解済み。綴りを足す回で戻す)。残り: 配列・末尾の値・再代入の Script(P5c〜)、`"v=" + n` |
| 締め 51 | P4-3・P5b-1・P5b-4 を束 50 の候補 `3b4f442e52` と比較(候補 `2635ba37c7`) | 済: 新しい誤った値・二重の終了・crash 0、全コーパスの実行 2,748 本・公開 JSON 692 本は同じ、`--verify` の新しい違反 0。dev gate は manifest の数え 2 つを直すと 67/67。公開 JSON の成功 → 拒否 9 本(Script 8・App Main 1)、形の道具の成功 → 拒否 16(要素をそのまま条件に使う形、DT で戻す)。次に戻す公開 JSON の案は、新しい名前なしで本体 +60 |
| DT | 要素の値をそのまま条件に使う: `if a.get(0)`・`if s`・`not`・`and`/`or`。0 と空の文字列は偽、null は型の Fault | 済(`eea6d0f02c`): 承認済みの `DynamicTruthy`・`dynamic_truthy`・`nyash.dynamic.checked_truthy_v1`。src/mir 本体 +219/−23。P4-3 で断られた 16 形が戻り、整数・文字列の要素でも使える。metadata の guard は行番号でなく出現の数で照合する。残り: loop の中の `if`、`not (a or b)`(どちらも静的な Bool でも断る) |
| P4-4 | 小数を運んで表示する: `print(1.5)`・`"v=" + 1.5`・小数の local・配列の要素の表示/push/set/loop/条件 | 済(`108a64d78a`): 承認済みの `f64`・`normal_float`・Dynamic の tag 6・`nyash.array.checked_set_f64_v1`。小数の計算と比較の制限(FL-1)はそのまま。残り: 小数の local の条件が偽になる前からの誤り(FC で直す)、再代入・別の local への代入・引数、literal の配列の負の小数は断る |
| PJ-1 | `print` を持つ本体を公開 MIR JSON に書けるように戻す | 済(`ded751faf8`): 新しい公開の名前なし(v3 に今ある `string_print`・`string_add`・`string_end`)。6,727 入力で書ける数 730 → 822、失った物と byte の変化 0。失った 9 本のうち 8 本が戻る。残り: 配列の要素の表示(`bool-array-print`)と `print(1.5)` の公開の綴り |
| FC | 前の道が、小数・文字列・null・配列の local の条件を「i64 が 0 でないか」で読み、誤った値を出していた | 済(`420f875702`): 正しい値にするには +250〜400 と新しい綴りが要るので、今は `condition-truth/unsupported`(小数は `float-execution/unsupported`)で断る。src/mir 本体 +33。整数・Bool・Dynamic の条件は変えない。たまたま正しかった `0.0`・`"a"` も断る。残り: P5 の後で正しい値にして、断りを外す |
| 締め 52 | DT・P4-4・PJ-1・FC を束 51 の候補 `2635ba37c7` と比較(候補 `420f875702`) | 済: 新しい誤った値・二重の終了・crash 0、コーパスの EXE の成功 → 拒否 0、拒否 → 成功 1。expected の mismatch 0、`--verify` の新しい違反 0、dev gate は緑。公開 JSON は 731 → 823 本(失った物 0。束 50 から失ったままは `bool-array-print` の 1 本)。4 回の src/mir 本体は +542。次は P5c |
| P5c-1 | 末尾が整数の literal の Script を帳簿で終える。共通の一周の失敗を「まだ移していない形」3 種と、証拠の誤り(エラー)に分ける | 済(`d76344c104`): src/mir 本体 +99/−42。`print(true)` と `7` は `true`、exit 7。成功 → 拒否 0、公開 JSON とコーパスの MIR の差 0。残り: 末尾の式・local の読み・`if` の後の整数は旧い道(値は正しい)。末尾を literal の形で見分ける条件は、一周の整数の証明に替えて外す |
| P5c-2 | 配列を持つ(読まない)Script を、App Main と同じ持ち主と終了で帳簿に通す。末尾は構文でなく整数の証明で選ぶ | 済(`cb6b29bd2e`): src/mir 本体 +127/−53。確保・追加・出力の失敗でも、作れた配列の終了は 1 回ずつ。`new ArrayBox()` も Script で使える。EXE の成功 → 拒否 0。公開 JSON は 1 本減(`script-tail/array-mid-float.hako`、小数の定数の綴りが無い)。残り: 配列の読み書きと末尾の演算(P5d) |
| P5d | Script の配列の読み書き・別名・要素の計算/比較/条件・`if` を帳簿に通す。Script も Resolve の値の流れを持つ | 済(`fb2d67d827`): src/mir 本体 +179/−75。App Main が断る物を Script が通す例は 0。コーパスの EXE の成功 → 拒否 0。`"v=" + n`(null)は App Main と同じ名前で断る。公開 JSON は 821 → 818(減 4、文字の足し算)。残り: 末尾の整数の証明の条件、loop、入れ子の `if`、`print(配列)` が `1`(App Main も) |
| 配列と Map の表示 | 決定(2026-12-24、設計相談の後): 種の前は表示をエラーにする(静的なら compile、実行時に分かれば TypeError の Fault、種類を運べない道は名前付きの拒否)。内容の表示は種の後 | 仕様 `function-call-evaluation.md` の「How an Array or a Map displays」。中の文字は引用符つき、Map は鍵の UTF-8 順、循環は `<cycle>`。深さと大きさの上限と専用の Fault は、作る時に決める。誤った番号の表示を止めるのは P5e |
| 締め 53 | P5c-1・P5c-2・P5d を束 52 の候補 `420f875702` と比較(候補 `fb2d67d827`) | 済: 新しい赤 0、コーパスの EXE の成功 → 拒否 0、実行の違い 0、expected の mismatch 0。公開 JSON 823 → 819(失 5・増 1、綴り不足)。旧い道の残り: Script 41 本(うち 35 は本体が空の宣言だけのファイル、4 は整数でない末尾、2 は初期値なしの local)、App Main 1 本(`nested-array-print`) |
| P5e | Script の文字・配列の末尾と、配列の表示(`7ba9a16c7b`、本体 +339/−93) | 済: 末尾は後始末の後に Fault 116(`details` は文字 3・配列 4、番号は manifest の 1 か所)。`print` と String の `+` の配列は拒否。自分の確かめ 3,261 本: 失ったのは番号の表示だけ。残り: 整数と配列が混ざる配列の要素と、`if` で配列を入れ直した local は、まだ番号。種類が実行時に決まる末尾は旧い道 |
| li | 初期値の無い `local` を断る(A29、ユーザー承認 2026-12-24)前の書き直し(`91fb5ac662`、333 file) | 済: `.hako` の `local x` を `local x = null` に。805 か所、書き換え以外の差 0、成功 → 失敗 0。A29 はまだ入れない: `local c` の後の `c = new Cell(7)` は今動くが、`= null` だと断られる。先に `null` の local に `new` を入れる形を帳簿の道で通す(NH)→ A29 → P5f |
| NH・A29 | `null` の local に `new` を入れる形を帳簿の道で受け(`bfdb1625fd`、本体 +7/−1)、初期値の無い `local` を Resolve の 1 か所で断る(`a379a01895`、本体 +13/−3) | 済: 初期値なしで動いた形は `= null` でも同じ出力。自分の確かめ 3,299 本: 前からの 3,261 本は差 0。残り: Resolve を通らない互換の道(`record`・`interface box` のある file)は、まだ断らない。その道が無くなる時に閉じる |
| P5f | 宣言だけの Script(本体が空)を帳簿の root へ | 止めた(コードの差 0): method の本体が全部検査され、今通る library が断られる(公開 JSON 18、EXE は確かめた 6)。実測の残り: 旧い Script の状態 250 本(宣言だけ約 223)、static-v2 18 本、Resolve を通らない互換の入口 325 本(EXE は 0、公開 JSON は 7) |
| 旧い道を消す順番(RV) | 決定(2026-12-24、設計相談の後): RV-1 static-v2 の 18 本と番号の表示を V4 か拒否へ → RV-2 static-v2 を消す → RV-3 method の検証を root の種類から切り離し、空の本体を普通の Unit の終わりへ → RV-4 旧い Script の状態と compat-process を消す → RV-5 Resolve を通らない入口を閉じる(未対応の機能は名前付きの拒否。全機能の実装は種の条件にしない) | 正しい成功を失う変更と、公開の CLI・ABI の削除は、main に入れる前に利用者に見せる |
| file の top-level の文(FM) | 決定(2026-12-24、メンテナ): file に書けるのは宣言だけ。文は `static box Main { main() {...} }` の中に書く。main の無い形は、selfhost の後の REPL のために取っておく。順: 当たる入力を数える → 一覧をメンテナに見せる → その入力を Main で書き直す → 上流の 1 か所で断る → Script 専用の下ろし方を消す | RV-1 の後、RV-2 の前にやる(文のある Script が static-v2 を選ぶ間は、static-v2 を消せない)。RV-4 は小さくなる: 文のある残りの Script は、移さずに断る |
| 締め 54 | P5e・li・NH・A29 を束 53 の候補 `fb2d67d827` と比較(候補 `a379a01895`、両側とも書き直した入力) | 済: 止まる差 0。違いは末尾の文字の Fault 116 と A29 だけ。旧い Script の状態 250 本の内訳: 本体が空 226、文あり 24。EXE が通るのは 83(空 76)。空の本体を帳簿へ移すと断られる EXE は 13 本(P5f の 6 は数え漏れ): 原因は、`if` の中の `return` と、返す式の種類を、method の検証が覆えない事(RV-3) |
| RV-1・RV-3a | static-v2 の 18 本の仕分けと、method の検証の調べ(コードの差 0) | RV-1: `main` の無い Script 10(FM で断る)、宣言だけ 6、`Main.main` 2。RV-3a: 覆えない根は、引数の事実を呼び出しからしか作らない事。呼ばれない method の引数の持ち主を、設計相談中 |
| FM・AC の承認 | メンテナ 2026-12-24: 動いている 38 本を `Main` に書き直して A13 `decl/top-level-statement` で断る。配列の中の配列を V4 に足す(所有の枠の種類の番号 4 を追加、2 回) | 整数と配列が混ざる配列と、自分自身を入れる配列は、名前付きで断る |
| TR・FM | `test_` の逆の旗(TR `1893a4e772`)と、file を宣言だけにする A13(FM `cb0ce101a0`) | 済: `Main` のある入力 2,236 本で差 0。成功 → 拒否は書き直しの対象の 16 件だけ(EXE 5、公開 JSON 11)。`using` の名前の `-` も直した。`print(true)` が `1` になる誤りは、文の形ごと無くなった。REPL 用の下ろし方は RV-4 で消す(REPL は後で新しく作る) |
| 言語の文書の整理 | 言語の文書どうしの食い違いと、引数の決まり | 済: 引数への代入は、呼んだ側の変数を変えない([variables-and-scope.md](../../../../reference/language/variables-and-scope.md#parameters))。残る問い: `weak` の取り出しの失敗が `null` か `Option::None` か |
| 文書の整理 2 | 入口とガイドの直しと、古い記録の削除(メンテナ OK 2026-12-24) | 済: `docs` 12,339 → 5,535 本。戻す時は `git checkout 24d3a40d4f -- <path>`。残した物: Active と書いた段階 16(1,580 本)、決定の言葉がある 1,274 本(読んで移してから)、手で流す検査が読む約 1,050 本。壊れている道具: `repository_artifact_lifecycle_inventory.py`(`AGENTS.md` が無い) |
| AC 1 回目 | 配列の中の配列(`ff88f1954d`)。所有の枠の種類 4 | 済: `[[1]]`・`[[]]`・深さ 3・`a.push([2])`・`a.length()`・`a.get(0)` の読み捨て。子の End は 1 回ずつ(valgrind で漏れ 0)。混ざる配列・自分自身・要素の受け取り・`set` は `array-element/...` で断る。番号の表示は無くなった。残り(AC-2): 名前のある配列と定数でない子は前の道のままで、中の End が無い。本体 +874 行 |
| FP-1 | 呼び出し 0 件の static method の仮引数を、宣言だけから借りた Dynamic と決める(`6f1f914f56`) | 済: 決める所 2 → 1(`declaration_only_entry_v1`)。拒否 → 成功は公開 JSON だけ、成功 → 拒否 0。本体 +62。注釈あり・instance・`Main` の無い file は前のまま。呼び手がある形は、実引数の種類がまだ本文の扱いを変えるので、FP-1b で揃える。引数の表 112 本のうち通る物は 22 |
| 締め 55 | TR・FM・AC・FP-1 を束 54 の候補 `a379a01895` と比較(候補 `6f1f914f56`) | 済: 止まる差 0。成功 → 拒否は A13 と入れ子の配列の公開 JSON だけ。lib の赤 54 は同じ、dev gate 67/67、`--verify` の新しい違反 0。旧い Script の状態 250 → 228(全部が宣言だけの file)。static-v2 は 18 → 10: 宣言だけの file 6、`local x = null` の後に別の種類を入れる形 3、`StringBox` の `length()` 1 |
| FP-1b | 呼び出しの位置を揃える: `print(Q.m(1))`・条件・`+` の中(`d15e3bbfeb`) | 済: 有限の入力の入口を選ぶ所 2 → 1(`selects_original_expression_input_v1`)、入力の列の条件 10 → 9。失う成功 0。引数の表 112 本は `print` の中 22 → 31、`local r =` 31 → 34。本体 +28。残り: 文の `Q.m(1)`、入れ子、`return Q.m(1)`、小数。整数の上書き(消すと EXE を 15 本失う)は、`return x` と整数の演算の回(FP-3)で外す |
| FP-2 | 型を書かない仮引数を条件で読む: `if x`、早い `return`、続けて比べる形(`6c73e9ece9`) | 済: 実行時の種類で決める。0・`""`・false は偽、null は Fault 302。`x == "a"` は種類が違えば false。条件の位置を答える所は 1 つ。失う成功 0、EXE の拒否 → 成功 5。引数の表 36・35(112 本中)。本体 +83。残り: 整数だけの呼び手(上書き、FP-3)、`local r =` の `if x`、`a == b`(両方が動的。kernel の操作が無い)、`not`・`and`、引数に直接書く連結 |
| OR-1 | 返す値の証拠を 1 か所にまとめ、呼び手が同じ証拠を読む(`586d7a2c96`) | 済: 出口を調べる走査 2 → 1、`print` だけの可否の判断を消して文の値の可否と 1 か所に。`box Q { m(x) { return x } }` の結果を local・別名・直接の `print` で表示(整数・Bool・null・文字)。失う成功 0、EXE の拒否 → 成功 5。引数の表は 36・35 のまま。条件 9 のまま、`ordinary_new_borrowed*` +11、本体 +59。残り: static box の `return x` は入口の壁(OR-2・3)の後、`r == s` は拒否のまま |
| KL-1 | kernel の番号の表の鍵を、二重に取る所を無くす(`758776a8cd`) | 済: 鍵は分類と Arc の写しの間だけ持ち、放してから書く。直した所 4(`with_array_store_str_source`、`with_array_box_direct`、`with_array_box_ready`、`owned_string_from_handle`)。kernel の test を並列で 1000 回流して停止 0(前は 12 回で 2 回)。1000 回中 11 回は、解放した番号を確かめる test 同士のぶつかりで赤(正式の 1 本ずつは緑)。push の loop の時間は同じ |
| OR-2 | 入口の構造の選び直しを消し、仮引数の読みの確かめを共有する(`b0149cb0c2`) | 済: 重複 6 件を各 1 か所に(締めの中の構造の選択、読みの元の式と起点、宣言の照合、引数の位置、関数の枠、転送 Copy)。受理の差 0(corpus 6,727 本、公開 JSON・物理 JSON・EXE の出力も同じ)。引数の表は 36・35 のまま。条件 9 のまま、`ordinary_new_borrowed*` 42,436 行(始め 42,405)、本体 −12。残り: 構造を選び直す所があと 2 つ(OR-3 で見る) |
| OR-3 | 実引数の行を 1 度だけ読む(`030fee6c12`) | 済: 読む側の形の見直し(旗 8 つ)を消し、発行側が置いた行を読む。型なし組の入口は持ち主の判定を呼び直さない。失う成功 0。`ordinary_new_borrowed*` 42,374 行(始め 42,405。使われない code の削除 50 を除くと 42,424)、本体 +16/−131。**条件は 9 のままで未達。** 9 つをまとめて「行がある」に替えると失う成功は 3 本で、原因は整数だけの呼び手の別の仕上げの道。OR-3b で先に移す |
| 締め 56 | FP-1b・FP-2・OR-1・KL-1・OR-2・OR-3 を束 55 の候補 `6f1f914f56` と比較(候補 `030fee6c12`) | 済: EXE・公開 JSON の成功 → 拒否 0、出力とバイトの差 0。コーパスの EXE 2,706 → 2,716。dev gate 67/67、lib の赤 54 は同じ。**FP-2 で `--dump-mir`・`--verify` だけの成功 → 拒否が 1 本**(呼ばれない method の `if me.g(k) == "A"`。EXE は作れる)。OR-5 で直す。整数の上書きは、外すと今も EXE を 15 本失う(OR-7 で外す) |
| OR-3b | 整数だけの呼び手を移し、入口の 9 条件をまとめて消す | 中止(code の変更なし): 9 条件は、入口が仕上げられる形と、source の行のまま残す形の振り分けだった。まとめて消すと失う 3 本は、dump・`--verify`(2 本は公開 JSON も)だけが通る形で、EXE は元から作れない。足りないのは型なしの `x + 1` と入れ子の呼び出しの接続。順を変え、条件を消すのは加算・減算をつないだ後(OR-7)にする。それまで条件は 9 から増やさない |
| OR-4 | 全部の出口が借用の `return x`(1 回目) | 中止(code の変更なし): 出口の計画が、入口の準備の後で届いていた。設計相談 3 回目の答え: 計画を先に入口へ貸す → 返す現在値の証拠を、全引数の有限性から分ける → 借用の返却を開く → 加算・結果の移転・`Main` の終了値・公開 JSON → 入口の条件を「宣言に型なしの仮引数がある」へ替える |
| OR-4a・4b | 出口の計画を先に入口へ貸し、返す値を現在値として読む(`2ce7e797e8`) | 済(受理を変えない準備): 計画は宣言ごとに 1 個で、入口と本文が同じ物でなければ拒否。`return x` の読みは有限性を持たず、取得する所で、その引数の種類だけを確かめる。corpus 6,727 本の全段で成功 → 拒否 0、JSON はバイト一致。引数の表は 36・35 のまま。条件 9、`ordinary_new_borrowed*` 42,463 行(+89)、本体 +160。次は OR-4d: 計画がある宣言に入口を付け、`return x` を開く |
| OR-4d | 借用の仮引数を返す宣言には、呼び手に関係なく入口を付ける(`d49c2d3f65`) | 済: 整数・null・Bool だけを渡す `return x` も EXE になる。引数の表 47・46(前 36・35)、corpus EXE 2,716 → 2,718、全段で成功 → 拒否 0。取得と End は同数。入口の条件は 10(1 つ増。宣言だけで決まる条件)、本体 +64/−12。dump だけ通っていた自作 3 形は拒否になり、OR-6 で戻す。前からの遅さ: 型なしの呼び出しを 25・50・75 行並べると dump が 0.9・5・15 秒(OR-4b も同じ) |
| OR-4e | 直の Text 定数と借用の返却を混ぜる。出口の計画を static と instance で 1 つにする(`6b2ef53ed3`) | 済: `if x == null { return "n" } return x` が EXE になる。instance だけの再判定を消し、「借用を返すか」の判定は 2 → 1。corpus は全段で成功 → 拒否 0。引数の表 47・46、条件 10、本体 +56/−38、`ordinary_new_borrowed*` 42,455 行(−15)。残り: 渡す値が整数だけの時は、条件の読みで断る(前から)。捨てる呼び出しに Text 定数を渡す instance も同じ |
| SP-1・2 | コンパイルの速さ: 前の block の集計を capture ごとに 1 回、最適化の前の投影を関数ごとに 1 回にする(`b8c8eff4c8`) | 済: 出力と拒否の名前は corpus 6,727 本で同じ。PHI の検査は 103,579 件のまま、全辺の列挙は 114,159 → 10,580 回。`new` 80 組の dump 22.5 → 3.4 秒、EXE 104.6 → 85.1 秒。型なしの呼び出し 80 行の EXE は 2〜3% 遅い(触っていない code。原因は推定)。本体 +54 |
| OR-5 | 早い `return` の後の別名と、呼ぶ物が無い `if me.g(k) == "A"`(`36023715b3`) | 一部: 締め 56 で見つけた dump・verify の 1 本が戻った。全段で成功 → 拒否 0、引数の表 47・46 のまま。残り: 再代入・合流・Text と Bool の転送(OR-5b)、`return me.g(k)`(OR-6)。整数だけの呼び手の別名と条件は、整数の上書きが壁なので OR-7。本体 +66/−18、`ordinary_new_borrowed*` 42,499 行 |
| 締め 57 | OR-4a〜5 と SP-1・2 を束 56 の候補 `030fee6c12` と比較(候補 `ff9e178a9b`) | 済: 止まる差 0。corpus は全段で成功 → 拒否 0、出力とバイトの差 0。EXE 2,716 → 2,718、dump 3,063 → 3,066、`--verify` の違反 29 → 27。引数の表 36・35 → 47・46。dev gate 67/67、lib の赤 54 は同じ。OR-5 で直した dump・verify の 1 本も確認。型なしの呼び出し 80 行の EXE は OR-4d より 4〜5% 遅い(大半は OR-4e・5 の側) |
| SP-3 | EXE を作る C の shim で、block の番号引きと重複の検査に、今ある関数ごとの表を使う(`7efffef962`) | 済: `new` 80 組の EXE 85.2 → 41.9 秒(目安の 30 秒には届かない)。OBJ は 6,727 入力で同じ、検査は外していない、番号の負例 +10。C の本体 +137/−111(69 行は移動)。残りは `yyjson_arr_get` で block を端から辿る loop。監査で `owned_array_flow.inc:202` の比較の間違い(`!x == MAP`)も見つけた。どちらも SP-3b |
| OR-5b | 型なし仮引数への再代入 | 入れない: 整数か Bool の定数を入れる形の一部が正しい値で EXE になり、失う物も 0。ただし形と呼び手で成否がまだらで、「代入してよいか」を決める所が 3 つに増える。設計相談の結果、入口の借用を保ち、今の値を読む規則をローカルと共有する形に改める。self-host 用の `.hako` では、型なし仮引数 9,083 個のうち再代入は 93 個なので、残りの形へ送る |
| SP-3b | C の shim で block を端から辿る loop を 1 回の走査にし、`!x == MAP` の比較を直す(`99a9c8c60b`) | 済: `new` 80 組の EXE 42.7 → 12.3 秒(始めは 104.6 秒)。OBJ は 6,727 入力で同じ。Map の配列へ数える Array を足す物理 JSON は断る(corpus で断られる物は 0)。流れていなかった parser の C test を直して登録。型なしの呼び出し 80 行は 30 秒のまま(時間は Rust の側)。残り: id 順の表を元の順の番号で引く所が 2 つ(SP-3c)。C の本体 +99/−63 |
| SP-3c | C の shim で、元の順の番号を id 順の表に当てていた 5 か所を `lv4_block_at` に直す(`cc3a0b81ec`) | 済: 保存の 2,751 本の block を並べ替えると、直す前は 99 本で結果が違い、後は 1 本。残る 1 本は `return_contracts.exits` を block の並びの順に書く約束によるもので、約束のまま残す。普通の並びでは OBJ 6,727 入力で差 0。並べ替えの test を追加。`indexed_birth_fields` の 2 か所は、登録した test が無い。C の本体 +14/−11 |
| OR-5c-1・2 | 仮引数ごとの「来得る値の集合」を 1 か所から貸し、返却の取得は自分の引数の集合だけを見る(`6d600699c7`) | 済: 集合を出す所 3 → 1。corpus 6,727 入力の全段と probe 3,359 本で差 0。新しく通る EXE は無い(下ごしらえ)。残り: 有限の読みと Text の有無による振り分けは、まだ隣の引数で可否が変わる。OR-5c-3 で入口の構造と一緒に外す |
| RV-2a | 型なしローカルに別の種類を入れる形(branch `rv2a`、`59a8ca3a46`) | **main に入れない**: `Main` の 4 本は V4 で正しく動くが、動いていた EXE を断る形が出た(`x = null` の後の合流、配列の要素、`if x`、`==`、別名)。先に読む側を 1 つの口にそろえ、文字列の定数は所有しない値のまま置く(RV-2b)。`new StringBox("..")` の判断は parser に置かない |
| RV-2b-1 | ローカルの「今の値」を読む口を、初期化と再代入で 1 つにする(`977644e49b`) | 済: probe 3,563 本で成功 → 拒否 0、Bool の再代入の 5 本が新しく通る。corpus 6,300 入力は差 0。**前からの間違った値を発見**: `main` の中の `if` で種類が分かれる代入は、static-v2 が片方の種類で読む(`local n = null` の後 `if 1 == 2 { n = 7 }` で `print(n)` が `0`)。RV-2a の行の「合流」の 2 本も、正しく見えたのは偶然。RV-2b の合流の段で直す |
| RV-2b-2 | 文字列の定数の local に、直線で別の文字列の定数を入れる形を、所有しない定数のままにする(`fd369184b9`) | 済: 監査 3,585 本で成功 → 拒否 0、間違い 0。`x = "b"` の後に `local w = x` と別名を取って、もう一度入れる形が新しく通る。corpus 6,300 入力は成功 → 拒否 0、MIR の違い 2。C・kernel の変更なし。loop の中の再代入 6 本は拒否名が汎用になる(前も後も拒否)。種類が変わる直線の代入(番号 4)は、動いていた EXE が拒否になるので未採用。先に lifecycle の読み(Bool 以外の `if v`、違う種類の `==`、定数の別名を配列へ)を足す |
| OR-5c-3(1 回目) | 取得の可否を引数ごとの集合だけで決める案(branch `or5c-3-rejected`) | 未採用: corpus の EXE 12 本を失った。決めた事: 借りた値の転送と、所有済みの結果の返却は、集合が無くても通す。新しい所有者を作る取得は、証明が要る。C へ公開するのは、C が入口の辺ごとに確かめられる範囲だけ。C の検査は減らさない。順: 3a〜3h(static は 3c、instance は 3h)→ 4a → 4b。段ごとに失う物 0 で閉じる |
| RV-2b-stop | `main` が、`if` の後で種類が分かれる値を読む形を断る(`88dd827096`、`static-v2/mixed-kind-join`) | 済(利用者の許可あり): 前は片方の種類で読み、違う値を黙って出した。corpus 6,300 入力で断られる物は 0。監査 3,585 本で、変わったのは種類が分かれる形の 66 本だけ(偶然正しく見えていた物を含む)。RV-2b の番号 3(合流を種類つきの値にする)が入ったら、この拒否を消す |
| OR-5c-3a〜3c | 有限の読みは自分の引数だけを問う。種類の分からない carrier が届く引数は「開いている」とし、新しい所有者を作る取得を物理化の前に断る。C には、入口の辺ごとに確かめられる集合だけを出す(`1de6725e9b`) | 済: static の中から別の static へ渡して返す形が、null・整数・Bool で新しく通る。監査 3,585 本で差 0、自作 285 本で間違い 0・新しく通る 18、valgrind の漏れ 0。corpus 6,727 入力の全段で成功 → 拒否 0。C・kernel の変更なし。Text・Float・instance は 3d 以降 |
| RV-2b-4a(1 つ目) | 文字列の定数を持つ local(別名も)を、配列リテラルの要素に書ける(`8975929d1e`) | 済: 監査 3,882 本で成功 → 拒否 0、間違い 0、配列の形が新しく通る(`local x = "a"; local a = [x, x]`)。valgrind の漏れ 0。C・kernel の変更なし。残りの 2 つの読みの決め方: 整数の `if v` は MIR で `v != 0` にして C の検査はゆるめない。種類が違うと分かっている `==` は types.md 4.3 のとおり偽(static-v2 の再代入の後の `0 == false` の真は間違い) |
| OR-5c-3d〜3f | tagged の入口も、全呼び手が文字列・整数だけの引数に view を出す。文字列の有無で static の転送の道を選ぶ所を消す(`80e1c451ce`) | 済: 道を選ぶ所 2 → 0。監査 3,892 本で成功 → 拒否 0、間違い 0、valgrind の漏れ 0。corpus 6,727 入力の全段で成功 → 拒否 0。5 入力は、要らない文字列のコピーが減る(公開 JSON と結果は同じ)。拒否名は具体的な名前の間で移る。新しく通る EXE は無い。呼び手 0 件を証明に数えない。lib の赤 54 → 53。C・kernel の変更なし |
| OR-5c-3g | instance の呼び出し元が仮引数をそのまま渡す時の証明を 1 か所にし、use 行の照合を static と共有する(`ac39477228`) | 済: 転送してよいかを決める所 2 → 1、use 行の照合 2 → 1、本番コード +42/-72。監査 3,892 本と corpus 6,727 入力で成功 → 拒否 0、間違い 0。C・kernel・公開名の変更 0。3h と 4a は成功 → 拒否が出たので入れていない。先に instance の実引数の分類の穴を埋める |
| 閉じ 58 | 対象 `678f1b4be0`(OR-5c-3 の前、RV-2b-2 まで) | 済: 全段で成功 → 拒否 0。ビルドの時間は、呼び出し 80 個の直線で 86.6 → 12.07 秒。大きい入力 6 本の End の確認は未実施 |
| RV-2b-6(4a2 を含む) | `if`・`not`・`and`・`or` が Bool と整数の真偽を 1 か所で読む。種類が違うと分かっている値の `==` は false、`!=` は true(`1dadd4dc3f`) | 済: 監査 3,892 本で失う物 0・新しく通る物 16、真偽の試験 202 本で間違い 0、corpus 6,300 で成功 → 拒否 0。表の「main は正しく、lifecycle は拒否」は C〜G が残る。i64 と宣言して Bool を返す関数の拒否名が汎用の名前に下がり、`--verify` は通る(EXE は出ない)。次の回で直す |
| 閉じ 59 | 対象 `c681e1e339`(RV-2b-stop、OR-5c-3a〜3g、RV-2b-4a、RV-2b-6) | 済: 成功 → 拒否は承認済みの「種類が混ざる合流」だけ(試験 176 本、corpus 0 本)。corpus の EXE 2,718 → 2,727。End 3,169 本で漏れ 0。値が変わった 36 本は前が誤り。static-v2 の `print(null)` が `0` になる 8 本が残る。大きい入力 6 本は縮めた形だけ確認 |
| OR-5c-6(3h0) | instance の実引数を、種類ごとの 3 分岐でなく「閉じた集合なら受ける」1 規則で選ぶ(`999551e5e9`) | 済: +19/-56 行。Bool の局所変数を渡す形が通る。監査 3,892 + 252 本、表 1,472 本で失う物 0・間違い 0。3h と 4a は、試作で見つけた原因 3 つ(use 完了、field の receiver、公開の view)を N1〜N3 で先に直す |
| RV-2b-7(1 つ目) | 呼ばれる関数が、宣言と違う種類(i64・Bool・String)を返す時は、呼び先の Return で断る。`--verify` も同じ名前で断る(`ab65714a9f`) | 済: EXE の成功 → 拒否 0、間違い 0(監査 4,144 + 460 本、corpus 6,300)。宣言が違う `g5d`・`x2` は dump も断る(EXE は前から拒否)。呼ばれない関数の宣言違いは今も通る。C〜G は、試作で今通る null の比較を失うので入れず、順番を設計から見直す |
| 設計の見直し(2026-12-26) | 値の種類と演算の契約は Resolve が 1 回決める。どの値でも通れる道を正本にし、直値の道は実装の選択にする。式を置く場所で演算の可否を変えない(設計図 5・10 節) | 順: 種類と参照 → 演算を node ごとの規則へ → 条件を一般の式へ(並べて引数の N1〜N3、3h+4a、OR-6・7)→ 条件の旧経路の削除 → 混在の合流 → D〜G → static-v2 の削除。毎回、書き足しの数・場所別の判定・`selects` の行・参照と証明の種類が減るかを見る |
| RV-2b-9(1a・1b) | 運ぶ形で元の種類を上書きするのをやめ、参照の読み方を参照の型が 1 か所で答える(`e84673e67c`) | 済: src +52/-68 行。監査 5,020 本、corpus 6,300、OBJ 3,132 で差 0。種類ごとの書き足し 10 → 9。JSON を書く所で不要な null を省く案は採らない |
| OR-5c-7(N1・N2・N3 の整理) | 転送する引数の読みを、場所に依らない 1 つの規則で数える。field の receiver を、照合後に instance の着信として受ける。閉じた集合を仮引数ごとに 1 つにする(`a053b4ef60`) | 済: +114/-51 行。main と合わせた版で監査 5,130 本の差 0。corpus 6,727 の全段で差 0。N3 の残りは、整数と Bool を分ける条件になるので入れず、「入口はいつも組で受け、view は証明できる時の近道」として 5a〜5c で行う |
| RV-2b-10(2a・2b・3a) | 比較・参照・literal の可否を、置き場所でなく node ごとに 1 回決める。固定種の等値を順序の比較から分ける(`b20f1d7a51`) | 済: 製品 +185/-277 行。場所で分ける腕 17 → 4。監査 8,290 本で失い 0、誤った値 0、得 17。corpus 6,300 の失い 0。3b・3c(読まれない null を作らない、既知の null を固定種に入れる)は、拒否を期待する試験 2 本を正しい値へ変えて次に入れる |
| RV-2b-11(3b・3c) | 読まれない null を作らない。既知の null を固定種に入れ、等値を種類だけで決める(`f3ec0c7972`) | 済: 監査 17,861 本で失い 0、新しい誤り 0、得 720。null の誤り 8 本を正した。残る穴: `return` の無い `main` は、新しい道が拒否した後に旧経路で下がり、旧経路の演算は種類を見ない(2,430 本中 156 本が誤った値)。次は W1(型の誤りを拒否)、W2(旧経路へ落ちる入力を数える)。条件の一般化 4a・4b は 8f の後 |
| RV-2b-12 W1 | 旧経路の生の二項演算の 1 か所で、確定した種類の組を型の規則に聞き、型の誤りを拒否(`1d49ab9fe3`) | 済: 本体 +47/-4。監査 17,861 本で誤った値 108 → 0(前の行の 156 は、規則どおりの 48 本を誤りと数えていた)。失う正しい形: `return` の無い `main` の、null の局所と別の種類の等値(`return 0` のある版は前から拒否)。`String + null` の判定を types.md 4.1 に合わせた。次は W2(旧経路だけが受ける入力を数える) |
| RV-2b-12 W2(調査) | 新しい道の拒否で止めた時に失う入力を数える | 済: EXE で corpus 6,300 本中 38、`return` 無しの監査 5,989 本中 64。旧経路はまだ閉じない。次は V1(値を捨てる式の文と単項を同じ評価へ)、V2(null からの直線の再代入)、その後 8a〜8f |
| OR-5c-9 A2 | 借用値が届かない代入は、借用の被覆を持たない(`99b3ae953b`) | 済: 本体 +40/-36、loop 専用の cover を 1 つ削除。監査 19,101 本で失い 0、誤った値 0、得 4。A1(field の読み)は、`new` の中の格納に種類の検査が無く安全が呼び手に頼るため、検査を置く E1 の後へ。順: B → C1 → C2 → E1 → A1 → D1 → D2 |
| OR-5c-10 B | 実引数は、確定した operand から 1 度だけ綴る(`e700d653b5`) | 済: 整理だけの回。呼び元の組は、呼び元が貸す view 1 つから綴る。元の kind を見て組を引き直す分岐と、計算した実引数に有限集合を必須にする判定を削除。食い違いは C が値の種類を見て拒否する。監査 19,101 本で差 0。本体 +65/-51、A2 との合計は本体 +18・test +31。C1・C2 の後も増えたままなら、E1 の前に整理の回を入れる |
| OR-5c-11 C1 | 整数の入口を証明できない順序比較は、比較した所で検査する(`e9a4dc152e`) | 済: 整数でない呼び手が混じっても関数ごと断らない。全呼び手が整数なら今までの近道。監査 19,101 本で差 0、混ぜた呼び手の 500 本で得 75・失い 0・誤った値 0。Fault は比較の所で exit 70、漏れ 0。仮引数を読むだけの形に限る。A2+B+C1 は本体 +42・test +52(C2 の終わりに判定) |
| 閉じ 60 | 対象 `7fdf0d3ace`(OR-5c-6 3h0〜OR-5c-9 A2、RV-2b-7〜W1) | 済: corpus の EXE 2,727 → 2,731、成功 → 拒否 0。probe 13,971 本と End 5,168 本で漏れ 0、正 → 誤 0、値の差 24 は前が誤り。W1 で正しいのに拒否になった形が残る(`return` の無い main の、null の局所・種類を入れ直した局所・捨てる文の、違う種類の等値)。V1c と 8 で戻す。大きい入力 6 本は縮めた形だけ確認 |
| RV-2b-13 V1 | 捨てる式の文を同じ評価へ(`83e111aee0`) | 入れない: 形の道具と挿入 probe で成功 → 拒否(16・5・169)。V1c で、成功する出口の frame だけを出し、使われない fault frame を作らない形に直す。V2 は 8 の後 |
| OR-5c-12 C2 | `8097a969c3` | 借りた組を渡すだけの所の証明を外した(guard の無い instance の転送、結果の引き先)。監査: 19,101 本で差は拒否名 48 だけ、転送 672 本で得 116・誤り 0、漏れ 0。A2+B+C1+C2 の本体は +29。`static_execution_scope_preserves_…` は、無関係な object の転送が static の入口を止めなくなった分を、行の中身まで照合する形へ直した。次は片付け T1、続いて E1 |
| RV-2b-15 N2 | `7ff1172992`(保留) | 定数の条件を 1 つの関数で畳む。1 版は正しい program 16 本を失い、2 版は例外が 4 つに増えたので、どちらも入れない。原因は文字列・null・Float の真偽を断る古い門。順を N1 → 8a → 8b(その真偽)→ N2(1 版)→ V1c に変えた |
| OR-5c-13 T1 | `2c8e2b512e` | 片付け: Birth の実引数の照合で source と下書きの引き直しを 1 回に、行の綴り 3 通りを 1 つに、診断の重複を削除。本体 -51、A2+B+C1+C2+T1 で -22。振る舞いの差 0(19,101 本、corpus 6,728 本の全出力)。非借用の receiver・holder の cover は残す(消すと `boxtorrent-mini` など 4 本を失い、lib test では見えない)。次は E1(枝 `or5c15-e1`) |
| RV-2b-16 N1 | `9d10c721b8` | 真偽に変える所を値の評価の 1 か所に(`not`・整数の計算の条件)。src +106/-32。監査: 19,101 本で得 20・失い 0、真偽の組 444 本で成功 129 → 278・誤り 0。公開 JSON の失い 0。残る偏り: 掛け算の条件(演算の表に Multiply が無い)、`print(a - 7)`(根の一覧に PrintValue が無い)、入口に足した 2 つの種類の一覧。どれも 8a で消す表に入れる |
| OR-5c-15 E1 | `1b2d192ac4` | 関数に来た値を `new` へ渡すのに、先に比べる決まりを消した(3 か所 → 0)。検査は受ける欄(`x: i64` は呼び辺で 302)と store(103)の 1 か所ずつ。本体 +96/-126。監査: 19,101 本で差 0、E1 の形 1,248 本で成功 104 → 684・誤り 0・失い 0、Fault の道の漏れ 0。残り: 別名の `new Item(a)`、型の無い欄へ整数以外、method の中の `return h.v` |
| RV-2b-18 K1 | `4f8d4460dd` | 条件の入口で、もう何も決めていなかった仕分けを消した(null 比較だけの別の道、割る数の証明の下見、loop の中だけの門 2 つ、実引数の種類の門、早い戻り 2 つ)。演算の可否は表 1 つを聞く。src +18/-189。監査: 19,101 本で失い 0・誤り 0、普通の形 160 本は 79 のまま、loop の中の `a * 2 > 7` 型が通るようになった。残り: 割り算の拒否の名が後ろの段の名に変わる(O1 で元の理由を残す) |
| RV-2b-19 K2 | `952bf343d1` | 引き算・割り算・余りが、式の置き場(引数・初期値・代入・return・条件)の一覧を見て断っていたのを消した。足した判定 0、src +1/-22。`print(a - 7)`、loop の中の `print(a / 2)` などが通る。普通の形 79 → 84/160。監査: 19,101 本で失い 0・新しい誤り 0、計算と置き場の組 480 本で成功 187 → 276。前からの誤り 1 種: `return` の無い `main` の `["n" + 5]` が 5(次の回で直す)。残り: 箱の `new` の引数の計算、複合代入(K9)、0 で割る形は断りのまま |
| RV-2b-20 K3a | `a29f8de5e3` | `== null` の答えを、式の評価の 1 か所(`known_equality_v1`)で出す。null どうしは true、`new` の生きた箱と null は false。横取りしていた `DirectNull` 一式を消した(+44/-53)。断った loop の途中の計画は巻き戻す。null かもしれない箱は別の種類のまま、実行時に調べる。監査: 19,101 本で失い 0・誤り 0、null を返す関数・欄の形 72 本で誤り 0。条件・print・`!= null` は K3b |
| RV-2b-20b | `01951691e6` | 前からの誤った値の修理: `return` の無い `main` の `["n" + 5]` を print すると 5 だった。文字列どうしと同じ所で断る(`+` の片側が文字列なら文字列と見る)。+36/-9。監査: 誤り 7 種 → 0、別の書き方 60 本で 9 → 1。残り 1: 比較 `q.get(0) == 5` が真(書き込みの時に文字列を落とすのが根。次に直す)。失い 1 形: 同じ配列を `q.set(0, 3)` で上書きした後の print(3 が出ていた)も断る |
| 閉じ 61 | 対象 `845bc1237c`(OR-5c-10 B〜OR-5c-15 E1、RV-2b-16 N1) | 済: 成功 → 拒否 0、値の差 0、漏れ 0。EXE は full 2,782 → 2,784、corpus 2,731 → 2,733(新しく通るのは `bool-result` の `j4d`・`j4u`)。probe 16,835 本で通る物 6,435 → 7,362、End 6,179 本で 1,697 → 1,840。共通の OBJ 2,805 は同じ。中間の JSON だけ corpus の 266 本でバイトが違う。公開 JSON 809 は同じ。普通の形 78 → 79/160。大きい入力は縮めた形だけ確認、時間の比べは未測定 |
| RV-2b-21 K3b | `a90f691cef` | `==`・`!=` の片側に置いた変数の読みを、条件・print・初期値のどれも、1 か所(`compared_direct_read_v1`)で深さに関係なく貸す。初期値だけの一覧と、条件の狭い null の判定を消した(+57/-41)。普通の形 84 → 87/160。監査: 19,101 本で失い 0・誤り 0、種類と置き場を混ぜた 124 本で成功 10 → 44・誤り 0、漏れ 0、公開 JSON の新しい綴り 0。残り: 箱どうしの `==` を条件と print で(EXE の段)、loop の中の null 比較、`null` と整数の変数を条件で比べる形 |
| RV-2b-23 K4a | `9e445ae0da` | 読みの `a[i]` が、`a.get(i)` と同じ呼び出しの記録を Resolve で 1 つ出す。構文木は `Index` のまま、書き換えない。答えるのは Array と Map だけで、利用者の箱の `get` は呼ばない。`FastMemRegion` の中と書き込みは触らない(+52/-10)。普通の形 87 → 92/160。監査: 19,101 本で失い 0・誤り 0、正しい値の表と比べた 118 本で成功 0 → 39・誤り 0。残り(K4b): 書き込みの値に置いた `a[i]`、添字の計算、読み捨て、旧い読みの道の削除 |
| OR-O1 | `4c61ce33fe` | 最初に分からなかった理由を、文の記録(`PrefixNotCovered`)に 1 つ持たせ、後ろの段は自分の名の後ろに `cause=` で添える(つなぐ関数は `refusal_with_cause_v1` の 1 つ)。理由は判定に使わない(+188/-135)。監査: 19,101 本と普通の形 160 本で、通る・断る・出力・段の名の変化 0、変わったのは文だけ 784 本。理由が付いたのは断る 73 本のうち 6 本。残りの所は、書き直す回(K3d・K6・O3・O4)で触った時に付ける。独立の 2 本目はやらない |
| RV-2b-25 K5 | `512e7b5f30` | 公開 MIR JSON に、承認済みの 2 つだけを足した: 文字列の比較 `string_compare` と、呼び出しの結果 `"result":"bool"`。比較と結果の綴りは、公開と内部で 2 本ずつあったのを 1 本に。JSON から EXE を作る入口は広げていない(名前つきで断る)。監査: 今まで出ていた 1,010 本は 1 byte も変わらず、出るようになった 50 本の新しい語は `string_compare` だけ。普通の形は 92/160 のまま。K4b は K3d の後へ |
| RV-2b-27 K3d-1 | `0b4ba9fb49` | 配列へ書く値の種類を前もって決めず、普通の評価の結果で保存の仕方を選ぶ。整数でないと静的に分かる添字(定数・型を書いた local・`new`)は、`get`・`set`・`insert`・`a[i]`・`a[i] = v`・複合代入とも Resolve の 1 か所で断る。監査: 19,101 本で変化 0、普通の形 92/160。残り: 計算した添字(`"0" + ""`、`1 == 1`)は `return` の無い `main` で今も黙って通る(前からの穴)。K3g と E3 で直す |
| OR-O2 | `c4fa3cb33b` | 箱の method の `return` の値を、初期値と同じ 1 つの読み方で種類を決め、`return` だけの形ごとの文字列の判定を消した(+156/-105)。引数を素通しする `return a` は種類を足さない。普通の形 92 → 93/160。監査: 19,101 本で失い 0・誤り 0、欄の書き換えや注釈の 432 本で新しく通る 26 本は全部正しい値。残り(O2c): `return` を下ろす側はまだ初期値と別で、真偽・`a + 1`・文字列の欄の連結などは断る |
| RV-2b-29/31 K3d-2・K3d-3 | `4591804974` | 配列の literal の要素を、配列への書き込みと同じ普通の評価で作る。定数の文字列は「この読みに届く定義」から評価が 1 か所で答え、別に持っていた文字列・種類の控えと旧い下ろし方を消した(+217/-177)。公開 JSON は 139 本で block の並びだけ変わり、新しい綴りは 0。監査: 19,101 本で失い 0・誤り 0、`[-2.25]` のような負の小数が新しく通る。普通の形 93/160。計算・呼び出しの要素は K3d-4 |
| OR-O2c | `3f2cffdc64` | `return` の式を 1 回だけ評価し、その種類と関数の出口の約束で出口を選ぶ。文字列用の 2 回目の評価(`observe_text_return_expression_v1`)と、評価の前に見た目で種類を決める所を消した(src +136/-293)。`return me.s + "!"`、`me.s.length()`、`me.s.substring(0, 1) + "z"` が正しく通り、`: i64`・`: Bool` で文字列を返す形は断りのまま。残り: 文字列を返す出口が 2 つある関数と、型を書かない `return a + 1` は断り(O2d) |
| OR-O2d-1 | `c1d34bf4fa` | 呼び出しの結果を、置いた場所ではなく種類で受ける。「場所 × 種類」の手書きの表と、比較で作った真偽だけを受ける条件を消した(src +28/-48)。下ろす側は呼び出しの真偽を真偽のまま持つ。型を書いた `local k: i64 = 5` が配列の隣でも通る。真偽を返す関数の試し 160 本は、動く物 2 → 54、誤り 0。残り: 箱の method の真偽を local・print に置く形(O2d-3)、条件専用の口を消す(O2d-2) |
| RV-2b-38 K3d-4 | `6abedefb15` | 配列の中の計算した要素(`[n + 1]`、`["a" + "b"]`、比較、null・小数の local)を、書き込みと同じ値の評価で読む。`return` 無しの `main` で `["n" + 5]` の `get(0) == 5` が true になる誤りも直る。O2d-1 と合わせた 19,101 本: 新しく通る 102(値を全部読んだ)、失い 0、誤り 0。daily 94、二つの書き方で違う組 51 → 43。`return` 無しの `main` の 7 本は公開 JSON がいったん出なくなる(EXE の失い 0。承認 2026-12-28) |
| KR-1 | `e32c14ebee` | 式の計算から「どこに置くか」の名前(`ValueDemandV1`・`ElementValueV1`・`CheckedScalarDestination`)を消し、親が受け取れる class の一覧を 1 つの部品 `take_value_classes_v1` に渡す。欄の文字列は、いつも新しく取った持ち分。受け付ける形の差 0: 19,101 本と 26 組が同じ、公開 JSON 1,060 個はバイトまで同じ。place-count 178 → 162 行。親がまだ選ぶ 3 つの読み(`SelectedReadsV1`)は KR-2 で消す |
| OA | `69c1b77cef` | 文字列の欄がある箱と配列が、同じ関数にあっても通る。所有の検査に「片付け中」の状態を足し、欄の終了を `ObjectEndIfOwned` と同じ 1 つの列(宣言の逆順)で 1 歩ずつ数える。子の箱の欄も同じ列。検査は弱めず、否定の試験 14 形が断りのまま。19,101 本と公開 JSON 1,060 個は差 0、新しく通る 9 本は値も正しい。残り: 箱だけの関数の「未確認で通る」を理由ごとに数える |
| KR-2a | `a8d6404868` | 型の書いていない呼び出しの結果を、値の立つどの場所でも読む。`SelectedReadsV1::dynamic_result`(場所ごとの条件)を消した。`return "a" + v`・`return v == 1`・`return not v` などが、`local` に置いた形と同じ答えで動く。19,101 本と公開 JSON 1,060 個は差 0、別の組で 60 本が新しく動き、失い 0。残りの 2 つの条件(右の Text、根の下の operand)は KR-2b で消す |
| O2d-2 | `b351c71741` | 条件の中の呼び出しだけを読む受け口 3 つを消し、`issue_source_expression_call_v1` だけから読む(受け口 6 → 3、本番 +9/-275)。条件全体が呼び出しの時も、条件の持ち主が同じ口で読む。`if Main.flag(3) { … }` が動く。19,101 本と公開 JSON は差 0、失い 0、日常の 160 本は 94 → 95。残した 2 口(`local` と捨てる文)は、止めると今通る物が落ちるので O2d-3 と E2a-3 で寄せる |
| 閉じ 62 | 対象 `f7edd5925a`(O1〜O2d-2、K1〜K5、K3d、KR-1・2a、OA) | 済(O2d-2b で直した後): 前は動いた `apps/boxtorrent-mini` と公開 JSON 2 本が O2d-2 で断られていたのを、O2d-2b で戻した。公開 JSON は 809 → 883。ほかの成功 → 拒否は、前の答えが誤りだった 2 本だけ。漏れ 0。EXE は full 2,784 → 2,866、corpus 2,733 → 2,810、probe 20,783 本で 8,394 → 9,831、普通の形 79 → 95/160。今後は毎回 `apps/` の全部を前の版と比べる |
| O2d-2b | `7ac0274318` | 条件の中の呼び出しで、引数の読みが出した命令を、出した側が渡す。条件の側にあった「配列の読みなら足す」を消し、比較と真偽の入力にも static の呼び出しの発行口を渡した(渡していなかったのが大きい断りの原因)。本番 +42。`apps/` 708 本は O2d-2 の前と同じに戻る。条件の中の呼び出し 1,856 本で新しく動く物 114、失い 0。19,101 本は 16 本が新しく動き、誤り 0。普通の形 95 → 96/160。漏れ 0。残り: 配列が生きている時の `if Main.f(3)` は所有の検証で断る(CU で見る) |
| NL-1 | `f50bc21bc4` | 改行は文を終える。字句の列を 1 回見て、続きの改行だけを落とす関数 1 つ(`src/parser/newline.rs`)にした。parser が各所で改行を飛ばしていた所を消した(本番 -19 行、案内の文は別)。行の頭の二項記号と `return` の次の行の値は断り、直し方を出す。`.hako` 33 行を書き直し。構文 6,731 本: 失い 1(承認ずみの形)、新しく読める 3、差 12。`apps/` 708 本と公開 JSON 882 本は差 0。約 1 万 9 千本: 誤った値が断りに 1、新しく動く 1。残り: `.hako` の parser(NL-2) |
| CU-0 | `eb150d5dcf` | 呼び出しなどの結果の持ち方を、命令の名の一覧でなく結果の種類の網羅的な `match` で決める(本番 -45)。配列が生きている時に、型の無い呼び出しの結果を条件・Local・計算で使える(`local a = [1, 2]  if Main.f(3)`)。24,559 本: 新しく動く 67(値と Fault 302 とも正しい)、失い 0。`apps/` 708 本と公開 JSON 差 0、漏れ 0、普通の形 96/160。carrier の End を 1 つ抜くと段 5 と C が断る。完成 MIR だけで carrier の寿命を見る Rust の検証は無い(CU-5) |
| K3g-1 | `4a914411e6` | 局所の配列へ書く添字(`set`・`a[i] = v`・`insert`)を、読みと同じ普通の式の評価にした。添字の種類の規則は 5 か所から 1 つ(`require_integer_index`)。添字の一時値を終えてから値を評価する。本番 +164(段 5 の順の照合と、型の診断)。私の試し: 新しく動く 78、失い 0。真偽や文字列を添字にして別の所へ書いていた 18 本は型の誤り、範囲外を通していた 2 本は Fault 204 に。`apps/`・公開 JSON 差 0、漏れ 0、普通の形 96/160。残り: loop の中・field・`insert` の整数でない値・借りた引数の添字 |
| CU-1 | `3ed9418a71` | 式の途中の一時値を、文字列も carrier も型つきの 1 本の列のまま子の呼び出しへ渡す(発行側の「文字列だけ抜き出す」所 1→0)。文字列の取得の独立の照合は残した。箱の method の引数の所有の照合を 1 か所補った。本番 +26。End の欠落・入れ替え・別の carrier は 3 つとも断る。私の試し: 新しく動く 64、失い 0、`apps/`・公開 JSON 差 0、漏れ 0、普通の形 96/160。残り: `new` の引数で文字列と carrier が混ざる形(`arguments.rs:70`)は今は手前で拒否。広げる回で片付けを直す |
| CU-2 | `76fac849f3` | 枝で入れ直した文字列を、普通の片付けの列の項目(`TextBranch`)にした。横の列・`older`・場所の逆算を消した。`new`・配列・Map の確保の Fault の片付けは、発行の記録を独立の順で照合してから渡す。field の配列へ足す時の Fault の順も直した(新しい箱が先)。本番 +164。私の試し: 新しく動く 219、失い 0、答えを計算した 640 本で 112→308・誤り 0、`apps/`・公開 JSON 差 0、漏れ 0、普通の形 96/160。残り: loop の中の枝は loop が持つ(CU-4) |
| 閉じ 63 | 対象 `76fac849f3`(O2d-2b、NL-1、CU-0〜2、K3g-1) | 済: 承認の外の差 0。EXE は full 2,866 → 2,878、corpus 2,810 → 2,822、probe 21,854 本で 10,028 → 10,577、公開 JSON 881 → 883、`apps/` 70 → 71(`boxtorrent-mini` が戻った)、普通の形 96/160。漏れ 0、lib 4,943 成功・既知 53。別に、同じ 200 本を置き場だけ変えて測ると、外 120・`if` の中 64・loop の中 35。loop の断り 63 本が 1 つの名前に隠れている → LP-0・LP-1 を足した |
| CU-3a | `220fb37d61` | 持っている文字列を同じ変数に入れ直すと、新しい値が古い値の場所を継ぐ。外と loop の中で 2 か所だった決まりを 1 つの関数に。Rust の検証も、古い値の End が成功した辺だけで場所を継ぐ(C と同じ)。C は不変。本体 +30。私の試し: 入れ直しの 518 本で 210 → 328、誤り 0、失い 0、`apps/`・公開 JSON 差 0、漏れ 0。残り: 式の途中の値が 2 つ以上ある入れ直し(CU-3b)、枝の後の入れ直し(CU-3c) |
| LP-0 | `97b9d11bcf` | loop の断りに、最初に起きた理由と文の場所を付けた(前は `source Loop has an unavailable path` の 1 つの名前)。受理は不変。本体 +129。私の比べ: 27,376 本で動く・断るの差 0、変わった 516 本は断りの文の後ろだけ。分かった事: 入れ直しは値の種類(`root-class-or-transfer`)、条件は式の写し(`source-loop/bool/*`)で断る。直す順は CU-4・CU-5 の後に LP-1 |
| CU-3c | `04b68ba547` | `if` の後の文字列を入れ直せる。合流した値の片付け(`EndIfOwned`)と場所を、読む道と同じ証拠から渡す。本体 +43。私の比べ: 27,402 本で同じ、559 本が新しく動き、失い 0・誤り 0。入れ直しの表 0→420/432、daily2 25→27/40。残り: 若い別の文字列がある時の直値への入れ直し 12、2 つの合流した文字列の両方の入れ直し(C のフロー検査が断る)。CU-3b は停止中(動的な一時値が混ざる時の順。C の受理の判断待ち) |
| K4c | `0bd9ecd84f` | 種類の分からない値と整数の大小の比較を、書き方の一覧ではなく、値の class と持ち方で受ける。`a[0] > 3`・`x > n + 1`・`q.get(1 - 1)` が動く。本体 −46。私の比べ: 28,310 本で同じ、85 本が新しく動き、失い 0・誤り 0。別に作った 150 本は 6→108、演算の表 403→435/660。残り: 両側とも分からない値、型の無い仮引数を直接比べる形(公開の口が要る)。整数同士の一覧は K4d で消す(比較が 2 回出る件と一緒に) |
| CU-5 | `ad9d8c61e8` | 動的な carrier の二重の終わり・抜け・終わった後の読みを、完成した MIR だけから Rust で断る(前は C だけ)。発行と C は不変。28,636 本で失い 0・誤り 0、公開 JSON 883 本の差 0。最初の版は `if` の合流のたびに検査の時間が倍々に増えた(12 個で 25 秒超)ので、1 block 1 状態の固定点に直した(12 個で 2〜6 ms)。loop で `d = d + 1` を運ぶ形(前から拒否)で、終わった値を読む MIR が見つかった。CU-4 で直す |
| CU-3b | `e2223c9a05` | 文字列を入れ直す時の片付けを、「式の一時値(取った逆の順)→ 古い値」の 1 つの順にした。普通の時も Fault の時も同じで、並べ替え専用の `displaced.rs` を消した。照合は発行と別に順を作る。C は、置き換えの途中の `dynamic_carrier_end` を受ける条件 1 つだけ(メンテナの OK 済み、行数は不変)。28,636 本で失い 0・誤り 0、16 本が新しく動く。別に作った 10 形は 7 形が動き、値は全部正しい。依存の輪は 1,153 |
| CU-4a | `c3867a0140` | 固定の文字列(直値の Text)も、End を試みた時点で終わった物にする。今までは 2 回目の End を Rust の検査が黙って通した(C は止めていた)。本体 +2 行。二重の End・Fault 側のやり直し・End の後の読み・移っていない所への上書きを試験で止める。28,771 本が前と同じ、apps 708 本と公開 JSON の差 0。種類をまたぐ片付けの順の検査は CU-4c に分けた |
| CU-4b | `6fb0e87285` | loop が運ぶ文字列と動的な値を、普通の片付けの列の 1 項目(`LoopCarrier`)にした。入口では同じ場所の中身を Header の値に替えるだけ。横の道 6 つと 1 件の上限を消し、本体 -969 行。新しく 77 本が動き、失い 0、間違い 0、apps と公開 JSON の差 0。順は手で書いた試験 6 本(`tools/checks/loop_home_cleanup_order.py`)で見る。残り: 直値の Text 2 本(CU-4d)、loop の後の値の入れ直し・本体の `if` だけの更新(CU-4e) |
| CU-4e・d | `dec40da08a` | loop の後の文字列を、普通の値と同じ読み口で読む(読み口 2 つを 1 つに)。loop の後の入れ直し・初期化・次の loop、本体の `if` だけの更新、`if` の後の loop が動く。直値の文字列を 2 つ以上運ぶ時は、宣言の順に 1 つずつ入口へ渡す(C は不変)。検査は、別の loop への引き渡しも C と同じ順で見る。新しく 74 本、失い 0、間違い 0、apps と公開 JSON の差 0 |
| 閉じ 64 | `0252d5140f` | 合格。失い・値の差・漏れ 0。EXE は全体 2,878 → 2,897、probe 24,663 本で 11,472 → 12,646。lib 4,948 成功・既知 53、dev gate 67/67、seed 45/45。前からある問題 2 つ: 文字列の寿命の検査が `if` の数の 2 の N 乗で伸びる(CU-4c で直す)、field の配列の範囲外 `get` が `null` でなく `0`(O3・O4 で直す)。LP-1 は、横の依存をはがす → 写しと予定表を 1 度に消す → 運ぶ値の種類、の順に変えた |
| PR-2-6a-1 | reader が v3 の宣言の表・handle と string の型・`field_set` を読む(Astra `pr26` §1・§2) | 済(`f24f0fd300`): 版を読む所 2→1(`VersionV1`、v3 は種の権限なし)、宣言の表 `ObjectTable`、handle の綴りの解析を plugin と共有。`field_set` は受け手の箱・i64・借りた受け手・Fault 辺を照合。非空の検査は版の入口 1 か所(v3 統一に備える)。正例と負例 28 件。既存の文書・種・全部の段は差 0。writer は不変。本体 +388 |
| PR-2-6b-1 | reader が v3 の `new_box`・`birth_call`・`home_release`・`reclaim_unpublished` を読み、閉じた箱の入口で既存の Home の走査に渡す(Astra `pr26` §3・§4) | 済(`a1e6cc6fb8`): 所有の walk 1→1、閉じた入口 1→1(配列と箱の 2 条件、`ClosedBoxRootV1`)、「閉じているか」の判断 2→1(`is_closed`)。初期の公開は空で、Birth の正常の辺だけが公開に進める。Fault の極性に箱の取得を足す。v3 の op を読む所は `box_operation.rs` 1 つ。z09 の正例、負例 17 件(監査で 3 件足して拒否を確認)。既存の文書・種・全部の段は差 0。writer は不変。本体 +244 |
| PR-2-6a-2 | writer が箱の欄を書く公開の module を v3 で書き、保存バイトを source 無しで読み直す(Astra `pr26` §5、`pr26a2`) | 済(`3ccf28d4fd`): 選択 1→1(読み手 公開・内部・互換を渡す。旧 OBJ・selected EXE は内部)、版は `TransportV1::version`。宣言の表・v3 の綴りの持ち主 0→1。carrier は宣言と一致する暗黙の受け手だけ i64 を許し、照合した列を閉じた入口へ。整数は定数と裏付けのある引数だけ。v3 の関数 metadata は 3 キー、表せない契約は `contract-outside-profile`。報告用の箱 1 本が成功、5 本は拒否の名前だけ変化、他は差 0。本体 +440 |
| PR-2-6b-2 | writer が箱の作成と後始末の 4 つの op を v3 で書き、z09・ft0s を往復させる(Astra `pr26` §5、`pr26b2`) | 済(`97d5f71c68`): 綴りと選択の持ち主 `BoxRowV1` 1→1(選択は 5 op)。入口の契約は reader が保存した宣言から writer と同じ `build_parameter_entry_contracts` で 1 回作り直す。出口の契約は拒否のまま(PR-2-U で `declared_return_type_name` を承認後)。v3 の関数 metadata は 3 キーだけ読む(監査で足させた)。新しい成功 4 本、拒否の中身の変化 275 本は入力ごとの一覧で固定。他は差 0。本体 +139 |
| PR-2-7a | 種の確かめを repo に置く(Astra `pr2` の表の 7、`pr26b2` §3) | 済(`8abfd2c0d8`): 本体 0 行。固定の種 56 本(種 2・保存 45・境目 8・旧 v2 1)と負例 13、`expected.json`、`seed_v2_manifest.toml`(版・長さ・SHA-256)、`seed_v2_check.sh`(照合 → 空の場所で既存の種の道 → 実行と比べる)。種の確かめの持ち主 scratch→repo 1。回帰の確かめで、昇格の条件ではない(SSOT に 1 行)。後回し: gate の段(guard_rows 案)、7b 注入の Fault、7c 緩い道 2 つの退役(ユーザー承認済み、PR-3 か PR-2-U と一緒) |
| PR-2-U1 | v3 に戻りの宣言 `declared_return_type_name` を足す(ユーザー承認 2026-12-18、Astra `pr26b2` §1) | 済(`ac32eb885f`): 注釈がある時だけ書く。reader は関数に戻し、writer と同じ `build_return_exit_contract` で出口の契約を 1 回作り直し、通常の出口の値を確かめる。整数の証明は `IntegersV1` 1 つ。新しい成功 7 本(r6・r7・h4・cn_ii/cn_in の _d)、拒否の名前の変化 3 本(take の g5)。他は差 0。本体 +132 |
| RN-1e | Birth の残りと取った後の New の発行を 1 つのまとまりに(Astra `rn1rest` §4 の 1・2、`order` §1 の新しい決まり) | 済(`ca4163fcf2`): 消す物を先に名指しして全部消えた。発行の入口 2 → 1、選んだ道の発行 3 → 1(引数の `to_vec()` 2 か所を削除)、準備と 2 つの `pending` は core を借りる、birth-site の 2 段の借用と遅い計画の重複を 1 つに。ABI の消費と provider の拒否を pin。339 本で差 0。本体 −180・test +156・合計 −24(RN-1 の累積は本体 +361・test +817) |
| RN-1f | PHI・cleanup の記録と main の原本を 1 つのまとまりに(Astra `rn1rest` §4 の 3) | 済(`4bcf005107`): L と R を別の commit に。Dynamic の branch の原本の照合を 1 つの式に、main の引数の root の owner と source の照合を 1 回に、New の準備の port を 2 → 1。Text と Dynamic の検査、main の独立の照合はそのまま。339 本で差 0。本体 −16・合計 −16(RN-1 の累積は本体 +345・test +817) |
| PR-2-U2 | 公開 MIR JSON を v3 に 1 つにする:v1 の移し②の reader の側(明示の i64 の戻りの整数の証明) | 済(`5bcc46104a`): v3 reader の既存の整数の証明で、i64 の Return が頼る PHI の全部の incoming と初回値を照合(循環した算術の偽の証明は拒否)。v1 の v3 投影は 109 → 118/119(ID 388 はタグ付きの値に整数の根拠が無いので拒否のまま)。保存 v1・v2・v3 の読みは同じ。393 本で差 0。writer・実行の許し・種は変更 0 |
| close-41 | 束 41 の締め④(PR-3a・PR-2-U1・RN-1e・RN-1f)。基点は束 40 の候補の CLI、比べは AU-1 の道具、記録は import の証拠つきで保存 | 済(候補 `6b34768c2c`): 止まる種類の差 0。差は PR-3a の物だけ:c09 の経路 compat → V4(承認済み)と、拒否 → 成功 4 本(Bool の否定、出力は意味どおり)。公開 JSON 667 が一致。EXE 2,640 → 2,644。V4 2,626 → 2,631、compat 53 → 52。src 本体 −60・test +214。RN-1 の累積は本体 +345・test +817 |
| AW-1 | 配列の書き込みの失敗を Fault にする仕様と、検査付き Insert の kernel(ユーザー承認 2026-12-20、Astra `pr3c` §1・§2) | 済(`146c171ebe`): 仕様に評価の順と Insert の範囲(0 ≤ i ≤ n)・失敗の扱いを書いた。Array の本体が同じ lock の中で範囲・格納・要素の契約を照合。kernel `nyash.array.checked_insert_i64_v1`(Normal 0・Fault 1・InvalidContract 2)と Fault の理由 206・207 を正本から。archive の公開名 +1。古い Insert の 1/0 は互換で保つ。393 本で差 0。src 0 行 |
| RN-1g | 子と root の下書き・仕上げを 1 つのまとまりに(Astra `rn1rest` §4 の 4) | 済(`670fb98cd2`): `PendingChildPhysicalValidationV1` と re-export 3 か所を消し、子は全部の照合の後で直に登録。子と root の物理の境界の作り方を 1 つに(前半の検査の順はそろえない)。RN-1 で増えた test の同じ source と確かめを helper にまとめた(名前・期待値・入力のバイトは同じ)。339 本で差 0。本体 −35・test −109・合計 −144(RN-1 の累積は本体 +310・test +708) |
| PR-3b2 | EXE の入力を V4 にまとめる 2 回目:古い値の解放の義務が無い事を Resolve で決め、raw の代入まで届ける(Astra `pr3b`) | 済(`d592dcafb1`): 初期値を明示した 3 件だけ。既存の所有の走査の事実を completion に 1 回持たせ、Lower は target・束縛・古い SSA 値を照合して裸の ReleaseStrong だけを省く。3 件が compat → V4、出力と exit 0 は同じ。公開 JSON はその解放と、それだけが使う Const・Copy が DCE で消える差(私の判断で許可)。初期値なしの 8 本は同じ。393 本の外は差 0。本体 +378 |
| RN-1h | 出口の再束縛と封を 1 つのまとまりに(Astra `rn1rest` §4 の 5) | 済(`5f4f52772c`): preflight の `validate_call_entry` を 1 回に(選び方は `root && call_required` のまま)、再束縛の行の分けを 1 つの match に。RN-1 で増えた test の契約の写しと同じ確かめを helper に。339 本と unavailable 18 本で差 0。本体 −13・test −77・合計 −90(RN-1 の累積は本体 +297・test +631)。P 1 回では両方を負にできない見込み |
| PR-2-U3 | 公開 MIR JSON を v3 に 1 つにする:v2 相当の文書を v3 で読む(reader の側) | 済(`fcfd8fa632`): v3 の文書を既存の String と Array の decoder につないだ。v2 → v3 の投影の読みは 0 → 224/224(String 222・配列の生成 2)。共通の scalar producer の規則 2 → 1。保存 v1・v2・v3 と種 45 本の読みは同じ。投影した文書の実行は版で拒否のまま(実行の許し・種は不変)。束 41 の 4 本に expected を登録。393 本で差 0 |
| close-42 | 束 42 の締め⑤(PR-2-U2・AW-1・RN-1g・PR-3b2・RN-1h)。基点は束 41 の記録を `--check-base` で使い回し、同じ root でも確かめ | 済(候補 `2ffaf3bc35`): 差は PR-3b2 の 3 本(compat → V4、公開 JSON の解放と Const・Copy)と AW-1 の archive の公開名 +1。加えて `phase29x_rc_return_cleanup_min` の dump で同じ仕組みの 3 命令が消えた(前後とも同じ拒否、私の判断で許可)。expected 一致 266・不一致 0。V4 2,631 → 2,634、compat 52 → 49。src 本体 +374・test −22 |
| PR-2-U4 | 公開 MIR JSON を v3 に 1 つにする:Generic の reader の側(writer は P の後) | 済(`fb186c3f07`): 比較の種類・通常の Call の整数の結果・Text の加算を、オペランドの出所と実際の引数と戻りで照合(型のヒントだけでは認めない)。Generic の v3 往復 207 → 225/312。writer の第一拒否は 87 本(Const.Null 28、NewBox 25、Mod 10 など)。保存物の読みは同じ。投影の実行は版で拒否のまま。393 本で差 0。src 本体 +260(src/mir の外) |
| AU-2 | 道具の 2 つの直しと A29 の影響の名簿(tools だけ) | 済(`16627f8ee4`): `corpus_sweep.py` が公開 JSON の `source_file` を checkout 相対で比べ、`--check-base` は root が違えば使い回し不可。束 42 の別 root の比べは 94 → 4 本(残りは PR-3b2 の承認済み)。`failure_outcome_site_inventory --check --strict` の行番号を更新(334 件)。A29 の名簿:初期値の無い `local` は 157 本・326 束縛、当てると成功 → 拒否は dump 56・公開 JSON 13・物理 11・EXE 4 |
| TC-2 | IV-1 の残りの掃除(同じ規則の写し、挙動の差 0、RN-1 とは別集計) | 済(`7c4a9e22af`): DCE と memory-effect の定義の走査と生存の伝え方を 2 → 1(起点と dense・sparse は保つ)。`.hako` の `_coerce_text_compat` 22 個の統合は、拒否の診断が変わるので外した。使い手 0 の残りは無し。393 本で差 0。本体 −1 |
| RN-1i | P:公開の側から親の台帳へ戻る入口を閉じる(Astra `rn1net` §2) | 済(`7dd31329a2`): `CallValidationContextV1::ledger()` を package の中へ(公開の側からの戻り口 1 → 0、Seal の後の書き手 0、`RefCell` の貸し出し 0)。`FinalizedRootHandoffV1` を `Module`・`Callable` にして構築 1 か所、保存用の `keys` を削除。借用の use を数えるだけの投影 3 本を削除。339 本と unavailable 18 本で差 0。本体 −79・合計 −85(RN-1 の累積は本体 +218・test +625) |
| PR-2-U5 | 公開 MIR JSON を v3 に 1 つにする:Generic の writer の 1 回目(今ある綴りだけ) | 済(`aefc50be87`): 検査付きの整数の余り `%` を v3 で読み書きし独立に照合(正の除数の規則は同じ)。Generic の v3 往復 225 → 235/312。発行済みの StringLength も v3 で運ぶが、concat-if・literal-if は完成 MIR がまだ Call.Method なので 0/2(発行は Resolve・Lower の別の回)。保存物の読みは同じ。393 本で差 0 |
| RN-1j | P の後の一括の点検(RN-1 の最後のまとまり、Astra `rn1net` §3) | 済(`8348c973f5`): 再照会を 1 回の借用に、field の読みの生成を 1 回に、New の原本の 4 欄を `NewClaimOriginalV1` に 1 回だけ。test の準備と drift の検査を helper に。339 本と unavailable 18 本で差 0。本体 −43・合計 −111。**RN-1 の最後の累積は本体 +175・test +557(合計 +732)で純減は未達。** 権限の分け方は完了(公開の側からの戻り口 0・Seal の後の書き手 0・`RefCell` の貸し出し 0) |
| close-43 | 束 43 の締め⑥(PR-2-U3・PR-2-U4・RN-1i・AU-2・TC-2・PR-2-U5・RN-1j)。基点は束 42 の記録を `--check-base` で使い回し(3 つの plan とも適格)、候補も同じ root で回した | 済(候補 `cdb3134ad7`): 止まる種類の差 0。公開 JSON 667・物理 JSON 2,669・単体 OBJ 2,647 はバイト一致、実行 2,644 も同じ。expected 一致 266 → 270(PR-2-U3 の 4 本)、不一致 0。V4 2,634・compat 49・static-v2 6 は同じ。src 本体 +233・test +249(src/mir −102/−74)。RN-1 の累積は本体 +175・test +557 で確認 |
| PR-3d-1 | Script の検査済みの入口と結果を、P の第 3 の種類として保つ(経路は変えない、Astra `pr3d` §4 の 1) | 済(`5f17d56c09`): `FinalizedRootHandoffV1::Script` を足し、Lower は Normal の末尾を 1 回だけ渡す。最後の検査は完成 MIR の届く全 Normal 出口の ValueId と I64・Unit の分類を、共通の Copy の出所照会で照合(命令の完全一致はしない。Null は Unit にしない)。`1==1` の畳み込みも前と同じ。393 本・別枠 6 本・対照 2 本で全段差 0。本体 +261・test +108 |
| PR-3d-2 | 検査済みの Script の結果を通常の V4 で物理化する(Unit と I64、Astra `pr3d` §2・§4 の 2) | 済(`a779149391`): C は frame の無い `root_unit` と null の Normal 戻りを通常 V4 でも受ける(新しい名前なし)。検査済みの座標の Unit だけ `return.value=null` に投影。Script Unit 35 本のうち 32 本と別枠 int・add・local が V4(残り 3 本は入口の拒否)。393 本の物理 99/49/6 → 131/17/6、EXE 99/40/4 → 131/8/4。実リンクの OBJ で範囲外の整数(-1・256)が仕様どおり ExitCodeOutOfRange・exit 70 に(直接 EXE と同じ、私の判断で許可)。本体 +207 |
| PR-2-U6 | 公開 MIR JSON を v3 に 1 つにする:Generic の writer の 2 回目(承認済みの Null と Bool Not の綴り) | 済(`8f306e4c9c`): Null は `const.value.type="null"`・payload null で Void と別、Bool Not は実際の Bool の producer を照合して `op=unop,operation=not`。Generic の v3 往復 235 → 237/312。古い C の入口が JSON の true・false を 0 と読む誤りを直し(1・0)、ほかの読めない値は使う所で拒否。保存 1,290 本のうち 4 本が誤った値 → source どおりの値(and-reach・or-reach・or-skip・c02、直接 EXE と同じ)。既定の出力は差 0。src 本体 +65 |
| RN-1k | RN-1 の最後の正規化の小さな回(ユーザー承認 2026-12-21) | 済(`b51a37a800`): `UnacquiredRowsV1<C>`・`SiteRowsV1<R>` で同じ形の行の操作を 1 回だけ書き、型ごとのメソッドは残す。重複の拒否 15 か所を `insert_free_v1` に、差し替えの試し 6 か所を helper に。転送の getter は読める範囲が広がるので残した。339 本で差 0。本体 −38・test −16。**RN-1 を閉じる:権限を分ける仕事は完了、行の純減は未達(累積 本体 +137・test +541)** |
| close-44 | 束 44 の締め⑦(PR-3d-1・PR-3d-2・PR-2-U6・RN-1k)。基点は束 43 の記録を `--check-base` で使い回し(3 つの plan とも適格)、候補も同じ root。FFI は両側の source から別々に build | 済(候補 `148647e799`): 止まる種類の差 0。PR-3d-2 の compat → V4 が 32 本(物理 JSON・OBJ だけ変わり、実行は同じ)。拒否 → 拒否が 5 本(U6 の 4 本は call target の壁へ、PR-3d-2 の 1 本は具体的な名前どうし)。公開 JSON 667・実行 2,644 は同じ。V4 2,634 → 2,666、compat 49 → 17、static-v2 6。expected 270・不一致 0。src 本体 +495・test +327 |
| AW-2 | 配列の取得・書き込み・End を検査済みの形で V4 へ:最初の段(C の受け口と End、Astra `pr3c` §3・§4 の 3) | 済(`732b32a87b`): C は承認済みの `array_indexed_write`(set・insert、i64)を厳密に検査し、検査付きの kernel の status で両辺へ進む。End は今ある混合と residence の解放で閉じ、新しい名前は不要。正常の読み戻し・Insert −1 と n+1(配列は変わらず 206・exit 70)・Append の Fault・InvalidContract を C の test で確認。作り手はまだ無く、全コーパスで差 0。残りは AW-2b(取得と Append・Push)・2c(Set・Insert)・2d(公開 JSON) |
| AW-2b | App Main の counted local 配列への整数の Push を検査済みの形で V4 へ(Astra `pr3c` §2・§3) | 済(`e4f08c256c`): Resolve が証明が整数の Push に plain I64 の印を付け(Text・carrier との混在は拒否)、Lower は既存の `ArrayElementWrite` を Scalar で 1 回出し、Seal・Verify が照合する。返る読み取りは Resolve が具体的な名前で拒否。全コーパスで拒否 → 成功 23 本(source どおりの値)、具体的な名前どうしの移動 8 本、成功 → 拒否 0。V4 2,646 → 2,669。Script の root とリテラルの取得は次の回 |
| AW-2b2 | App Main の無注釈の配列リテラルを counted local の取得として V4 へ(Astra `pr3c` §2・§3) | 済(`a1c58efb46`): Resolve がリテラルを `New` と同じ取得として受け(要素は全部証明が整数)、Lower は確保の後に要素ごとに検査つきの LiteralAppend を 1 回ずつ出し、Seal・物理化が同じ構築の記録で照合する。Main の引数の配列は counted の外。全コーパスで拒否 → 成功 4 本(source どおり)、具体的な名前どうし 1 本、V4 2,669 → 2,673。本体 +414。Script の root は次の回 |
| close-45 | 束 45 の締め⑧(AW-2・AW-2b・AW-2b2)。基点は束 44 の記録を `--check-base` で使い回し(3 つの plan とも適格)、候補も同じ root。FFI は両側の source から別々に build | 済(候補 `ebec80be18`): 止まる種類の差 0。差は束の中で受け入れ済みの 36 本と入力ごとに一致(拒否 → 成功 27・具体的な名前どうしの拒否 → 拒否 9)。公開 JSON 667・前からの実行 2,644 はバイト・結果とも同じ。V4 2,666 → 2,693、compat 17、static-v2 6。expected match 270 → 285。GR-1 の数は同じ。src 本体 +498・test +170 |
| AW-2c | 書き込み 4 種を 1 つの確定行にまとめ、公開 JSON の `array_element_write` を入れる(Astra `sr2` §4) | 済(`2cf8b21671`): 発行の時に書き込みの種類を見分け直す所 4 → 0。元の記録の 1 つの名簿を発行と受け入れが読み、確定行が種別・producer・添字・値を持つ。Set・Insert は承認済みの `array_indexed_write` に綴る。公開 JSON は canonical の文書で書き・読み・往復(種の範囲は同じ)。expected 12 本を登録。差は公開 JSON の拒否の添え書き 20 本だけ。Set・Insert の Resolve・Lower は AW-2c2・2c3 |
| AW-2c2 | `ArrayBox.insert` の契約の行と、Set・Insert・添字つきの代入を Resolve・Lower へ(AW-I0 を V4 へ) | 済(`97f4f780cb`): Push 前提の部品 8 → 0。契約に `insert`(引数 2・`ArrayInsert`・値なし・`mutates_shape`・`cold_fallback`)を足し、counted local の Set・Insert・`a[i] = v` が Push と同じ部品を通る。AW-I0 は static-v2 → V4(出力は同じ)、公開 JSON は canonical の `array_element_write`。`array_min_ops` の dump は Push だけの形と同じ拒否へ(メンテナ受け入れ)。`plain/in/a3` は具体的な名前どうしの移動。古い生の Set・Insert の道は型つき・外へ逃げる・field の配列が使うので残す。本体 +587・test +113 |
| X-2 | 種のバイトを読む緩い道 2 つの退役(ユーザー承認 2026-12-18、Astra `crate-order` の表の 1) | 済(`db69eb468a`): `--mir-json-file` は `--emit-exe` との組だけ(単独は CLI が exit 2 で拒否)。`NYASH_VERIFY_JSON` の早い出口と、それだけが使う loader・v1 parse・getter を削除。種を読む道 3 → 1。reader test 3 か所は `decode_string_seed` へ移す。退役した道だけを見る script 46 本を削除。seed_v2 69 行・公開 6,449 本は差 0。本体 −1,170。builder の canary 70 本は main でも赤で、実行段だけ明示の退役(扱いは別の回) |
| Y-1 | 値の出どころの記録 `value_origin_callers` を 1 つにまとめる(Astra `crate-order` の表の 2、Y の第 1 束) | 済(`8899452868`): 発行中は `FunctionValueOriginFactsV1` だけに書く。通常の関数と直接下ろす関数の確定は、同じ `prepare → commit_into`(合流 2 → 1、metadata に書く所 6 → 2)。記録と診断の文は前後同じ、公開 450 本は差 0。本体 −17。記録は joinir debug の時だけで、関数ごとに切れていない。確定した診断の置き場が metadata に残るので、表の移管は未完了 |
| RT-1a | runtime の既定の準備:旧い探しの実測と、明示を子まで届ける(ユーザーの決定 2026-12-18、Astra `rt1-env`) | 済(`a08ee93b95`): 既定は exe の隣、env `NYASH_EMIT_EXE_NYRT` は退役、`HAKO_ROOT`・cwd の段も消す(1b〜1d)。この回は実測と配線だけ。明示が子に届かない道 6 → 0(`--backend llvm`・`ny_mir_builder`・selfhost_build・test)。env を設定する tools 12 → 2。453 本で差 0。旧い C ABI の 4 引数版は触らない(消すのは別の承認) |
| RT-1b | runtime の既定を exe の隣に:runner で 1 回だけ決め、env と root の探しを退役(ユーザーの決定 2026-12-18、Astra `rt1-env`) | 済(`0f1176cb00`): 決める所 4 → 1、省略時に読む env・場所 5 → 1。閉じた EXE と物理 dump の Ready は V4 に固定。省略で断られていた EXE 2,509 本が既定で通り、全部 明示と同じ結果。隣に runtime が無い CLI の物理 dump 76 本・static-v2 7 本の拒否はユーザーが承認。残り:runner を通らない入口(`From<Option<&str>>`)と harness の `--nyrt` 省略は RT-1c で直す |
| RT-1c | 4g0 の省略時だけの処理を消し、runtime の場所を runner の 1 つの解決からだけ作る(Astra `rt1-env` §3 の 3) | 済(`7c7aa75eaf`): 準備の callback・`compat_root`・互換の root の writer を消した(本体 −245・test −44)。runner を通らない入口 1 → 0、場所の型 2 → 1。RT-1b との差 0(586 本 × 3 形、EXE・物理・OBJ)。残り:OBJ だけ「明示したか」で Ready が V4 に行く(150 本で道が変わる)。RT-1c2 で解消 |
| RT-1c2 | Ready の単体 OBJ も V4 にし、`ready_to_lifecycle` の bool を消す(Astra `rt1-obj` 案 1、ユーザーの承認 2026-12-19) | 済(`1b67b8aac7`): 「明示したか」で道を選ぶ所 1 → 0。物理 dump・EXE・単体 OBJ の Ready は全部 V4。453 入力 × 3 形で、変わったのは承認の 79 入力だけ(隣に runtime が無い CLI で OBJ 73 本が明示要求に、6 本が拒否 → 成功)。link 13 本は直接の EXE と同じ |
| RT-1d | 道具(`ny-llvmc`・FFI)の暗黙の探しを退役し、exe の隣にそろえる(Astra `rt1-env` §3 の 4、ユーザーの承認 2026-12-19) | 済(`9fbed2115a`): 道具を決める所は呼ぶ所ごとの 3 → runner で 1。明示しない時に見る場所は ny-llvmc 2 → 1、FFI 6 → 1。子には親の FFI の絶対 path を渡す。一式を移すと EXE 0 → 123。`target/release` の CLI は 1,758 行で差 0。壊れた明示から探し直す所 2 → 0。旧い C 互換の探しは README に残す |
| close-37 | 束 37 の締め(X-2・Y-1・RT-1a〜1d)。基点は Y-1 の CLI、runtime と道具を同じ物で明示 | 済(候補 `653f6ca120`): 止まる種類の差 0。差は EXE の拒否のヒント 1 行の 10 本だけ(退役した env の案内 → `--emit-exe-nyrt`、名前と位置は同じ)。公開 JSON 672・physical 2,670・EXE 2,643・OBJ 2,646 が一致。expected 一致 269・不一致 0。sweep 5:23(close-36 は 5:25)。src 本体 +91・test +344(src/mir 本体 −81) |
| GR-1 | 下げる事だけを許す構造の ratchet を足す(GLM の提案、2026-12-19) | 済(`19257d6c76`): `mir_owner_count_guard.sh` に 9 行。台帳の欄 60・メソッド 835・書く file 161、依存の輪の最大の塊 1,166、Resolve で命令を作る file 15、下ろす入口 式 1・呼び出し 5・if 2・loop 1。増えたら失敗、減ったら基準を下げる。測る道具は runtime を引数で受け取る。道案内の無い path 11 → 0。compiler の code の差 0 |
| RN-1a | 台帳の 3 つの権限の 1 回目:スカラー演算と null 比較の発行表を Lower の非公開の型へ(Astra `rn1` 修正版 B) | 済(`455a5ae8a7`): `ScalarEmissionTableV1` に 3 欄。外に貸すのは読む 2 つだけ、記録は 3 か所に閉じた。`derived` の二重の空を削除。台帳の欄 60 → 58・メソッド 835 → 833・書く file 161 → 160。339 本で差 0。src/mir 本体 +44(名前のある操作へ移した分。RN-1 の終わりで純減を見る) |
| RN-1b | 台帳の 3 つの権限の 2 回目:「取った」を Lower の明示の操作に(Astra `rn1` #1・#2) | 済(`1c31b48be1`): `claims`・`result_claims` を L の表 `UnacquiredNewClaimsV1` へ。取る前は表、取った後は pending commit で追う(別の Taken 集合なし)。取る順と S2 の短絡順は同じ。読む所は問いと閉じた借用だけ。台帳の欄 58 → 57・メソッド 833 → 831。339 本で差 0。src/mir 本体 +211(純減は RN-1 の終わりで見る) |
| RN-1c | 台帳の 3 つの権限の 3 回目:field と引数の読みの原本と L の進みを分ける(Astra `rn1` #8) | 一部済(`082d268513`): field の読みの原本を private にし、L は `local`・`progress` だけ書く。行の登録は空いた site への 1 つの操作。RN-1b の表の小さな整理。書く file 160 → 143・輪 1,166 → 1,165。339 本で差 0。本体 +230。引数の種を 1 か所にする所は設計の判断で止め、Astra に相談 |
| close-38 | 束 38 の締め①(GR-1・RN-1a〜1c)。基点は束 37 の候補の CLI、runtime と道具を同じ物で明示 | 済(候補 `edaade59d5`): 止まる種類の差 0、他の差も 0。公開 JSON 672・physical 2,690・EXE 2,663・OBJ 2,646 が一致。expected 一致 269・不一致 0。lib の名簿は足した 3 本だけ。sweep 5:24。src 本体 +485・test +224(全部 src/mir)。RN-1 の終わりまでに本体と合計の純減が要る |
| RN-1c2 | RN-1c の残り:引数と構築の計画を R の 1 つの原本にし、commit と共有(Astra `rn1c` 案 B) | 済(`5c15e44412`): `NewClaimOriginalV1` を core が `Rc` 1 つで持ち、取る時は pending に同じ原本を渡す。写し 4 か所と commit の 2 組の欄を削除。書けるのは取る前の 3 つの操作だけで、`cores_mut` は表の中に閉じた。発行の重複と遅い計画の拒否を pin する test を追加。339 本で差 0。ratchet は同じ。本体 +57(RN-1 の累積は本体 +542・合計 +921) |
| SR-1p | Script の root の明示 return を退役する前の準備(挙動の差 0、Astra `sr1` §3 の 1) | 済(`5430ff950a`): 明示 return だけで終わる test 10 本を今の入力へ。C の test の 39 個の物理入力を `apps/tests/corpus/script-native-array/` に保存。test 専用の分類の写し(witness・旧 window)を消し、呼び手は本番の window へ。457 本で差 0。src 本体 −379・test −300。輪 1,165 → 1,163 |
| SR-1m | Script の root の明示 return に全部 A46(ユーザー承認 2026-12-20)、型付き配列だけの return の経路を退役(Astra `sr1` §3 の 2) | 済(`d2100b3cde`): Resolve の 1 か所で拒否。`ReturnExit` の admission・配列の recipe・`ScriptArray`・NativeArray の枝・parser の `RootReturn`・`NonfinalReturn`・C の作る元を退役。return の無い配列 20 本の最初の拒否と通常の末尾は同じ。457 本の差は承認の 6 本だけ。src 本体 −2,418・test −2,058。輪 1,163 → 1,158 |
| close-39 | 束 39 の締め②(RN-1c2・SR-1p・SR-1m)。基点は束 38 の候補の CLI、runtime と道具を同じ物で明示 | 済(候補 `4f25a71d03`): 止まる種類の差 0。差は SR-1m の承認の範囲の 6 入力だけ(成功 → A46 が 5、拒否 → A46 が 1)。公開 JSON 667・physical 2,665・EXE 2,640・OBJ 2,643 が一致。expected 一致 266・不一致 0。sweep 5:27。src 本体 −2,709・test −2,203。RN-1 だけの累積は本体 +542・test +379 |
| TC-1 | 使い手 0 の物と本体に置かれた test 専用の code の掃除(挙動の差 0、RN-1 とは別集計) | 済(`f6002ed8d2`): 使い手 0 の調べの module を削除。数値の参照の演算・MapStore shadow・retained parser を test の build だけに。空の collection 推論と operand 列挙の写しを削除。MIR map と道案内の古い行を修正。339 本で差 0。src 本体 −864・test +313・合計 −551。輪 1,158 → 1,157 |
| AU-1 | 毎回の手作業の比べを今ある道具に足す(tools だけ) | 済(`0c9fb4b106`): `corpus_sweep.py` に 4 段の差の 1 枚表と、基点の記録を使い回せるかの照合(CLI・runtime・道具・入力・import・設定・cwd・段)。`round_report.py` で ruler v2 の commit ごとの差と census の 1 回採取。lib の目録の差と既知の赤を 1 回の観測から。束 39・TC-1・RN-1c2 の手の数を再現。道具の test 17 |
| PR-2-7b | 種の確かめに注入の Fault を repo の試験として足す(PR-2-7a の後回し分、本体 0 行) | 済(`1a0ec9bb1f`): `tools/checks/fixtures/seed_v2/` に C の observer と期待値。種 2 本の直接と保存種の EXE で `new-first`・`old-end` の 8 件(exit 70、reason 100)。前の scratch の結果と出力・終了値が一致。通常の EXE・CLI・archive に注入の symbol は無い。PR-2-7c の緩い道 2 つは X-2 で退役済み |
| RN-1d | 呼び先と移譲を表の操作に閉じる(Astra `rn1c` §5 の行 57・58、#4・#7) | 済(`ca23399087`): lexical・root の行は `CallSlotTableV1` の insert・upgrade_pending・take だけが書く。経路は全部か無しの登録と表の上の移譲だけ。static return の移譲は検査の直後・引数の準備の前のまま。移譲の成功と 2 度目の拒否を pin。339 本で差 0。メソッド 831 → 830・書く file 143 → 142・輪 1,157 → 1,156。本体 −1・test +282(RN-1 の累積は本体 +541・test +661) |
| PR-3a | EXE の入力を V4 にまとめる 1 回目:型付き Bool の否定(Astra `order` §2 の 1) | 済(`eb3df2f6cf`): 完成 MIR の Bool の Not を、物理化で V4 の既存の false 定数と Bool の等値比較に写す。Resolve・Lower・物理 JSON の仕様・公開 C 名は同じ。c09 が compat → V4(exit 18、反転の対照 17)。393 本で差は c09 の物理 JSON と経路だけ。古い Not の分岐は直接 CLI/C と static-v2 に使い手が残り、削除 0。本体 +138 |
| close-40 | 束 40 の締め③(TC-1・AU-1・PR-2-7b・RN-1d)。基点は束 39 の候補の CLI、runtime と道具を同じ物で明示、比べは AU-1 の道具 | 済(候補 `d56e02a7c0`): 止まる種類の差 0、他の差も 0。公開 JSON 667・physical 2,665・EXE 2,640・OBJ 2,643 が一致。expected 一致 266・不一致 0。lib の名簿は RN-1d の pin 4 本だけ。sweep 6:00(Codex と重なった)。src 本体 −865・test +595。RN-1 の累積は本体 +541・test +661 |
| PR-2-U1 | 公開 MIR JSON を v3 に 1 つにする:v1 の移し①(reader の側、Astra `v3u` §4・`order` §2) | 済(`68c7f0b009`): v3 の reader が箱の無い文書の `object_definitions: []` を受理(表の欠落と空表からの箱参照は拒否)。タグ付きの仮引数は無注釈のまま、usize の契約は元の宣言から既存の規則で作り直す。保存 v1 119・v2 224・v3 12 の読みは同じ。393 本で差 0。writer・実行の許し・種は変更 0 |
| CMP-A | 借用整数比較の退役 A: 整数の証拠を 5 つの利用元へ | 済(`16bb1c7c6d`・`be7be3f89d`・`88e8b8eb39`、統合 `a26219ce2e`): guarded 実引数・field write・array set・Mul・整数 Return が、旧比較表ではなく `CheckedIntegerGuardV1` → 検証済み Normal Compare の対応を読む。旧表の直接の照会 5→0。9 入力・負例 16・対照 5 は段ごとに差 0。全体の確かめ二巡差 0。本体 −19。 |
| DZ-2 | test だけが使う本体 code を、その test ごと消す(メンテナの決定) | 済(`6c0c316ba5`・`fea97a2b00`、統合 `6f2e4a8e96`): 437 候補を再照合し、古い LoopForm・JoinIR の構造と使われない shadow の語彙表など 10 項目、lib test 15 本・doctest 2 例を削除(名前は統合前に承認)。427 項目は生きた契約の test の部品なので残す。全体の確かめ差 0、lib 6,454→6,439。本体 −219・test −261。 |
| BF-1 | compile できない feature 3 つの退役と、`--build` の既定を LLVM に(メンテナの決定) | 済(`af686cda44`・`2c1c1c2af2`・`f31841c36b`、統合 `6c6794dfaf`): `jit-direct-only`・`llvm-inkwell-legacy`・`cranelift-jit` と後ろの code、依存 crate 4 つ、無い module を呼ぶ test 10 本(名前は統合前に承認)を削除。`--build` は既定 LLVM、`cranelift` は `build/aot-backend-retired` で拒否。全体の確かめ差 0。src/mir 0、外側 raw −1,166。 |
| RN-1 | 正規化の 1 番目: raw new の中継を消す | 済(`35c354f37a`・`92271f4957`、統合 `298b29b88f`): 本番で呼ばれない package adapter の raw new の 22 メソッドと、scope の素通し 22 個を削除。生きた 5 呼び出しは `child_mut()` で実の child を借りる。claim の 1 回の消費と scope の完了の検査は従来どおり。全体の確かめ差 0。本体 −502。 |
| FT-1 | 共通の事実の表の 1 回目(メンテナの決定) | 済(`ba4d5f5ada`・`fb7a6099ad`・`ede37aa32a`・`c308ba7445`、統合 `c3878caef0`): 借用仮引数の実引数を、全 call の検索(2→0)ではなく元の親 method と ordinal(`method_argument_at`)で引く。`original.reads()` の列挙 2→1。使い手の無い読み口(+409)は外した。退役した関数を固定していた guard の 1 行を付け替え。全体の確かめ二巡差 0。本体 +42。 |
| EX-1 | 出口の終了順を 1 か所で決める(D1・D2・D4・D7) | 済(`81dbbc0008`・`26dd2d354c`・`8fae33bdf9`、統合 `e3525ae46a`): 明示の出口の後始末(引数 Map・loop Text を含む)と displaced の Home の順を、発行と照合が同じ正本から読む(各 2→1)。Fault 列の取り出しも 2→1。生成元 0 の `ArrayRelease` を削除。D5 は触らない。全体の確かめ二巡差 0。本体 −127。 |
| RC-wire | counted Box の Retain/Release を公開・Rust・C・EXE に通す(A+B、メンテナの決定) | 済(`3d29c5389a`〜`5fdd3c8b82` の 7 commit、統合 `37118cae2f`): direct の Pair を本物の serializer と strict な Rust の所有権の検証、同じ JSON で C の reader・object・link・EXE まで通す。1→2→1→0 で End と free が 1 回、null は何もしない、overflow は加算前に Fault。不正な所有権の MIR 7 種を Rust と C が名前付きで拒否。source の受理は不変、全体の確かめ二巡差 0。本体 +490、C shim +225。 |
| EV-D1 | 読み手 0 の env の名前を docs から片付ける(メンテナの決定、sonnet5_5) | 済(`e8ac7a3286`・`e57816d3a8`・`ac6a0edbd3`、統合 `bb9c8beae4`): archive の外の docs から 56 名を削除、手順が成り立たない 10 名は 1 行の注記で残す。docs の外・script が持つ・行番号固定の manifest にかかる 43 名は後の回へ。archive は触らない。基点で既に赤の docs の check 4 本は前後同じ。src 0。 |
| EV-D2 | EV-D1 の続き: docs の外の説明文と、行のずれで赤い manifest(sonnet5_5) | 済(`d717e9792d`・`f7568a50f1`・`9754925ae5`、統合 `44d008321f`): lang・apps・dev・tests の README と docs の残りから読み手 0 の env 28 名を削除(CHANGELOG は残す)。基点で赤の control-flow manifest を `--write` で作り直して緑に。ほかの赤い docs の check 3 本は script・registry の変更が要るので前後同じ。src 0。 |
| DC-G1 | 黙って赤の docs・tools の check を緑に戻す(sonnet5_5) | 済(`93f27ff638`〜`5b3e1f638a` の 6 commit、統合 `c91d8b0e43`): failure_outcome の manifest 4 本を `--write` で作り直し、`llvm_pipeline_inventory` を `llvmlite-compat` に追随、cleanup の lint に狭い許可 7 つ、route guide を registry に登録、無い script 名を README と card から削除。7 本が緑に。projection_binding は 7 本目の silent fallback(製品の判断が要る)で赤のまま。src 0。 |
| CD-1 | 現役のカードが名指す、もう無い check の名前を片付ける(sonnet5_5) | 済(`cfc32c2e38`〜`d55815f4d0` の 6 commit、統合 `65cea50a3b`): archive の外の phase card・taskboard・調査から、退役した tools の path 1,232 種類を外す(前例 `9c338e51b6` の形)。文中の言及は退役 commit を書いた 1 行の注記、移動した smoke 30 種は今の path へ。注記なしの退役 path の参照 1,935→0。956 file・−1,609 行。src 0。 |
| TR-1 | test を減らす専用の回・1 回目と、test の build の測定(メンテナの決定) | 済(`54aa5c7304`・`5af3436be4`・`e663f9eca3`、統合 `de049374d2`): 2 本を既存の後継(名簿の tl/g0、Pair の公開 lib test と固定 suite の EXE)へ渡して削除(名前は統合前に承認。後継も同じ故障で赤くなる事を確認)。ほかの 30 本は独立の観測があるので残す。test の build: 既定の profile は debug=true・line-tables-only とも 8 GiB で OOM、debug=0 は 224 秒。dev gate は既に quick profile(debug 0)。test −32。 |
| HP-1 | 公開の docs の家のフォルダの絶対 path を repo の相対 path に(メンテナの決定、sonnet5_5) | 済(`2e9f51be00`・`0959fb922d`・`0274333d30`、統合 `4a52af73b6`): archive を含む md 143 file・約 667 か所。リンク 510 本は文書からの相対 path(行き先は前後一致)、本文の repo 内 path は root から、repo の外は `<outside-repo>/`。行数は不変。script・code・guard が読む manifest の 26 か所は後の Codex の回へ。src 0。 |
| MD-1 | `FunctionMetadata` の死んだ表の退役(crate 化の準備、メンテナの決定) | 済(`b3917fe60f`、統合 `2098f5f1d2`): 書き手 0・読み手 0・JSON の検査だけの表 21 個を、書く所・型と一緒に退役。公開 JSON の key 2 つと、その表だけを試す test 16 本を削除(名前は統合前に承認)。guard が守る・読み手がある 8 項目は残す。metadata.rs の参照 51→48、最大の強連結成分 126→123 module。全体の確かめ差 0。本体 −1,713・test −885。 |
| LC-1 | 旧 `LegacyCallV0` だけを照合する route plan の退役(品書き ①、メンテナの決定) | 済(`af54e4b763`〜`3ebeff722c` の 4 commit、統合 `730a5f2f92`): 8 file と producer・登録・生成の読み表、旧 get だけの `MapMissingEmptyRoute` を退役。公開 key `map_lookup_fusion_routes` は空配列で残し、push/set の lane も残す。その道だけの test 114 本を削除(名前は統合前に承認)。guard は消さない。最大の強連結成分 123→121。全体の確かめ差 0。本体 −6,217・test −6,608。 |
| CR-3/4 | crate 化の最初の物理の移動(メンテナの決定) | 済(`5c9c345721`・`d654360ebc`、統合 `4fbd9b244e`): `EdgeArgs` を `hakorune_mir_core` へ(旧い入口は再公開)、空 carrier の手書きの判定 3→1。CFG の predecessor・dominator・定義 block・Catch を含む到達性を共有の読み取り解析 `src/mir/function/cfg.rs` へ。builder→verification 31→10 file。全体の確かめ差 0。build は 1 回ずつの計測で root の編集 30→34 秒(要再計測)。本体 −19。 |
| LP-2 | test だけで回る古い legacy port の退役(品書き ⑦、メンテナの決定) | 済(`04502b9744`、統合 `989cb0f890`): `RawLegacyChildLoweringPortV1` と static・instance の直接発行、そこからしか届かない静的 Main の互換の束を退役(旧型の行 218→0)。test 30 本のうち 12 本は今の入口へ移管、18 本は削除。guard `rawlegacy_nested_main_retire_guard.sh` とその行を削除(名前は統合前に承認)。全体の確かめ差 0。本体 −809・test −1,937。 |
| CE-1 | 環境変数の code の側の退役と、読む所の一本化(メンテナの決定) | 済(`2b73a75627`〜`fa54709ca8` の 7 commit、統合 `14ff95b703`): 読み手 0 の getter 20 個・書くだけの設定 30 個を退役、何か所でも読む 110 個を境界ごとに getter 1 つへ(`JOINIR_STRICT` は両方の綴り、`LOOPFORM_DEBUG` は env_bool)。src/mir の env の直接読み 54→22。test 1 本削除(承認)。設定されない動きの 85 個は表にし、selfhost の 7 個を残して退役と決定。全体の確かめ差 0。本体 −27。 |
| CE-2 | 中身の無い CLI option・VM の黙った逃げ道 7 本・設定されない env の退役(メンテナの決定) | 済(`4f8ed758dc`〜`092d2b39ac` の 3 commit、統合 `b31be50097`): `--jit-*` 15 個・`--compile-native`/`--aot` を削除(付けると exit 2)。VM の `unwrap_or(Ok(Void))` 7 か所は既存の `InvalidInstruction` に(通る入力 0)。env 78 個のうち 59 個を退役、設定元・既存の拒否契約・名前の差がある 19 個と selfhost の 7 個は残す。test の削除 0。全体の確かめ 2 周差 0。本体 −83。 |
| CE-3 | `--jit-native-f64` の退役・dev gate の欠けた smoke・公開 repo の home の path(メンテナの決定) | 済(`ccdfbae2cc`〜`3fa5eb6d40` の 3 commit、統合 `1326ec3434`): `--jit-native-f64`/`NYASH_JIT_NATIVE_F64` と plugin の f64→整数の読みを退役(float の読みは不変)。JIT の説明 50 file を更新。dev gate の HM1・G3 の 12 行を移動先の smoke へ(全 17 profile で欠け 0)。tools と docs の 21 file の path を相対に。全体の確かめ差 0。本体 ±0。 |
| CM-D1 | crate の完成図を設計図に書く(メンテナの決定 2026-12-04、sonnet5_5) | 済(`6d2d6ec6e6`、統合 `850cafaf7a`): 設計図に 27 節(MIR の目標 8 crate `defs`・`core`・`ir`・`resolve`・`builder`・`verify`・`opt`・`json_emit`、依存の向き、段 2→3 と段 5 を公開 API で守る事、今の 6 crate の行き先、剥がす順)。古い crate 分けの SSOT 2 本の頭に「27 節へ移った」の注。docs だけ、+87 行。食い違い 9 か所は記録のみ |
| G-fix 1 | 見張りの共通の道具(束 1 の 1 回目) | 済(`416f52829a`〜`2c81dc6865`、統合 `4ed5062d83`): mimalloc を固定 pin から手元で build、EXE runner の toolchain を Cargo で鮮度確認して同じ profile の成果物を渡す、provider の 4 利用元の path と SHA-256 を共有。E1 の元 workload 3 本は MIR 生成の既知の拒否のまま。src・lang・crates は 0 行 |
| CMP-B2 | 古い比較の道を通常の比較へ(束 1 の 2 回目) | 済(`cf3d13686e`〜`a4463025a6`、統合 `4ed5062d83`): 比較を通常の二項式の source・LocalSSA の Copy・確定 CFG の Branch へ。旧 11 API の本番の呼び出し 21→0、専用 file 2 本を削除、本体 −341。仕様の通りに移った差(dynamic-operators.md 379–395・types.md 539–549): y1・z1 の MIR、y2・y3・y4・m1・m2・counter-bool は EXE 前の拒否 → 実行時 TypeError 302・exit 70。counter-string は拒否名だけ変化(足した入力) |
| VB-1 | 確かめを速くする道具と束 1 の全件(束 1 の 3 回目) | 済(`e2a6c26650`〜`b524ea3ee0`、統合 `4ed5062d83`): `tools/checks/corpus_sweep.py`(EXE は 1 段、長い入力から、再開可)。全件 1 周 約 23.5→12.6 分、全 lib 49.3→9.8 分(本体だけ opt0)、K2 501→133 秒(quick、当たり 0 個は赤)。名簿・監査 2 周と 4 app・selfhost で認めた範囲の外の差 0、dev gate quick 67/67。test の削除 0 |
| CR-5 | `ir` crate の始まり(束 2 の 1 回目、設計図 27 節) | 済(`3a450f6104`〜`9814ee1f48`、統合 `772a069377`): 命令の物理の語彙(Array write の kind・Text/Dynamic の operand・`MemOpKind` など)を `hakorune_mir_ir` へ、旧 path は再公開。Dynamic operation と pinned Text の ID は元の発行者に残す。`MemOpKind` の繰り返し 4→1。使われない `hakorune_mir_joinir` を退役(test 3 本の削除はメンテナの OK)。本体 −99 |
| IR-N1 | 命令と block の重複を消す(束 2 の 2 回目) | 済(`e555c46053`〜`43215ea04e`、統合 `772a069377`): `instruction_kinds` と JoinIR の id remapper を退役(test 9 本の削除はメンテナの OK)、使う値の書き換え・タグ名・表示・CFG の行き先・SSA の定義索引を 1 つに。本体 −945、test −1,000 |
| BS-1 | birth の中の `me.method()` を通す(束 2 の 3 回目) | 済(`2881086698`〜`aac2de99ec`、統合 `772a069377`): 未公開の receiver を、同じ box の証明済みの一段の Unit method に貸す(lifecycle.md 157–164)。Core method の判定は既存の表引きを共用。正の例 1・負の例 5 を名簿へ。82 本は拒否のまま後ろの壁へ(F3・E1 は `usize` 戻り値)。全件 2 周で受理の差 0、dev gate quick 通過。束 2 で本体 −825、test −963 |
| SE-1 | 入口 compiler_stageb の最初の壁を越える(束 3 の 1 回目) | 済(`0b2b1af4cb`〜`1b4fcb3e86`、統合 `421610f333`): StageBTraceBox の 8 か所を static 呼び出しへ、利用元 0 の stub 3 つを削除、`V1PhiAdapterBox` を static box に。入口は `AppMainDirectCall(IndexSeal)` まで進む。parser の文脈の目印を整数にした 2 commit は TX-1 で revert(source でコンパイラの穴をよけない) |
| TX-1 | 連結・substring の Text を local 配列へ push(束 3 の 2 回目) | 済(`645002c5f6`〜`09c5e55694`、統合 `421610f333`): Text の出典の判定を `callable_source_ledger.rs` の `text_source_at` 1 本に(旧 `core_method.rs` の判定 −111)。既存の checked 評価と Text-copy append を使う。正の例 2・負の例 4 を名簿へ。14 本が後ろの壁へ。本体 +1,119 |
| UR-1 | `: usize` の戻り値を selected C で検査(束 3 の 3 回目) | 済(`19b974513e`〜`70f934bc36`、統合 `421610f333`): 既存の ReturnExitContract と元の return site を V4 公開形式に載せ、cleanup 後に範囲を検査。Fault reason 115(ユーザー決定 2026-12-04、usize のみ)。field と比較の発行を共用。25 本は `ordinary-new/integer-field/source-missing` へ進み、F3・E1 は未復旧。全件 2 周で成功 → 拒否 0、selfhost EXE 160→160、dev gate quick 67/67。束 3 で本体 +1,447、test +50 |
| DL-1 | 消すだけの回: 束 14〜17 の「整理したい所」と、呼び手が 0 の code | 済(統合 `a810c6e9a7`) |
| IS-1 | 入口の `IndexSeal` を越える(束 4 の 2 回目) | 済(`f62653fd1a`〜`1a48ef7104`、統合 `2e193792bf`): file mode の static method を Box 所有者つきのキーで登録(重複キーの直し)。事前照合の範囲は DL-1 と同じ(IS-1e)。19 本が後ろの壁へ、正の例 1・負の例 1 を名簿へ。Lower の分岐追加 0。全件 2 周で成功 → 拒否 0、selfhost EXE 160→160。束 4 で本体 −188、test −1,463 |
| SF-1 | 元の call・引数番号ごとの渡し方を記録(束 5 の 1 回目) | 済(`99a50cf6d7`〜`0cfe5a40fa`、統合 `a5058c8b97`): 実引数の準備時に「I64 と分かっている」か「借用を tag と payload のまま渡す」かを 1 か所で記録。Dynamic carrier 取得の入力に `scalar` 形を追加(ユーザー OK 2026-12-05)。旧 `tagged` の MIR 表示 19 入力のみ変化。C 公開形式の正負 11 ケースを固定 suite へ |
| SF-2 | static 呼び出しの結果に、比較を通った整数の事実を残す(束 5 の 2 回目) | 済(`345070bf41`、統合 `a5058c8b97`): checked compare の Normal を通った値は I64 のまま返す(SF-2b で normalize_size の carrier 化を戻した)。`w16.hako` の dump が成功、pick 4 本を名簿へ。既存 EXE の実行差 0 |
| SF-3 | 箱をまたぐ無注釈の転送(束 5 の 3 回目) | 済(`a57f1f587e`、統合 `a5058c8b97`): 元 call・ordinal で箱内・箱間を同じ規則に。縮約 6 本を名簿へ。閉包の `string_scan.hako:21` 31 本が `json_scan.hako:101`・:56 へ。汎用拒否への移動 5 段は元の壁の通過を trace で確認。if の合流(B)は退避。全件 2 周で成功 → 拒否 0、selfhost EXE 160→160。束 5 で本体 +987、test +130 |
| CR-6 | 物理の呼び出し定義を defs から ir へ(crate 化 (d) の最初の移動) | 済(`a5237ad5f8`〜`69481373cc`、統合 `9e2fc3b566`): `call_unified.rs`・`physical_callable_lane.rs` を `hakorune_mir_ir` へ。defs→core 1→0、ir→defs 0→1、root への逆辺 0。使い手 51 file・80 か所は import だけ。2 crate の unit test を quick-static へ登録。試し 133 本で受理差 0、全 lib の名前と結果が一致。本体 −5(src/mir −2) |
| DL-2 | 同じ判定を 1 つに(束 6 の 1 回目、削るだけの回) | 済(`5f10155dec`〜`87d5762a6d`、統合 `c2b5ebc955`): static の整数の実引数の判定 4→1、frame の同一性 3→1、旧 I64 判定の呼び手 28→24。汎用の拒否 `unsupported-or-unavailable` に元 call・ordinal・引数の位置を付けた(23 入力)。受理差 0。本体 −19 |
| SF-4 | if 合流の試作 B を 3 つに分けて戻す(束 6 の 2 回目) | 済(`b6eb666158`〜`59ca7e4698`、台帳 `b55072cb9a`、統合 `c2b5ebc955`): 比較の記録を `function/integer_comparison_record.rs` へ。引数の由来を 1 つの enum にし、公開側が全 incoming と照合。検査済みの整数の if 合流を、段 2 の事実を読んで受理。alignment は `:82` のまま。閉包 30 本が `json_scan.hako:101` から `json_frag.hako:235` などへ。SF-5 は止まる線で退避。全件 6,430×2 で成功→拒否 0。束 6 で本体 +722 |
| SF-6 | static の NullableText の結果を戻す(束 7 の 1 回目) | 済(`c86c74aee1`〜`1f840c46bc`、統合 `ddc5edaa25`): static の NullableText の結果と Return の素通しを、元 call の証拠で受理。SF-5 の 2 つの止まりは上の段の検査で直した。規則の持ち主 5 か所を 2→1。下の段の新しい分岐 0。本体 +165 |
| DB-1 | Dynamic の結果を call の間だけ借りる(束 7 の 2 回目、決定 A) | 済(`97517ad758`〜`e3d7b4d2af`、統合 `ddc5edaa25`): 呼び手が生きた token から tag/payload を同期で借りる。null・I64・Bool・Text(コピーなし)、Box は実行時に InvalidContract。公開は export `nyash.dynamic.checked_borrow_tagged_v1` と JSON actual `borrowed_carrier`。C build に書式検査。拒否の前進 9 本。本体 +662 |
| TJ-1 | Text の if 合流(束 7 の 3 回目) | 済(`25da2287ab`〜`89a83ea900`、統合 `ddc5edaa25`): 片腕で入れ直した Text を if の外で読み、既存の Phi と EndIfOwned で片付ける。合流規則と目録の持ち主 2→1。新規成功 1 本(`plain/in/p10.hako`)。45 本は `json_frag.hako:235` のまま。全件 6,446×2 で成功→拒否 0。束 7 で本体 +1,865 |
| DL-3 | 重なった持ち主を詰める(束 8 の 1 回目) | 済(`e05224fb74` まで 5 commit、統合 `0705bed073`): 持ち主の数え道具の誤検出を直し、基準を下げた(binop 15・compare 11・unary 3・opaque 0)。挙動の差 0。本体 −12 |
| TC-1 | 計算した式を Dynamic の借用で運ぶ(束 8 の 2 回目) | 済(`5b0e255a70`・`88556f1aee`、統合 `0705bed073`): 借用の出所を局所と `ComputedRoot` に分け、計算した根は段 2 で根と全部の子がそろった時だけ資格を取る。欠けたら基点と同じ拒否(N7)。片付けは EXE で各 1 回を確認。`call_emit_box.hako` の拒否が後ろへ進んだ。本体 +553 |
| DR-1 | 要らなくなった古い道を消す(束 8 の 3 回目) | 済(`2ba8103d9c`〜`6368dd74e1`、統合 `0705bed073`): Loop と字句の Text End の投影を段 2 の 1 か所に、古い Home の suffix 照合を片付け順の持ち主に、分岐 Phi の Text 検査を Scalar と同じ幾何に寄せた。S1・F1 は届く入力があるので残した。全件 6,446×2 で成功→拒否 0、EXE 2,557 同じ。本体 −7 |
| DF-1 | 区切りがずれた return の片付け(束 9 の 1 回目) | 済(`5f020bd0e9`・`24f30bd069`、統合 `2a087f33df`): 実行用の Text Phi の return を片付けの照合に通し、`EndIfOwned` を 1 回にした。`j9` が EXE で exit 4。dump は後ろの `string-owned-escape` へ(B)。本体 +16 |
| SK-1 | 借用の Text の scanner と StageB の整数の実引数(束 9 の 2 回目) | 済(`507993f7dd`・`9ba4e26f61`・test `3c52c1e2a8`、統合 `2a087f33df`): 所有の Text の Add と短絡の比較を条件に認め、StageB の checked 整数の実引数と元の拒否を残した。scanner 53 本は後ろの拒否へ(B)。全件 6,446×2 で成功→拒否 0、新しい EXE 12 本。本体 +176 |
| AY-1 | 型の無い結果を普通の Array へ(束 10 の 1 回目、AY-1b を含む) | 済(`7284a95c57`〜`f73364e5b6`、統合 `b6964a9b2d`): Text・null の結果を checked append で普通の ArrayBox に入れ、同じ関数で `size()`・`get(j)` で読む。carrier の Append を引退。`c07` が EXE で exit 15。拒否は元の Push の site を名指す形へ。全件 6,446×2 で成功→拒否 0。本体 +347 |
| DZ-1 | 使われていない古い道を消す(束 10 の 2 回目) | 済(`b04235dc8d`〜`632a96b5e0`、統合 `b6964a9b2d`): kernel の export 29 本、MIR の未参照の読み口、Placement の Python 試作、PinnedText の 4 命令と専用 C・guard・smoke を引退。全体 +372/−10,227、振る舞いの差 0。HotCore は公開出力があり残した。本体 −859・test −770 |
| LO-1b | lifecycle-v4 の EXE に、選んだ時だけ LLVM O1 | 済(`7539651fee`、統合 `fb79350835`): options 付きの入口を 1 つ足し、古い入口は O0。段 1 だけ `default<O1>`・codegen `Less`、0・2・3 は O0。IR の属性は足さない。O0 の差 0。O1 の差は `v/c.hako` だけ(折り返しの答えが先に出る)。既定にするかは後で決める |
| DT-1 | MIR の出力を HashMap を回す順に頼らない | 済(`47c9af159a`..`6cdc61559b`、統合 `07323e700f`): `MirFunction.blocks` と箱の宣言の map を BTreeMap に、constructor は key の順。並べ直すだけの sort 60 か所を消す。候補 2 回は byte まで一致。基点との差は、もともと揺れていた `local_stmt.hako` の 1 本だけ。dump は約 3% 遅い |
| CM-1 | C の V4 の独立の確かめに、借用 Array の子 Map の支えを持たせる | 済(`fc8a5993ef`、統合 `2f89cec8f3`): 既存の worklist の状態と合流に、install の子の支えを足す。子の End・入れ場所の移動で失効し、次の読み取り・受け渡しで判定。子を先に閉じる Fault の cleanup は通る。拒否は既存の `unsupported-cohort` `phase=flow`。O0・O1 の正負 3 対。名簿・監査・133・selfhost は差 0、2 回の間も 0。`src/mir` 0、C +200/−61。 |
| S2-1 | 掃除の段 2 の 1 回目: builder の test だけが使う本体を、その test と消す | 済(`4eb0e006ac`..`412856a883`、統合 `2150ffaa27`): 読まれない extern の test を mount(free は void の契約に直す)、消えた if_control の test を退役、2 回 mount の test を 1 回に、caller-zero 17 個を消す。承認済みの test 68 本と本体 91 定義を消し、残す test が使う 42 定義は test build へ。名簿・監査・selfhost は差 0、2 回の間も 0。本体 −1,779、test −1,875。 |
| S2-2 | 掃除の段 2 の 2 回目: compiler・N/ ほかの test だけが使う本体を、その test と消す | 済(`a6b0985843`、統合 `fee4b34926`): 承認済みの 104 項目のうち 33 定義を消し、本番の入口で同じ事を確かめられない 71 定義は `#[cfg(test)]` へ。承認済みの test 9 本だけを退役。名簿・監査・selfhost は差 0、2 回の間も 0。本体 −1,581、test +1,505(git の差は −359)。 |
| GG-1 | 毎回走る guard を緑に戻し、C API の transport を分け、LLVM の既定を O1 にする | 済(`90992806ec`..`a3b17504e5`、統合 `b3107b5170`): 毎回走る guard 4 本と名前・道・実行の仕方を直し、対象の消えた guard 1 本を退役。`capi_transport.rs` は 818 → 559 行。既定は O1(`HAKO_LLVM_OPT_LEVEL=0` で O0)。全体 6,251 件は O0 も O1 も基点と差 0。O0 と O1 の差は `v/c.hako` の 1 本だけ(時間切れ → Fault 102・exit 70)。`dev_gate.sh quick` は 57/66 → 62/65。|
| HI-1 | selected Dynamic の helper を、名前でなく 2 つの印と契約で受け入れる | 済(`95d8e2f1d4`・`135960567a`、統合 `27e3567cab`): C の shim と Rust の linker から `ParserScanLoopBox.skip_while/4` の決め打ちを外した(メンテナ OK の受理の変化: 名前だけ違い契約を満たす helper が拒否 → 受理)。正例・負例は dev_gate quick と linker の test から走る。全体 6,251 件は基点と差 0、2 回の間も 0。|
| S2-3 | 掃除の段 2 の 3 回目: resolved・source・loop ほかの test だけが使う本体を、その test と消す | 済(`c7bf2fea88`..`606dee9023`、統合 `a2f29ffa2a`): 承認済みの 108 項目のうち 44 定義を消し、本番の入口で同じ事を確かめられない 64 定義は `#[cfg(test)]` へ。承認済みの test 6 本と helper 1 個だけを退役。名簿・監査・selfhost は差 0、2 回の間も 0。本体 −1,549、test +987。|
| GR-1 | どこからも走らない guard を消し、意味のある物を繋ぐ(その 1) | 済(`0d265158ba`..`250d4c84e8`、統合 `8dc208be8a`): メンテナ OK の L4(GG-1b の退役の候補 13 行、guard 15・付き物 34)を消し、quick-static は 37 → 24 行。生成物 13 file を作り直して比べる検査を 1 行足した(中身の差 0)。CLI・shim の SHA-256 は基点と同じ。L1 は付き物に `lang/generated/` の生成物が入るので止まり、続きは次の回。|
| GR-1b | GR-1 の続き: L1〜L3 を消し、通る guard を繋ぐ | 済(`89ab0e5a73`..`333fc221c7`、統合 `8269e975ad`): メンテナ OK の一覧どおり、guard 2,311 本・付き物 1,971・使い手の無い file 465 を消した(rust_lifecycle の生成物 101 を含む)。C の形当ての枝を守る 127 本と `tools/allocator/` の 50 本は残す。繋ぐ候補 8 本のうち通る 6 本を quick-static に足した。CLI・shim の SHA-256 は基点と同じ、selfhost 488 は差 0。|
| S2-4 | 掃除の段 2 の 4 回目: 小さい module と caller-zero の連鎖を、その test と消す(S2-5 を含む) | 済(`c45dea84fb`..`fead8917e2`、統合 `a2be3390ed`): 承認済みの 99 項目のうち 71 定義と caller-zero の根 8 個を消し、17 定義は `#[cfg(test)]` へ。承認済みの test 10 本と helper 8 個だけを退役。消した module 3 つを root の目録から外した。全体 6,251 件は差 0、2 回の間も 0。本体 −1,639、git の差 −1,700。|
| IR-1 | 本番から届かない島 K1・K2・K3 を退役させる | 済(`b4dabb1a6a`..`ccff2eb7a4`、統合 `8b8eb6b14d`): 常に Ok の cleanup の検査と効かない env `NYASH_CLEANUP_ALLOW_*`、Dynamic Loop canary と旧 rebind、Script の読まれない受領証の欄を消した。後始末・二重の完了の拒否・source と Match の照合は残す。承認済みの test 8 本だけを退役。全体 6,251 件は差 0。本体 −496、test −780、git の差 −1,694。|
| RG-1 | 毎回走る入口に残る赤を減らす | 済(`29a25bf771`..`78cdd93556`、統合 `fa8fa08bce`): 古い guard の語・anchor・基準を今の source に合わせ、退役した code を求める pin を退役の commit 付きで外した(負の pin は残す)。weak handle の cache が寿命を延ばす不具合と、入れ子の gate の位置の不具合を直し、vm-reference の build を戻した。承認済みの test 3 本を退役し、lib の台帳を取り直した。quick-static の赤 6 → 0、dev_gate quick の赤 3 → 0。全体 6,251 件は差 0。|
| LR-1 | lib の赤の test を、入力を名簿に移してから消す・書き直す | 済(`0faf9edcb9`..`2ffe6f35e3`、統合 `e0bd936c1f`): 元の入力 9 本を名簿へ(5,987 → 5,996)。メンテナ OK の 13 本を退役し、9 本を今の正規の入口で同じ誤りを見る形に書き直した。全 lib の失敗 88 → 68、新しい失敗 0。全体の確かめは差 0、quick-static 32/32・dev_gate quick 66/66。|
| WC-1 | 読まれない latest-fresh の TLS cache を退役 | 済(`9f4888aa7e`..`fd962a41e0`、統合 `dd7201cdaa`): 専用の test 2 本だけが読んでいた TLS cache・登録の時の更新・読み口を退役(メンテナ OK)。別 thread の LIFO 再利用で weak・古い lease・raw 番号を見る test を 1 本追加。retain→release 44.49 → 33.72 ns、発行→set_his→解放 160.82 → 144.96 ns。C ABI の名前差 0、全体の確かめは差 0、quick-static 32/32・dev_gate quick 66/66。 |
| IR-2 | 本番から届かない島 K4・K5 を退役 | 済(`7a53c77ef6`..`dff671622a`、統合 `0510e701bf`): K4 の古い suffix range と cfg(test) の source coverage、K5 の LoopCond 限定形の射影を、島ごとの commit で退役。承認した 9 本だけを消し、桁あふれの test 1 本は同じ検査のまま改名、forest 版の ForeignOwner の負例を残した。全体の確かめは差 0、quick-static 32/32・dev_gate quick 66/66。本体 −109・test −1,024 行。 |
| IR-3 | 本番から届かない島 K6 を退役 | 済(`05909d491c`..`b735fb58fb`、統合 `2e7b837688`): test だけの portable Loop source adapter と、本番の呼び手の無い V2 artifact の専用検査の入口を退役。V2 の wire・本番の `verify(recipe)`・source と schedule の照合は保持し、reference に「外部 artifact を受ける本番の入口は無い」と書いた(メンテナ OK)。承認した 9 本だけを消し、30 本は同じ名前で移した。全体の確かめは差 0。本体 −272・test −462 行。 |
| AC-27b | #27 の転送の実引数を整理し、受理の道を調べる | 一部済(`e755e4d389`、統合 `b246e03f4e`): 照合済みの実引数を包み直さず直に返し、二重の包みと再公開 2 か所を消した(振る舞い不変、全体の確かめは差 0 を 2 回、本体 −42)。受理の試作は #27・#11 が exit 0、f4 が `6`・exit 6 に届いたが、本体 +164 で専用の道が残り、宣言 ABI の負例の dump と Bool の対照の公開 JSON も変わったので止めた。 |
| IR-4 | 本番から届かない島 K8・K9 を退役 | 済(`da3d07f87f`..`d3d7265c57`、統合 `64530ab0f9`): K8 の旧 CAT0 callable catalog と、K9 の旧 instance 宣言・declared Home ABI の試作を、島ごとの commit で退役。reference は「試作は退役」と現役の宣言 catalog・entry Home の範囲に直し、同名・異 arity の文を ADR-005 に合わせた(メンテナ OK)。承認した 27 本だけを消した。全体の確かめは差 0。本体 −842・test −1,201 行。 |
| IR-5 | 本番から届かない島 K7 を退役 | 済(`d5d1301aa4`..`e6aa49388b`、統合 `561bb703d8`): 本番で作れない Rust の pinned Text residence carrier と投影、metadata の欄、JSON の枝、常に偽の transport 引数を退役。C の受け口・寿命の検査・`pinned_text_backend_frame_v1` は保持し、既存の C selected preflight smoke を dev_gate quick に接続して root 写像違いと trap 上の Finish の拒否を確かめた(67 step)。承認した 2 本だけを消した。全体の確かめは差 0 を 2 回。本体 −316・test −296 行。 |
| IR-6 | 本番から届かない島 K11 を退役 | 済(`51466bbf3a`..`597f306626`、統合 `f70d7ce381`): test だけの batch PHI、使われない PHI の古い plan、偽の token 発行器を退役し、IR-5 の残りの getter 4 個も消した(warning 723 → 721)。単件 PHI・prune・`issue_raw` は保持し、実際の repair と `issue_raw` を直に見る test を 3 本足した。`mir-owner-count` の基準を 260 → 259 に下げた。承認した 6 本だけを消した。全体の確かめは差 0 を 2 回。本体 −83・test −486 行。 |
| IR-7 | 島 K10 を、仕様と C の確かめを先にして退役 | 済(`7c8f95fa88`..`d91aab7601`、統合 `b5fb4a3ad8`): 仕様に「各 site の結果は専用の Normal 着地点の最初の非 PHI で 1 回だけ定義」と書き、C が実際の終端と着地点で照合(メンテナ OK)。公開 C 入口の 32 wire で受理が変わったのは新しい負例 2 本だけで、既存の projection の拒否。8 群の負例も足した。Rust の plan 表・census・旧 projection と seal を退役し、承認した 13 本だけを消した。全体の確かめは差 0 を 2 回。本体 −460・test −613 行。 |
| IR-8 | 島の外の、test だけが読む getter と欄を退役 | 済(`8a96df42fc`..`1365a81b1c`、統合 `3bb98adce9`): 一覧の 27 個を今の呼び手と照合し、test だけが読む getter と、そのためだけの欄・計算を持ち主ごとの 4 commit で退役。本番の拒否(`app_main_identity` を使う照合、seal の重複、outward scope、`NonTerminalReturn` など)は保持。承認した 6 本だけを消し、3 本は改名。全体の確かめは差 0 を 2 回。warning 708 → 693。本体 −253・test −367 行。 |
| AC-27c | 静的な実引数の完成の道を 1 本にし、#27 の受理を調べる | 一部済(`01cb50ad2a`、統合 `bf9636eb4f`): 転送専用の仕上げと読み取りを外し、一般の静的入力の仕上げで元の call・ordinal・届く定義・順・Completion を照合。宣言 ABI の負例は宣言と物理署名の直の照合で止まる(振る舞い不変、全体の確かめは差 0 を 2 回、本体 −230)。受理の変更は、既存の返却の読みに繋いだが本体が整理の後から +332 になったので止めた。 |
| CU-1 | C の名前決め打ち C1・C2 を外す | 済(`1436aed34c`..`1359a4d178`、統合 `0468d707b2`): `HakoAllocPageModel.acquire_usize/1` b45 の配列 get・copy・set 融合(C1)と受け手コピーの先送り(C2)を外し、普通の C 発行へ。C shim 50,560→50,236。専用 guard 6 本と依存 1 本を退役(ユーザー OK 2026-11-30)、通す 45 本は残す。同じ保存 MIR で受理・出力・終了・Fault 後始末は同じ、本体の時間 960→965 ms。全体の確かめ二巡差 0。 |
| DC-2 | Resolve で Dynamic に依ると確かめた、残りの raw `icmp` を直す(挙動の直し。commit を分ける) | 済(2026-11-20、code の変更なし)。契約のある比較で検査の抜けは 0。契約の無い演算子・向きの raw 比較は 1,606(Eq 1,533、Ne 46、Le 26、Ge 1)。注釈なし仮引数の `x <= 3` は、整数で正しく、Bool では診断なしの exit 70。C の test 4 本は、元の Bool 入力がまだ compile できず止まる |
| DC-1c | 順序比較の残り 5 組(`Dynamic <= I64`・`Dynamic >= I64`・`I64 > Dynamic`・`I64 <= Dynamic`・`I64 >= Dynamic`)を DC-1 の形で検査つきにする | 済(`4faaa82292`)。新しい ABI なし。整数 15/15、Bool 5/5 で比較の site に TypeError 302。DC-2 の未照合 68・I64 証明待ち 5 は残る |
| DC-3 | `Dynamic != I64`(4.3 の適用。等値の否定)と、戻りの型が無い呼び出しの結果(`release_source`) | 3a 済(`fef17df98e`): Int と Float の等値の 2^63 の境界を直した。呼び出しの借用 Home を通した(拒否→成功 4、値一致)。元の `release_source` の呼び出しは、user box の受け手を実行時に解決する契約が無く止まる。混合等値の ABI は保留。続きは UBD-1(決定 25) |
| DC-4 | 古い plan の入口(bc・複合)の使い手を移し、入口と中の `if` の書き手を消す | LR-8・LR-10 に置き換わった(古い loop の道は全部消えた) |
| DC-5 | Local の初期化の比較(`local c = x < 3`)と入れ子の `if` も、検査つきの借用整数の比較にする。Text の実引数は今ある Return の式で評価する | 済(DC-5..5d、統合 `f233f01a9e`): 名簿で dump 成功 2,295→2,323、EXE 2,318→2,333。拒否→成功の 3 本と u01 の dump、拒否名の変化 37 段はメンテナが 1 本ずつ OK。入れ子の分岐は、最適化で省かれた空の飛び先の後も、元の分岐を照合する。本体 +80 行 |
| LC-1 | 引数の渡し方の型 `PhysicalCallableLaneCarrierV1` を `hakorune_mir_defs` に移す(crate の境界の 1 つ目) | 済(`3ed1145b9f`、統合 `4b77ad3047`): 検証から `compiler` への参照は本番 8→0。名簿の全部で差 0。移した行は本体 29・test 11。整形で `src/mir` は +51 行(長い path が短くなり、rustfmt が展開した)、生の行は −42 |
| SI-1 | static の実引数で、引数 0 個と混在の古い道を消し、行が要る呼び手を 1 つの判定にする | 済(SI-1・1b、統合 `32719192cb`): 行を省けるのは、closed-app の co-seal が省いたと記録した呼び手だけ。root・Birth・選ばれた物・判別できない物は行が要る。名簿で成功・拒否・MIR の差 0。拒否名の変化 3 件と test の削除 2 本はメンテナが OK。本体 −1,077 行 |
| RU-1 | Script の、試験用の main の下書きを別に組み立てる道を消す | 済(`0bb74c886c`、統合 `5172da03e9`): `entry_session.rs` を削除。本番の Script は既定の root の catalog が作り、`RootValidation::Script` が照合する。共有の Return は残す。guard は古い file・型の要求だけを外した。専用の test 2 本はメンテナの OK で削除。名簿の全部で差 0。本体 −228 行 |
| RU-3 | local の呼び出し結果の MIR を二重に書く所を、同じ file の持ち主にまとめる | 済(`dba9a56bf8`、統合 `9f8b49b217`): `emit_local`・`emit_local_lexical` の手書きの Invoke・Normal・結果の取り出しを消し、`emit_call_normal` を使う。検査・採番・Fault・台帳は呼び手のまま。名簿の全部で差 0。本体 −19 行。RU-2(DirectAccum の古い発行器)は、今の入口で途中の失敗を作る手段が無く止めた |
| BD-3 | 本番から届かない Raw root の家族(物理状態・receipt 台帳・source facts・環境の install・Script の物理出口・本体出口・module の shell)と、旧公開のいつも None の分岐を消す | 済(`4444adbd89`・`31c882b690`、統合 `4b273e2bbc`): 共有の code を確かめる test 42 本は、今の通常の root/catalog・collector・finishing の test に移してから消した。消えた code だけの test 96 本はメンテナの OK で削除。名簿の全部で差 0。本体 −15,793 行 |
| BD-4 | 呼び手のいない canonical の Invoke・Compare の書き手と、それだけが使う証明を消す | 済(`6d0fd6eee0`・`4e56234fb3`、統合 `c202484493`): 名簿の本物の入力で、loop の発行が仮の PHI の後に失敗しても live が変わらず、同じ compiler で次が成功する事を test にした。test 15 本はメンテナの OK で削除。名簿の全部で差 0。本体 −1,185 行。古い DirectAccum の発行器は BD-5 で扱う |
| BD-5 | 古い DirectAccum の loop の発行器と、family_admission の test だけの五行 window の組み立てを消す | 済(`0b2dd4b9fb`・`85639768e1`、統合 `600220a613`): 今の入口の途中の失敗のやり直しは BD-4 の test が確かめる。GenericG0 は単独の observation から demand を作る形だけを残した。共有の検査 8 本は本番の道に移し、test 30 本はメンテナの OK で削除。名簿の全部で差 0。本体 −2,259 行 |
| BD-6c | 開発用の環境変数でだけ動く control_tree と strict の検査を消す。CallableSingleLoop は残す | 済(`6054e712d6`・`26d787c717`、統合 `b4d5d50d25`): 変数は他の読み手があるので残す。strict の拒否名 1 つと StepTree の行が消える事はメンテナが OK。CallableSingleLoop は App Main の loop の test 2 本がそれだけで成功するので残した(BD-6 で停止)。test 13 本はメンテナの OK で削除。名簿の全部で差 0。本体 −1,257 行 |
| BD-7 | 本番が通る file の中の、本番の build が名前でも使わない関数を消す | 済(`30172eb18f`・`9965fa5d76`・`601c58a958`、統合 `7350083803`): BD-0 の候補 3,246 件を、本番の lib と bin の参照で見分けた。共有の検査 18 組は今の持ち主を呼ぶ形に付け替えた。test 5 本と確かめ 1 か所はメンテナの OK で削除。名簿の全部で差 0。本体 −1,565 行。確かめ切れない 1,987 件は BD-8 で扱う |
| BD-8 | BD-7 で決め切れなかった関数を、compiler で確かめて消す | 済(`80b2b989c2`、統合 `03dd72fc43`): 一時の `cfg(test)` の印で本番の lib と bin の参照を確かめ、使い手が消える連鎖も拾った。1,161 件は本番が使い、671 件は共有の test が使うので残した。共有の検査 54 組は今の入口に付け替えた。test 6 本はメンテナの OK で削除。名簿の全部で差 0。本体 −1,278 行 |
| BD-9 | trivial の道と stage_missing の道を消す | 済(`0e897bc391`・`88ee5132e7`・`419f23e4b1`、統合 `cea85304af`): cataloged の static method は source driver を通る。変わる入力(MIR 53 本、拒否の名前 55 か所、外の包み 1 本)は全部メンテナの OK。成功・拒否・実行は不変。本体 −233 行 |
| LB-4 | file 関数と static box の状態だけが使っていた code を消す | 済(`bfeeff209e`..`1b2b539ac7`、統合 `66de516cfe`): parser の単独関数の入口、選択・投影・結果契約、file 関数用の Generic G0 の本番 emitter、static box の状態の解析、古い VM の static instance の別名を消した。raw AST・直接 MIR・C の入力が使う部品は残す。test 4 本はメンテナの OK で削除。名簿の全部で差 0。本体 −3,130 行(うち 1,800 は test へ移動) |
| NR-1 | `N/` の小さな組み替え(外から見える変化なし) | 済(`b6bbae1f2c`..`0e12cb9ea4`): CoreMethod の表の往復、呼び手の無い入口、位置ごとの包み 8 本、claim の取り出しの重なり、Resolve の行の写しを消した。test 1 本はメンテナの OK で削除。名簿の全部で差 0。本体 −659 行 |
| LB-5 | static box の中の `me.f(x)` を動かし、箱の名前なしの `f(x)` を `call/target-missing` にする | 済(`1ea8328f33`・`5ccf4c7ce2`・`44d3bb0d5b`、統合 `8f6c39aacd`): `me.g(x)` は `Box.g(x)` と同じ書き手。変わる入力と test 7 本の削除はメンテナの OK。本体 +257 行(仕様の実装) |
| LB-5c | 箱の名前なしの予約の名前を仕様の特別な形だけにする(math を外す、`panic` を method に結び付けない) | 済(`55e634b841`..`684489d2a4`、統合 `fbd6c7235e`): 変わる試しの入力と名簿の拒否名 1 本はメンテナの OK。CallableSingleLoop の書き手は名簿でも試しでも MIR 0 本。本体 +17 行 |
| LB-5e | 残りの予約の名前を決めた形にそろえる | 済(`0f5e8e6a3f`..`42e8c06c11`、統合 `46a3e3373a`): `print` と `mem.*` を仕様に書き、`exit`・`str`・`Range` と `a .. b` の糖衣を退役。どの予約の名前も同じ名前の method に結び付かない。名簿・監査の差 0。試しの入力の変化と test 1 本の削除はメンテナの OK。本体 +8 行 |
| LB-6c | CallableSingleLoop を退役する | 済(`a5926b52eb`、統合 `c77887d71a`): 予約の名前の穴を LB-5b〜5e で塞いだ後、専用の書き手を消した。名簿・監査の差 0。test 53 本の削除はメンテナの OK。本体 538,948 → 534,313 行 |
| LB-6d | LB-6c の後の warning を片付ける | 済(`904536d30a` まで、統合 `8c7c4c05f4`): warning 1,897 → 1,643。本番の使い手が無い物を test の側へ移し、本体 −7,135・test +6,880(合計 −255)。test の削除 0 本 |
| NR-2 | 配列の整数の確かめを 1 か所にし、比較の照合を書き手から独立させる | 済(`d8b426ae03`..`a80c75de1c`、統合 `5d4f95cc1f`): 整数の確かめは `resolved_semantics/named_array_residence.rs::array_integer_source`。比較の照合は完成した MIR を直接比べる(`scalar_condition_operation.rs::matches_direct_comparison`、取り違えを拒否する test を追加)。差 0。本体 −87 |
| LB-7 | ふつうの static method から Generic G0 の入口を外す | 済(`77d785127f`..`3344b5700c`、統合 `b05f3c8286`): G0 の probe・専用の拒否・物理の組み立てを退役。名簿の差 0。試しの Helper 4 本が拒否→成功、test 35 本の削除はメンテナの OK。本体 527,091 → 521,625、合計 −7,771 行 |
| NR-3 | V1 Recipe の退役と、封じた call の事実の使い回し | 済(`f06774be60`..`85bb8a87d1`、統合 `020dd6c69b`): 旧 V1 Recipe・G0・source window の検証を退役し、App Main・direct call・仮引数の契約・引数 frame の 2 度目の照合を消した。差 0。test 246 本の削除はメンテナの OK。本体 → 517,733、合計 −23,550 行、warning → 1,484 |
| DC-1 | 使い手の無い code を warning から片付け、V1 Recipe の残り物を消す | 済(`302bd68dee`..`755d53f119`、統合 `5ae8f524a4`): V1 の fixture 9 つと `.hako` の書き手 6 つ(名簿 6,005 → 5,999、メンテナの OK)、古い loop の観測と route 選択、使われない AST の分類器を退役。差 0。test 56 本の削除はメンテナの OK。本体 → 513,559、合計 −6,091 行、warning 1,484 → 1,145 |
| UBD-1 | ユーザーの box の Dynamic 呼び出しを、program ごとの表で選ぶ(決定 25)。型付きの受け手・整数の引数・I64 の結果。入力形 1、tag 1、metadata 1、C ABI 2、kernel export 2 | 済(`ac50c423b2`): 拒否→成功 3(値一致)、成功→拒否 0。3 つ目の class で MirBuilder 差分 0。MIR 本体 +約 630 |
| DEL-1 | 使い手が 0 の code を消すだけの回 | 済(`753d5121bd`): production −548、test −918 行。名簿・B は全部同じ。feature・flag の道は残した |
| UBD-2 | Text の引数(決定 26): 引数は元の種類のまま。入力形 `BorrowedText` 1、tag 4 を使い直し、新しい tag・export 0 | 済(`fd76ae108a`): 拒否→成功 2(値一致)、成功→拒否 0。受け手の class が 1 つだけの時に古い道へ入る穴は、2b(`651ebe331c`)で直した。I64 を直接返す呼び出しだけ。それ以外の結果では、静的な候補の道が残る |
| LOOP-1 | loop の止まり(`UnsupportedAncestor{ProgramBody}`) | 一部済(`7f7dfbf250`): 解決済みの loop 木を読む形に寄せて、本体 −75 行。名簿は差 0。本当の止まりは `parser_control_box.hako:102` の裸のブロック `{ … }` で、その scope の通常の出口で Home・carrier を End する接続(`transport_port.rs:33`)が無い。止まる線で止まった |
| LOOP-2 | 裸のブロックの scope の閉じ | 済(`3652ef7525`): 普通の終わりを `finish_source_body_v1` から今の後始末(`source_home_end_selection_v2`)につなぐ。scope の親の走査は `scopes_until` に 1 つ。正規 EXE で 17 本が期待の値で通り、成功→拒否 0。2b: 外の変数へ入れた Text の End の順を C 側が証明できない形は、発行前に `retained-text-order-unavailable` で断る(`apps/tests/corpus/lexical-block/a3-move-out.hako`)。release-source は `app-main-identity` で止まり、ブロックに届かない |
| APP-1 | `app-main-identity` の止まり | 済(`8f0264aed9`): 取り込んだ module の未選択の呼び手を Main と照合していた。今ある omitted static の key を、宣言の読みに渡す(本体 +25 行)。名簿は差 0。release-source の 2 本は次の `borrowed-static/text-expression-execution-pending` で止まり、8 行目は未達 |
| TXE-1 | `text-expression-execution-pending` の止まり | 済(`4133382207`): 止まった式は `string_helpers.hako:10` の `me.int_to_str(0 - v)` の実引数(I64)。未注釈の formal 全体の SUM でなく、実引数の到達値から I64 を決める(本体 +25 行、重なっていた判定を 1 つに)。名簿は差 0。release-source の 2 本は次の `borrowed-static/core-source-identity: UnresolvedCaller` で止まり、8 行目は未達 |
| UCR-1 | `core-source-identity: UnresolvedCaller` の止まり | 済(`60f641b02a`): `StringHelpers.index_of` の静的な呼び出しに、別の関数の値の受け手の `ctx.index_of` が名前と arity だけで混ざっていた。今ある静的な受け手の判定 `admits_static_receiver_v1` を、観測と候補の照合で共有(本体 +12 行)。名簿は結果の差 0。release-source の 2 本は次の `borrowed-static/forward-source-missing`(owner 1/29)で止まり、8 行目は未達 |
| FSM-1 | `borrowed-static` の止まりを原因ごとに | 済(`b134d443d2`): 285 本を原因で 14 に分けた。直したのは、検査済みの引数なしの i64 呼び出し(26 本中 25 本)と、完成した Text の結果を受け手にする形(8 本)。名簿で拒否→成功 35 本(値は全部一致)、成功→拒否 0。単独 MIR dump で take の実引数がある物は、名前つきで断る(内部検証エラー 75 本→名前つきの拒否)。release-source は `i2s(i)` の `i` の SUM が閉じず同じ所で止まる |
| SFW-1/1b/1c | 決定 27: 型の無い値を static の呼び出しへ tagged のまま運ぶ | 済(`5a32c90ce2`): 入口は 1 つ(loop 専用の選び方を消した)。呼び先の結果は呼び先の Return の証拠で決め、呼び手の値から決めない(検証で落ちていた 3 本は名前つきの拒否へ)。名簿の差 0。release-source は `StringHelpers.skip_ws(src,i)` の `required-integer-source-unproved` で止まる |
| SIS-1/SIC-1 | static の入力の入口を調べて、まとめる | 済(`7c78393d9b`): 入口は 4 つ(Input 286 本・One 4・Scalar 4・Mixed 0)。One・Scalar の file を消し、仕上げと packet の読みを 1 つにした。形ごとの準備(転送・整数・Mixed)と Bool は残る(決定 28 の運び方で消す予定)。本体 −42 行。名簿の差 0 |
| DYN-1 | 決定 28 の最初の回: 形④⑤ | 済(`b6bd6af2d8`): 同じ関数に転送した値と literal を渡す形、呼んだ後に渡した値を読む形が通る(監査の新しい入力 8 本で値が一致)。`i - 5` のような型の無い値の計算は、まだ止まる。形ごとの準備は理由つきで残る。本体 +166 行。名簿の差 0。結果の ABI と所有の表を作った |
| DYR-1 | 決定 29: 型の無い値を結果として返す(A・B) | 済(`eedfb73190`): instance の `id(v)` が、整数・Bool・null を `== null` で、Text を literal と比べて通る(元の借用が終わった後に読む)。Box は名前つきの拒否。名簿の拒否→成功 4 本、成功→拒否 0。返った値を数や Bool と比べると C の段で止まる(DYR-1b、決定 30)。本体 +1,162/−507 行 |
| DYR-1b | 決定 30: 仮引数と返った値で同じ等値 | 済(`86c7d1437f`): `true == 1` は false、`5 == 5` は true、左右逆も同じ、`true < 5` は TypeError 302。監査の新しい入力 9 本が期待の値。名簿の拒否→成功 8、成功→拒否 0。本体 +1,053/−270 行(古い関数・file の削除 0)。次は片付け CL-1〜CL-3(設計図 26 節) |
| DYR-1b2 | 決定 30: 仮引数と戻り値の Dynamic 等値 | 実装・検証済み。I64/Bool の左右両順で同じ比較。大小は比較位置の 302。失効した carrier が正常な false にならないことは kernel の既存領域に独立のテストを追加。名簿 5,992 本の EXE 回帰 0、受理 8、固定 suite 8/8。本体 +1,053/−270 行、test +109/−67 行（rustfmt 後）。 |
| CL-1 | 片付け: 戻り値の種類を呼び先で 1 度だけ決める | 済(`649211f03c`): 呼び手の上書きと既定の I64 を本番で 0 にした。`direct_call_result.rs`・`uniform_call_result_kind`・仮の I64 を書き換える分岐を退役。名簿の成功→拒否・拒否→成功 0、拒否の名前の変化 7(Bool の結果)。監査の新しい入力 12 本が基準と同じ。本体 +533/−537、test ±7(rustfmt 後、差し引き約 −5 行。見積もり 100〜130 行には届かず) |
| CL-2 | 片付け: 静的な呼び出しの入力の照合を 1 つに | 済(`51cfbc169b`): Forwarded・Numeric・Mixed・Bool の仕上げが、呼び先・site・ordinal の同じ照合(`ordinary_new_borrowed_static_source_actuals.rs`)を読む。仕上げの関数と file は残した(usize の ABI、Mul、Bool の入口、Forwarded の借用元は別の契約)。名簿の結果と拒否の名前の変化 0。監査の新しい入力 10 本が基準と同じ。本体 +144/−164(rustfmt 後、−20 行) |
| CL-3 | 片付け: 初期化と再代入を 1 つの書き込みに | 済(`c500983f88`): 意味は `CheckedBindingWriteV1`、右辺は `emit_binding_write_rhs_v1` 1 つ。`refine_expression_plan`・`initializer_expression_v1`・2 つの `corroborate_loop_frame_v2` を退役。別の束縛へ書く MIR と End の後に install する MIR を独立の検証が拒む。右辺に 1 つ足す試しで初期化・再代入の file の変更 0。右辺の形を見る判定 22→21。名簿の変化 0、新しい入力 11 本が基準と同じ。本体 −74、test +34(rustfmt 後、−40) |
| LR-1 | 片付け: loop の古い道 c(variable_accum)を丸ごと退役 | 済(`06ebda3ada`): 名簿の全部で道 c の入口と発行が 0 回(印を入れて測定)。道 c だけの 13 file を退役、physicalizer と道 d・`g0` の共有は保持。loop の他の経路 5→4。道 c が拒否していた 5 本は別の名前の拒否になり、失敗の種類は変化 0。名簿の結果の変化 0、新しい loop の入力 10 本が基準と同じ。本体 −2,468、test −1,215(rustfmt 後、−3,683) |
| LR-2 | 退役: loop の道 d(JoinIR の router) | 済(`f8468bf2dd`): 4 段の印で、名簿 5,992 本のうち古い入口に来たのは 89 本、winner の発行・physical admission・MIR を書いた数は 0。router・routing・winner spine・node admission・node の書き手など 13 file を消した。callable の検査つきの道が無い loop は、書く前に `[raw-loop-child-entry/checked-source-route-unavailable]` で拒否(関数名と位置つき)。拒否の名前の変化 89 本、失敗の種類の変化 0、受け付けの変化 0。新しい入力 16 本が基準と同じ。本体 +178/−2,278、test +116/−674(rustfmt 後、−2,658)。ADR-003 の物差しで `src/mir` 605,463 → 603,363 |
| AR-1 | 片付け: field の確定の手書きの写しを 3 つ消す | 済(`08255ccef2`): 引数・条件・field の書き込みが、手で書いた「結ぶ → 置けるか確かめる → 一括で確定」をやめ、`ExpressionPlanInstallationV1::with_fields` を使う(同じ source の Rc)。`f(mark(1), mark(2))` は 1・2・12 の順のまま。field を別の field に差し替えた MIR を検証が拒否。名簿の結果と拒否の名前の変化 0、新しい入力 11 本が基準と同じ。本体 +6/−48、test +21/−1(rustfmt 後、−22)。ADR-003 の物差しで `src/mir` 603,361 → 603,319 |
| LR-3 | 測る: loop の道 e(static の callable loop) | 段 0 だけ(code の変更なし)。e を通る関数は `SizeClassBox.size_to_bin/1` の 1 つ、入力 7 本(EXE 成功 4)。e だけの file は 23 個、本体 5,576 行・test 1,251 行。e を外すと 4 本とも失敗。持ち主の道に足りないのは、同じ box の method の I64 の結果を検査済みの値として条件と比較に渡す事(`home_local_source_scalar_call.rs:447`、`qualified_static_incoming_source.rs:107`)。足すと e の外でも受け付けが広がるので、退役は見送り、メンテナと相談 |
| LR-4 | つなぐ: 同じ box の I64 の呼び出しを、共通の比較の式へ | A(`4c93347375`)は動いたが、e を外すと直接の `return Box.f(x)` が `static-input/cohort-unfinished` で止まった。A だけは統合せず、LR-5 へ続けた |
| LR-5 | 消す: loop の道 e | 済(`75e0103c06`): 直接の return と local の初期値が、同じ `OriginalInputs` と `checked_completed_static_expression_input_v1` で元の実引数を照合(A2)。callee の Sub・Div・Mod は共通の式の走査を使う。e の file 25 個を削除(B)。`size_to_bin` は境界 0/9/4194304/4194305 → 1/2/72/73、4 本の EXE は同じ。成功→拒否 0。拒否→成功は全部期待と一致。型の無い値を別の box へ渡す 1 本の成功と、失敗の種類の変化は、メンテナ OK。rustfmt 後 −9,092 行、`src/mir` 596,234 行 |
| LR-6 | つなぐ: field から借りた配列への loop 内の push | 済(`bb56bce80c`): `seedBlocks` の push の受け手と引数を、共通の Home の走査が 1 度だけ決め、今の field 配列の書き手(`field_array_append.rs::emit`)が書く。`NoExitArrayAfter`・`prove_array_home_after`・`install_no_exit_array_after` を削除。4 本の app はバイト一致。容量 0/1/3 の値と、壊した MIR 3 つの拒否を確認。rustfmt 後 本体 −730 |
| LR-6b | 直す: push の引数の Sub・Div・Mod | 済(`129c836f4a`): Resolve が受けた引数を、書き手が書けなかった(監査で見つけた)。引数の評価を共通の一覧へ載せて解消。正と証明できない除数は前と同じ拒否。本体 +5 |
| LR-7 | 段 0 で停止 | Stage1 の `resolve_for_source` は、条件の他に、型の無い受け手の `get` と、型の無い値の return が持ち主の道に無い。新しい受け付けの範囲なので、この系列ではやらない。loop の条件の検査つきの比較は、道 b の系列でやる |
| LR-8 | 消す: loop の道 a(LoopCond plan) | 済(`1a47b9adc7`、統合 `07f9f2a4c6`): Rust 15 file・guard 11 file・lib test 45 件を削除。Stage1 の fixture の単独 dump と、lib の 3 入力(型の無い値どうしを確かめずに `icmp` で比べていた)は、名前つきの拒否に変わった(EXE と実行は同じ。メンテナ OK)。拒否の名前だけが変わった入力 25 本もメンテナ OK。名簿 5,992 本で、成功→拒否はその 1 本の dump だけ。系列の全体で rustfmt 後 本体 −3,347・test −2,417、`src/mir` 592,887 行 |
| LR-9 | 測る: loop の道 b(code の変更なし) | 済: b の成功は `parse_or_null/4` の 2 本だけで、どちらの `main` もその関数を呼ばない。その関数は loop の外も、型の無い値を確かめずに比べていた(13 か所)。名簿で型の無い値に直に届く `icmp` は 234 入力・1,741 命令。ChatGPT Pro に相談して、b を消すと決めた |
| LR-10 | 消す: loop の道 b(LoopBreak composite)と旧 CorePlan | 済(`5d6655c3ae`、統合 `17ca266829`): 158 file を削除(Rust 132)。旧 `PlanVerifier`・normalizer・lowerer も消えた。`release_source.hako` と `loop_short_circuit_blockexpr_if.hako` の dump と EXE は名前つきの拒否に変わった(メンテナ OK。本物の selfhost の source を単体で compile できなくなった)。拒否の名前だけが変わった 21 本と、消した test 137 本もメンテナ OK。rustfmt 後 本体 −21,713・test −8,630、`src/mir` 571,174 行。loop の古い道は 0 本 |
| UBD-2 以降 | `release_source` まで(決定 26 の順): 裸のブロックの scope の閉じ → 受け手の後始末 → `!= 1`。普通の呼び出しを通した Text の引数は、`finite-domain-unclosed` で止まる(`ordinary_new_borrowed_formal_entry_finite.rs:112`) | 次: 元の引数 plan と位置の照合の共有(`call_argument_source.rs:55`・`ordinary_new_argument_expression_lifecycle.rs:5`)、`id(id(v))`、`pick` |

W-2 ① の基点は `80124e0cbf`。直接 EXE で `StringHelpers.skip_ws` に進む 3 本は、197 行目の Text initializer と 198 行目の長さの読み取りを確定済み。202 行目の `s.substring(j, j+1)` を `is_space` の元の実引数として渡す証明で止まる。trace の `prior_issue=None` と `prefix_known=true` を確認した。

| 入口 | dump・公開 JSON の最初の push | 閉じた EXE の最初の site |
| --- | --- | --- |
| `compiler_stageb.hako` | `lang/src/compiler/entry/func_scanner.hako:626` の `merged.push(params.get(pi2))`。仮引数名 Text を配列から読み直した値の証明。 | `lang/src/shared/common/string_helpers.hako:202` の実引数。 |
| `program_json_v0_entry.hako` | `lang/src/mir/builder/internal/compat_mir_emit_box.hako:315` の `insts.push(MirEmitBox.make_const(next_reg, arg_value))`。要素は命令の Map。 | `lang/src/shared/common/string_helpers.hako:202` の実引数。 |
| `stage1_cli_env.hako` | 同じ `compat_mir_emit_box.hako:315` の命令 Map。 | `lang/src/shared/common/string_helpers.hako:202` の実引数。 |
| `stage1_cli.hako` | 同じ `compat_mir_emit_box.hako:315` の命令 Map。 | `lang/src/compiler/entry/using_resolver_box.hako:200–203` の `out.push(entry)`。要素は using 記録の Map。 |

4 本とも 3 段は終了値 1。① の配列要素と引数の証明は、② の gate 10 の原因とは別。次は Text 要素の get→push の証拠、Map 要素の格納・所有、および `substring` の実引数の証拠を個別に追う。

W-2 ② の縮約 B・C は、元の initializer に足りない読み取りがあり gate 10 で停止。既存 checked String Add は I64・Bool・借用 Text descriptor（tag 4 の kind 5）を読み、独立した結果を一度だけ End できる。null は加算 site に TypeError を記録し結果を書かない。未注釈 formal へ Float を渡す入力は元の実引数の段で拒否。既存のタグ対と checked Add の公開 operand に Float の運搬形式が無いため、元のタグを保つ契約が決まるまで製品変更を止めた。

- 道案内: `design/mirbuilder-route-guide.md`。
- 確かめ方: 編集中は、変えた所を通る入力だけ。main に入れる前に 1 度、全入力の比較・全 lib・固定 suite。**到達の地図の取り直しは、毎回はしない**(道をまとめて消した回か、数回に 1 度)。

### これからの予定(2026-12-24 に整理。済の行は上の表へ)

上から順にやる。MirBuilder の整理が終わるまで、あと 27〜38 回の見込み(2026-12-24)。回のゴールは「持ち主を減らす(N → 1)」と「振る舞いを決まりどおりに」で、拒否が先へ進んだかは目安。crate 化は、まとめ直しの回の中で進める([設計図 27 節](../design/mirbuilder-blueprint.md))。

#### いまの順(2026-12-27。下の「次にやる」の 1・割り込みの行より、こちらが先)

普通に書く小さい program 160 本を物差しにする(2026-12-27 の main で 79 本が動き、誤った値は 0。12-28 は 93 本。末尾の `return 0` を外した 160 本も 93 本で、中身は 3 本ずつ違う)。この 160 本は試験だけの物で、compiler は形の一覧を持たない。向きは設計図の決定 31 のまま。2 つの列を並べて進める。

| 列 | 順 |
|---|---|
| K(式) | K1〜K3b・K4a・K5(済) → K3d-1〜4・KR-1・KR-2a・NL-1(済) → **CU 片付けの列を 1 つに(決定 33。CU-0〜3a・3c・LP-0・K4c・CU-5・CU-3b・CU-4・閉じ 64 済、CU-4c → LP-1)** → K3g-1 配列へ書く添字(済。残りは K3g-2) → E2a-1 演算の種類の規則を 1 つに → E2a-2 整数の単項 `-` → E2a-3 捨てる式の入口を 1 つに(O2d-3 と続けて) → E2b・E1(下の列) → KR-2b と、参照を拾う 5 か所を 1 つに → K3d-5 呼び出しの要素 → K4b 添字の読みを呼び出しの記録に → K3e loop の中の初期値も外と同じ評価 → K3f 複合代入を「場所を 1 回評価して普通の代入」に → K3c null 比較の証拠を消す → K6 条件の入口の選び分けを消す、式の `if` → K7 短絡と真偽(文字列・null・小数) → K8 再代入の再着地、V1c → K9 ビット・シフト → K10 別の種類への再代入 |
| O(値と置き場) | O1 最初の拒否の理由を最後まで残す(土台は済。残りは触った回で) → O2 箱の method の return の種類を初期値と同じ読み方に(済) → E0(済) → O2c `return` の式の評価を 1 本にして文字列用の枝を消す(済) → O2d 呼び出しの結果の種類を受ける口を 1 つに(1・2 は済。残りは箱の method の真偽を `local`・`print` に置く形) → OA 文字列の欄がある箱と配列を同じ関数で使う(済) → O2e 型を書かない static 関数の `a + b` → E2b・E1 → O2b 種類の分からない値の比較と `print(p.g(5))` → O3 `new` を `if` と `{ }` の中でも → O4 loop の中の `new` と配列 → O5 呼び出しの結果の箱、複数の return → O6 E1 の検査の位置を MIR で決める、別名の `new Item(a)` → O7 組のままの貸しと受け渡し → O8 欄を、宣言と、種類と中身の組で持つ(メンテナの判断の後) |
| E(終わり) | `main` は、`return` を書かずに終わる時だけ、新しい道の断りを捨てて旧い道で進む(`implicit_unit_completion_source_v1`)。形: 本文を受けるかは Resolve が関数ごとに 1 回だけ決め、正常な終わりの一覧は `RootHomeExitKeyV1` の 1 つ。E0(済、測っただけ): `main` だけ閉じると 173 本を失う(捨てる式 91、`local x = -1` 42、真偽でない `and`・`or` 16、入れ直し 13、計算した要素の配列 3 など)。他の本文も閉じると、さらに 221 本。順: E2a 捨てる式と単項の `-` を普通の評価へ(K3d-4 の後)→ E2b 別の種類への入れ直し → E1 終わりの一覧を 1 つにして `main` を閉じる、`Main.hi()` → 他の本文を数え直して閉じる → E3 下ろす側の「記録が無ければ旧い処理」の入口を、入口ごとの回で消す(断りに変わる正しい形の一覧をメンテナに見せてから) |

#### 次にやる

| 順 | 回 | やる事 | 詳しく |
|---|---|---|---|
| 1 | OR-5c、OR-6〜8(10 条件を消すのは OR-7d) | 型なし仮引数の道を 1 本にする。順: 5c = 転送の証拠(元の値の種類を引数ごとに保つ → 取得の照合を引数単位に → Text の有無で道を選ばない → 使わない引数も対応付ける)、6 = 呼び出しの結果の移転、7 = 加算・減算・整数の上書きと 10 条件の撤去、8 = `print(x)`。再代入・合流・loop の代入は後(残りの形)。1 回の本体の追加は 300 行まで | [OR](#残りの詳細) |
| 割り込み | RV-2b | OR と並べる。RV-2b: 再代入した値を読む口を 1 つにしてから、`local x = null` の後に別の種類を入れる形と `StringBox` の `length()` を V4 に移す(static-v2 の残り 10 本のうち `Main` の 4 本) | [SP](#残りの詳細)、[RV](#残りの詳細) |
| 2 | OR の終わりの確かめ | 終わりの条件: `static_expression_input_owner_v1` の条件(始め 10、今 10)と、`ordinary_new_borrowed*` の行数(始め 105 file・42,405 行、test を除く)が、始めより少ない事。残った旧い条件を消す | FP の計測 |
| OR の後 | SP-4〜6 | 呼び出しの検査を速くする: 元の呼び出しを site で引く、owner ごとに引く、同じ呼び先の照合を共有する | [SP](#残りの詳細) |
| 3 | RV-2 | static-v2 を消す。先に、残る 10 本を移す: `Main` の 4 本(`local x = null` の後の代入、`StringBox` の `length()`)と、宣言だけの file 6 本(RV-3 と同じ仕事) | [RV](#残りの詳細) |
| 4 | RV-3・4 | 宣言だけの file を普通の Unit の終わりにして、旧い Script の状態と compat-process を消す | [RV](#残りの詳細) |
| 5 | RV-5 | Resolve を通らない入口を閉じる | [RV](#残りの詳細) |
| RV の後 | SP-7・8 | 最終の検証と EXE で、参加する関数の表を共有する。残りを測り直す | [SP](#残りの詳細) |
| 6 | AC-2・RB | 代入の位置の配列に、作る場所と持ち主を与える: `a = ["q"]`、`a = null`、`a.set(0, [2])`、名前のある配列・定数でない子(`[b]`、`[[x]]`)を入れる形、`local c = a.get(0)`、`a.get(0).get(0)`(2〜3 回) | [残った形](#残りの詳細) |
| 7 | 残った形 1 | `Main` で断られる小さな形: 値だけの文(`10 - 3`、`x`、`null`)、`print(void)`、`return` の無い終わりの代入(`local q = 1` の後の `q = 7`) | FM の確かめ |
| 8 | 残った形 2 | loop の中の比較・`set`・`if` と、入れ子の loop | [残った形](#残りの詳細) |
| 9 | 残った形 3 | 小数・文字列・null・配列の静的な条件に、正しい値を出す | [残った形](#残りの詳細) |
| 10 | 残った形 4 | 公開 JSON に足りない綴り(名前は先にメンテナへ) | [残った形](#残りの詳細) |
| 11 | 残った形 5 | 型なし仮引数の再代入: 直線 → `if x == null { x = 5 }` の合流 → loop。入口の借用は保ち、今の値の読み・置き換え・取得をローカルと同じ規則にする。配列や文字列の結果を入れる形が多い(self-host 用の `.hako` の 93 個: if 59、直線 21、loop 13) | OR-5b の行 |

#### 種の前

上の後に、この順でやる。

| 順 | やる事 | 詳しく |
|---|---|---|
| 1 | 技術プレビュー(先にメンテナへ) | [プレビュー](#残りの詳細) |
| 2 | 消すだけの回 | 設計図 14 節 |
| 3 | RN-3: Resolve と Lower を経路ごとに分ける(先に設計相談) | [RN-3](#残りの詳細) |
| 4 | 整数の算術: 既定を検査つきにする(切り替えと名前はメンテナへ) | [整数](#残りの詳細) |
| 5 | module の依存の輪をほどく | 設計図 27 節 |
| 6 | 同じ入力から、同じバイトの出力を作る(公開 JSON のバイトを変える前にメンテナへ) | [再現](#残りの詳細) |
| 7 | 小さい WASM(WAT)の出力を `.hako` で作る | [WASM の順](../design/wasm-hako-only-output-roadmap-ssot.md) |
| 8 | SEC-1 と CG-1〜3: 種の読み手と、C へ渡す入口を固める | [SEC-1](#残りの詳細)、[C は接着剤](#残りの詳細) |
| 9 | 種: Stage1 → Stage2 → Stage3 の公開 MIR のバイト一致 | [種](#残りの詳細) |

種の前にやるが、上のどこに入れるかは決まっていない物:

| 印 | やる事 |
|---|---|
| Stage1 の壁 | Stage1 の入口 4 本を EXE まで通す(AB-2〜5、ST-13・18〜21、W-4b・5b、W-rel、CLI-1、PM-2)。[詳しく](#残りの詳細) |
| FL-2 | 整数と小数の算術の規則を実装する。static-v2 の退役と RN-3 の後。[詳しく](#残りの詳細) |
| B0 | payload の無い既知の enum と、網羅の match を通す。`.hako` への移植の前。[詳しく](#残りの詳細) |
| PR-2-U の残り | 公開 MIR JSON を v3 の 1 つにし、形式の選択を消す。[詳しく](#残りの詳細) |
| PT-1 | 種の EXE を別の機械で動かせるように、`llc` の `-mcpu=native` を決まった target にする |
| VR-2b-2 | 局所の handle の別名。Resolve で持ち分と使う区間を扱う回で再開する(上の表の VR-2b-2) |
| C-1 | `.hako` の MirBuilder の `defs[]` の列挙を、要素ごとの JSON cursor にする |
| DOC-ONR | null・`T?`・`Option<T>`・`Result<T,E>`・void・Fault の、利用者向けの早見表(docs だけ。中の決まりは [option.md](../../../../reference/language/option.md)) |
| KL-2 | 番号を解放する時、`retire_slot_now`(`host_handles/call_lifetime.rs`)が書きの鍵を持ったまま Box を drop する。drop が表に戻る型があると、thread が 1 本でも止まる。表から外して鍵を放した後に drop する(KL-1 で見つけた。再現はまだ無い) |
| CI | PR の CI の赤を直す(Windows の C harness と macOS の build。2026-12-23 の PR でも赤) |

#### 種の後

順は、その時に決める。

| 印 | やる事 |
|---|---|
| REPL | `.hako` で REPL を作る。main の無い形は、ここで使う(FM の決定) |
| 表示 | 配列と Map の内容の表示([仕様](../../../../reference/language/function-call-evaluation.md#how-an-array-or-a-map-displays)) |
| ADR-004 | 失敗の書き方(`Result`・`?`・`cleanup`・`catch`)。[詳しく](#残りの詳細) |
| 安全の 3 段目 | parser の fuzz、C の shim の test に ASan・UBSan、kernel の配置・lease・outcome に Miri |
| PX-2〜4 | plugin を広げる・薄くする・ABI を 1 本にする。[詳しく](#残りの詳細) |
| RC-1 | record を公開 MIR から閉じた EXE まで通す(Stage1 の壁の後)。[詳しく](#残りの詳細) |
| DX-1 | 利用者向けのエラー表示(Stage1 の壁の後)。[詳しく](#残りの詳細) |
| 軽い検証 | 今ある `@rune CallableContract(query)` の設計をつなぐ。証明の仕組みは、それまで範囲の外 |
| ME-1 | 段ごとのメモリの山と、同じ文字列の複製を測る(名前の番号化の効き目の見積もり) |
| 名前の番号 | `.hako` のコンパイラに、名前の番号(symbol)の表を入れる |
| DY-1 | selfhost の無注釈の変数で、本当に別の型を入れ直す物を数える(数えだけ)。[詳しく](#残りの詳細) |
| 残りの WASM | 文字列・配列・canvas・binary の出力 |
| `.hako` の道具 | `tools/hako_check` を作り直し、`.hako` を読む Python の道具も移す |
| 文法の比べ | Rust と `.hako` の parser の文法の比べを、EXE で比べる形に戻す(DZ-8a2 で VM の段を外した) |
| CBOR | バイナリの形は、本物の種で大きさ・読む時間・メモリが問題になった時だけ |
| Mac・Windows | 使いたくなった時に、その OS で「公開 MIR → EXE」の道を通す |
| 文字列の写し | `.hako` に残る `_coerce_text_compat` の写しを std へ寄せる(使い手が出た時。TC-2 では診断が変わるので外した) |
| weak | weak の Option を活性にする回で、失効・解放後の不在の証拠を結ぶ。[詳しく](#残りの詳細) |

#### メンテナに聞く事

| いつ | 聞く事 |
|---|---|
| RV の各回 | 正しい成功を失う入力の一覧と、公開の CLI・ABI(旧い C ABI の 4 引数版など)の削除 |
| 残った形 4 | 公開 JSON に足す綴りの名前 |
| 技術プレビュー | 出してよいか |
| 整数の算術 | 数えた後に、既定を切り替えるか。Fault の番号と、折り返しの演算の名前 |
| 再現 | 公開 JSON のバイトを変えてよいか |
| SEC-1 | 新しい CLI・環境変数が要る時 |
| CG-1・CG-5 | 公開の口(`ny-llvmc --in`、公開 C API)や物理 JSON を閉じる・消す時 |
| PT-1 | 変える target |
| ST-21 | Dynamic の `String.lastIndexOf/1` を足すか(必要になった時だけ。今の exit 70 の実行が変わる) |
| 種 | 印の公開(その都度) |
| 種の後: 表示 | 深さと大きさの上限と、専用の Fault |
| 種の後: ADR-004 | 古い例外の家族(MIR の `Catch`・`Throw` など)を消す範囲 |
| 種の後: DX-1 | エラー表示の形 |
| 種の後: PX-3 | 型付きの C の入口の新しい ABI と、その名前 |

#### 残りの詳細

上の行に入らない決定と条件だけを書く。

| 印 | 決定と条件 |
|---|---|
| RV | 順と決定は、上の表の「旧い道を消す順番(RV)」、残りの実測は「P5f」。未対応の機能は、名前付きの拒否でよい。物理 dump だけ成功する入力も守る。FileBox を使う物は、PX-2 の後でもよい。公開フラグの削除・改名はメンテナが決める |
| FM | 決定は、上の表の「file の top-level の文(FM)」。決まりの持ち主は [repl.md の File Mode](../../../../reference/language/repl.md#file-mode-a-file-holds-declarations-only)。拒否の名前は設計図 23 節の A13 `decl/top-level-statement`(`print`・`if`・`loop` も当てはまると書き足す)。断るのは上流の 1 か所。「まだ適用していない」と書いた文書も、同じ回で直す |
| FP | 決定(2026-12-24、設計相談の後): 注釈の無い仮引数は、宣言から「同期借用の Dynamic」。実引数は、照合と表現の選択にだけ使う。返す時は、借用が有効なうちに呼び先が結果を確保し、呼び手が独立して持つ。順: 宣言から読み位置まで → null・等値・真偽と早い `return` → 全出口が借用の `return x` → 文字の足し算 → 引き算(`a - 1` の契約は既にある)→ method 呼び出し。成功 → 拒否が 0 になったら、宣言だけの file を移す。公開 JSON と EXE は、収める関数の範囲だけ違ってよい |
| OR | 決定(2026-12-24、設計相談 2 回目): 新しい道を横に作らず、失敗したら別の道という試行も入れない。仮引数は tag と payload、一般の結果は所有する carrier。有限性・整数の証明は、値に添える事実。新しい命令・export・公開名は 0。順: OR-1 返却の証拠を 1 つにし、呼び手の local と `print` が同じ証拠を読む / OR-2 入口の再選択を消し、読みを共有 / OR-3 実引数の出所を 1 度で決める / OR-4 全出口が借用の `return x`(4a・4b 計画と現在値の準備、4d 開く) / OR-5 早い `return`・別名・再代入・合流・転送 / OR-6 呼び出しの結果を返す形と、整数の読みの統合 / OR-7 `x + 1`・`x - 1` をつなぎ、整数の上書きを外す(失う EXE 15 本を守る)。形がそろったら、入口の 9 条件を解く(OR-3b の結果で、OR-3 からここへ動かした) / OR-8 `print(x)`。引き算の桁あふれは、今と同じ 64 bit の折り返し |
| SP | 決定(2026-12-25、設計相談): 検査は減らさず、同じ入力の探し直しだけを消す。索引は元の台帳と同じ型の中に置き、重複は 1 度調べて、拒否は今の位置で出す。変換の後の再検査は残す。基点(1 本ずつの測定、dump / EXE の秒): `new` と `print` の 80 組 22.5 / 104.6、型なしの呼び出し 80 行 9.4 / 30.1、`print(1)` 80 行 0.05 / 0.16。`new` の EXE で残る時間の 7 割は C の shim(`hako_physical_block_by_id` の端からの検索など)。seed の前の目標: 80 行の呼び出しは dump 1 秒・EXE 3 秒、`new` 80 組は dump 3 秒・EXE 10 秒。見張りは時間でなく、探した回数を数える |
| 残った形 | 配列の付け替えは P4-1 と RB の調べ(2026-12-24: `local t = ["q"]; a = t` は通る。`a = ["q"]` は、作る場所の名前が初期化の位置にしか無いので断られる。直す所は 6 か所)、loop の中は FX-2 と DT、静的な条件は FC、綴りは PJ-1・P5c-2・P5d の「残り」が元。綴りが要るのは、小数の定数と表示、配列の要素の表示、文字の足し算の結果を local が持つ行。表示の穴の一覧は[仕様の表](../../../../reference/language/function-call-evaluation.md#how-an-array-or-a-map-displays) |
| プレビュー | 今の制限を書く。確かめた例だけを使う言語の案内を 1 本作る。reference の `Status:` の段落を、読める 1〜2 文に直す |
| RN-3 | 局所の束縛 → 呼び出しと引数 → 分岐と loop の終了順、の順に分ける。振る舞いの差は 0。先に、重なる包み(実引数の準備 3 種、compare と mul の 2 群)がどこまで残るかを確かめる。MC-1 の残りの 117 もここで下げる |
| 整数 | 方向は決定済み(2026-12-22): どの build でも、範囲外と 0 の割り算は Fault。`MIN / -1` は範囲外、`MIN % -1` は 0。正と証明できない除数は、compile の拒否から実行時の検査に変える。複合代入は、Normal の時だけ書き戻す。折り返しは、明示の標準の box で書く。先に、折り返しに頼る入力と費用を数えてから、切り替えを決める |
| 再現 | kernel の archive を、build ごとに同じバイトにする。公開 JSON の `source_file` を相対 path にする。「自分で作り直してバイトが一致」を、種と selfhost の合格の線にする |
| SEC-1 | 手元で作った種の JSON も、外の入力として扱う。種の起動側が今ある reader に「plugin 不可」を渡し、plugin の宣言は、設定を読む前に拒否。読み込みの byte と検証の仕事量に上限。保存した JSON だけから、別プロセスで EXE。reader の短い fuzz(別の checkout、1 worker・10 分) |
| C は接着剤: 種の前 | 決定 34。CG-1: 物理 JSON を C へ直に渡す入口を守る。`--backend llvm` の普段の道は、検証の結果を見ずに MIR を書き換えて C へ渡している(`src/runner/product/llvm/mod.rs:207-220`)ので、完成 MIR の検証を通す。CG-2: C にだけある検査(Map から借りた配列の失効、PHI の完全な型、Birth の途中の失敗の逆順、block をまたぐ借り)を、不正な MIR の試しと一緒に段 5 に置く。CG-3: 比べるための `.ll`・実行結果・Fault の位置を保存する |
| C は接着剤: 種の後 | CG-4: `.hako` の LLVM の書き手を作る(整数 → 分岐と PHI → 呼び出しと Fault → 文字列・配列・Map → 箱)。試しは族ごと、切り替えは 1 度に。15〜23 回の見積もりで、整数の族の後に見積もり直す。Rust 版の書き手は作らない。CG-5: C の旧い書き手・検査・物理 JSON を消す(先にメンテナへ) |
| 種 | plugin なし。`.json.zst` の Release と manifest を作り、Rust の frontend を印で固める |
| Stage1 の壁: 配列 | AB-2〜5 は、返す → 貸して書く → `func_scanner.hako:626` の Text → 実物の helper と 4 入口、の順に 1 回ずつ EXE で確かめる。A〜F は承認済み、G・H は本物の Dynamic Add が出た時だけ。W-5b(配列を返す関数の要素の証明)も `:626` |
| Stage1 の壁: `using_collector_box.hako` | ST-18: 分岐の両腕で逆の取得順(`:62`・`:98`)を、1 つの Bool の Phi で選ぶ(正本は Resolve の `HomesV1`)→ ST-19: 同じ規則を loop と `out` で → ST-20: `:81–89` の `idx + 1`。最後に `:129` を見直す。待っていた RN-1 は閉じた |
| Stage1 の壁: ほか | ST-13: 解決済みの `env.get` の結果を引数へ貸す(`Unknown` の救済はしない)。CLI-1: 欠けた env の null を、`stage1_cli_env.hako` の clean の先頭で空にする。W-4b: Dynamic Add の実引数(`i2s(pos + 1)`)。W-4a の一時 carrier の借用を使う。W-rel: `release_source.hako:12` の、`else` で `break` する loop。どれも、先頭に来た時にやる |
| Stage1 の壁: 公開 MIR | PM-2: Stage1 が使う操作を、公開 MIR に 1 組ずつ足す(残りは Map・入出力など) |
| FL-2 | 整数どうしは今のまま(`7 / 2 = 3`、`-7 % 2 = -1`)。片方が小数なら `+ - * / %` は小数。0.0 割りは IEEE、`%` は fmod 型。整数と小数の大小は丸めずに比べる。型の規則の持ち主は `dynamic_operator_contract/issuer.rs` の 1 つ。定数・変換・算術・比較を EXE まで一緒に通して、FL-1 の拒否を外す |
| B0 | 承認済み(2026-12-17)。最初の利用者(種類で分ける本体)を選んでから、3〜5 回の見込み。番号の比較と分岐へ下ろし、種に新しい命令は足さない。`enum_match_demand.rs` に成功形を足さず、置き換えた旧判定は同じ回で外す。payload 付きは種の後 |
| PR-2-U の残り | 決定は、上の表の「PR-2-U」と「SEED-V3」。plugin の root と内部の読み手は、まだ v2。Generic の往復は 237/312(PR-2-U6)。v2 の読みと、保存した 45 本は残す |
| ADR-004 | 順: 型付きの `Result` と `?` → 単独の `cleanup` → 後ろに付ける `catch`・`cleanup`(初版は、式と `Result` を返す method だけ。新しい語は 0)→ Stage1 の失敗の値(`return null`・`.status()`・`[freeze:contract]`)を、呼び出しごとに移す。最初の確かめは BoxTorrent mini の確保の失敗(`""` を返し、`store.put` の結果を見ない): 途中の登録の片付け、成功時の引き渡し、cleanup 中の Fault でも元の失敗を保つ事を書けるか |
| PX-2 | 引数と結果を広げる: 文字列を貸す(ptr と len)→ 決まった長さの結果 → 所有の文字列・bytes(token と解放関数)→ handle。「短ければもう一度呼ぶ」は使わない。`CounterBox.inc` の E_SHORT と、`FileBox.read` の型の食い違いも直す。広げる相手は、Text → FileBox → Map・Array → python の parser |
| PX-3 | ① `birth → inc/get の反復 → fini` を測る ② 空の TLV を定数に、固定長の結果を 1 回で受け、宣言の照合を prepare に集める ③ 型付きの C の入口を `.so` で ④ 条件を証明できる Box だけ、全体のロックを外す ⑤ 同じ入口を静的リンク・LTO。MIR は `PluginInvoke` 1 種類のまま |
| PX-4 | 型付きの C の入口だけにする。名前は `hako_<提供元>_<Box>_v<版>_<method>`(承認済み)。header と包みは、型付きの宣言から作る。使う plugin を移す → 使わない plugin を消す → TypeBox の TLV の道と、古い呼び出し口を消す |
| RC-1 | 意味は [ADR-003](../../../adr/adr-003-counted-box-default.md)。欄は、数 → Bool・enum・入れ子 → `String` の順。最初の 3 歩: 宣言だけの record で `equals`・`toString` が作られて止まる所を直す → 構築・`with`・読み → 等値 |
| DX-1 | 内部の拒否名と Fault reason は残す。別の層で「どの行の、どの引数が、何の型を要るのに、何を渡したか」を見せる |
| DY-1 | Dynamic でないと書きにくい処理と、Dynamic のためのコンパイラの複雑さも、分けて数える |
| weak | 不在は言語の決まり([failure-outcome-relations.md](../../../../reference/language/failure-outcome-relations.md))だが、製品の道に実装の証拠が無い。DZ-8a3 で外した site は `runtime_backend.weak.weak_upgrade.dead_freed_absence` |

### 文書

| # | やる事 | 状態 |
|---|---|---|
| D-1 | 「古い」と注意書きを付けたのに `Status:` が SSOT / Active のままの 32 本を、Historical にする | 済み |
| D-2 | 入口(`DOCS_LAYOUT.md`、設計の README、`15-Workstream-Map.md`、`RULES.md` の 0〜3 節)を、今の進路に合わせて短くする。古い文書を「現役」と紹介している行を消す | 次 |
| D-3 | 中身の無い札 155 本、`design/archive/` 46 本、元の場所の札 40 本を消す(入口の link と台帳を、同じ commit で直す) | D-2 の後 |
| D-4 | `phases/`(5,426 本)と `design/fixtures/`(GR-1b などで 1,512 → 7 本)。`tools/checks` の約 500 file が `phases/` の path を見ているので、script と同じ塊で消す | 後 |


## 撤去した新しい builder から、分かった事

- 数と Bool の範囲(`local`、代入、`if`、loop、`break`/`continue`、`return`、短絡、入れ子の呼び出し)は、約 2,600 行で、source から EXE まで通った。式・呼び出し・loop の入口は各 1 つ。形ごとの分岐は 0。形を 1 つ足す費用(`>=`)は 3 file・3 関数。
- 共有の C backend は、計算した Bool を引数に渡す形と、Bool 同士の `==` を、正しく扱えなかった(compile の時に止まる。間違った値は出ない)。今の既定の道では起きていないが、Bool を広げる時に当たる。
- 文の拒否の位置が `1:1` になる。parser が、代入・`local`・range の loop に位置を保存していない。
- 詳しい数は、git の履歴(`blueprint-builder-1-2026-11-17.md`、取り消しの前の commit)にある。

## 文書の整理(2026-11-17)

- 設計図を置いた。`RULES.md`・`CURRENT_STATE.toml`・設計の README・`src/mir/README.md` が、設計図を指す。ADR-003 と ADR-004 は、`RULES.md` から届く。
- source → MIR に関わる文書 140 本に、印を付けた: 32 本は `design/archive/` へ動かして元の場所に札を残した(code と tool から見られていない物だけ)。58 本は頭に「古い。新しい作業の根拠にしない」、35 本は「設計図が上書きした所がある」、4 本は「家族の見分けは、診断と最適化のため」、source の中の README 11 本は「今の code の記録。設計は設計図」。
- **分類は、頭と見出しだけを読んで付けた物が多い。** 迷う物は動かさず、注意書きだけにした。間違って「古い」と書いた文書は、その 1 行を消せば戻る。
- 触っていない物: allocator の文書(約 393 本)、`current/main/` の直下の中身の無い札(155 本)、`investigations/`(約 1,515 本)、`phases/`(約 5,426 本)。入口の道からは外してある。
- 札の決まり(2026-12-24): 動かす時は、参照を同じ commit で直し、札は残さない。外から指される入口だけに残す(`DOCS_LAYOUT.md`)。

## 分かっている赤(今回の作業と関係なく、前からある物)

- `tools/checks` の検査のうち、自分が実行できるかを最初に確かめる物は、この checkout では全部落ちる(script が実行の印なしで登録されていて、`core.fileMode=false`)。設計の文書の path を見ている検査 333 本のうち、281 本がこれで赤。**検査をまとめて走らせても、文書を動かした事の確認にはならない。** 直す時は、別の回で。(本数は 2026-11-17 の数え。その後 G-1・GR-1・GR-1b で guard を 2,300 本あまり消し、本数は測り直していない。)
- 設計の台帳は `mode = "warning"`、台帳に無い文書が 77 本。

## lib の test(メンテナ決定 2026-11-17。設計図の決定 7)

- archive しないで消す。消す前に、言語の動きを見ている物を `.hako` へ取り出す。検証の負の例は残す。消すのは、置き換えの時に、古い code と同じ回。
- ずっと赤い 205 本(名前の集合は、お掃除 5 から同じ)を、読むだけで分類した(2026-11-17)。test は走らせていない。全文を読んだのは約半分で、残りは頭と失敗の文だけ。

| 判定 | 本数 | 中身 |
|---|---:|---|
| 消す | 122 | 古い道が選ばれた事、古い台帳の行、block の数、古い拒否の名前だけを見ている |
| 本物の不具合(見込み) | 37 | 正しい source が拒否される、など(下) |
| 分からない | 24 | うち 12 は、builder の後ろの最適化の pass の test。古い入口で source を作っているので赤い。入口を付け替えてから見直す |
| 取り出す | 20 | 言語の動きを見ている。`.hako` と期待の出力に書き直す |
| 残す | 2 | PHI を入れる所の test。fixture が定義の無い値を渡していて赤い |

分かった事:
- **一番多い原因は、意味の包みが、正しい source を拒否している事。** 26 本の test から source を取り出して、今の binary(お掃除 9 の後)の command に通した。**26 本のうち 23 本が、`ordinary-new/…` の名前で拒否された**(`new` が 1 つも無い source を含む)。例: `me.normalize_size(size)` を呼ぶ static の method、引数の field を読む、`"x" + line + count`、loop の中で `maker.make(i)` の結果の method を呼ぶ、呼ばれない method の中の Map のリテラル。
- **test の入口が、command の入口と違う。** 約 35 本は、古い入口(AST から直接)で compile している。古い入口は、`main` の中の普通の `loop` や、同じ file の中の static の呼び出しを拒否する。**test が「拒否された」と言っても、command が拒否するとは限らない。** 新しい builder では、入口を 1 つにする。
- ほかの不具合の見込み: vm-hako の橋が `externcall` を全部拒否する(6 本。`lang/src` で使っている)。Map の `get` の結果が、整数を 1 回 `set` しただけで「整数」と決まる(2 本)。`once` の property が、名前付きの拒否ではなく内部の誤りで落ちる(1 本)。最後の持ち主を放した後も、weak から取り出せる(1 本。runtime の側)。
- 23 本の拒否される source は、意味の包みの拒否を直す回の入力に使う。

分類から出た仕様の事は、メンテナが決めた(2026-11-17。設計図の決定 8〜11): 宣言した型と違う値を field に入れられない / 宣言した戻りの型と違う値を返せない(`true` も `1.5` も) / `birth_once` は外す(selfhost の使用 0) / 値を関数として呼ぶ形は、closure の形が決まるまで拒否。新しい builder の Resolve の決まりで、今の builder は置き換えまで変えない。

## まだ決めていない事

承認待ちは、上の「[メンテナに聞く事](#メンテナに聞く事)」にまとめた。ここに書いていた事は、決まった:

- **型の注釈の無い source の扱い**(メンテナ 2026-11-17。設計図の決定 12〜17): 注釈が無い = Dynamic。仕様は `docs/reference/language/types.md` の "Static contract checks"。selfhost の source(`lang/src`)は、仮引数の 95%、戻り値の 87%、`local` の 99.5% に注釈が無かった(2026-11-17 の数え)。初期値の無い `local` は `= null` に直し(li)、今は断る(A29。Resolve を通らない互換の道だけは、RV-5 で閉じる)。受ける範囲を広げた成果は、拒否が消えた数ではなく、正しい MIR・EXE まで行った入力の数で数える。
