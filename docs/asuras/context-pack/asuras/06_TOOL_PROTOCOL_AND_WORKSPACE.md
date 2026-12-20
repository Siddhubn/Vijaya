# Tool protocol, local workspaces and execution

## Unified descriptor

```json
{
  "id":"fs.read_text",
  "version":"1.0.0",
  "title":"Read a permitted text file",
  "input_schema":{"type":"object","properties":{"root_ref":{"type":"string"},"relative":{"type":"string"},"max_bytes":{"type":"integer","maximum":262144}},"required":["root_ref","relative"],"additionalProperties":false},
  "output_schema":{"type":"object","required":["status","source_ref"],"properties":{"status":{"type":"string"},"source_ref":{"type":"string"},"text":{"type":"string"}}},
  "capabilities":["filesystem.read"],
  "effect_class":"read",
  "resource_types":["portable_dir","host_mapping"],
  "network":"none",
  "default_policy":"deny_until_granted",
  "retry":"read_only_bounded",
  "timeout_ms":10000,
  "max_output_bytes":262144,
  "isolation":"path_broker",
  "required_features":[]
}
```

IDs assigned by trusted registry, not user-visible labels. Strict JSON validation, length/depth limits, unknown fields rejected, tool version pinned. Typed ToolRequest = agent_id, run_id, step_id, tool_id/version, canonical args, resource refs, correlation ID, cancel token. Response = status, source/evidence refs, sanitized summary, bounded inline data or artifact revision, metrics, typed error, effect receipt/uncertainty. Worker never self-reports permission; broker checks before launch and revalidates precondition at effect time.

## P0 tools

| Tool family | Default scope / behavior |
|---|---|
| fs.list/stat/search/read_text | approved root, explicit length and pagination; bounded binary metadata |
| doc.extract/query | V1 local parsers and knowledge ACL; sources/page refs |
| artifact.write/list/read | per-agent portable scratch/output, versioned, safe extension/format |
| fs.stage_edit/diff | copy or patch approved file into agent workspace; no host mutation |
| fs.apply_patch | ONLY explicit user-approved exact diff + preimage hash and allowed root |
| git.status/diff/log | approved read-only repo, disable hooks/external diff, no credential use |
| test.run | known approved command manifest in isolated copied workspace; no host shell |
| math/csv.inspect | deterministic computation; formula-injection safe exports |
| db.query_readonly | optional approved local copy or read-only DB role; query allowlist, timeout/rows cap; don't trust string prefix |
| asura.delegate | bounded child scope, parent budget, no permissions escalation |
| memory/skill/routine.propose | draft only until owner review where required |
| web.fetch/search | default off; explicit provider/origin grant; citations attached; see 11 |
| notification.local | local inbox only; rate-limited |

P0 can ship useful agents without full desktop browser/command support. If platform isolation cannot be proven, disable generic command execution and expose safe deterministic helpers only; surface limitation. Do not advertise unavailable controls.

## Workspace paths and grants

Use Storage Manager root and generated IDs:
```text
PortaLLM/asuras/workspaces/<agent-id>/runs/<run-id>/staging/
PortaLLM/asuras/artifacts/<artifact-id>/<revision-id>.<safe-ext>
PortaLLM/asuras/skills/<skill-id>/...
```
Portable files belong to private agent or explicitly shared artifact grants. Host directories chosen via native picker and saved as host-specific mappings with scope/read/write and confirmation. Never infer access to all of /home, C:\Users, browser data, .ssh, environment, cloud credentials, other apps or entire disk. Read-only by default, writes to staging. Reject absolute paths, traversal, NUL, reserved Windows names, device/UNC paths, alternate data streams, malformed UTF-8, symlink/junction/reparse escapes, mount jumps and race-prone path changes. Resolve and open within directory handle using platform-safe no-follow primitives; verify handles, not just lexical prefix. On exFAT don't assume POSIX permissions. Deny insufficient isolation. Bound file count, size, path depth, archive expansion and parser duration; no hidden files/secrets scanned unless explicit narrowly scoped grant.

## Command execution

Prefer dedicated API wrappers and argv array, no shell interpolation. Approved tool configuration pins executable path/version/hash, working directory in isolated workspace, argument schema, no interactive stdin unless safe, scrub environment/credentials and network default deny, enforce timeout, output cap, process group kill, CPU/memory/storage caps. Use OS supported sandbox/container only if verified and available without silent installation; Windows restricted worker and appropriate sandbox support, Linux isolated process/user namespaces or vetted sandbox; process group alone is not isolation. Untrusted repo scripts, dependencies and build hooks are executable code: approval and isolation required before running, not equivalent to read-only analysis. No administrator/sudo, service persistence, global package install, raw disk access, disabling security software, credential dumping, arbitrary scripts or network package fetching by default. Never pass model-produced string directly to terminal.

Commands produce structured exit status, stdout/stderr truncation and artifacts. Exit 0 is not necessarily task success; verify expected output. Apply changes to staged branch/worktree or copy where supported; if no Git, stage copies. Changing original repo, git push, opening PR, merging or deploying requires separate destination-bound approval. No destructive clean/reset automatically.

## Tool failure and limits

Unavailable, stale, denied, timed out, rejected, offline, missing host mapping, locked vault, invalid response and uncertain effect are first-class. Reject untrusted tool outputs claiming authority. Tool response may suggest a new tool; validate via registry and permissions. Do not execute downloaded files automatically. Output bytes beyond limit stored as bounded artifact or truncated with visible marker; do not leak secrets in errors. Resource reservations cooperate with model broker.
