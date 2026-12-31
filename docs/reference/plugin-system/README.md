# プラグインの入口

プラグインは、`.hako` から普通の箱として使える、外の library。まず [kernel とプラグインの分け方](../runtime/kernel-and-plugins.md)を読む。

| 知りたい事 | 読む物 |
|---|---|
| C の形(目標と、今動いている形) | [box-method-abi.md](../plugin-abi/box-method-abi.md)(正本) |
| 寿命、作り手が守る事 | [ADR-007](../../development/adr/adr-007-plugin-calls-follow-the-ordinary-lifecycle.md) |
| どのプラグインを読むかの選び方 | [plugin-loadsets.md](../runtime/plugin-loadsets.md) |
| 診断の道具 | [plugin-tester.md](plugin-tester.md) |
| 通信のプラグイン | [net-plugin.md](net-plugin.md) |

**今は、新しいプラグインを増やす時期ではない。** C の形が、これから変わる。下は、今ある物を動かして直すための説明。

## 今の動く例

小さい順に、[`plugins/nyash-counter-plugin/`](../../../plugins/nyash-counter-plugin/)(数えるだけ)、[`plugins/nyash-filebox-plugin/`](../../../plugins/nyash-filebox-plugin/)。`.hako` の側は [`apps/tests/phase29cc_plg03_counterbox_pilot_min.hako`](../../../apps/tests/phase29cc_plg03_counterbox_pilot_min.hako)。閉じた EXE から呼べるのは、引数なしで結果が `i64` の method だけ。

## 設定

プラグインごとに `nyash_box.toml` を置く。型・method・番号を書く([ひな形](nyash_box.toml.template))。

```toml
[provides]
boxes = ["CounterBox"]

[CounterBox]
type_id = 7

[CounterBox.methods.inc]
id = 1
args = []
returns = { type = "i64" }
```

使う側の `hako.toml`(前の名前の `nyash.toml` も読む)に、library を書く。

```toml
[libraries."libnyash_counter_plugin.so"]
boxes = ["CounterBox"]
path = "plugins/nyash-counter-plugin/target/release/libnyash_counter_plugin.so"

[libraries."libnyash_counter_plugin.so".CounterBox]
type_id = 7
abi_version = 1

[libraries."libnyash_counter_plugin.so".CounterBox.methods]
birth = { method_id = 0 }
inc = { method_id = 1 }
get = { method_id = 2 }
fini = { method_id = 4294967295 }
```

2 つの file とプラグインの code で、番号と型が合っていないと動かない。

`singleton = true` と `returns_result = true` は設定として読まれるが、新しいプラグインでは使わない。寿命は普通の箱の決まりに、失敗は [ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md) の形に寄せる。

## コンパイラの側の code

- 宣言を読む: `crates/hakorune_runtime/src/box_callable/providers/plugin_declarations.rs`
- 読み込みと呼び出し: `crates/hakorune_runtime/src/runtime/plugin_loader_v2/`
- 閉じた EXE の入口: `crates/nyash_kernel/src/plugin/checked.rs`
