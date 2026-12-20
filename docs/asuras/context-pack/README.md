# Asuras — PortaLLM V2 implementation context pack

This is the additive V2 foundation. It is a specification package, not application source or a claim that PortaLLM V1 has already been implemented. The original V1 context archive was retrieved and checked: its 00_PRD.md is byte-for-byte identical to the separately saved PortaLLM_PRD_original.md. All 26 original files are preserved under baseline_v1/ (do not edit). The standalone Asuras_V2_PRD.md is identical to asuras/00_ASURAS_V2_PRD.md.

## Using this in Cursor

1. Extract this ZIP into a documentation folder in your existing PortaLLM repository (e.g. docs/context/asuras-v2/). Do not overwrite V1 code or documents.
2. Read baseline_v1/00_PRD.md and baseline_v1/01_CONTEXT_PACK_INDEX.md, then asuras/00_ASURAS_V2_PRD.md and 01_SOURCE_AND_PARITY_MATRIX.md.
3. Read 02_ARCHITECTURE_INTEGRATION.md, 17_IMPLEMENTATION_ROADMAP.md and 19_CURSOR_BUILD_RULES.md before implementing.
4. Ask Cursor to inspect the real repo, map V1 capabilities and identify missing prerequisites. Implement one vertical slice at a time; consult subsystem docs rather than re-supplying the entire context on every turn.
5. Preserve original V1 behavior. Track requirement IDs AS-01..AS-18, acceptance evidence and milestone status. Never mark a feature complete merely because the UI is visible.
6. Do not upload private repos, files, credentials or model prompts to external services while building the app without permission. This pack does not include model weights, credentials, live integrations, executable code, or a cloud service.

## Document authority

- V1 PRD governs the existing portable AI platform. V2 PRD governs Asuras only. It explicitly specifies opt-in, scoped online tool access as an extension; it NEVER allows remote inference.
- Safety constraints (deny by default, policy broker, host isolation, no cloud inference) cannot be overridden by a skill, memory or prompt.
- Detailed subsystem docs implement the PRD, not silently widen it. Proposed choices can be revised via an ADR and owner approval when necessary.
- Baseline docs describe intended contracts, not necessarily the current repository. The actual code and migrations must be inspected.

## Navigation

| File in asuras/ | Purpose |
|---|---|
| 00_ASURAS_V2_PRD.md | Normative scope, requirements and acceptance |
| 01_SOURCE_AND_PARITY_MATRIX.md | Official reference capability families, local equivalents and limitations |
| 02_ARCHITECTURE_INTEGRATION.md | Existing subsystem reuse, boundaries and contracts |
| 03_AGENT_EXECUTION_AND_STATE.md | Planner/executor, state machines, effect journal |
| 04_MODEL_RESOURCE_BROKER.md | Same weights, adaptive scheduling and 8 GB profile |
| 05_SCHEMA_AND_MIGRATION.md | SQLite additive schema, transactions, portability |
| 06_TOOL_PROTOCOL_AND_WORKSPACE.md | Tool contracts, filesystem, command isolation |
| 07_SECURITY_APPROVALS_AND_VAULT.md | Threat model, deterministic policy and secure inputs |
| 08_MEMORY_KNOWLEDGE_AND_SKILLS.md | Memory, RAG, skill versioning and teaching |
| 09_ROUTINES_AND_EVENTS.md | Scheduler, triggers, offline/misfire semantics |
| 10_COLLABORATION_AND_TEMPLATES.md | Delegation, groups, packages and future teams |
| 11_CONNECTORS_AND_COMPUTER_USE.md | Online adapters, MCP, browser and takeover |
| 12_ARTIFACTS_PAGES_AND_APP_BUILDER.md | Deliverable storage, preview, pages and apps |
| 13_VOICE_MULTIMODAL_AND_CHANNELS.md | Local speech, vision, mobile/meeting/channel strategy |
| 14_UI_UX_DESIGN_SYSTEM.md | Experience, wireframes, states and accessibility |
| 15_API_CLI_AND_CONFIGURATION.md | Routes, DTOs, SSE, CLI and settings |
| 16_PORTABLE_PACKAGING_RECOVERY.md | OS/media constraints, recovery, backup |
| 17_IMPLEMENTATION_ROADMAP.md | Vertical slices, exit gates, releases |
| 18_TESTS_AND_TRACEABILITY.md | Test cases, V1 regression, coverage and evidence |
| 19_CURSOR_BUILD_RULES.md | Implementation instructions and kickoff prompt |
| 20_ADRS_AND_RISK_REGISTER.md | Architecture decisions, unresolved design risks |
| 21_STATUS_TRACKER.md | Initial planned status and evidence ledger |

See MANIFEST.md for hashes and file inventory. Acronym definitions: RAG = retrieval-augmented generation; MCP = Model Context Protocol; KV = inference key/value cache; SSE = server-sent events; STT/TTS = speech-to-text/text-to-speech; P0/P1/P2 = release priorities; ACL = access control list; DST = daylight saving time; OOM = out of memory.
