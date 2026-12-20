# Implementation roadmap and release gates

Build incrementally with Cursor; do not rewrite V1 or attempt all integrations in one turn. Every phase includes tested vertical slice through domain, persistence, API/CLI, UI and failure/diagnostics. Actual V1 repository may require prerequisites. Keep feature flags off until validated.

## Sprint 0 — Audit and compatibility (P0)

- Read canonical source files; inspect Git status, current V1 domain, runtime APIs, schema/migrations, GUI routing, CLI, CI and supported host/OS; map docs to real code.
- Run existing tests/build and basic local model chat if available; capture baseline commit, failures, supported features and environment. Do not change unrelated behavior.
- ADR for any actual stack divergence. Decide tool-capable test model based on V1 registry and evaluation fixtures. Inventory actual dependencies/licenses/platform support. No new model download by default.
- Release check: baseline tests and migration plan recorded; explicit list of unavailable host tests.

## Sprint 1 — Entity/persistence and read-only agent desk (P0)

- Namespaced migrations (agents/revisions/threads/tasks/runs/events/resources), feature flag + capability manifest, repository/services and audit.
- New Asuras entry/create/edit/archive/primary, one thread per agent, V1 conversation store linkage. Add CLI/API parity and model broker adapter.
- Test profile isolation, V1 history unchanged, CRUD after restart, no network, model missing gracefully.
- Gate: two agents different role use same installed runtime; durable histories.

## Sprint 2 — Safe task engine and local artifacts (P0)

- Structured plans, run/step/event state machines and leases, queue/cancel/pause/steer, budgets, model output validation.
- Deterministic tool registry/path broker, read-only files/Git, artifact writes, safe fixture docs/calculation. Effect journal. Permission/scopes at broker, pending approval binding, exact preview and UI/CLI decisions.
- Add sandboxed command/test helper only after OS isolation validated; apply staged diff flows separate. No generic shell or direct provider write.
- Gate: actual report generated from permitted local files, denied path/injection/approval replay, failure and cancellation evidence; ordinary chat remains operational.

## Sprint 3 — Memory, skills and RAG (P0)

- Scoped memory suggestions/review/correction/forget, V1 knowledge permission adapters and source provenance.
- Skill draft/test/approved revision, package format, assign/pin and safe execution. Original starter skills.
- Gate: no cross-agent leakage, scope revocation affects pending calls, skills cannot override rules, source and artifact validation. 
   
## Sprint 4 — Routines and collaboration (P0)

- Durable scheduler time/file events, dedupe, misfire/timezone, disabled-by-default background opt-in, notification inbox.
- Sequential bounded delegation and parent run budget, queue fairness, task dependencies, results.
- Gate: repeat trigger/restart no duplicate effect, sleep/removed device reports missed, leader/child permission intersection, 8GB profile with one model lease. Online read-only research adapter where feasible behind strict network opt-in; if no safe egress support mark unavailable with explicit gap and do not claim parity.

## Sprint 5 — Portable release hardening (P0 V2.0)

- Safe eject, recovery journal, backups/migrations, stop-all, diagnostic export, package smoke, accessibility and path/mount changes.
- Real Windows/Linux 8GB CPU-only and NVIDIA test when possible; SD/card reader plus USB. Run security and 30-case benchmark with declared model.
- Release gate: mandatory P0 tests and V1 regression passed; unsupported isolation/online functionality documented and disabled; no cloud inference, no hidden data transfer. Real hardware gaps recorded as unverified, no claims beyond evidence. Ship release notes, license/manifest, rollback instructions.

## V2.1 P1 feature slices

A. Connector/scoped OAuth/vault/offline egress foundation + read-only initial Gmail/Calendar/Drive or equivalents where available; approval-bound draft/write. Add MCP manifest and fixture conformance.
B. Isolated browser workspace (live view/takeover, secure input, redaction, action classification); validate OS constraints.
C. Event-trigger integrations/webhooks/polling, group collaborations, permission-aware shared skills, local template import/export and proactive suggestions.
D. Rich artifacts and Pages, generated files verify open/render, safe editor/revision/refresh. Teach-by-demo with review and no credential capture.
E. Optional local STT/TTS/voice notes/live dialogue; actual latency/memory evaluation, interrupt/consent.
For each: implement one adapter/workflow end-to-end before adding providers; pass same effect/recovery/privacy tests. Feature manifest gates unsupported combinations. No claim "all connectors" until individual tests and docs.

## V2.2+ P2 feature slices

- Rich group/parallel tools/agent workflows, optional isolated desktop and point-to-context.
- Local app builder sandbox preview, optional approved publish adapter.
- Authenticated user-owned always-on host/LAN/VPN/mobile and team identity/access. Threat/authorization review, one writer, review network architecture before enabling. No mandatory service.
- Provider-dependent meetings, telephony/chat/Slack/Teams/X channels, media generation where local components supported. Explicit consent and no automated purchase, secret capture or abusive messaging.
- Additional OS/architecture targets follow V1 platform roadmap.

## Status tracking and Definition of Done

At each milestone update 21_STATUS_TRACKER.md: ID, implementation paths, tests/commands, actual result, platform/model, limitations, migration/config impact, risks and next step. No fake success from mock UI or fixture-only tests. Distinguish unit fake runtime from real local inference. Every capability: needed behavior, safe defaults, error/empty/loading states, offline behavior, docs/help, test evidence, diagnostics, cancellation/recovery, backward compatibility, reviewed permissions and license. Release flags default off until gate. Don't consume credits on broad speculative rewrites; implement vertical slices, rerun narrow tests then full suite at milestone.
