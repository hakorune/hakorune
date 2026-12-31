# Examples

Small programs to read and run. Each one is registered in
[the corpus manifest](../apps/tests/corpus/manifest.json) with its expected
output, so the corpus sweep builds and runs it.

Build and run one, from the repository root (see [README](../README.md) for the
build):

```bash
target/quick/hakorune --backend mir --emit-exe hello examples/hello_world.hako
./hello
```

An EXE prints `Result: <value>` after the program's own output.

| File | What it shows |
|---|---|
| [hello_world.hako](hello_world.hako) | printing a line |
| [calc.hako](calc.hako) | integers and local variables |
| [branch.hako](branch.hako) | `if` / `else` |
| [loop.hako](loop.hako) | a loop with a condition |
| [fizzbuzz.hako](fizzbuzz.hako) | `else if` and `%` |
| [string.hako](string.hako) | string length, part, search, joining |
| [array.hako](array.hako) | array literal, `push`, `get` |
| [map.hako](map.hako) | map literal, `set`, `get` |
| [box_fields.hako](box_fields.hako) | a box with a field, `birth` and methods |
| [static_call.hako](static_call.hako) | functions in a static box |
| [word_count.hako](word_count.hako) | a small text program |

Kept for tools: `jit_arith.hako` (read by a Rust test), `llvm11_core_smoke.hako`
(`tools/smokes/curated_llvm.sh`), `plugins/autoload_sample/` (plugin loading).

`match`, `record` and a loop over an array have no sample yet: the EXE route
refuses them today.
