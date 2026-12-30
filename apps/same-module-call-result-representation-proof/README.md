# same-module-call-result-representation-proof

S0 checks that same-module static Call results can serve as integer loop
carriers. The fixtures cover forward declaration order, an explicit local
copy, reverse declaration order, a typed forward declaration, and a numeric
control. Each generated executable returns 6.

Build the native LLVM runtime in `target/quick` as described in the root
README, or pass `--runtime DIR` to use an existing runtime.
`--bin PATH` checks an existing LLVM harness CLI.

Run the direct checker through:

```bash
bash apps/same-module-call-result-representation-proof/test.sh
```

