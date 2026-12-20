# PortaLLM V2 PRD — Asuras

**Product:** PortaLLM / Asuras  
**Document status:** Proposed implementation baseline, V2.0  
**Date:** 20 December 2026  
**Audience:** Product owner, Cursor implementation agent, software engineers, QA and release maintainers  
**Predecessor:** PortaLLM PRD (V1, unchanged) and PortaLLM Context Pack v1.0.0  
**Delivery:** Additive feature module, not a separate AI product or replacement runtime.

## 1. Executive summary

Asuras are persistent, task-oriented local AI teammates within PortaLLM. A user can give an Asura a name, role, instructions, memory, approved tools and workspace; assign an objective rather than a single question; watch it perform bounded multi-step work; approve sensitive operations; and receive an inspectable deliverable. Asuras can work together, learn reusable procedures, and run user-enabled routines while PortaLLM is running on a suitable host.

The same models already imported and configured through PortaLLM V1 are the reasoning engines. An Asura is an agent configuration and persistent state, not a separately trained LLM, model download, subscription or cloud account. Multiple Asuras may share a loaded model without sharing private context or unrestricted permissions. The user can move the removable drive to another supported machine and resume safe work after hardware re-detection.

**North star:** One portable AI drive, multiple specialist teammates, one shared local inference infrastructure, user-controlled actions and durable work.

## 2. Reference and product differentiation

The functional reference is **Grok Bot**, the proactive agent product distinct from the general Grok chat app. Public documentation describes named teammates, memory, connected apps, persistent computer access, collaboration, skills, scheduled/event-driven jobs, approval checkpoints, mobile/workplace access, and deliverables. Asuras is an original local-first implementation of corresponding workflows, not a copy of Grok's visual identity, proprietary code, characters, service, model weights or exact product UI.

Sources reviewed on 20 December 2026:
- https://docs.grok.com/grok-bot/overview
- https://docs.grok.com/grok-bot/how-grok-bot-works
- https://docs.grok.com/grok-bot/skills-routines-and-automations
- https://docs.grok.com/grok-bot/initiative
- https://grok.com/product/bot/changelog
- https://help.x.com/en/using-x/about-bot

The reference is a changing service. The accompanying parity matrix covers documented capability families, including features deliberately adapted or deferred. It does not guarantee every third-party integration or cloud-only feature, model intelligence, latency or release-note detail.

## 3. Relationship to V1

V1 remains authoritative for model discovery and import, source verification, hardware/resource profiles, runtime configuration and lifecycle, portable storage, existing conversations, GUI/CLI/API, local knowledge/RAG, multimodal capabilities, offline mode, diagnostics, backup, security and packaging. Reuse Rust, Tauri 2 + React/TypeScript, Axum, Tokio, SQLite, llama.cpp and existing adapters when present. Inspect actual repository before assuming that the planned V1 implementation exists or matches the reference docs.

- V2 MUST NOT duplicate model storage, replace the V1 chat UI, create a second independent inference server, require Ollama or external AI API, or invalidate V1 data.
- Add tables, service interfaces, routes, CLI subcommands, settings and navigation behind an Asuras feature flag. Old conversations remain ordinary chats. No automatic conversion.
- V1 local-only defaults remain unchanged. V2 network use is an explicit extension: separately enabled online tools may retrieve information or perform user-authorized data-service operations. No cloud LLM, cloud embeddings, remote agent inference, hidden uploads, telemetry or silent connectors.
- Existing PRD restrictions on sending private data outside the machine remain the default. Connector transactions may transfer **only** the specific data necessary for an explicitly approved destination and purpose; show preview and data flow. Strict offline overrides all networking by agents.
- No mandatory account or server. No OS formatting, partitioning, boot alterations or global installation by default.

## 4. Goals and success metrics

1. Named persistent agents that perform real tasks with verified results instead of pretending to perform work.
2. A safe, shared inference queue that supports an 8 GB RAM, CPU-only supported host with a compatible lightweight tool-capable model and bounded contexts.
3. More capable hosts can increase context, offload to GPU, and run eligible tools concurrently without duplicating weights.
4. Durable jobs, memory, skills and outputs survive app exits and changes in mount paths/hosts.
5. Explicit plans, activity, audit, user takeover and reliable pause/resume.
6. User-facing workflows work through GUI, CLI and local API.
7. Online features are optional and isolated; offline tools and existing files work without internet.

Proposed measurable release gates (not measured performance claims): 100% of mandatory-approval fixtures halt before side effects; zero unauthorized outbound connections during offline tests; 100% passing V1 migration/rollback and ordinary chat regression suite; at least 90% of a curated, deterministic 30-case local task benchmark completed or correctly blocked on a declared supported model/host; zero unreported external effects in interruption replay fixtures. Report model, runtime, host, dataset and failures. Performance targets are specified in the resource and test docs; no universal speed promise.

## 5. Users and supported environments

- Developer: repository inspection, tests, read-only database and API investigation, logs, documentation, proposed changes.
- Student/researcher: local documents, cited research, summaries, notes and study material.
- Personal productivity user: files, plans, calendar summaries, reminders, inbox drafts.
- Knowledge worker: reports, spreadsheets, presentation drafts, research, project status, dashboards.
- Advanced operator: multi-agent jobs, skills, custom MCP plugins, scheduled and event routines.
- Team/self-hosted administrator (later): controlled shared agents, roles and audit.

V2 inherits V1 Windows x64 and Linux x64 support; macOS/ARM follow V1 roadmap. Support USB flash, external disks/SSD, SD and microSD via built-in readers or adapters if the mounted volume is writable, stable, large enough and runtime is supported. No guarantee for arbitrary old CPUs, locked-down machines or read-only volumes. Unsupported driver, insufficient free RAM, disk or incompatible model should produce a usable status/recovery screen, never a crash.

## 6. Scope and delivery priorities

**P0 (V2.0 core, required):** agent CRUD, primary agent, private context/role, local chat and task runs, same-model broker, resource budgets, tool registry, approved file workspace and read-only operations, safe restricted command execution on supported isolation, structured plan and activity, approvals, cancellation, artifacts, editable memory, reusable skills, time/file-trigger routines, local notification inbox, bounded sequential delegation, GUI/CLI/API, migrations, audit and portability tests. Online opt-in read-only web research with citations is a core connector where available; strict offline remains default.

**P1 (V2.1, capability expansion):** richer group collaboration, vetted API/MCP integrations, Gmail/Calendar/Drive and equivalent Microsoft/Slack/Notion/GitHub connectors (prioritized by actual API availability), isolated browser workspace with live observation and takeover, secure sign-in/vault, event and authenticated webhook bridges, voice input/output/live dialogue with locally installed components, demonstration-to-skill, Pages/reports/dashboards, workflow builder, template import/export and preview, proactive suggestions, richer artifact rendering.

**P2 (V2.2+, advanced/conditional):** local app builder/preview, authorized desktop UI automation, meeting participation, notification channels and mobile companion over authenticated user-owned host, cross-device and team sharing, user-managed always-on host, additional adapters (Teams, X, email-to-agent, social monitoring, phone calls, password manager integrations), advanced workflow parallelism and enterprise policy. This scope is planned, not promised by P0. Individual providers can require accounts, permissions, payment or unavailable features. No automatic purchase or payment credentials automation; prepare orders and hand final transaction to the user. No cloud computer fallback or cloud inference. Image/video generation requires separate optional compatible local media runtime/model; same chat model cannot magically generate media.

## 7. Functional requirements

Priority and stable IDs are normative. Companion technical specs include acceptance details and failure states.

### AS-01 — Agent identity and lifecycle (P0)
Create, duplicate, edit, archive, restore and delete Asuras. Set name, original avatar/color, purpose, standing brief, tone, language, boundaries, starter requests and model selection mode (inherit active/recommended or pin installed variant). Create via form or chat draft. Set one primary Asura; starter templates are editable. Each Asura has its own profile revision, conversations, memory, skills assignments, tools, routine definitions, permission scope and artifact references. Archival disables triggers; deletion preview lists affected items and does not delete shared models. No arbitrary agent-created bots without user confirmation.

### AS-02 — Unified local model routing (P0)
Reuse V1 model registry, capability engine, runtime and streaming. No new model required when installed variant satisfies agent capabilities. Separate logical contexts, tool schemas and KV sessions; single active model by default; queue multiple requests; prefer compatible role model only when user-selected and memory permits. Re-evaluate available RAM/VRAM and task capability at startup and before generation. Handle tool-call support by verified adapter or schema-constrained JSON fallback. If unsupported, offer chat-only or approved manual workflow, or recommend compatible installed model. Never silently change model mid-side-effect. Record model/version/backend per step, fallback reason and evaluation result.

### AS-03 — Chat, assignment and steering (P0)
Send messages, paste links, attach files/images, mention Asuras/skills/routines, reply to prior messages, search, regenerate safe text, export and continue. Distinguish chat response, proposed plan, running task, question, approval, artifact, failure and completion. User can send additional instructions while run is active; version objective and interrupt/replan only at safe boundaries. Ask concise clarifying questions if inputs or permissions are missing. Do not treat chat text such as "yes" as approval unless the UI/CLI/API resolves one exact pending action and displays its binding.

### AS-04 — Agent execution and planning (P0)
Turn an objective into bounded structured steps, choose allowed tools, validate arguments, execute via policy broker, observe result, update plan, verify actual objective and return a result with sources and outputs. Distinguish plan-only from execution and dry run from real effects. Bound steps, tokens, time, calls, recursion, retries and artifact bytes. Pause for input, unavailable model/tool or permission. Resume safely from durable checkpoint. No infinite agent loops, invented tool results, fabricated web citations or success without evidence.

### AS-05 — Workspace and real tools (P0/P1/P2)
Each Asura has scoped workspace; shared folders require explicit grants. P0: browse/search/read permitted files, create and edit staged workspace copies, diff, checksum, parse PDFs/text/CSV/code, local retrieval, calculation, Git status/diff/log, verified command/test helpers, artifact generation. P1: isolated browser profile, website/source retrieval, downloads, forms, live computer activity, user takeover, persistent authorized login where supported. P2: optional isolated desktop/VM apps, explicit screen-region capture, selected-window reference and documented capability availability. Never use host desktop as unrestricted computer. Default deny arbitrary shell, outside-root file access, privilege elevation, device writes or untrusted executable installation. Harden browser against SSRF, injection and credential theft. Manual user login, CAPTCHA, MFA, final purchase and irreversible actions are not bypassed.

### AS-06 — Tools, plugins and connectors (P0/P1)
Register built-in and custom tools through one typed registry. Each tool declares schema, capabilities, side effects, access scope, timeouts, retry class and required approval. Use local MCP (stdio) and optional explicitly authorized remote MCP/HTTP/API adapters; verify manifests and versions, review tool changes and restrict process/network access. Custom plugin/skill development creates a staged reviewable draft, security scan and tests, then requires explicit install. Prefer structured connectors over GUI automation. Credentials isolated from model prompts and ordinary storage. Online capabilities disabled until user enables destination and account scope.
Reference service families: files/drives, docs/spreadsheets, calendar/mail, team chat, issue trackers/code repositories, notes/CRM, approved data APIs, web search, team notifications. See integration matrix; not all providers are required for P0.

### AS-07 — Persistent memory and learning (P0)
Keep user-approved shared profile facts, Asura-specific preferences and rules, task history, explicit memory records, knowledge references and dated summaries. Provide remember/correct/forget, inspect sources, search, edit, export, reset, expiry and visibility. Inferred durable facts are suggestions (default review); no secret retention. Memory cannot grant permissions or override policy. Distinguish current facts from stale observations and inspect authoritative source for fresh data. No training or fine-tuning implied. Portable memory follows device; host credentials remain separately scoped.

### AS-08 — Collaboration and delegation (P0/P1)
User can assign work to multiple Asuras via leader and specialist agents. P0: sequential bounded subtask handoff with explicit goal, inputs, artifact references, deadline, return contract and permission intersection. P1: groups, @mentions, branch work, review/merge, bounded parallel independent tools and shared artifact revisions. Distinct agent context; no implicit memory/credential sharing; parent cannot confer permission it does not have. Deduplicate handoffs, cap depth and fan-out, detect cycles. Show attribution, dependency graph, failures, approvals and consolidated result. Direct messages and work queues persist.

### AS-09 — Skills, teaching and versioning (P0/P1)
Create reusable skill from successful run or written instructions. Include description, inputs, steps, decision/validation rules, outputs, dependencies, resource limits and permissions. Draft, preview diff, test safely, approve version, attach files, assign to one or more agents, pin version in routines, export/import and roll back. Skills are untrusted procedural content, not executable privilege. P1: teach by explicit recorded browser interactions or steps; redact credentials/sensitive screens; do not collect global activity, clipboard or mic without consent; user reviews learned draft and tests before activation. Never auto-install code captured in a demonstration.

### AS-10 — Routines, triggers and proactive suggestions (P0/P1)
Create manual, once, interval, calendar/cron and bounded file-watch routines. Include owning agent, skill version, inputs, schedule/time zone, limits, misfire handling, write policy, expected output, enabled state, next run, dry run/test and history. Pause/resume/edit/delete. Event adapters (mail, PR, calendar, message, webhook, data change) P1. Persistent trigger cursor and dedupe; debounce, cooldown, bounded retries, no event feedback loop. Routine drafts may be suggested in chat; no auto-enablement or scope expansion. System may propose renewal of failed connector or routine simplification; user confirms. Jobs run only when an authorized host/device is active; offline networks and sleep show blocked/missed states, not pretend 24/7 operation.

### AS-11 — Approvals, controls and safe handoff (P0)
Deterministic policy checks every tool call, with deny > mandatory approval > ask rule > scoped allow > default deny. Model risk assessment may escalate, never relax. Present exact action, target/account, preview/diff, sensitive fields redacted, intended data recipients, risk, expiry, one-time grant, approve/deny/edit. Bind grants to action hash, agent, run, policy revision, target, expiry, nonce and input digest. Changes invalidate grant; revalidate immediately before effect. Writes outside isolated staging, sends, public posts, access changes, deletion, execution/install, credential use and external state changes require appropriate user approval; certain prohibited operations remain blocked. Stop all / pause / cancel / revoke are independent of model. No preapproval of unknown future destructive actions.

### AS-12 — Artifact library, Pages and work products (P0/P1)
Produce tangible files with manifests: Markdown, JSON, CSV, TXT, code/diffs, reports, source-linked tables; where optional verified exporters exist PDFs, DOCX, XLSX, PPTX and media clips. Preview, open, copy, export, download, attach to other tasks and inspect provenance/version/hash. Never label text as a generated office file. P1 editable local Pages for living briefs, tables, trackers and dashboards with revisions, comments, sources and routine refresh. Render safely, no executable markup from model. P2 local web-app prototype builder with sandboxed preview and approved export/publish; no default external hosting or automatic public link.

### AS-13 — Multimodal, voice and accessibility (P0/P1)
Reuse V1 multimodal support and local attachment/document parsing. Vision only with supported model/projector; show unavailable otherwise. P1 local microphone dictation, editable transcript, voice notes, playable response, read aloud, interruptible voice chat with explicit mic permission, clear capture state and stop; use optional vetted local STT/TTS packages, not a cloud speech API. ASR/TTS are not LLM replacements, may require separate files and resource budgets. Text alternative always available. P2 meeting/audio integrations conditional on consent and policy. UI keyboard accessible, scalable, high contrast, reduced motion and no-only-color states.

### AS-14 — Background service, notifications and channels (P0/P2)
Application supports foreground tasks and opted-in background runner while local host is awake, drive present, daemon healthy and unlocked as required. Display running/queued/paused/attention states, tray control where supported, unread/action inbox, local notifications, quiet hours and actionable links. Shutdown/eject stops new admission, drains/checkpoints and leaves no worker accessing device. P2 optional authenticated LAN/VPN/mobile client and approved external channels (Slack/Teams, mail, X); no public exposure or remote execution by default, no external wake guarantee. External replies confirm identity and policy; dedupe incoming messages and ensure local authorization before actions.

### AS-15 — Vault and sign-in (P1)
Secrets never appear in prompts, chat, skill source, ordinary logs, screenshots or exports. Store references in DB; OS credential store for host-bound secrets or separately unlocked encrypted portable vault with audited crypto library, revocation/lock, scoped connector identities and secure input/handoff. User enters credentials in dedicated form or browser directly; mask them from observation and recorders. OAuth uses provider-supported flows and explicit scopes. No cookie/password extraction or reuse of another agent's login without explicit grant. Portable lock on removal; lost passphrase cannot be silently recovered.

### AS-16 — Portability, reliability and performance (P0)
Same device on second supported machine detects mount path and host capability, reopens data, leaves running/unknown external effects interrupted, revalidates grants, model and host-specific mappings. Single writer daemon and device lock, durable DB states, safe atomic artifact writes, limited writes/updates to flash, storage margin, schema migration/backups, no hard-coded drive letter. Graceful safe-eject, low RAM fallback and recovery. Never promise zero corruption after sudden removal. FAT32 single-file limits, exFAT no POSIX ACL assumptions, OS noexec and read-only media get explicit handling.

### AS-17 — Template ecosystem and team extension (P1/P2)
Local curated templates and importable Asura/skill packages with manifests, licensing, versions, signatures/checksums and permission preview; no secrets, private chat or raw memory by default. Optional online registry for approved downloads only. P2 private team/self-hosted workspaces, roles (owner/operator/viewer), access controls, membership lifecycle, resource limits, policy management and audits. Shared agents and files require explicit grants; no implied access to personal data. Never connect to Grok or use its marketplace assets as implementation dependencies.

### AS-18 — Administration, audit and diagnostics (P0)
Expose health, job history, tool calls and sanitized results, source evidence, approvals, changes, resource use, model/backend, event triggers, errors, log export, scoped permissions, credentials status (not values), version and backup/restore. Record observable events, plans, evidence and concise reason summaries; do not require display of private chain-of-thought. Provide retention and deletion controls, clear logs vs private transcripts, metrics local only. Maintain feature status per capability and host, do not present unimplemented tools as working.

## 8. User journeys

1. Insert supported USB/SD, launch existing PortaLLM, detect device and host, open Asuras, create named agent from blank/template, confirm tools/permissions, reuse active model and submit task.
2. Ask developer Asura to inspect a permitted sample repository. It proposes plan, reads and analyzes, uses approved tests, creates patch/report in workspace, shows diff and sources. Applying patch to host repo is separate approval.
3. Research Asura reads local files offline and generates a source-linked summary. Online web mode asks domain/data access consent before fetching; source results clearly labeled untrusted.
4. Primary Asura delegates source review and report creation to two specialist agents; on 8 GB host the calls queue sequentially under one model. It merges verified outputs, no shared memory by default.
5. After a task succeeds, save skill, inspect change, test on sample, create weekday routine with time zone and preview. While host off missed run recorded at next startup; no auto-replay destructive side effects.
6. Connect calendar/mail using secure UI, search permitted data, draft response, present exact recipients/content and wait for approval to send. Offline queues or blocks without sending.
7. Disconnect storage safely, move to second PC, resume pending local tasks after rechecking host and tool permissions; uncertain writes require reconciliation.

## 9. Experience and quality expectations

A visually original workstation with an Asuras directory, agent desk (chat + plan/activity + workspace), work queue, approval inbox, routines, skills, memory, tool connections and resource panel. Use native forms, accessible focus, meaningful status and consistent design with V1. Avoid copying reference layout or branding. Show active device, offline/online mode, model, task status and resource limiter consistently. Every long operation reports stage/progress when measurable, with cancel/recovery. Include empty/no model, low RAM, permission-denied, unsupported tool, missing drive, credentials locked, network blocked, model unavailable, interrupted and blocked states. Users see what happened, impact, and next action.

## 10. Non-functional requirements

- Local inference and embedding enforceable at runtime, no remote AI endpoints or model proxy fallback. DNS/HTTP only from separately permitted adapters; offline tests prove no agent egress.
- 8 GB total memory is an eligibility target, not guarantee: measure available RAM and leave host reserve. P0 use one loaded model, bounded context and queue. Don't let tool subprocesses exhaust RAM/disk/CPU.
- Explicit supported OS/backend matrix; no silent driver/OS changes or elevated execution. Isolate commands/browser; unsupported isolation means disable action.
- Use SQLite versioned migrations and portable relative paths. Stage/checksum artifacts; verify DB before recovery. Distinguish model-generated statements from observed tool outcomes.
- Privacy: minimize data, local logs, encryption optional but mandatory for portable vault, no hidden screen capture/recording, explicit network opt-in. No account requirement for offline.
- Reliability: effect journal, idempotent operations, reconciliation when uncertain (no exact-once promise across external services); retries limited; preserve state on crash/exit; safe eject.
- Security: least privilege, prompt-injection defense, deny dangerous host privileges, auth/CORS/CSRF, versioned grants and revocation, untrusted files/tool outputs isolated, supply-chain review.
- Accessibility and internationalization: keyboard navigation, accessible labels/focus, text-only alternative, locale/time-zone handling, Unicode filenames and language selection. 
- No expensive benchmarks on flash without opt-in. Show actual measured capability/latency rather than advertised estimates.

## 11. Release gates and acceptance

P0 cannot be marked complete unless:
- exact V1 original files preserved; existing model registry/chat/history work unchanged after V2 migrations;
- at least two differently configured Asuras use one installed local model and maintain distinct memories;
- sample task uses actual tools and returns file with checksum/provenance; malformed output blocked; unauthorized read/write/exec denied;
- scoped file/test execution works within supported isolation, denies escape and arbitrary privileges; invalid approval and expired/replayed approval blocked;
- run state, events, outputs and approvals survive restart; repeated external effect is not blindly replayed;
- create skill from task, review and run; schedule/test/pause routine; file event dedupes; missing host records missed event according to policy;
- bounded delegation and human-in-the-loop works on 8 GB class host; unsupported model produces actionable fallback; no cloud inference even online;
- GUI, CLI and API use common services; offline regression passes with network unavailable; safe removal/mount change/recovery exercised;
- real Windows/Linux hardware/media tests plus security fixtures, regression and benchmark evidence documented. Do not claim universal device support.

P1/P2 have separate gates in roadmap. No fake success, placeholder buttons or untested "full parity" claims. Use feature flags until implemented and verified.

## 12. Out of scope and decisions requiring confirmation

- Cloud LLMs, cloud-hosted agent compute, mandatory subscriptions, proprietary UI/assets, arbitrary privileged actions, stealth monitoring, unsolicited mass messages, automatic payments or unsafe bypass of authentication are excluded.
- Optional online data services and shared teams/remote access require user-provided credentials, legal/organizational permission, security review and provider availability; private employer data stays local unless owner authorizes exact transfer.
- Baseline assumes existing V1 planned Rust/Tauri/Axum stack; actual repo inspection may reveal changes. Any adjustment must be documented with migration/compatibility rationale.
- Startup/background behavior is manual/opt-in; cannot run while removable media is absent or host off. Optional user-owned always-on host requires explicit setup and is not baseline.
- Proposed timings, resource defaults, priorities and connector coverage are engineering defaults to validate in real tests, not measured results.

## 13. Companion context pack

The Asuras V2 context pack contains the unchanged V1 baseline, this PRD, source/feature mapping, architecture, lifecycle, hardware/model broker, schemas and migration, tools/workspace, security/vault, memory/skills/routines, connectors/browser, collaboration, artifacts/Pages, voice and channels, UI/UX, API/CLI, packaging/recovery, tests, phased roadmap, traceability, ADRs and Cursor implementation rules. Begin with README and PRD, then inspect V1 code and implement in verified vertical slices.
