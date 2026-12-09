#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
TAG="dynamic-v2-vm-nonconsumer-fence"
source "$ROOT_DIR/tools/checks/lib/guard_common.sh"

guard_require_command "$TAG" rg
guard_require_files "$TAG" \
  "$ROOT_DIR/src/mir/a_prime_i64_physical_receipt.rs" \
  "$ROOT_DIR/docs/development/current/main/investigations/dynamic-fault-exit-transaction-d0-design-task-2026-08-10.md"

# The physical receipt is an LLVM-only transport projection.  A VM variant
# would reopen the retired reference lane as a second capability authority.
if ! rg -n -F -q "Llvm" \
  "$ROOT_DIR/src/mir/a_prime_i64_physical_receipt.rs"; then
  guard_fail "$TAG" "A-prime physical receipt no longer declares its LLVM-only backend"
fi
if rg -n -e \
  "APrimeI64BackendFamilyV1::(Vm|Interpreter)|^[[:space:]]*(Vm|Interpreter)[[:space:]]*[,}]" \
  "$ROOT_DIR/src/mir/a_prime_i64_physical_receipt.rs"; then
  guard_fail "$TAG" "A-prime physical receipt declares a forbidden VM backend variant"
fi

echo "[$TAG] ok"
