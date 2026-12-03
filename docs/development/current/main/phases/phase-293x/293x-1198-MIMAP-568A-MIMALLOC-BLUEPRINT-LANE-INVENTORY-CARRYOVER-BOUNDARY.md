# 293x-1198 MIMAP-568A Mimalloc Blueprint Lane Inventory Carryover Boundary

Status: completed
Date: 2026-05-22

## Purpose

Fix the inventory and carryover boundary before phase-293x closeout.

This row is boundary-setting only; it does not add execution seams.

## Inventory Snapshot

Current snapshot:

| Family | Count | Notes |
| --- | ---: | --- |
| taskboard unique MIMAP rows | 350 | `MIMAP-001..350` durable order table |
| `lang/src/hako_alloc/**/*.hako` | 241 | policy-plane + allocator modeling owners |
| `apps/hako-alloc-*` with `main.hako` | 214 | proof app surface |

## Carryover Boundary

Classification for phase closeout:

1. **Keep in phase-293x close pack**  
   `566A/567A/568A/569A` cards, closure guards, close-criteria SSOT, and the
   terminal planning pilot proof surface.
2. **Carryover to next execution lane**  
   explicit C runner execution/opening work, memory evidence API wiring, and
   execution-phase winner-claim logic.
3. **Frozen (no new growth in this phase)**  
   deep presentation follow-on extension chains and historical scaffolding.

## Explicit Deferral

Record syntax expansion (`default/shorthand/with` ergonomics widening) is
deferred to the post-293x lane and must not be mixed into this closure row.

Deferred design owner:

```text
docs/development/current/main/design/record-ergonomics-expansion-post-293x-ssot.md
```

## Validation

Validation profile: `inventory-boundary L2 pack`.

Validated:

注記(CD-1): `tools/checks/k2_wide_hako_alloc_allocator_comparison_c_mimalloc_result_phase293x_inventory_carryover_guard.sh`(`628ea6be17`) は退役済み。

## Decision Result

Selected:

```text
MIMAP-569A Phase-293x Mimalloc Blueprint Lane Closeout
```
