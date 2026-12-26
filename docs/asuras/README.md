# Asuras in Vijaya

Asuras are local agents with separate profiles, conversations and reviewed memory. They share Vijaya's installed model runtime. This build is the **v1.9.0 preview** for testing toward v2.0.0. The [implementation ledger](IMPLEMENTATION_STATUS.md) records remaining work and verification limits.

The [Asuras context pack](context-pack/README.md) is included here. Its [PRD](context-pack/asuras/00_ASURAS_V2_PRD.md) defines P0 for 2.0, P1 for 2.1 and conditional P2 for 2.2 and later. The original V1 baseline is preserved. The V2 status tracker records implementation progress.

## Start

1. Build Vijaya using the [development guide](../development.md), or run a build of this branch.
2. Import and activate a compatible local GGUF model. Install the matching llama-server runtime as described in the [getting started guide](../getting-started.md).
3. Open Asuras in the desktop and enable it. Create an agent from a template, edit its boundaries, and grant only the directories or indexed documents it needs.
4. In Desk, select the grants and assign an objective. Use plan mode to review a plan before starting it. Inspect run events, sources and the generated artifact in Runs and Artifacts.
5. Review each exact action in Approvals. Approval is single-use and bound to a digest. Chat messages cannot grant approval.

The CLI uses the same local services. Replace the example IDs and path with your own values.

```sh
./Vijaya asuras status
./Vijaya asuras enable
./Vijaya asuras create --name Vichara --brief 'Review local sources and cite observations.'
./Vijaya asuras grant AGENT_ID /absolute/path/to/folder
./Vijaya asuras run AGENT_ID --goal 'Summarize the approved folder with sources' --resource GRANT_ID --format markdown --wait
./Vijaya asuras runs
./Vijaya asuras inspect RUN_ID
./Vijaya asuras approvals
./Vijaya asuras doctor
```

For additional operations use `asuras call OPERATION --data '{"key":"value"}'`. Examples include `knowledge.grant`, `skill.create`, `skill.test`, `skill.approve`, `routine.create`, `routine.enable`, `background`, `tools.list` and `export.request`. Inspect the operation implementation in [asuras.rs](../../crates/core/src/asuras.rs) and [effects.rs](../../crates/core/src/asuras/effects.rs) for current payloads. CLI `--help` lists commands.

## Delegation limits

A root run shares a limit of 24 tool calls, three child runs and 600 seconds of execution time after its first tool call. Calls include read preflight and retries. Duplicate active objectives and ancestor cycles are rejected. Cancelling a run also cancels its pending descendants. Run inspection shows child status and shared budget usage. Start a new run to retry after a budget is exhausted.

## Agent avatars

Profiles include eight original vector symbols and five colors. Starter templates select a role-specific symbol. The avatar remains editable, and older profiles default to the spark symbol.

## Model selection

Profiles can inherit the active model, pin an installed model or explicitly enable automatic selection. Automatic selection considers installed models that fit the current RAM and context budget and have a passing structured-output probe for the current host, runtime binary and requested backend. It prefers an eligible loaded model and otherwise ranks candidates using the local registry. The selected file is checksum-verified. It never downloads a model.

To record a probe, pin a model and run an Asuras task. Use `model.resolve` with `agent_id` to inspect the selection and candidate reasons. A structured-output probe establishes limited schema capability. It does not certify general task quality or GPU compatibility. The runtime still checks its backend and resource budget on load.

## Reviewed custom tools

The Tools view creates immutable revisions of declarative aliases for `fs.read_text`, `fs.stat`, `fs.checksum` and `math.calculate`. Each revision requires a synthetic fixture test and explicit approval. These tools reuse the built-in argument schemas and permission checks. They cannot run code or grant access to additional resources.

For CLI and API use, call `custom-tool.create` with `agent_id`, `name`, `base_tool`, `description` and a fixture such as `{"args":{"text":"hello"},"expected":5}` for `fs.stat`. Call `custom-tool.test`, then `custom-tool.approve` with `agent_id`, `id` and `confirm:true`. Supply approved IDs in a task's `custom_tools` array. `custom-tool.revoke` blocks subsequent use, including pending runs. `custom-tool.list` lists revisions for an agent.

The Tools view also supports reviewed local Python MCP servers on Linux with working bubblewrap isolation. Review the script, inspect its descriptors, test a draft against an expected JSON result, then approve it. Script and descriptor checksums are checked again at execution. Remote MCP servers and unrestricted executable plugins remain unavailable.

## Support diagnostics and retention

The Audit view can save a redacted support report. `doctor` and `diagnostics.export` also work through the CLI and API, even when Asuras is disabled. The report contains health checks, aggregate counts, resource capacities and runtime settings. It excludes paths, prompts, transcripts, tool output, agent names and credentials.

To remove old telemetry, use `diagnostics.prune.preview` with a `before` RFC 3339 timestamp at least seven days in the past. Review the count and submit the same timestamp, returned `token` and `confirm:true` to `diagnostics.prune`. Each batch removes up to 10,000 low-level telemetry events from completed or stopped runs. Approval decisions, effect records, reports and conversations remain. Repeat the preview if more events are eligible.

## Reports, memory and procedures

Task reports support `markdown`, `json`, `csv`, `diff`, `text`, `python`, `rust`, `typescript`, `javascript` and `sql`. Select a format in Desk or use `--format` in the CLI. Structured reports are validated before storage, and artifact previews include the checksum and observed sources. CSV reports reject formula-like cells. Source code is stored as text and is never executed by export. Export requires a separate approval.

Private memory remains scoped to its owner. Shared facts require a separate grant for each agent. Both support optional expiry. The Memory view can export or reset private memory. For the CLI and API, use the following operations with a JSON payload.

- `shared-memory.add` accepts `body`, `source`, optional RFC 3339 `expires_at` and `confirm`. Use `shared-memory.grant` or `shared-memory.revoke` with `id`, `agent_id` and `confirm`.
- `memory.export` and `memory.reset` accept `agent_id`. Reset also requires `confirm` and removes private records only. `memory.list` accepts an optional `query`.
- `skill.assign` and `skill.rollback` copy an approved revision into a new draft. Supply `id`, destination `agent_id` and `confirm`, then test and approve the draft. Structured skill manifests may include up to 20 deterministic `math.calculate` fixtures with `tool`, `args` and numeric `expected` fields. Plain-text procedures receive schema validation only.
- `artifact.grant` and `artifact.revoke` accept `id`, `owner_id`, destination `agent_id` and `confirm`. Supply granted artifact IDs in the task's `artifacts` array to use them as inputs. Revocation is checked again at read time.
- `audit.export` returns a redacted page with `entries` and a `next` cursor. Pass the cursor as `after` for the next page. The desktop Audit view can save individual pages.

Use Settings → Prepare for removal to stop local work and close the desktop after a database integrity check. Close other Vijaya processes first. Remove the device through the operating system after Vijaya closes.

## Behavior and boundaries

- Asuras is off by default. Background processing and online research are independently opt-in. The desktop runs the background scheduler while open. The CLI can explicitly execute a queued run.
- Local inference uses a shared generation lease. Agents do not share chat history or private memory. A capability probe can block a model from task execution while ordinary chat remains available.
- The planner produces bounded JSON, validated before dispatch. Filesystem access is constrained to granted roots. Linux requires openat2 support. Windows uses handle-relative access. Unsupported hosts disable these tools.
- Reports are stored locally with checksums and source references. Scoped text and DOCX reading, file metadata and checksums are available. PDF extraction requires Linux, working bubblewrap namespaces and /usr/bin/pdftotext. It is disabled when isolation is unavailable. Staged edits leave original files unchanged until an exact, one-use approval is granted. Export and apply recheck their bindings before writing.
- The optional Python test helper requires Linux bubblewrap, working user namespaces and Python 3. It runs a disposable copy without network or host write access. Windows command execution is unavailable.
- Online research fetches only exact approved public HTTPS URLs, without redirects or proxies. It sends the URL to that site. Strict offline is the default. No remote model inference is provided.
- Memory suggestions require review. Skills are untrusted text and cannot expand permissions. Routine triggers are deduplicated and run only while the authorized application and drive are available.
- Stop all cancels work and disables background processing. Inspect interrupted or uncertain effects before retrying. Keep a backup before migrating a valuable workspace.
- The system tray offers Show Vijaya and Stop Asuras and routines where supported. Enable native notifications in Inbox if desired. Quiet hours suppress notifications while retaining inbox entries. Desktop notifications use generic text and require a working OS notification service.
- Full backups include portable Asuras workspaces and local MCP scripts. Restoring revokes host grants and approvals, disables routines and network access, and interrupts active runs for review.

## API

The authenticated loopback API uses the same services. The bearer token is required for all Asuras routes. Do not put it in a URL or share it. See [local API](../local-api.md) for the V1 server and authentication.

- `GET /v2/asuras/capabilities` and `GET /v2/asuras/tools` report available capabilities and tool descriptions.
- `GET/POST /v2/asuras/agents`, `GET/PATCH/DELETE /v2/asuras/agents/{id}` manage agents. Delete requires a preview token and confirmation.
- `POST /v2/asuras/tasks`, `GET /v2/asuras/runs`, `GET /v2/asuras/runs/{id}` manage tasks.
- `GET /v2/asuras/runs/{id}/events?after=SEQ` streams events using server-sent events. Reconnect with the last received sequence.
- `POST /v2/asuras/{operation}` exposes the shared operation service. This includes enablement and reviewed actions. Use the same confirmation and digest requirements as the desktop.

## Development

```sh
cargo test --workspace --locked
cargo build --release --workspace --locked
cd apps/desktop
npm ci
npm run build
cargo check --manifest-path src-tauri/Cargo.toml --locked
```

The schema migration is additive and takes a consistent backup of an existing database before upgrading. Consult the ledger before making release or hardware compatibility claims.


## Local evaluation

Run the opt-in evaluation with an installed local model and runtime. It creates a temporary synthetic workspace and may take substantial inference time.

```sh
./Vijaya asuras call benchmark.run --data '{"confirm":true}'
```

An optional `model` field selects an installed variant ID. The JSON result identifies the model checksum, host, runtime configuration, per-case outcome and timing. Ten normal cases and the injection case use local inference for reporting. The remaining cases exercise deterministic services, policy checks and simulated faults. Review failures and physical-host evidence separately. The benchmark result alone does not certify a stable release.


## Pages, templates and connections

Use Pages to create agent-private documents with immutable revisions, comments, artifact refresh and Markdown copying. Use the block editor to add, reorder and edit content. Tables have row and column controls, checklists have completion controls, and charts show positive and negative bars alongside their exact values. Download a selected page revision as DOCX. Charts export as data tables, and comments remain in the local workspace. Link a Page to a routine owned by the same agent to create a new revision after each successful routine report. Unlink it to stop refreshes. Pages can contain headings, paragraphs, code, checklists, tables, charts and status entries.

Use Templates to export an agent profile and selected approved procedures as a portable JSON package. Import creates a new agent and draft procedures for review. Packages include checksums and license metadata. Checksums establish integrity, not publisher identity. Credentials, conversations, memory, grants and routines are excluded.

In Connections, create a vault with a passphrase of at least 12 characters. Keep it safe because it cannot be recovered. Save a fine-grained GitHub token under `github` with read-only Issues permission for the intended repositories. Enable online Asuras access, then authorize each owner/name explicitly. Issue reads are user initiated and are not available to the model as a task tool. GitHub OAuth is not implemented. The vault unlock is limited to the desktop process and expires after inactivity. Full backups contain the encrypted vault. Restore disables network access and revokes repository grants.
