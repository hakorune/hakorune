#!/usr/bin/env bash
# usage: c_abi_python_tests.sh <runtime-dir> [<captures-dir>]
# Runs every lang/c-abi/tests/*_test.py with its own arguments and records the
# test's own exit status. This file is the one place those arguments live.
#   runtime-dir   libhako_llvmc_ffi.so, libnyash_kernel.a, libnyash_lifecycle_kernel.a
#   captures-dir  where a lib test run wrote its hako-issued-*.json (its TMPDIR)
# Exit 0 only when every failing or unrun test is on the known list below and
# every test file is registered.
set -u
[ $# -ge 1 ] || { sed -n '2,7p' "$0"; exit 2; }
N=$(cd "$1" && pwd) || exit 2
C=${2:-}
cd "$(dirname "$0")/../.." || exit 2
work=$(mktemp -d "${TMPDIR:-/tmp}/c-abi-tests.XXXXXX") || exit 2
trap 'rm -rf "$work"' EXIT
cap=$work/captures; mkdir -p "$cap" "$work/shims" "$work/native"
[ -n "$C" ] && cp "$C"/hako-issued-* "$cap/" 2>/dev/null
export PYTHONDONTWRITEBYTECODE=1 HAKO_AOT_FFI_LIB=$N/libhako_llvmc_ffi.so HAKO_TEST_FFI_DIR=$N \
  HAKO_TEST_LIFECYCLE_ARCHIVE=$N/libnyash_lifecycle_kernel.a
# A test that looks in the Cargo target finds this runtime, not the caller's.
mkdir -p "$work/target" && ln -s "$N" "$work/target/release"
export CARGO_TARGET_DIR=$work/target
ulimit -c 0
t=lang/c-abi/tests; y=plugins/nyash-json-plugin/c/yyjson
K=$N/libnyash_kernel.a; A=$N/libnyash_lifecycle_kernel.a

# Failing before this script existed; a new failure is anything outside this list.
known_fail=" static_v2_execution_test published_lifecycle_owned_object_layout_test
  published_lifecycle_v4_add_view_execution_test published_lifecycle_v4_set_view_execution_test
  published_lifecycle_v4_new_argument_execution_test "
# No lib test writes these captures today.
known_no_input=" published_lifecycle_v4_borrowed_ingress_test published_lifecycle_v4_counted_test
  published_lifecycle_v4_null_compare_scalar_test published_lifecycle_v4_static_borrowed_local_execution_test
  published_map_counted_residence_test "

ran=0 bad=0 seen=" "
listed() { case " $(echo $1) " in *" $2 "*) return 0;; esac; return 1; }
run() {
  local name=$1 rc=0 a; shift; seen="$seen$name "
  for a in "$@"; do
    case $a in "$cap"/*)
      if [ ! -f "$a" ]; then
        if listed "$known_no_input" "$name"; then echo "known-no-input  $name  ${a##*/}"
        else echo "NO-INPUT        $name  ${a##*/}"; bad=$((bad+1)); fi
        return
      fi;;
    esac
  done
  timeout 1200 python3 "$t/$name.py" "$@" > "$work/$name.log" 2>&1; rc=$?
  ran=$((ran+1))
  if [ $rc = 0 ]; then echo "ok              $name"
  elif listed "$known_fail" "$name"; then echo "known-fail      $name  exit=$rc"
  else echo "FAIL            $name  exit=$rc"; tail -5 "$work/$name.log"; bad=$((bad+1)); fi
}
driver() { cc -I$y "$t/$1.c" $y/yyjson.c lang/c-abi/shims/hako_aot.c lang/c-abi/shims/hako_json_v1.c -o "$work/$1" \
  > "$work/build-$1.log" 2>&1 || { echo "FAIL            build $1"; bad=$((bad+1)); }; }
for d in static_v2_execution_driver allocation_config_capture_driver named_query_driver pure_document_lifetime_driver; do driver $d; done
python3 $t/published_lifecycle_v4_test_support.py build-shims "$work/shims" > "$work/shims.log" 2>&1 \
  || { echo "FAIL            build-shims"; bad=$((bad+1)); }

run allocation_config_capture_test "$work/allocation_config_capture_driver"
run named_allocation_emission_test "$N/libhako_llvmc_ffi.so"
run named_query_test "$work/named_query_driver"
run physical_definition_emission_test "$N/libhako_llvmc_ffi.so"
run pure_document_lifetime_test "$work/pure_document_lifetime_driver"
run static_v2_session_test "$N/libhako_llvmc_ffi.so"
run static_v2_execution_test "$work/static_v2_execution_driver" "$K"
run static_v2_array_read_execution_test "$work/static_v2_execution_driver" "$K"
run published_lifecycle_owned_object_layout_test "$N/libhako_llvmc_ffi.so" "$cap"
for n in add_view get_view set_view borrowed_source checked_compare declared_borrow field_return_projection \
    new_argument null_compare nullable_actual param_field_acceptance param_field call_result; do
  HAKO_TEST_LLVMC_SHIM_DIR=$work/shims run published_lifecycle_v4_${n}_execution_test "$cap"
done
HAKO_TEST_LLVMC_SHIM_DIR=$work/shims run published_lifecycle_v4_stored_child_receiver_test "$cap"
HAKO_TEST_LLVMC_SHIM_DIR=$work/shims run published_lifecycle_v4_birth_formal_execution_test "$cap"
run published_lifecycle_v4_array_literal_test
run published_lifecycle_v4_array_print_test
run published_lifecycle_v4_carrier_borrow_test
run published_lifecycle_v4_local_array_write_test "$A"
run published_lifecycle_v4_owned_array_map_slot_test
run published_lifecycle_v4_materialization_test "$A"
run published_lifecycle_v4_borrowed_ingress_test "$cap/hako-issued-borrowed-ingress-local.json"
run published_lifecycle_v4_counted_test "$cap/hako-issued-counted.json"
HAKO_TEST_LLVMC_SHIM_DIR=$work/shims run published_lifecycle_v4_execution_test \
  "$cap/hako-issued-physical-v2.json" "$cap/hako-issued-physical-v2-bool-0.json" "$cap/hako-issued-physical-v2-bool-1.json"
run published_lifecycle_v4_null_compare_scalar_test "$cap/hako-issued-null-compare-scalar.json" "$A"
run published_lifecycle_v4_static_borrowed_local_execution_test "$cap/hako-issued-static-borrowed-local.json" "$A"
run published_lifecycle_v4_owned_slot_consumer_test \
  "$cap/hako-issued-owned-slot-consumer-false.json" "$cap/hako-issued-owned-slot-consumer-true.json"
run published_lifecycle_v4_owned_slot_consumer_execution_test \
  "$cap/hako-issued-owned-slot-consumer-false.json" "$cap/hako-issued-owned-slot-consumer-true.json"
run published_map_counted_residence_test "$cap/hako-issued-physical-v2-map-replace-key.json"
run published_map_physical_execution_test "$A" "$cap/hako-issued-physical-v2-map-call.json"
run published_native_array_physical_test "$work/native"

# The one C test of the physical parser; it links the runtime's FFI library.
n=published_lifecycle_physical_parser_preartifact_test; ran=$((ran+1))
if cc "$t/$n.c" -L"$N" -lhako_llvmc_ffi -Wl,-rpath,"$N" -o "$work/$n" > "$work/$n.log" 2>&1 \
  && "$work/$n" >> "$work/$n.log" 2>&1; then echo "ok              $n"
else echo "FAIL            $n"; tail -5 "$work/$n.log"; bad=$((bad+1)); fi

for f in $t/*_test.py; do
  n=$(basename "$f" .py)
  case $seen in *" $n "*) ;; *) echo "UNREGISTERED    $n"; bad=$((bad+1));; esac
done
echo "[c-abi-python-tests] ran=$ran unexpected=$bad"
[ $bad = 0 ]
