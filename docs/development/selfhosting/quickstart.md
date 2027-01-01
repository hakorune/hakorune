Status: Active
Date: 2027-01-01

# セルフホストの、今の状態と見る所

**`.hako` で書いたコンパイラは、まだ EXE になっていない。** 始める条件と順は
[作業カードの「種の前」](../current/main/investigations/mirbuilder-blueprint-work-2026-11-17.md#種の前)だけを見る。
Rust の VM と PyVM を使う昔の手順は撤去した。

## 入口の `.hako`

| file | 役割 |
|---|---|
| `lang/src/compiler/entry/compiler_stageb.hako` | source から Program(JSON v0) を作る |
| `lang/src/runner/launcher.hako` | コマンド(`build`・`emit` など)を選ぶ、CLI の入口 |

`compiler_stageb.hako` に渡す `--syntax-3` は、syntax-3 surface enable の指定(古い別名もある)。

ほかの入口は [`lang/src/runner/README.md`](../../../lang/src/runner/README.md)。

## 今どこで止まるかを見る

公開 MIR を書かせると、最初に止まる所が名前つきで出る。

```bash
target/quick/hakorune --backend mir --emit-mir-json out.json lang/src/runner/launcher.hako
```

普通の program を EXE にする手順は [getting-started.md](../../guides/getting-started.md)。
