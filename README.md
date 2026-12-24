# 🐱 Hakorune

**Small surface, strong boundaries.**

Hakorune is an experimental programming language and compiler, built as a serious hobby project. It aims to become self-hosting: a compiler written in Hakorune that compiles itself.

The source language stays small. Ownership, sharing, waiting, failure and low-level access must each cross an explicit boundary instead of happening silently.

*[🇯🇵 日本語版 / Japanese](README.ja.md)*

> Naming: the binary is `hakorune`. Scripts and docs name it by its built path (for example `target/quick/hakorune`) or `$HAKO_BIN`; the legacy `nyash` binary and `$NYASH_BIN` remain compatibility aliases. Configuration prefers `hako.toml`; `nyash.toml` is still read for compatibility.

> **Status: pre-release.** The compiler builds native executables, but only for a small part of the language so far.
> The language reference also describes planned features. Read [Status](#status) before trying a program.

---

## Status

*As of December 2026.*

- **One compiler route:** source → resolve → MIR → verify → LLVM → a closed native executable linked with the Hakorune runtime.
  - This compiler is written in Rust and serves as the bootstrap compiler.
  - The old Rust VM, PyVM, interpreter, Cranelift and JIT routes are retired.
- **Public MIR JSON:** `--emit-mir-json` writes the compiler's MIR as a versioned JSON document, and `--mir-json-file` builds an executable from a saved one.
  - This format is the planned *seed* for self-hosting.
- **What compiles today:**
  - integers, strings and their basic methods;
  - `if`, `loop` and printing;
  - local arrays;
  - top-level script files without a `Main` box (accepted for now, to be refused later; see [Run](#run)).
- **What does not compile yet:** many constructs in the reference are still refused, including user boxes with fields, records, recursive methods and concurrency.
  - The compiler refuses them with a named diagnostic. It never guesses.
  - Each refusal is tracked in the development records.
- **Next steps:**
  1. Move the remaining programs to the new lifecycle route and retire the old static route.
  2. Fix the seed format.
  3. Bring up the compiler written in Hakorune, and check that it rebuilds itself to the same result.
- **WebAssembly** is an unmaintained experiment.

---

## Build

Requirements:
- Linux x86-64
- Rust (the version is pinned in `rust-toolchain.toml`)
- `clang` and `lld`
- LLVM 18 (`llc`)

Build the compiler, its native tools and the runtime into one directory (`target/quick`):

```bash
git clone https://github.com/hakorune/hakorune.git
cd hakorune

cargo build --profile quick --bin hakorune
cargo build --profile quick -p nyash-llvm-compiler      # ny-llvmc
cargo build --profile quick -p nyash_kernel             # runtime
cargo build --profile quick -p nyash_lifecycle_kernel   # runtime
bash tools/build_hako_llvmc_ffi.sh --out-dir target/quick
```

The compiler looks for the runtime, `ny-llvmc` and the FFI library **next to the running `hakorune`**. It does not search `PATH`, the working directory or the project root.
- To use a runtime in another directory, pass `--emit-exe-nyrt DIR`.
- To use other tools, set `NYASH_NY_LLVM_COMPILER` and `HAKO_AOT_FFI_LIB`.

## Run

```hako
// hello.hako
static box Main {
    main() {
        print("Hello, Hakorune!")
        return 0
    }
}
```

```bash
target/quick/hakorune --backend mir --emit-exe hello hello.hako
./hello
# Hello, Hakorune!
# Result: 0
```

Without a `hako.toml`, the compiler warns on stderr that plugins are disabled. This is expected for programs that use no plugins.

A loop and string methods:

```hako
static box Main {
    main() {
        local total = 0
        local i = 1
        loop(i <= 10) {
            total = total + i
            i = i + 1
        }
        print("sum = " + total)          // sum = 55

        local s = "Hakorune"
        print(s.length())                // 8
        print(s.substring(0, 4))         // Hako
        return 0
    }
}
```

A file holds declarations only, so a program's statements go inside `Main`. This [file rule](docs/reference/language/repl.md#file-mode-a-file-holds-declarations-only) is decided, but the compiler does not apply it yet: it still accepts statements at the top level of a file.

Through the public MIR JSON:

```bash
target/quick/hakorune --emit-mir-json hello.json hello.hako
target/quick/hakorune --mir-json-file hello.json --emit-exe hello
```

---

## Language design

Hakorune treats every crossing as a named boundary. This table is the design; [Status](#status) says what compiles today.

| Construct | Boundary |
|---|---|
| `record` | an identity-free value |
| `box` | identity, behaviour and lifecycle |
| `sync box` | serialized shared state |
| `co`, `nowait`, `await`, `Channel<T>` | tasks and ownership transfer (experimental) |
| `Result<T,E>`, postfix `catch` / `cleanup` | failure |
| `brand`, capability routes | meaning and low-level authority |

Older documents used the phrase "Everything is Box". The current design is broader: a box is one important boundary, not the only one.

## Documentation

- Language reference: [`docs/reference/language/README.md`](docs/reference/language/README.md)
  - Its [feature status index](docs/reference/language/status-index.md) separates "the parser accepts it" from "it compiles and runs".
- Current development state: [`docs/development/current/main/CURRENT_STATE.toml`](docs/development/current/main/CURRENT_STATE.toml)
- Compiler design (MirBuilder blueprint): [`docs/development/current/main/design/mirbuilder-blueprint.md`](docs/development/current/main/design/mirbuilder-blueprint.md)
- Development rules: [`docs/development/RULES.md`](docs/development/RULES.md)
- Check script index: [`docs/tools/check-scripts-index.md`](docs/tools/check-scripts-index.md)

---

## History

| Date | Milestone |
|---|---|
| Aug 2025 | The project starts as **Nyash**; the first native executable comes 20 days later. |
| Sep 2025 | Plugin ABI work; the "Everything is Box" era. |
| Feb 2026 | First public release as **Hakorune** (the `nyash` binary remains as an alias). |
| 2026 | Rebuilt around one compiler route to closed native executables; the VM and interpreter routes are retired. |

The full story is in the git history and [`CHANGELOG.md`](CHANGELOG.md).

## Contributing

Issues and pull requests are welcome. Please read [`docs/development/RULES.md`](docs/development/RULES.md) first.

## License

[MIT](LICENSE) © charmpic

Developed with AI collaborators (Claude, ChatGPT, Codex).
