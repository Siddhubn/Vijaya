# Architectural decisions and risk register

Status: proposed V2 decisions; validate against actual implementation. V1 ADRs are preserved; supersede only with owner-reviewed ADR for changed requirement. Date 20 December 2026.

| ADR | Decision | Rationale / tradeoff |
|---|---|---|
| A01 | Add Asuras services to existing V1 daemon, not standalone product | Reuse model/storage/UI; integration coupling managed by interfaces |
| A02 | Same installed model broker, single loaded model default | Fit 8GB, avoid copies, sequential agents slower but stable |
| A03 | Structured bounded agent loop; deterministic policy outside LLM | Small models unreliable; explicit schemas and actual effect receipts |
| A04 | SQLite additive namespaced migrations | Durable portable state; one writer, explicit backup and restore |
| A05 | Resource grants + staged files; sandbox capability required for code | Host privacy and security; unavailable sandbox disables generic exec |
| A06 | Approval bound to canonical action and revocation | Prevent stale/changed/replayed grants; extra friction deliberate |
| A07 | Effect journal with reconciliation, not exactly-once claims | External providers can't guarantee atomicity with local DB |
| A08 | Offline default; explicit online data adapters only, never cloud inference | Extends V1 privacy narrowly; external services may be unavailable |
| A09 | Distinct agent memory; shared facts/artifacts opt-in | Prevent leakage; collaboration via structured handoff |
| A10 | Skills procedural versioned draft/test/approve, no implicit permission | Reproducible work and safe rollback |
| A11 | Local scheduler records misfires; no promise when host asleep/off | USB storage not compute; optional always-on host later |
| A12 | Browser workspace isolated account profiles; human secure takeover | No personal browser scraping, login bypass or ambient privilege |
| A13 | Optional OS or encrypted portable vault, refs only | Host keychain not portable; encrypted vault requires passphrase |
| A14 | Artifact immutable revisions, verify content before success | Tangible deliverables, avoids fake files; storage overhead manageable |
| A15 | Feature flags for advanced/conditional P1/P2 | No pretend parity; phased delivery |
| A16 | Remote access/team only explicit separate security review | One writer, no public endpoints by default |
| A17 | Original visual identity leveraging V1 theme | Functional inspiration only, no proprietary copy |
| A18 | Model evaluation based on actual capabilities, not brand/parameter count | Small tool-call models vary; plan-only fallback |
| A19 | Local speech and media extras optional distinct components | Chat weights not all modalities; budget/license and hardware-dependent |
| A20 | No automatic payment/credential automation; user completes final transaction | Prevent high-impact side effects while retaining research/preparation |

## Risk register

| Risk | Likelihood / severity | Mitigation and gate |
|---|---|---|
| V1 planned docs differ from repo | high/high | Sprint 0 audit, adapters and evidence, no rewrite |
| Weak 1–3B models unreliable at planning/JSON | high/high | verified schema fixtures, deterministic skills and fallback, accurate unsupported label |
| 8GB total RAM insufficient when host busy | high/high | actual free RAM reserve, queue, small context, disable heavyweight browser/speech |
| GPU driver/backend mismatch | medium/medium | detect/probe, CPU fallback only if fits, display actual |
| Slow SD/USB wear | high/medium | bounded I/O, transaction batching, no stress writes, explicit storage warnings |
| Unexpected unplug/DB corruption | medium/high | single writer, flush/backup/intents, integrity/recovery; cannot eliminate physical risk |
| Tool prompt injection/unsafe shell | high/critical | deterministic deny/ask, worker isolation, strict schema and adversarial tests; disable unsupported |
| Cross-agent/account data leak | medium/critical | scoped resource/memory/artifact grants, separate profiles, test retrieval/delegation |
| External effect duplicates on crash | medium/high | journal idempotency/reconcile unknown; never blind retry |
| Local API exploited by hostile website/process | medium/high | loopback auth/origin/CSRF/rate, no direct system tools; remote review |
| Vault loss or host malware | medium/high | encrypted at rest, lock/secret isolation, trusted hosts warning, no false guarantee |
| Remote provider permission/cost/API changes | high/medium | verified docs/adapter conformance, scope disclosure, optional feature disable |
| Browser automation fragile | high/medium | structured API preferred, verify selectors/origin; human handoff |
| Meeting/voice consent and privacy | medium/high | opt-in visible capture, local speech, explicit provider data flow |
| Scheduling missed if off/sleep | high/medium | explicit runner status, misfire policy, optional owned host |
| Feature expansion increases build scope | high/high | P0 release gates then P1/P2 slices, track limitations |
| Model/license/tool supply chain | medium/high | pinned signed/verified releases, review license and checksums, no scripts auto-run |
| UI reads as clone | low/medium | V1 tokens, original layout/icons, no proprietary imagery |
| Team sync conflict on removable media | medium/high | one daemon writer, no live SQLite sync, design team storage separately |

Open owner choices before P1/P2: order of connector providers, whether portable vault vs host keychain default, actual browser sandbox/strategy per OS, supported STT/TTS language/runtime and media scope, optional trusted always-on host and remote auth model, team access model. P0 can proceed without deciding these. All feature claims conditional on verified host/runtime/permissions; no production code or benchmark run in context pack generation.
