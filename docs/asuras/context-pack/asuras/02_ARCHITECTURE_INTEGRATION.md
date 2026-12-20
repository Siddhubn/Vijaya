# Add-on architecture and integration

## System diagram

```text
V1 Tauri/React GUI + CLI + local Axum API
        | Asuras views / commands / routes (feature flag)
        v
Asura Application Service ---- Event stream / approvals / notification inbox
        | CRUD, submit, cancel, query, schedule, backup
        v
Job Coordinator + durable queue ---- Scheduler / event dedupe
        | Agent session / context composer / planner / verifier
        v                      v                            v
V1 Inference Broker      Policy + Tool Broker          Memory / Skills / RAG
(model registry,         (authorize, journal,          (reuse V1 embeddings,
hardware, runtime)       dispatch, reconcile)           retrieval, SQLite)
        |                      |
llama.cpp local          Worker adapters
(single weights)         | FS/Git/calculation | sandbox | browser | MCP/API |
                         | secret broker via opaque handle |
        \__________________________ _______________________/
                                    v
Single-writer DB + portable volume (V1 Storage Manager)
                                    |
                     Workspace / artifacts / checkpoints / logs
```

Do not run a parallel runtime per agent by default. The agent orchestrator is an application service in the existing daemon or equivalent existing V1 lifecycle; worker processes are disposable; only broker can accept tool actions. Model responses are untrusted suggestions, never commands. Frontend has no direct filesystem, shell or provider credentials.

## Integration audit before coding

| V1 spec | Reuse | V2 change |
|---|---|---|
| 03_SYSTEM_ARCHITECTURE | Launcher, orchestrator, interfaces | Register Asura application service; daemon serves both |
| 05_TECHNOLOGY_STACK | Rust/Tauri/React/Axum/Tokio/SQLite/llama.cpp | New domain modules; avoid new frameworks |
| 06_HARDWARE_CAPABILITY_ENGINE | Snapshot resource/host/storage | Refresh before jobs; worker budget; capability confidence |
| 07_MODEL_REGISTRY_AND_RECOMMENDATION | Installed variant ID and task/profile | Add tool-structured-output eval metadata; no duplicate catalog |
| 08_RUNTIME_AND_INFERENCE | RuntimeConfig, streaming, cancel | Broker per-turn lease, context isolation, adapter tool calls |
| 09_PORTABLE_STORAGE_AND_PERSISTENCE | Root discovery, device identity, lifecycle | Add scoped workspaces/artifacts + journal + shutdown participants |
| 10_DATA_SCHEMA | models, model_variants, hosts, conversations/messages, settings | Namespaced tables + relation to conversations, migrations |
| 11/12 API/CLI | Shared commands and local auth | /v2/asuras namespace; portallm asuras |
| 13 UI | Existing theme and nav | New Asuras entry; preserve chat |
| 14 RAG/MULTIMODAL | Local file ingestion and embeddings | Scope by agent/workspace; attach provenance |
| 15 Privacy | Local inference and safety | Explicit per-provider opt-in data tools; no inference egress |
| 16 Packaging | Cross-platform launcher | Optional workers, feature probes, no privileged setup |
| 17/18 Recovery/test | doctor, benchmarks and tests | Job/effect checks and V1 regressions |

Record actual symbols/files in STATUS_TRACKER; use adapters when repo differs. Do not rewrite V1 to match hypothetical directory names.

## Domain/service boundaries

- AgentRepository: profiles, revisions, lifecycle, memberships. No inference.
- TaskService: submit, steer, plan approval, cancel, resume, read history. Only coordinator owns execution transitions.
- JobStore: leases, events, step checkpoints, optimistic revisions, idempotency. One write transaction per state/event.
- ContextBuilder: role revision, user task, permissions summary, message window, memory/knowledge candidates and typed tool list. Treat files/tool results as data; sanitize and enforce token budget.
- ModelBroker: acquire resource lease, call existing runtime, stream structured output, cancel/release. No tool execution.
- ToolRegistry: typed versioned descriptors. PolicyEngine evaluates descriptor, grant, approved resource, payload and host state. EffectJournal tracks intended/executed effects.
- WorkerSupervisor: isolation capability, child lifecycle/timeouts, scrubbed env, staged outputs. No raw DB access by worker.
- Scheduler: durable due events, cursor, dedupe; submit through TaskService only.
- ArtifactService: checksummed immutable blob/revision, preview/render/export. Safe references rather than untrusted paths.
- MemorySkillService: scope, search, review/version, retention and redaction.
- ConnectionService/Vault: connector account scope, credential handles, OAuth/revocation/health; online egress adapter.
- EventHub: persistent sequence and live fan-out with replay cursor; no private reasoning traces.
- Diagnostics: safe health checks, audit export, queue/resource summaries, storage space.

## Suggested additive repo structure

```text
crates/asuras-domain/       # IDs, DTOs, invariants, policies (no IO)
crates/asuras-service/      # use cases, coordinator/context builder
crates/asuras-tools/        # registry + adapters; pure contracts
crates/asuras-workers/      # optional sandbox/browser/MCP worker supervision
crates/asuras-persistence/  # SQLite repos, migrations integrated with V1
apps/desktop/.../asuras/    # pages, shared components
apps/cli/.../asuras/        # existing binary subcommands
migrations/                # next available migration sequence
tests/asuras/              # fixtures, fake model/tools, actual runtime smoke
catalog/asuras/            # licensed original templates
```

Combine packages if current workspace favors fewer crates. Dependencies flow UI/API/CLI → application → domain; adapters implement ports; V1 dependencies via interfaces, no reverse coupling. Avoid cyclic imports. Domain interfaces illustrative; implement Rust typed errors and async only where I/O.

## Execution and trust boundaries

User and local service authenticate. Agent has untrusted model outputs, retrieved data and tool schemas. Tool broker holds capability handles; enforce path/destination/action against policy. Worker receives minimal input and no vault key, private DB or unrestricted network. Separate process isolation is defense-in-depth; same user host process can still be dangerous, so unsafe worker capability stays disabled if OS sandbox cannot be established or verified. Local vault protects from loss of drive, not malware/admin on a host.

## Version compatibility

Asuras schema version, API version, tool descriptor version, skill revision, agent profile revision and policy revision are independent. Pins resolve at task start plus revalidation before each effect. UI capability manifest reflects available hosts and feature flags; unknown capabilities are disabled. If model was removed, retain historical display and ID, mark new tasks needs-model; never delete associated chats. Preserve V1 paths, migration backups and model files.
