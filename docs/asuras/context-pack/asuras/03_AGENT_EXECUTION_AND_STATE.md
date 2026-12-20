# Agent execution contract

## Inputs and normalized plan

A Task is user intent + explicit scope, agent profile revision, optional skill revision, allowed resource refs, budget, task mode and expected artifacts. Run is one attempt, with parent run/delegation lineage, pinned policy/profile/model and timestamps. Steps are durable records. Plans are not privileged; no effects until validated.

```json
{
  "goal": "Produce a read-only repo review",
  "success_criteria": ["List relevant files", "Write findings.md with evidence"],
  "steps": [
    {"key":"scan","operation":"tool","tool_id":"fs.list","args":{"root_ref":"granted_repo","relative":"."},"depends_on":[]},
    {"key":"review","operation":"generate","depends_on":["scan"]},
    {"key":"save","operation":"tool","tool_id":"artifact.write","depends_on":["review"]}
  ],
  "limits":{"steps":12,"tool_calls":20,"wall_seconds":600}
}
```

Plan schema must bound array size, allowlisted operations, DAG acyclicity, JSON size/depth, refs and types. Do not resolve permissions from text. Steps may be updated at a safe checkpoint; record plan revision and diff. System instructions from trusted app policy; agent profile and user objective below policy; memory, pages, tool results and remote content quoted/tagged as untrusted data. Never include raw credentials.

## Coordinator loop

```text
submit -> validate input -> dedupe -> persist task/run & event
lease eligible queued run -> check drive/host/model/budget/policy
load context -> ask local model for structured plan/action
parse & validate -> if malformed, one schema repair then block/ask
if question: persist and release lease, await user answer
if action: resolve tool/version and resource; evaluate policy
    deny -> event + explain; no call
    ask -> persist action digest and pending approval; release inference lease
    allow/valid grant -> reserve effect + journal; invoke worker
collect bounded sanitized observation -> persist step/evidence
verify expected output and effect status; replan only within budget
if done: verify artifact, summarize actual results -> terminal
if budget exceeded: block with partial results + offer continuation
```

Read-only outputs may be cached with source digests and freshness limits. No silent filesystem writes. Model-generated status is never authoritative. Use deterministic validators for file existence/hash, schema, tests and explicit preconditions. A failed test is failure evidence, not success simply because report was created.

## Run state machine

| State | Meaning / transitions |
|---|---|
| queued | awaiting lease; -> preparing/cancelled/blocked |
| preparing | resolve model/resources and pins; -> planning/blocked/failed |
| planning | generate or load validated plan; -> running/awaiting_input/awaiting_approval/blocked |
| running | one or more bounded steps; -> verifying/awaiting_input/awaiting_approval/paused/interrupted/failed/cancelled |
| awaiting_input | no worker held; user answer -> queued; cancel |
| awaiting_approval | evidence and binding persisted; approve -> queued; deny -> blocked or safe replan; expiry -> blocked |
| blocked | missing model/tool/permissions/network or budget; user fixes -> queued/replan; cancel |
| paused | deliberate stop at safe checkpoint; user resume -> queued |
| interrupted | drive/host/process loss; reconcile -> paused/blocked; explicit resume if uncertain |
| verifying | deterministic checks; -> succeeded/partial/failed/blocked |
| succeeded | expected output validated; immutable terminal |
| partial | useful output exists but some objective unmet, exact shortcomings; terminal |
| failed | terminal with typed error and observed effects |
| cancelled | terminal; known effects reported; not "rolled back" unless verified |

Never transition terminal run back; retry creates linked attempt with same task and references. Steer while running creates new task revision, cooperatively cancel current generation, finish/reconcile in-flight effect, then replan. User can request pause/cancel, stop-all stops admission and workers immediately where safe and prevents new effects; in-flight external actions may already have happened. UI shows "stopping" until confirmed, unknown if timeout. Cancellation must not be interpreted as undo.

## Step execution and side-effect journal

Step statuses pending, authorized, executing, observed, verified, failed, skipped, uncertain. Before any effect commit a journal row with unique effect key (run/step/attempt-independent logical operation + canonical argument hash), approval ref and precondition. Record dispatch and results; for local staged file use temp+rename/checksum and discover committed artifact on restart. For external effects use provider idempotency keys when supported; otherwise verify current state/reconcile or ask human. A crash after dispatch but before receipt means uncertain: no blind resend. A provider 429 may be retried only when known not performed or idempotent. Read retries bounded with jitter and deadline. Unknown effect blocks related workflow. Only effect broker writes approval consumption and effect reservation in same DB transaction. Recheck revocation/target before dispatch.

## Budgets and error categories

Limits proposed: small host max 12 steps/20 tool calls/600s foreground, 2 recovery attempts per read, 1 malformed-plan repair, delegation depth 2 and children 3, max rendered tool observation 8 KiB plus artifact ref. Larger host can raise within owner policy; routines have tighter limits by default. Wall time excludes waiting for user but has separate expiry. No unbounded retry, follow-up or recursive delegation. Use typed codes E_MODEL_UNAVAILABLE, E_SCHEMA, E_POLICY_DENY, E_APPROVAL_EXPIRED, E_RESOURCE, E_OFFLINE, E_TOOL_UNAVAILABLE, E_EFFECT_UNCERTAIN, E_STALE_INPUT, E_DEVICE_REMOVED, E_CANCELLED, E_BUDGET, E_VERIFICATION.

## Concurrency and observability

Queue lease has owner process instance, heartbeat, expiry and optimistic version; daemon is sole writer and controls child process group. No lease overlap; after expiry reconcile external intents before rescheduling. Do not hold inference lease while user approval or slow tool runs. Persist event sequence per run; events: created, model_selected, plan_proposed, step_started, tool_requested, approval_required, tool_observed, artifact_created, step_verified, question, pause, interrupt, completed, failed. Include bounded reason summary, sanitized metadata and pointers; not hidden chain-of-thought. UI uses actual events and SSE replay; CLI streams same events.

## Chat-only and simulation

Chat message can use ordinary V1 inference without tools. Task mode plan-only emits proposed steps with no tool effects; dry-run verifies schemas, permissions and staged/fixture outputs; never invokes external writes. A test run of a routine is distinct from live Run now; clear banner. User confirms when switching to live.
