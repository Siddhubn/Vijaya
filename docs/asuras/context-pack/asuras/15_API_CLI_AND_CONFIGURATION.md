# Asuras API, CLI and settings contract

Reuse V1 Axum service and existing authenticated loopback port/IPC. No separate unauthenticated service. V1 /v1/chat/completions semantics remain stateless/chat-only; do not silently expose Asura tools through generic OpenAI endpoint. API routes below are proposed additive /v2/asuras namespace; adapt router conventions without breaking. JSON UTF-8, request/body limits, stable error codes, correlation ID; auth mandatory for management/actions, strict loopback origin/CORS/CSRF, no token in URL/log. Remote access P2 separate security review. Tauri IPC commands call same service, avoid separate business logic.

## DTO conventions

Return object with id, revision, created_at, updated_at and status where applicable. Paginate list with opaque after cursor and limit default 25/max 100. Request fields validated, no arbitrary absolute file paths; file-picker resource references only; CLI path handling resolves through local storage grant. Mutations use expected_revision (or If-Match) to prevent stale changes. POST submit includes idempotency_key; same key+same payload returns existing ID, conflicting payload 409. All async work returns 202 with job/run ID and event cursor; status via GET. Secrets handled by secure local native flow, never public JSON. Auth token generated/stored in safe client context; no secret echo.

## Endpoints

All paths below prepend /v2/asuras.

| Method + path | Request / response contract |
|---|---|
| GET /capabilities | feature flags, runtime/model availability, resource/profile, allowed tool categories and disabled reasons |
| GET /agents | filter status/search/cursor; summaries |
| POST /agents | name, brief, model_mode, optional variant_id, template_id, language, requested tools; agent revision; starts with no new grants |
| GET /agents/:id | profile, current revision and capability summary |
| PATCH /agents/:id | expected_revision + editable fields; new revision |
| POST /agents/:id/archive, /restore, /primary | expected_revision; lifecycle; archive pauses routines |
| DELETE /agents/:id | preview token/expected_revision, separate archive/purge choices; does not remove models |
| GET /agents/:id/threads | paginated references to V1 conversations |
| POST /agents/:id/threads | title; returns V1 conversation and thread id |
| POST /threads/:id/messages | text/typed parts, chat mode or task mode, reply ref, request key; message/run refs |
| POST /tasks | agent_id, thread_id?, objective, expected[], resource_refs[], mode, skill_revision?, budgets, idempotency_key |
| GET /tasks/:id | task/revisions/linked runs |
| GET /runs | filters agent/state/routine/cursor |
| GET /runs/:id | state/revision, plans, steps, artifacts, model/runtime, pending approvals, safe error |
| POST /runs/:id/steer | expected_revision, objective change, input refs |
| POST /runs/:id/pause, /resume, /cancel | expected_revision; reconcile check, returns accepted state |
| POST /runs/:id/retry | new attempt with linked retry_of, idempotency key; uncertain effects block |
| POST /runs/:id/reconcile | evidence review; no blind resend |
| GET /runs/:id/events?after= | SSE replay and live stream |
| GET /events?after= | scoped timeline/inbox stream |
| GET /approvals | pending/history filters |
| POST /approvals/:id/decision | decision approve_once/deny, expected_digest, expected_revision; authenticated decision |
| GET /tools | descriptors, version, enabled state, requirements |
| POST /resources | explicit picker mapping/grant draft (UI local secure flow); returns resource ref |
| POST /grants/:id/revoke | immediate invalidation |
| GET /policies | current rules/revisions |
| PUT /policies/:id | draft/review, expected_revision; validate no bypass |
| GET/POST /memory | scoped list/create suggestion, source ref |
| PATCH /memory/:id | approve/reject/correct/forget with revision |
| GET/POST /skills | list/create draft |
| POST /skills/:id/versions | manifest+file_refs, digest |
| POST /skills/:id/versions/:revision/test | safe fixture test run, no external writes |
| POST /skills/:id/versions/:revision/approve | validated tested version + digest |
| POST /skills/:id/assign | agent_id and pinned revision |
| GET/POST /routines | list/create disabled, schedule/trigger/preview |
| PATCH /routines/:id | expected_revision, edit or enable/disable explicit |
| POST /routines/:id/test | dry-run default |
| POST /routines/:id/run | explicit live manual trigger |
| DELETE /routines/:id | confirmed revision, disables future triggers |
| GET /routines/:id/history | run history |
| POST /groups, GET /groups/:id | membership/leader (P1) |
| GET /artifacts, GET /artifacts/:id | scoped metadata |
| GET /artifacts/:id/revisions/:rev/content | authorized byte stream, size, safe disposition/MIME |
| POST /artifacts/:id/export | picker/target ref, explicit overwrite preview |
| GET/POST /pages | P1 create/version via artifact service |
| GET /connections | status/account aliases, tools no secrets (P1) |
| POST /connections/:id/connect, /disconnect | explicit native secure flow/revoke |
| GET /notifications | paginated local inbox |
| POST /notifications/:id/read | mark read |
| POST /control/stop-all | stop admission, revoke outstanding effect dispatch, cancel safely |
| POST /control/safe-eject | quiesce, close files/runtime, ready/blocked status |
| GET /doctor | redacted health, migration, model/resource, queue/effect/vault status |

Archive/delete/restore and all external-destructive actions require preview/confirmation. API is not a bypass; CLI and GUI approvals same broker. For P0 implement only available routes; unimplemented route 501 with E_FEATURE_UNAVAILABLE and capability state. Plugin creation via staged artifact not direct install; install through explicit reviewed native operation.

## Sample request / server responses

```json
{"agent_id":"asura-local-id","objective":"Review the approved repository","expected":["findings.md"],"mode":"live","resource_refs":["repo-read-ref"],"idempotency_key":"client-generated-unique-key","budget":{"steps":12}}
```
202:
```json
{"task_id":"task-id","run_id":"run-id","state":"queued","revision":1,"event_cursor":42}
```
403/409/422 example:
```json
{"error":{"code":"E_APPROVAL_EXPIRED","message":"The action or its approval changed; review the new request.","retryable":false,"correlation_id":"opaque"}}
```
HTTP: 400 malformed; 401 missing auth; 403 denied; 404 not found or inaccessible; 409 stale/collision/unsafe resume; 422 schema/compatibility; 423 locked storage/vault; 429 queue/rate; 503 runtime unavailable; 507 insufficient storage; 501 optional feature unavailable. Avoid leaking resource existence across scopes.

SSE event fields id (monotonic seq), event name, data {run_id, state, timestamp, payload, cursor}. Replay > after; duplicate-safe client reduce by seq. Token chunks ephemeral optionally; persist final message/checkpoint on cancel; never persist raw private reasoning. Heartbeats, bounded replay/gap response and reconnection; snapshot if retention gap. No auth query param; use authenticated stream support or native commands.

## CLI

Extend existing portallm executable:
```bash
portallm asuras status --json
portallm asuras create --name Yantra --template developer
portallm asuras list
portallm asuras show AGENT_ID
portallm asuras chat AGENT_ID
portallm asuras run AGENT_ID --goal "Review approved repo" --resource REPO_REF --mode plan
portallm asuras runs list --state blocked
portallm asuras runs watch RUN_ID
portallm asuras runs pause RUN_ID
portallm asuras runs resume RUN_ID
portallm asuras runs cancel RUN_ID
portallm asuras approvals list
portallm asuras approvals show APPROVAL_ID
portallm asuras approvals approve APPROVAL_ID --digest ACTION_DIGEST
portallm asuras approvals deny APPROVAL_ID
portallm asuras skills list
portallm asuras skills import ./review.skill.zip
portallm asuras skills test SKILL_VERSION
portallm asuras routines list
portallm asuras routines create --from routine.json
portallm asuras routines preview ROUTINE_ID
portallm asuras routines enable ROUTINE_ID
portallm asuras routines test ROUTINE_ID
portallm asuras routines pause ROUTINE_ID
portallm asuras memory list --agent AGENT_ID
portallm asuras memory forget MEMORY_ID
portallm asuras artifacts export ARTIFACT_ID --revision REVISION --output ./report.md
portallm asuras doctor
portallm asuras stop-all
portallm asuras safe-eject
```
Support --json and documented human output, --help for all, interactive confirmation for destructive operation, no generic --yes bypass for mandatory bound approval. CLI reads exact local token via protected IPC; do not print. Use V1 exit codes 0..8; extend 9 needs_input/approval, 10 interrupted/uncertain, 11 budget; document mapping. Run command queues vs --wait streams and returns terminal outcome. Noninteractive cannot grant new permissions silently. Handle Ctrl+C as explicit cancel or detach prompt; default watch detach does not cancel job; actual run foreground cancel behavior documented.

## Proposed configuration (merged with V1)

```toml
[asuras]
enabled = false
schema_version = 1
background_runner = false
primary_agent = ""
[asuras.resources]
max_active_generations = 1
max_light_workers = 1
default_context_tokens = 4096
max_steps = 12
max_tool_calls = 20
max_wall_seconds = 600
max_delegation_depth = 2
max_children = 3
max_read_retries = 2
min_system_ram_reserve_mib = 1536
[asuras.network]
strict_offline = true
web_tools_enabled = false
remote_mcp_enabled = false
[asuras.routines]
enabled = false
default_misfire = "skip"
max_catchup = 1
[asuras.security]
approval_expiry_seconds = 600
sandbox_required = true
vault_auto_lock_seconds = 300
[asuras.privacy]
record_prompt_diagnostics = false
auto_memory_review = true
telemetry = false
[asuras.api]
remote_access = false
```
Safety constraints are non-overridable. Resolution: hard bounds -> V1 host/storage safety -> user policy -> profile/skill request (can only narrow) -> session override within budget. Invalid settings surface diagnostic and safe default; version migrations, host overrides not portable grants. Defaults proposed and tune via real hardware tests. Never derive actual VRAM from example config.
