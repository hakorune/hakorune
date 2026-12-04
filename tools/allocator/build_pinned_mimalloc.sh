#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
source_dir="$root/.external/upstream/mimalloc"
build_dir="$root/.external/build/mimalloc"
pin=fef6b0dd70f9d7fa0750b0d0b9fbb471203b94cd

if [[ ! -e "$source_dir/.git" ]]; then
  echo "[pinned-mimalloc] prerequisite missing: local checkout at $source_dir" >&2
  exit 2
fi
actual="$(git -C "$source_dir" rev-parse HEAD)"
if [[ "$actual" != "$pin" ]]; then
  echo "[pinned-mimalloc] prerequisite failed: expected $pin, found $actual" >&2
  exit 2
fi
if [[ -n "$(git -C "$source_dir" status --porcelain --untracked-files=all)" ]]; then
  echo "[pinned-mimalloc] prerequisite failed: checkout has local changes: $source_dir" >&2
  exit 2
fi

cmake -S "$source_dir" -B "$build_dir" -DCMAKE_BUILD_TYPE=Release \
  -DMI_BUILD_SHARED=ON -DMI_BUILD_STATIC=OFF -DMI_BUILD_OBJECT=OFF -DMI_BUILD_TESTS=OFF >&2
cmake --build "$build_dir" --config Release --parallel 1 >&2

library="$build_dir/libmimalloc.so.2"
if [[ ! -f "$library" ]]; then
  echo "[pinned-mimalloc] prerequisite missing: $library" >&2
  exit 2
fi
printf 'source_revision=%s\n' "$actual" >&2
sha256sum "$library" >&2
printf '%s\n' "$library"
