# Nyash selfhosting-dev quick targets

.PHONY: build build-release clean fmt lint dep-tree \
	smoke-quick smoke-quick-filter smoke-integration stage0-release stage1-selfhost

build:
	cargo build --features llvm

build-release:
	cargo build --release --features llvm

# Stage0: Rust bootstrap binary (hakorune)
stage0-release:
	cargo build --release

# Stage1: Hakorune selfhost binary (Ny Executor prototype)
# - Requires Stage0 binary (hakorune) and LLVM toolchain; ny_mir_builder.sh will build ny-llvmc/nyash_kernel as needed.
stage1-selfhost: stage0-release
	bash tools/selfhost/mainline/build_stage1.sh

clean:
	cargo clean

# --- v2 smokes shortcuts ---
smoke-quick:
	bash tools/smokes/v2/run.sh --profile quick

# Usage: make smoke-quick-filter FILTER="json_*"
smoke-quick-filter:
	bash tools/smokes/v2/run.sh --profile quick --filter "$(FILTER)"

smoke-integration:
	bash tools/smokes/v2/run.sh --profile integration

fmt:
	cargo fmt --all

lint:
	cargo clippy --all-targets --all-features -- -D warnings || true

# --- Self-host dependency tree (Ny-only) ---
dep-tree:
	cargo build --release
	./target/release/hakorune --run-task dep_tree
