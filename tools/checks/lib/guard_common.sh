#!/usr/bin/env bash
# guard_common.sh - shared assertions for check guards

guard_fail() {
    local tag="$1"
    local msg="$2"
    echo "[${tag}] ERROR: ${msg}" >&2
    exit 1
}

guard_require_command() {
    local tag="$1"
    local cmd="$2"
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "[${tag}] ERROR: ${cmd} is required" >&2
        exit 2
    fi
}

guard_require_mimalloc_library() {
    local tag="$1"
    shift
    if [[ "$#" != 2 || "$1" != --c-library ]]; then
        guard_fail "$tag" "prerequisite missing: pass --c-library PATH (tools/allocator/build_pinned_mimalloc.sh)"
    fi
    if [[ ! -f "$2" ]]; then
        guard_fail "$tag" "prerequisite missing: libmimalloc.so.2 at $2"
    fi
    printf '%s\n' "$(realpath -s -- "$2")"
}

guard_find_mimalloc_library() {
    local tag="$1"
    guard_require_command "$tag" ldconfig

    local path
    path="$(ldconfig -p 2>/dev/null | awk '/libmimalloc\.so\.2[[:space:]]/ { print $NF; exit }')"
    if [[ -z "$path" ]]; then
        guard_fail "$tag" "libmimalloc.so.2 not found; pass an explicit library path"
    fi
    if [[ ! -f "$path" ]]; then
        guard_fail "$tag" "libmimalloc.so.2 path does not exist: $path"
    fi
    printf '%s\n' "$path"
}

guard_require_files() {
    local tag="$1"
    shift
    local path
    for path in "$@"; do
        if [[ ! -f "$path" ]]; then
            guard_fail "$tag" "required file missing: $path"
        fi
    done
}

guard_require_exec_files() {
    local tag="$1"
    shift
    local path
    for path in "$@"; do
        if [[ ! -x "$path" ]]; then
            guard_fail "$tag" "file missing or not executable: $path"
        fi
    done
}

guard_expect_in_file() {
    local tag="$1"
    local pattern="$2"
    local file="$3"
    local msg="$4"
    if ! rg -q -- "$pattern" "$file"; then
        guard_fail "$tag" "$msg"
    fi
}

guard_expect_fixed_in_file() {
    local tag="$1"
    local pattern="$2"
    local file="$3"
    local msg="$4"
    if ! rg -F -q -- "$pattern" "$file"; then
        guard_fail "$tag" "$msg"
    fi
}

guard_require_design_stop_pause_contract() {
    local tag="$1"
    local root_dir="$2"
    local work_mode="$3"
    local contract_file="$4"

    local expected_mode=""
    local entry
    local target
    local pattern
    while IFS= read -r entry; do
        [[ -z "$entry" ]] && continue
        [[ "$entry" = \#* ]] && continue
        if [[ "$entry" == work_mode=* ]]; then
            expected_mode="${entry#work_mode=}"
            if [[ -z "$expected_mode" ]]; then
                guard_fail "$tag" "design-stop contract missing work mode"
            fi
            break
        fi
    done < "$contract_file"

    if [[ -z "$expected_mode" ]]; then
        guard_fail "$tag" "design-stop contract missing work mode"
    fi

    if [[ "$work_mode" != "$expected_mode" ]]; then
        return 0
    fi

    while IFS= read -r entry; do
        [[ -z "$entry" ]] && continue
        [[ "$entry" = \#* ]] && continue
        if [[ "$entry" == work_mode=* ]]; then
            continue
        fi
        IFS='|' read -r target pattern <<<"$entry"
        if [[ -z "$target" || -z "$pattern" ]]; then
            guard_fail "$tag" "invalid design-stop contract entry: $entry"
        fi
        if [[ "$target" = /* ]]; then
            guard_fail "$tag" "design-stop pause target must be repo-relative: $target"
        fi
        if [[ ! -f "$root_dir/$target" ]]; then
            guard_fail "$tag" "design-stop pause target points to missing file: $target"
        fi
        if ! rg -Fq "$pattern" "$root_dir/$target"; then
            guard_fail "$tag" "$(realpath --relative-to="$root_dir" "$root_dir/$target") missing CURRENT_STATE token: $pattern"
        fi
    done < "$contract_file"

}

guard_require_docs_slim_no_move_stop_line() {
    local tag="$1"
    local card="$2"

    guard_expect_in_file "$tag" "Do not move numbered cards in this row" "$card" "card must keep no-move stop-line"
}

guard_require_docs_slim_card_metadata() {
    local tag="$1"
    local card="$2"
    local archive_policy="$3"
    local check_index="$4"
    local self_script="$5"
    local doc_tag="$6"
    local phase_phrase="$7"

    guard_expect_in_file "$tag" "$doc_tag" "$card" "$doc_tag card must exist"
    guard_require_docs_slim_no_move_stop_line "$tag" "$card"
    guard_expect_in_file "$tag" "$phase_phrase" "$archive_policy" "archive policy must record $doc_tag"
    guard_expect_in_file "$tag" "$self_script" "$check_index" "check index must list $doc_tag guard"
}

guard_require_no_phase_card_resolver_leak() {
    local tag="$1"
    local dev_gate="$2"
    local allocator_gate="$3"

    local leak
    leak="$(mktemp "/tmp/${tag}.phase-card-leak.XXXXXX")"
    if rg -n 'phase_card_paths|guard_require_phase293x_card' "$dev_gate" "$allocator_gate" >"$leak" 2>&1; then
        echo "[${tag}] ERROR: phase-card resolver helper must not be wired into dev_gate or allocator-wide directly" >&2
        cat "$leak" >&2
        rm -f "$leak"
        exit 1
    fi
    rm -f "$leak"
}

guard_timeout_run() {
    local tag="$1"
    local seconds="$2"
    local out="$3"
    local err="$4"
    shift 4

    guard_require_command "$tag" timeout

    local rc
    if timeout --kill-after=2s "$seconds" "$@" >"$out" 2>"$err"; then
        return 0
    else
        rc=$?
    fi

    if [[ "$rc" == "124" || "$rc" == "137" ]]; then
        echo "[${tag}] ERROR: command timed out after ${seconds}: $*" >&2
    fi
    return "$rc"
}
