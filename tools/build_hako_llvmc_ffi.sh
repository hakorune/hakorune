#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT/target/release"
if [[ "${1:-}" == --out-dir ]]; then
  if [[ "$#" != 2 || -z "$2" ]]; then
    echo "usage: $0 [--out-dir DIR]" >&2
    exit 2
  fi
  OUT_DIR="$2"
  # In this mode stdout is the artifact path for the caller.
  exec 3>&1 1>&2
fi
SRC_DIR="$ROOT/lang/c-abi/shims"
LOCK_DIR="$ROOT/target/perf_state/locks"
LOCK_FILE="$LOCK_DIR/hako_llvmc_ffi.build.lock"

mkdir -p "$OUT_DIR"
mkdir -p "$LOCK_DIR"

if command -v flock >/dev/null 2>&1; then
  exec 9>"$LOCK_FILE"
  flock 9
fi

cc_cmd=${CC:-cc}
uname_s="$(uname -s)"
out_name="libhako_llvmc_ffi.so"
link_mode="-shared"
extra_linker_flag=""
pic_flags=(-fPIC)
if [[ "$uname_s" == "Darwin" ]]; then
  out_name="libhako_llvmc_ffi.dylib"
  link_mode="-dynamiclib"
  extra_linker_flag="-Wl,-install_name,@rpath/libhako_llvmc_ffi.dylib"
elif [[ "$uname_s" == MINGW* || "$uname_s" == MSYS* || "$uname_s" == CYGWIN* || "$uname_s" == Windows_NT ]]; then
  out_name="hako_llvmc_ffi.dll"
  # Native MSVC-targeting clang rejects the POSIX-only -fPIC flag.
  pic_flags=()
fi
out_path="$OUT_DIR/$out_name"
tmp_dir="$(mktemp -d "$OUT_DIR/.hako-llvmc-ffi.XXXXXX")"
trap 'rm -rf "$tmp_dir"' EXIT

echo "[build] cc=$cc_cmd"
echo "[build] target=$uname_s"
echo "[build] compiling $out_name ..."

YYJSON_DIR="$ROOT/plugins/nyash-json-plugin/c/yyjson"

"$cc_cmd" "${pic_flags[@]}" "$link_mode" \
  -Wformat -Werror=format -Werror=format-extra-args \
  -I"$YYJSON_DIR" \
  ${extra_linker_flag:+$extra_linker_flag} \
  -o "$tmp_dir/$out_name" \
  "$SRC_DIR/hako_llvmc_ffi.c" \
  "$SRC_DIR/hako_aot.c" \
  "$SRC_DIR/hako_json_v1.c" \
  "$YYJSON_DIR/yyjson.c"

mv -f -- "$tmp_dir/$out_name" "$out_path"
echo "[build] done: $out_path"
if [[ "${1:-}" == --out-dir ]]; then
  printf '%s\n' "$out_path" >&3
fi
