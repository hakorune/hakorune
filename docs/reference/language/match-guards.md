# Match Guards — Syntax and Lowering (MVP + Design Notes)

Status: design notes. The guard chain, ranges and character classes on this page are not in EBNF.md, and the parser does not accept them. For guards that work today, see `guard` and `match` in [EBNF.md](EBNF.md).

Scope
- Guarded branches as a readable form of first-match selection.
- Canonical lowering target: if/else chain + PHI merges.

Syntax (MVP)
- Guard chain (first-match wins):
  ```nyash
  guard <cond> -> { /* then */ }
  guard <cond> -> { /* then */ }
  else         -> { /* else */ }
  ```
- Conditions may combine comparisons, `is/as` type checks, and literals with `&&` / `||`.

Lowering
- Always lowers to a linear if/else chain with early exit on first true guard.
- Merge points use normal PHI formation invariants (see `reference/mir/phi_invariants.md`).

Design additions (frozen; docs only)
- Range Pattern (sugar):
  - `guard x in '0'..'9' -> { ... }`
  - Lowers to: `('0' <= x && x <= '9')`.
  - Multiple ranges: `in A..B || C..D` → OR of each bound check.
- CharClass (predefined sets):
  - `Digit ≡ '0'..'9'`, `AZ ≡ 'A'..'Z'`, `az ≡ 'a'..'z'`, `Alnum ≡ Digit || AZ || az`, `Space ≡ ' '\t\r\n` (MVP set; expandable later).
  - `guard ch in Digit -> { ... }` expands to range checks.

Errors & Rules (MVP)
- In a `match`, a guarded `_ if cond` arm is part of the language and covers only what it matches ([EBNF.md](EBNF.md), decision 2026-11-17). The parser still refuses it.
- Type guard succeeds inside the then-branch; bindings (e.g., `StringBox(s)`) are introduced at branch head.
- Short-circuit semantics follow standard branch evaluation (right side is evaluated only if needed).

Notes
- Range and charclass are documentation-only sugar. The standalone `a..b` expression has been retired.
