# Comparison normalization: source meaning, one private plan, independent verification

Date: 2026-11-10. Base: `988a95b790`. Task: `$S/codex-compare-normalize-2026-11-10.md`.
Evidence: `$L=<outside-repo>/claude-scratch/compare-normalize`; immutable baseline `$SC`.

## Rules fixed before implementation

N1. The canonical issuer owns source domain, law, required evidence, result, Fault/suspension/order/borrow; it contains no JSON or C selection.
N2. A single private source-to-execution conversion retains original loan/site and operand indices, choosing Scalar, NullObservation, Text or Checked; physical binding never reclassifies MIR types.
N3. Frame decision, the existing writer and source correspondence consume that plan; independent validation inspects actual MIR and never treats the plan as a waiver.
N4. Exact I64/I64 six comparisons and Bool/Bool Eq/Ne explicitly issue NoSourceFault and NonSuspending; NormalInteger/NormalInteger checked view remains TypeError/MaySuspend.
N5. EQUAL_DYNAMIC_NULL explicitly issues NoSourceFault, retaining its existing NonSuspending and source capability restrictions.
N6. Nullable field, nullable result, borrowed Dynamic guard, Dynamic result and nullable field-alias initializer keep their distinct original laws; none is forged as another law's Dynamic/null envelope.
N7. The existing field-alias initializer Eq/Ne law is retained through the existing HomeExpressionPlan/source-operation owner before raw descent; no parallel comparison ledger is created.
N8. NullCompare is a nonterminator READ with dst:ValueId, op:CompareOp, lhs:ValueId, rhs:ValueId; op is Eq/Ne, result Bool, source operand order unchanged, no frame/edges/ownership transition.
N9. Exactly one NullCompare operand has a unique direct ConstValue::Null definition; 0, false and Copy(null) cannot replace that sentinel position.
N10. The other operand must be an available, dominating permitted live carrier; integer/Bool carriers remain distinct from null and Text-only residences are not null carriers.
N11. Independent checks preserve actual definition uniqueness/order/dominance, Copy/PHI origin and kind, borrower/holder/opaque carrier lifetime and faulted-state restrictions.
N12. Canonical Compare with a direct null operand is rejected by name before publication; compatibility producers do not gain canonical admission.
N13. Lifecycle physical serializer maps NullCompare to unchanged borrowed_null_compare five keys and Compare to unchanged compare; it does not search definitions or choose a representation.
N14. C, runtime and JSON spellings/predicates remain unchanged; no schema version, alias or new descriptor is introduced.
N15. Preserve current source Eq-only capabilities and existing nullable-alias Eq/Ne; do not broaden Dynamic/null Ne, Bool ordering, object identity or basic-expr acceptance.
N16. NullCompare may be reused in the same block or have IDs remapped, but is never added to the Compare SSA cloning/rematerialization arms.
N17. If an existing null observation is actually cloned in the fixed baseline, stop that migration stage and report evidence rather than replaying a borrowed observation.
N18. Source evidence mismatch refuses by an existing named boundary; no checked fallback, AST/source workaround, backend repair or integer-zero identity guess.
N19. Evaluate original left then right once; preserve executable Normal and surviving Fault acquisition/transfer/End responsibility and order, without requiring equal static End counts.
N20. Stage A contracts and stage B plan connection preserve admission/MIR; later changes are lighter or equal-weight Compare→NullCompare spelling only, with every changed input recorded.
N21. Functionality and cleanup have separate normalized production/test counts; cleanup includes all shared destinations and closes net negative without movement/formatting credit.
N22. Cleanup groups the six checked Integer envelopes into one constructor/array and shares identical Dynamic/I64 bodies, preserving every domain/result/suspension/Fault/lifecycle and refinement comment; comparison_index reduces selection arms, existing test expectations and all 1788 dumps/refusals remain unchanged.

## Private plan and NullCompare decision

Frame selection precedes ValueId materialization, so the source plan holds indices/op and execution kind; the existing scalar physical plan binds already evaluated values to it.
Reuse `home_expression_comparison_nodes`, `CheckedScalarConditionOperationV1` and the normal read plan rather than adding a second comparison compiler.
The source operation loan retains the original proof; the existing field-alias preflight currently returns Bool without saving one, so its accepted law must be retained at that owner before emission.
The raw recursive descent borrows a plan by original source site before evaluating children, passes it through the existing comparison append and retains original SSA correspondence.
The default approved NullCompare shape fits the existing wire: direct null operand and ordered carrier are already what borrowed_null_compare admits. No alternative public shape is needed.
Rust result-origin checks share a small scalar result-kind query, not the Text-operand query, because NullCompare borrows a different carrier domain.

## 1. Meaning issuance and selection (baseline positions)

| Owner | Responsibility |
|---|---|
| `dynamic_operator_contract/issuer.rs:82-114,265-340,369-386,393-533` | String/Bool, checked Integer, Dynamic/null and domain issuance |
| `resolved_semantics/home_expression_operations.rs:30-58` | Exact source I64 currently asks NormalInteger; split to I64 without changing checked consumers |
| `resolved_semantics/home_bool_condition.rs:305-414,445-480` | Four null authorities and exact scalar/Text comparisons |
| `resolved_semantics/home_scalar_operation_preflight.rs:57-70` | Fifth authority: field-alias local Eq/Ne with source-null, both orders; currently early return without loan |
| `resolved_semantics/home_expression_operator_loan.rs:70-109` | Original nullable field/result proofs, not tagged envelopes |
| `resolved_semantics/home_expression_comparison_nodes.rs:12,64,142` | Existing separate Text/checked Integer/exact Integer selection to consolidate |
| `resolved_semantics/home_expression_evaluation.rs:51-55` | Separate frame exclusions to replace by one plan query |
| `ordinary_new_borrowed_formal_use_operands.rs:91-98,230-280` | Keep checked NormalInteger and Eq-only borrowed/null capability |
| `ordinary_new_borrowed_compare_materialization.rs:183-238` | Original checked carrier/source evidence; not exact I64 |
| `loop_recipe_contract/source_loop_bool.rs:203-220` | Arithmetic keeps NormalInteger; exact compare follows I64 domain, logical may_fault stays conservative |

## 2. First MIR writers

| Owner | Responsibility |
|---|---|
| `builder/raw_invocation_source_transport/bool_condition.rs:201-225` | Source-scoped Binary observation, not a separate semantic decision |
| `builder/ops/binary_expression_descent.rs:248-267` | Source plan before left/right one-time evaluation; existing append flow |
| `builder/ops/comparison.rs:36-88` | Operand SSA finalization, existing comparison writer |
| `builder/emission/compare.rs:48-63` | Sole raw comparison append; plan selects the approved opcode |
| `builder/builder_emit_core.rs:92-105` | Canonical exact integer append, not a null producer |
| `selected/expression_value/invoke.rs:75,147-160` | Common Text read/scalar plan writer |
| `root_call_entry/scalar_condition_operation.rs` | Existing physical plan and expected-row source matcher |
| `resolved_lowering/trivial_ssa/operation.rs:12-56`, `control_flow/plan/lowerer/effect_emission.rs:356-366` | Existing compatibility/lowerer emission; do not infer new canonical source meaning |

## 3. SSA transformation and regeneration

| Owner | Responsibility |
|---|---|
| `builder/ssa/local/materialize.rs:224-235` | Reuse same-block condition value, preserve for NullCompare |
| same `:556-568` | Existing Compare cloning; do not add NullCompare |
| `builder/ssa/local/checked_compare.rs:305-365` | Reuse checked result, cross-block Bool Copy rather than replay |
| `builder/ssa/phi_input_materializer/edge_rematerialization.rs:170-174,198-203` | Dominating reuse versus existing Compare regeneration; no new NullCompare clone |
| `builder/joinir_id_remapper.rs:130`, `joinir_id_remapper_values.rs:26` | Preserve opcode while remapping IDs |
| `passes/simplify_cfg/value_uses.rs:56`, `passes/inline_soft_leaf.rs:302` | Operand substitution/inline ID remap, not semantic issuance |

Existing 1788 dumps contain 54 inputs/functions with one direct-null Compare each (53 Eq, 1 Ne), all RHS direct null; no double-direct-null or duplicated observation group was found.
Code-chain inspection confirms same-block/dominating reuse and checked-result Copy before clone arms; repeated null constants/operand Copies are not observation replay.
The single Ne and Copy(null) carrier examples require canonical-versus-compatibility classification; do not erase their existing acceptance based on the four Eq-only guard laws.

## 4. Verification, transport and readers

| Owner | Responsibility |
|---|---|
| `verification/invoke.rs:324-346` | Activate independent checks even for NullCompare-only and canonical old null Compare |
| `verification/invoke_string_read.rs:130,178,229` | Shared availability/scalar-origin components; keep Text borrowing separate |
| `value_origin.rs:118`, `ssa.rs`, `dom.rs` | Actual Copy/complete-PHI origin, definition/SSA/dominance, not overwritten def-map as proof |
| `compiled_entry_contract/borrowed_call_uses_null_compare.rs` | Existing null use/coverage and direct sentinel checking |
| `compiled_entry_contract/borrowed_call_uses.rs:154,232,522` | Scalar-authority fence, view pickup and null admission |
| `compiled_entry_contract/borrowed_call_uses_object_field.rs:43-87` | Existing Eq false-edge nonnull guard |
| `verification/invoke_owned_array.rs:245` | Holder/slot/carrier lifetime at actual use |
| `published_backend_view/physical_program_json.rs:276-301,463-480` | Replace selection and delete null_producer; direct transport only |
| `published_mir/*indexed_rows.inc:133-160`, `*emit.inc:290-322` | Existing carrier kinds/liveness and wire execution, unchanged |
| `src/mir/*_micro_seed_plan.rs`, instruction queries/printers/vocabulary | Inventory/readback of existing MIR, not source authority |

## All Fault/suspension readers before changes

| Reader | Effect of contract-only stage |
|---|---|
| `dynamic_operator_contract/model.rs` accessors | Definition only; sealed defaults remain unchanged |
| `dynamic_operator_contract/tests.rs:35,48,82,100,108` | Other Dynamic/mixed rows unchanged |
| same `:141,149` | Dynamic/null Fault expectation changes only |
| same `:268,277` | Integer arithmetic unchanged |
| same `:333,348` | Bool exact expectations change; checked NormalInteger remains unchanged; add exact I64 coverage |
| `home_expression_comparison_nodes.rs:49-50` | Only production DynamicOperator axis reader, guarded by exact String domain; unchanged for other rows in stage A |
| `dynamic_invocation_contract/tests.rs:101`, field-append/local-field `.fault()` | Different contract types, unchanged |

Evidence families: scalar six ops/Bool EqNe use N1-4; distinct null source capabilities N5-7/N15; direct-null and live carrier N8-12; stable wire N13-14; Copy/PHI and SSA N11/N16-17; short-circuit/Fault/Text End N18-20.

## Connected implementation and retained boundaries

The private `ComparisonExecutionPlanV1` is issued through `comparison_execution_plan_v1` for checked source operations, original source-null expressions and retained nullable-alias proofs. Frame selection, scalar operation emission and expected-row correspondence consume it. The raw recursive port obtains it before descending; it never infers null meaning from MIR types.
Nullable-alias local initializers retain the existing source loan and carry the final observed SSA relation through the existing initializer/prefix projection pool; source matching checks the loan, source site and actual NullCompare row.
Independent `verification/invoke_null_compare.rs` checks actual definitions, order/dominance, op/result, direct sentinel, Copy/PHI origin and path-selected lifetime. It does not replace the existing C ABI carrier-kind/lease/slot checks: generic formal ABI kinds remain that boundary's responsibility.
The four added verifier tests cover previously unrepresented NullCompare mutation/lifetime boundaries in the existing test family; existing alias evidence is extended without a new checker or test hook. No tests are deleted or renamed.
The serializer's `null_producer` and separate frame-free/exact-Integer/carrier-Integer/Text comparison queries are removed. NullCompare is added to value remapping and same-block reuse, never to comparison replay/SSA cloning arms. C/runtime sources and the five-key JSON schema remain unchanged.
The checked Integer envelope cleanup preserves existing test expectations and every refinement comment: formatted issuer lines 589 -> 480 (-109). The earlier private-plan cleanup is -21 formatted production lines; movement into responsibility helpers receives no cleanup credit. Final dump/EXE/root-test evidence is recorded in the external report, not this operational document.

A read-only final audit found that alias/null preflight also accepts a local storing null, not only a literal. Four additional EXE probes exposed a regression outside the fixed 1788. Preserve that existing scalar law unchanged: only the original literal supplies a retained NullCompare sentinel proof. A null local is not rewritten to a literal and keeps its pre-existing Compare/Copy path and rejection boundaries. The used-result variant was already rejected by the old C cohort; its rejection must also remain unchanged.

N23. Existing read-only interval/guard consumers explicitly recognize source-selected NullCompare while preserving operand relations and End checks; initializer source and Local Copy receipts remain in their existing owner, with dead-read omission governed by N25.

N24. Superseded by N28–31: the independent lifetime analysis summarizes finite relations per `(block, faulted)`, preserving correlated Copy/PHI substitution and all relevant Normal/Fault observations without enumerating paths. Whole-function structural/type/definition checks remain; no state-count budget is introduced.

N25. An unused NullCompare is an elidable NoSourceFault READ, never a generic READ waiver. Canonical drafts pass actual MIR validation before optimization. Ordinary source-validated initializer packets lend exact context-independently removable reads and Copy/ConstNull dependencies to the existing captured dead-cone owner; other mandatory consumers stay protected. FieldGet admission still belongs to its existing nonescaping-read law, not this packet collector. Omission requires the original whole-draft dead-user fixed point and final whole-function no-definition/no-use (including return_env). Shared operand producers may remain. No force-pinning or source-use heuristic is used to hide MIR growth.

N26. Ownership-SSA classifies NullCompare's result as the same non-owning scalar as Compare and recognizes it in the same readonly field-borrow window; managed-use, move/copy, End and acquisition checks remain unchanged. This preserves the existing CopyOnOwned refusal for the Opus n07 input rather than introducing an unsupported-opcode refusal.

N27. Compatibility MIR JSON keeps its existing compare keys for NullCompare without searching producers; it does not gain canonical source-transport admission (that profile still rejects the opcode). A legacy named FieldGet declared Box remains an opaque carrier-domain obligation, with base lifetime checked; canonical publication still demands its existing route/layout proof. Preserve the old missing-tool/field-route refusals rather than substituting unsupported-opcode or early coarse-domain errors.

## 監査後の直し（2026-11-11）

基点は `5f19e50566`。Pro回答と指示書は `$S`、旧結果は `$L`、今回の証拠は `$L2`。公開形・受理・拒否・EXEは保持し、このseries全体を整形後production純減で閉じる。

- N28: null生存検証は `(block, faulted)` ごとの一つの有限要約 `Bad(value)` と同一経路上の `Depends(value, support)` を用い、履歴を列挙しない。
- N29: 合流は辺上の変換後の事実の和であり、状態の違いだけで拒否せず、別経路の依存を推移閉包で結ばない。
- N30: Copyと辺ごとのPHIは同じ前状態から関係の両側を同時に置換し、観測値・支持元・Copy/PHI・関係するEndに解析を限定する。
- N31: 定義索引と共通SSA/CFG検査を再利用しparameter重複を補い、carrier-kindの完了結果を再利用して循環検出と既存診断名を保つ。
- N32: 比較initializerは既存のevaluation→initializer frame→Expression→projection→Local receiptへ統合し、比較専用observation・pending・packetを退役する。
- N33: 実行計画は元source ownerの許可からだけ作り、証拠欠落を構文のnull literalで補完しない。
- N34: preflightの非対象Noneと対象確定後の契約違反Errを区別し、既存拒否が変わる入力は列挙してその変更を止める。
- N35: NullCompareはREADのまま、削除可否は既存effect-sensitive read判定、省略の正当性は既存元行捕捉・dead-user・最終no-def/no-use検査へ集約する。
- N36: 全DCE入口は不正なEnd後null観測を消して合法化せず、他consumerの必須行・return_env・共有operandを保護する。
- N37: loop比較の実行形は共通計画と元loanから既存recipeへ写し、文脈の受理制限とoperand取得のFault inventoryは保持する。
- N38: 固定probeを先に保存し、小CFGで旧列挙との一致と相関PHI・再取得・Fault・失効拒否を検証し、k系列で処理回数と関係数を測る。一時の計数コードは着地に残さない。

### 読み取り経路（着手時）

| 責務 | 現在の経路と置換先 |
|---|---|
| 独立検証 | verification::verify_function/module → invoke::check_function_inner → null_compare::check。共通SSA/CFGを先に行い、同じ定義索引から有限関係解析へ |
| 初期化 | home_scalar_operation_preflight → alias_null_root → comparison observation → Pending::Comparison → comparison projection。既存CheckedExpressionEvaluation/initializer Expressionへ統合 |
| 省略 | DCE eliminationのroot/deletion判定とOriginalBorrowedCopiesの元行捕捉・最終省略照合。比較専用収集とDCE別例外を消す |
| loop | home_bool_conditionの契約発行を既存home_expression_operationsへ、source_loop_bool/executionの再分類を計画消費へ |

固定source probeは `$L2/probes` に保存。元の1,788本と前回probeは変更しない。sourceで表せない相関PHIやEnd後観測は既存actual-MIR検証testへ責務別に追加する。N36の低位入口への追加guardは下記の段階停止により未接続。canonicalの最適化前検証と独立した最終検証は保持する。

### 今回の接続と段階別の保持

比較initializerは通常Expression packetのreference/operationへ統合し、同じ元行を捕捉済み省略証明へ渡す。DCEとmemory-effectは同じrequired rootsを受け、最終projectionはexact captured membership・dead-user証明・最終no-def/no-useを照合する。Local格納自体のframe不要性とoperand取得・call・所有結果のFaultは区別する。

N33のうち`Original`構文fallbackの撤去は段階停止とする。`$S/place-survey/mx/condition__x-null.hako`のfresh-owned Box/null条件は正規EXEで受理されるが、source分類はHandle、condition installationはUnselectedで既存比較実行許可がない。後続のSourceNullExclusionはnarrowingであり発行権限ではない。受理を保つための新しいsource法則はこの整理の範囲外なので、Raw port第三lookupとOriginal腕を保持する。全該当入力・file位置・正規EXE実測は外部報告へ残す。

追加指示(オ)のissuer整理は既存`a2af095f4e`で接続済み。checked Integer比較6件は生成関数と配列、同じ契約のDynamic/I64比較は共通生成、dispatchはcomparison_indexを使う。全説明commentと既存test期待は保持。整形後589→480行(-109)は前seriesの削減であり、今回基点からは0として二重計上しない。

低位DCE/memory-effectへfull null検証を置く試作は停止した。既にcanonicalで拒否される`$OA/in/c21.hako`(String/null)では、carrier-kind拒否により無関係なdead行も最適化されず、dumpが9→14命令となった。検証結果を文字列で分岐したり、invalid観測をpinして不正CFG/重複定義の消失を見逃す回復は採らない。canonical前検証を保持したまま、低位guardの一般的な接続はこのseriesでは着地しない。共有READ削除判定と通常packet省略の統合は行うが、memory-effectへ新たなNullCompare削除権限は足さない。

`return_env`の使用は両passの共通control-anchorへ集約し、到達不能な捕捉scopeのmetadataも含めて生存を保持する。既存scalar/null actual-MIR testへmetadata-only useと真の未使用を加え、両入口を検証する。Scalar/Text比較の既存consumer protocolは保持し、frame不要のLocal receiptは既存のNull計画に限定する。全群のEXE照合で、Scalarまで省略するとOpusの`targets-and-unseen/e05`が正規publicationを外れる退行を確認したため、Scalarの既存frameを保持する。

## 直し方の ChatGPT Pro への相談（2026-11-11）

前の回（`db95057e79`〜`5f19e50566`）の Opus の監査は不合格だった。理由は 4 つ: null の検証が、比較の前に並ぶ if の数で指数的に遅くなる（p20 で 11 秒、main は 0.2 秒）。比較の初期化だけの専用の道と、その省略のための読み取りの集合ができた。loop の側が比較の種類を型の組から選び直していた。消し忘れの doc comment。ユーザー決定で直し方を ChatGPT Pro に相談し、Pro が引いた根拠は Opus が読んで確かめた。

- Opus の前提の誤り（Pro の指摘）: String の生存の検証は block ごとに状態を 1 つにしてはいない（`(block, faulted)` ごとに `Vec<Live>` を持つ）。真似るだけでは速くならない。
- Pro の答えの要点: `NullCompare` は残す。検証は `(block, faulted)` ごとに「終わった値」と「どれがどれに頼るか」の関係を持つ有限の dataflow にし、PHI は辺の上で同時に置き換え、合流は和、合流の後で推移閉包を作らない。初期化は通常の initializer の道へ寄せ、構文から計画を補わない。DCE は既存の effect-sensitive read の判定 1 か所へ寄せ、元の行の捕捉の安全装置は残す。loop の側の選び直しも今閉じる。順番は probe → 検証 → 初期化 → DCE → loop。
- Opus が確かめた事: SSA の検査は parameter 同士の重複を見ない（`ssa.rs`）。null の検査は SSA と CFG の検査より先に呼ばれていた（`invoke.rs`）。`value_origin` は合流でどの道からも同じ値の時だけ Copy をたどる。行数の 7 行の差（+1,370 と +1,363）は、inline test の数え方の違い。

## Opus の確認（2026-11-11）

Codex の `c409824e34`〜`72040b9178`（6 commit）を監査し、前の回と一緒に main `988a95b790` から fast-forward した。

- 速さ（`--dump-mir`、Opus が測った。main / この回）: p20 0.197 / 0.201 秒、q20 0.199 / 0.206 秒。Codex の測定では p60 も main 4.1 秒、この回 4.2 秒。
- 検証: 状態は `(block, faulted)` ごとに 1 つ。Copy と PHI は両方の関係を同時に置き換え、合流は和。状態の数の上限は無い。関係を持つのは null を見る値と、その Copy・PHI・field の元だけ。Codex は、実際の MIR の小さな CFG 70 個で旧い列挙と同じ答えになる事を確かめた。検査の順番も、SSA と CFG を先にした。
- 初期化: 比較専用の observation・pending・packet・prefix の腕を消し、通常の initializer の道（`CheckedExpressionEvaluationV1` → initializer frame → `Pending::Expression` → 通常の projection）1 本で運ぶ。退役した名前 15 個は src で参照 0。
- DCE: `NullCompare` は READ のまま。消してよい事は `is_removable_effect_sensitive_read_instruction`（`dce/local_fields.rs`）1 か所。DCE と memory-effect の control anchor の重複も 1 つにした。
- loop: `source_loop_bool.rs` と `source_loop_execution.rs` は型の組から選び直さず、計画の種類から既存の recipe の domain へ写す。`home_bool_condition.rs` は共通の qualifier を使う。
- 行数（`fmtcount.py`、`src/` の .rs、rustfmt の後）: この回は production −161 / test +263 で、Codex の数と同じ。main からの全体は production +1,209 / test +728。生の行数が +2,453 なのは、整形されていなかった file を rustfmt した分。
- 未見の入力: 前の監査の 20 本と、新しい 25 本（相関 PHI、比較で初期化した局所、使わない初期化、loop の中、`null == x`、`&&` の中、null を入れた局所、nullable な formal）を、main・前の回・この回で比べた。動作と拒否の文言は 45 本とも main と同じ。MIR の差は命令の名前（`icmp` → `null_compare`）と、初期化の比較を宣言の所で 1 回だけ計算するようになった 2 本だけ（main は使う所で計算し直していた。Copy が 1〜2 個増える）。
- 全 lib の失敗 227 件は main と同じ名前の組。固定 suite 8/8。
- 残した事:
  - `Original` の腕: issuer の許可が無い 42 本（fresh owned Box、Box の field、null を入れた局所、型の無い formal、Dynamic の結果、nullable Text field、null と 0/false の比較）は、構文の null literal から Null の計画を選ぶ。消すには、既存の受理の持ち主がこれらの許可を出す必要がある。意味は仕様で決まっている（`types.md` の `x == null`、`dynamic-operators.md` の「Null は true、Integer・Bool・object は false」）。Opus の案では basic-expr の残りの回に入れる。
  - 低い所の DCE の入口（optimizer の core、`semantic_simplification`、`string_corridor_sink`）は、最適化の前に null の生存を検証しない。canonical の道は最適化の前に検証している。`dce/local_fields.rs` の注釈「the common DCE entry validates its lifetime」はこれと合わないので直す。
  - `source_loop_execution.rs:200,218,334` は空白の無い長い 1 行で、`ComparisonExecutionKindV1` の長い path と Checked の判定を繰り返している。次の回の始めに直す。
  - 速さ（main にも前からある）: `if x > i { if me.leaf.v > 0 { ... } }` を k 個並べると、k が 1 増えるごとに約 3.7 倍遅くなる（k=12 で 29 秒）。中の条件が null 比較でも同じ。field の読みの側の問題で、この branch とは関係ない。速さの調査の候補。
