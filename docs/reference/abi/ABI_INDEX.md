# ABI の案内

外との境目は 2 つだけ。3 つ目を増やさない。

| 境目 | 正本 | header |
|---|---|---|
| kernel と、作った EXE・host の間(Core C ABI) | [nyrt_c_abi_v0.md](nyrt_c_abi_v0.md)、[nyrt_host_surface_v0.md](nyrt_host_surface_v0.md) | `include/nyrt.h`、`include/nyrt_host_api.h` ほか |
| Hakorune とプラグインの間(**プラグイン ABI**) | [プラグイン ABI](../plugin-abi/plugin-abi.md)(A が目標、B が今動いている旧 TypeBox 形式) | `include/nyash_abi.h`(B の間だけ) |

どの境目が何を持つかの表は [ABI_BOUNDARY_MATRIX.md](ABI_BOUNDARY_MATRIX.md)。

## 決まり

1. 起動・終了・host の呼び出しを変える時は、Core C ABI の文書を先に直す。
2. プラグインの method の呼び方を変える時は、`plugin-abi.md` を先に直す。
3. 移す間の橋渡しが要る時は、上の 2 つから作る薄い物だけにする。

メモリの割り当てを差し替える実験の関数表([provider-abi-v1-ssot.md](../../development/current/main/design/provider-abi-v1-ssot.md))は、箱の method とは別の物。
