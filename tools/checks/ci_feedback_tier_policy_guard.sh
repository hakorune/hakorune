#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MIN_GATE="$ROOT_DIR/.github/workflows/min-gate.yml"
PORTABILITY="$ROOT_DIR/.github/workflows/portability-ci.yml"
README="$ROOT_DIR/.github/workflows/README.md"
TAG="ci-feedback-tier-policy-guard"

fail() {
  echo "[$TAG] ERROR: $*" >&2
  exit 1
}

require_text() {
  local file="$1"
  local text="$2"
  grep -F -q -- "$text" "$file" || fail "missing contract in ${file#$ROOT_DIR/}: $text"
}

trigger='types: [opened, synchronize, reopened, ready_for_review, converted_to_draft]'
full_gate_condition="if: \${{ github.event_name == 'pull_request' && github.event.pull_request.draft == false }}"
portability_full_condition="if: \${{ (github.event_name == 'workflow_dispatch' && inputs.scope == 'full') || (github.event_name == 'pull_request' && github.event.pull_request.draft == false) }}"
portability_windows_condition="if: \${{ (github.event_name == 'workflow_dispatch' && (inputs.scope == 'windows' || inputs.scope == 'full')) || (github.event_name == 'pull_request' && github.event.pull_request.draft == false && needs.changes.outputs.windows == 'true') }}"

require_text "$MIN_GATE" "$trigger"
require_text "$MIN_GATE" 'CI feedback tier policy guard'
require_text "$MIN_GATE" "$full_gate_condition"
require_text "$PORTABILITY" "$trigger"
require_text "$README" 'Draft pull requests run the fast `rust-check` steps on every update.'

check_portability_job() {
  local job="$1"
  local condition="$2"
  local count
  count="$(awk -v job="$job" -v condition="$condition" '
    /^  [[:alnum:]_-]+:$/ { in_job = ($0 == "  " job ":") }
    in_job && $0 == "    " condition { count++ }
    END { print count + 0 }
  ' "$PORTABILITY")"
  [[ "$count" -eq 1 ]] || fail "expected one draft gate for portability job $job, found $count"
}

# The focused macOS job is manual. The four jobs below also run on non-draft PRs.
check_portability_job macos-build "$portability_full_condition"
check_portability_job windows-check "$portability_windows_condition"
check_portability_job windows-harness-check "$portability_windows_condition"
check_portability_job plugin-recovery-check "$portability_full_condition"

echo "[$TAG] ok"
