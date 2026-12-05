#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 exec cargo test -p hakorune-mir-ir -p hakorune-mir-defs
