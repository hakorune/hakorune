#!/usr/bin/env bash
set -euo pipefail

# Lints docs for deprecated surface keyword 'finally'.
# Allows occurrences under docs/archive and docs/private only (historical/papers),
# plus the listed sections below that name `finally` as a rejected surface or as
# terminology only. Each allowed section is keyed by file and nearest heading and
# caps its hit count, so a new mention in the same section still fails.

ROOT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT_DIR"

# file <TAB> nearest markdown heading <TAB> max hits
ALLOWED_SECTIONS=$(cat <<'EOF'
docs/reference/language/quick-reference.md	# Hakorune Quick Reference	1
docs/reference/language/scope-exit-semantics.md	## 1) Core Surfaces	1
docs/reference/language/failure-outcome-relations.md	## Profiles and Activation	1
docs/reference/language/EBNF.md	# Hakorune Grammar Reference	1
docs/reference/language/EBNF.md	## Historical Parser-Gate Evidence (not grammar authority)	1
docs/guides/comparison/hakorune-vs-others.md	# Hakorune vs Other Languages — Feature Comparison	1
docs/guides/loopform.md	# LoopForm ガイド — ループ正規化（ユーザーマクロ）	1
EOF
)

hits=$(rg -n "\bfinally\b" docs \
  --glob '!docs/archive/**' --glob '!docs/private/**' \
  --glob '!docs/reference/ir/**' \
  --glob '!docs/reference/architecture/parser_mvp_stage3.md' \
  --glob '!docs/reference/language/LANGUAGE_REFERENCE_2025.md' \
  --glob '!docs/development/**' --glob '!docs/phases/**' --glob '!docs/papers/**' | sort -t: -k1,1 -k2,2n || true)

violations=$(
  printf '%s\n' "$hits" | awk -v allowed="$ALLOWED_SECTIONS" '
    BEGIN {
      FS = ":"
      n = split(allowed, rows, "\n")
      for (i = 1; i <= n; i++) {
        split(rows[i], f, "\t")
        cap[f[1] "\t" f[2]] = f[3]
      }
    }
    NF < 3 { next }
    {
      file = $1; line = $2 + 0; heading = ""; k = 0
      while ((getline text < file) > 0) {
        k++
        if (k > line) break
        if (text ~ /^#/) heading = text
      }
      close(file)
      key = file "\t" heading
      used[key]++
      if (!(key in cap) || used[key] > cap[key]) print
    }'
)

if [[ -n "$violations" ]]; then
  count=$(printf '%s\n' "$violations" | wc -l | tr -d ' ')
  echo "❌ docs lint: found deprecated 'finally' mentions outside archive/private ($count hits)" >&2
  printf '%s\n' "$violations"
  exit 1
fi

echo "✅ docs lint: no forbidden 'finally' mentions found." >&2
exit 0
