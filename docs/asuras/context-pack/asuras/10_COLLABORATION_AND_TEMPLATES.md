# Multi-Asura collaboration, templates and teams

## Delegation design

Each Asura is a logical principal with own profile/memory, same local LLM backend. Primary or user-selected leader decomposes objective. A handoff is a typed subtask, not prompt concatenation or permission transfer.

```json
{"task_key":"verify-sources","target_agent_id":"research-id","goal":"Verify the statements in the draft against permitted files","input_artifact_refs":["draft-revision"],"required_return":{"format":"json","fields":["verified","unsupported","sources"]},"scope_refs":["approved-docs"],"deadline_seconds":240,"limits":{"steps":6,"tool_calls":10}}
```

Coordinator verifies target active, user granted collaboration, dependency DAG, available model and scope intersection: user grant ∩ parent effective scope ∩ child policy ∩ handoff resources. Child cannot enlarge privilege, obtain parent vault, or read private memory. Child uses own role and approved context; input refs explicitly shared and logged. Allocate from parent budget and cap fanout/depth; retry only with new run/linked attempt, duplicate task_key deduped. Messages/results delivered as untrusted data with evidence. Child approval remains bound to child run/agent; leader cannot approve own actions. Cancelling parent cancels pending children; already dispatched effects reconciled.

## P0 and P1

P0 sequential graph e.g. researcher → writer → reviewer → primary summary. One model generation lease by default, no claims parallel on weak machines. Show subtask statuses, partial failure/blocked and combine only observed outputs. P1 group chat @mention, explicit message target, leader assignment, user-created groups, bounded parallel independent read-only tools and separate staged worktrees/artifact branches. Group members read only group-shared resources, no private cross-chat by default. Use immutable revisions, conflict resolution via user review, don't merge conflicting changes automatically.

## Anti-loop rules

Track graph ancestry, reject self/ancestor delegation and duplicate active objective fingerprint; max depth 2, child count 3 default, global parent tool/token/wall budget; no repeated agent-to-agent follow-up without human task or permitted routine. Rate limit notifications and proactive wake-ups; repeated event feedback marks routine degraded. Tool/model failure propagates reason and partial artifact, not fabricated consensus.

## Agent templates

Manifest schema asuras.template/v1, template ID/version/title/license/author, original avatar asset or safe icon, role/brief, model mode inherit, capabilities and minimum runtime feature requirements, starter tasks, skill references/digests, routine drafts disabled, declared permissions ("requests"; never grants), no secret or personal data. Package is ZIP with manifest and content-addressed text assets, bounded size/file counts, no traversal/symlink/executable auto-run. Sign trusted bundled catalog, show hash/source/license and trust state. Import creates new agent and private namespace after review; all integrations disconnected, schedule disabled, memory empty unless explicit selective import. Update diff version, permission changes require approval, rollback preserve conversations.

Initial original templates:
- Sutradhar (coordinator): delegate verify/write/review, no extra tools.
- Vichara (research): local sources/read-only web opt-in.
- Yantra (developer): approved repo read and staged changes, sandboxed test.
- Niriksha (QA): inspect artifacts/tests, no repo mutation.
- Lekhaka (writer): local report and page drafts.
- Samaya (planner): routines/calendars read, changes approval.
- Lekha (data analyst): permitted CSV/DB read-only and reports.
Names/roles are proposed design choices, editable. No association with existing product characters.

## P2 team/self-hosted extension

Not required for P0/P1 single-device local workflow. Owner/admin manage members and role-based scope (owner/operator/viewer; team agent editor per grant). User identity verified locally/authenticated remote; team shared agents have isolated group memory and explicit share resources, no access to personal chat/vault. Separate credentials per user or reviewed service account; member removal invalidates grants/approvals and active sessions, routines re-evaluate owner. Quotas, retention, per-agent activity and audit configurable; policy can only tighten hard constraints. Conflict resolution/backup and data portability defined before multi-writer; initial architecture single daemon writer, no sync of writable SQLite across PCs. Optional user-owned host and mobile clients submit through authenticated API, not direct DB. No enterprise certification claims or mandatory cloud backend.
