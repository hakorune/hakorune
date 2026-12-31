#ifndef NYRT_H
#define NYRT_H

#include <stdint.h>

#include "nyrt_dynamic_v2_lease_v1.h"

#ifdef __cplusplus
extern "C" {
#endif

// Phase 20.36/20.37: C‑ABI scaffold (PoC)
// Minimal kernel API for Rust runtime; subject to evolution.

// Handle lifecycle extensions (Phase 29y ABI shim).
// Contract SSOT:
// - retain_h(0) -> 0
// - release_h(0) -> no-op
int64_t nyrt_handle_retain_h(int64_t handle);
void nyrt_handle_release_h(int64_t handle);

// Hako forward hook registry (Phase 29cc HFK-min2).
// Kernel ABI; dot-name aliases remain compatibility exports.
typedef int64_t (*nyrt_hako_future_spawn_instance_fn)(
    int64_t a0, int64_t a1, int64_t a2, int64_t argc);

// Register hook function pointers.
// Passing NULL resets/unregisters the hook.
int64_t nyrt_hako_register_future_spawn_instance(nyrt_hako_future_spawn_instance_fn f);

// Try dispatching to a registered hook.
// Returns 1 when dispatched and writes result to out_value; returns 0 when no hook.
int nyrt_hako_try_future_spawn_instance(
    int64_t a0, int64_t a1, int64_t a2, int64_t argc, int64_t* out_value);

// See docs/reference/abi/kernel-abi.md.

#ifdef __cplusplus
}
#endif

#endif // NYRT_H
