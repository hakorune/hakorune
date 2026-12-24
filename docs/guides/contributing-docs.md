# Contributing Docs — Small, Linked, 3‑Layer

Status: Active  |  Scope: how to write a page. Where a page goes is ruled by
[DOCS_LAYOUT](../development/current/main/DOCS_LAYOUT.md).

TL;DR
- Keep docs small. Use 3 layers: Overview → Reference → Details.
- No duplication: overview links to the single canonical reference.
- Every page shows Status/Scope and has a short summary.

Layers
- Overview (design one‑pager)
  - What/Why/How in bullets, ≤1 page; links to Reference/Details/Guides.
- Reference (docs/reference/)
  - Canonical spec: invariants, API, acceptance rules. Precise and stable.
- Details (docs/development/…)
  - Background, alternatives, rationale. Optional; link from overview only.

Authoring Rules
- One canonical spec per topic (in reference/). Others must link to it.
- Each directory has a README.md that points to its key one‑pagers.
- Cross‑links go under “See also” (≤3 items, relative paths).

One‑pager Template
- Title / Status / Scope
- TL;DR (3–5 lines)
- What (spec bullets)
- How (integration points, ownership boundaries)
- Links (Reference / Details / Guides)
- Notes (constraints / future work)

Examples
- Reference page: [using](../reference/language/using.md)
