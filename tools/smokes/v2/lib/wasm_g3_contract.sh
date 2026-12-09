#!/bin/bash
# wasm_g3_contract.sh
# Shared runner for WSM-G3 canvas contract smokes.
# This helper belongs to the `wasm` experimental lane and is not a product-mainline gate.

run_wasm_g3_contract_smoke() {
  local smoke_name="$1"
  local runtime_test="$2"
  local pass_msg="$3"
  local output

  if ! output=$(cd "$NYASH_ROOT" && cargo test --features wasm-backend --lib \
      "backend::wasm::runtime::tests::$runtime_test" -- --exact --nocapture 2>&1); then
    test_fail "${smoke_name}: runtime JS import test failed"
    printf '%s\n' "$output" | sed -n '1,200p'
    return 1
  fi
  if ! printf '%s\n' "$output" | grep -q '^test result: ok\. 1 passed;'; then
    test_fail "${smoke_name}: expected one runtime JS import test"
    printf '%s\n' "$output" | sed -n '1,200p'
    return 1
  fi

  test_pass "$pass_msg"
}
