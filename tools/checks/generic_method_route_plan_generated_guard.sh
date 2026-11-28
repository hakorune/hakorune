#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
generated=src/mir/generic_method_route_plan/generated
generators=tools/rust_lifecycle
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
status=0

check_artifact() {
    local name=$1
    shift
    local source="$generated/$name.rs"
    local expected="$scratch/expected.rs"
    local actual="$scratch/actual.rs"

    python3 "$@" > "$expected"
    cp -- "$source" "$actual"
    if cmp -s "$actual" "$expected"; then
        printf '[generated-route-plan] identical %s\n' "$source"
        return
    fi
    rustfmt --edition 2021 "$actual" "$expected"
    if diff -u --label "$source" --label "regenerated $source" "$actual" "$expected"; then
        printf '[generated-route-plan] formatting only %s\n' "$source"
    else
        status=1
    fi
}

for name in \
    collection_len_scalar_i64_hako_policy \
    collection_scalar_i64_caller_orientation_contract \
    mapload_scalar_i64_caller_orientation_contract \
    mapload_scalar_i64_hako_policy \
    string_scalar_i64_caller_orientation_contract \
    string_search_scalar_i64_hako_policy \
    write_push_arrayappendany_caller_orientation_contract \
    write_push_hako_policy
do
    check_artifact "$name" "$generators/generate_$name.py"
done

mapstore="$generators/generate_write_set_mapstore_route_policy.py"
while read -r artifact name; do
    check_artifact "$name" "$mapstore" --artifact "$artifact"
done <<'ARTIFACTS'
rust write_set_mapstore_route_policy
i64_policy write_set_mapstore_i64_hako_policy
any_policy write_set_mapstore_any_hako_policy
i64_caller write_set_mapstore_i64_caller_orientation_contract
any_caller write_set_mapstore_any_caller_orientation_contract
ARTIFACTS

exit "$status"
