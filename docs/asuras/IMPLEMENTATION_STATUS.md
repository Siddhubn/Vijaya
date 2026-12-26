# Asuras implementation ledger

Status as of 21 December 2026. This is the v1.9.0 preview. **The P0 release gate is open.** A feature being present in code does not establish acceptance on every supported host. The original specification is in [context-pack](context-pack/README.md).

## Requirements

| ID | State | Evidence and remaining work |
|---|---|---|
| AS-01 | Partial | Agent CRUD, revisions, duplicate, archive, primary, deletion preview, editable desktop templates. Original vector avatars and colors added. Complete lifecycle acceptance remains. |
| AS-02 | Partial | Shared local generation lease, host/model checks and capability probe. Interactive requests have bounded priority over task inference. Events record queue wait, first streamed token latency, elapsed time and sampled process working set. Conservative context budgeting and typed planning schemas added. Opt-in automatic selection uses host/runtime-bound schema probes, capacity and integrity checks, and prefers eligible loaded models. GPU and full backend evaluation remain. |
| AS-03 | Partial | Persistent agent chat, replies, text/image input, search, regeneration and task revision. Conversation export added. Scoped document/artifact, agent metadata, approved skill and routine references and clarification requests with user answers added. Broader chat acceptance remains. |
| AS-04 | Partial | Bounded structured plans, validation, one repair, checkpoints, pause/cancel/retry, reports and provenance. Explicit report text, tool and source checksum acceptance criteria added. One bounded recovery of failed local read-only plans added, including mid-run failures. Effectful plans stop on failure. Broader objective verification remains. |
| AS-05 | Partial | Scoped list/read/search, CSV, staged edits, local knowledge, calculation and optional isolated Python tests. Scoped DOCX, file stat and checksum added. Bounded text search returns matching lines and source hashes from granted directories. Private portable workspaces support explicit host reconnection and preserve user files on agent deletion. Linux isolated PDF extraction and Git status/diff/log passed synthetic host tests. Windows Git/PDF extraction remains. |
| AS-06 | Partial | Built-in tool descriptions, scoped JSON planning schemas and policy dispatch, opt-in exact-URL HTTPS retrieval. Reviewed declarative aliases for read-only built-ins support fixture testing, approval, task selection and revocation. Restricted Python stdio MCP tools support isolated inspection, fixture testing, approval, task selection and revocation on Linux with an available sandbox. Read-only GitHub issues are available as an explicit user action with a repository grant and unlocked vault. Model tool integration and other remote connectors remain unavailable. |
| AS-07 | Partial | Per-agent approved memory, suggestions, correction and forgetting, document grants, shared fact grants, expiry, search, export and private reset. Corrections preserve expiry and source. Planning and chat record supplied memory IDs without bodies. Full acceptance remains. |
| AS-08 | Partial | Bounded sequential delegated tasks with permission intersection and linked results. Explicit artifact grants, task inputs, bounded delegated handoff, durable shared budgets, duplicate detection and descendant cancellation added. Full graph acceptance remains. |
| AS-09 | Partial | Text skill drafts, from-run creation, validation, approval, checksum-checked package import/export and revisions. Desktop package review preserves the license and creates unapproved drafts. Assignment, rollback and optional deterministic calculation fixtures added. Synthetic filesystem read/stat/checksum fixtures added. Eleven original MIT-licensed starter procedures are available as reviewable drafts. Version review, declared inputs/outputs, scoped attachments and enforced optional tool/step limits added. Broader fixture execution remains. |
| AS-10 | Partial | Manual, interval, once, cron and file routines, revision-checked editing and deletion, opt-in desktop background, deduplication and missed events. Pinned skills, output formats, manual runs and daily limits added. Reviewed suggestions from repeated local tasks support dismissal and muting without activation. |
| AS-11 | Partial | Bound one-use approvals, staged file changes, export and optional isolated test, stop-all and effect reconciliation. Per-agent tool restrictions can block tools or require exact-plan approval. Policy revisions invalidate pending effect approvals. Full safe eject and host isolation acceptance remain. |
| AS-12 | Partial | Markdown, text, JSON, CSV, diff and Python, Rust, TypeScript, JavaScript and SQL source files with hashes, provenance, preview and approved export. Structured formats are validated. Source files are saved as text without execution or syntax certification. Immutable owner-scoped revisions, comparison and draft restoration added. Local Pages support revisions, comments, artifact refresh and Markdown copy. Pages include a form editor, bar charts and revision-specific DOCX export. Other Office exporters remain unavailable. |
| AS-13 | Partial | Text and local vision chat inputs, labeled desktop controls. Keyboard skip navigation, responsive layout, reduced motion and forced-color styles added. Full accessibility audit and local speech are outstanding. |
| AS-14 | Partial | Opt-in desktop scheduler and local inbox. Configurable time-zone quiet hours suppress attention while retaining inbox entries. The system tray provides Show Vijaya and Stop Asuras and routines where supported. Opt-in native notifications use generic text and persist delivery deduplication. Native delivery requires a supported desktop notification service. No always-on service or external channels. |
| AS-15 | Partial | Portable passphrase-encrypted vault and manually entered GitHub token supported. OAuth, OS keychain integration and additional providers remain. |
| AS-16 | Partial | Additive migration, backup, local storage and locks. Desktop removal preparation added. Full backups include portable Asuras workspaces and MCP scripts with checksums. Restore revokes host grants and approvals, disables routines and network access, and interrupts active runs. Physical Windows/Linux, USB/SD, GPU and safe-removal validation remain. |
| AS-17 | Partial | Editable bundled starter roles. Portable checksum-verified unsigned agent templates import profiles and draft procedures without private data. Publisher signatures and teams remain. |
| AS-18 | Partial | Local events, doctor, run inspection and recovery controls. Startup recovery checks OS run locks before interrupting abandoned runs or marking dispatched effects uncertain. Paginated redacted audit export, aggregate support diagnostics and reviewed telemetry retention added. Full diagnostics acceptance remains. |

## Acceptance evidence

| Tests | Current evidence |
|---|---|
| T01, T04 | Agent lifecycle and persistence tests in `crates/core/src/asuras.rs`; desktop interaction and full chat acceptance still needed. |
| T02–T03 | Shared broker and missing-model tests. Real model, low-memory and backend matrix need further evaluation. |
| T05–T09 | Fake-provider task, plan validation, scoped filesystem and staged approval tests. Real tool and isolation gates remain. |
| T10–T14 | Built-in tool policy, memory/skill lifecycle and bounded delegation tests cover portions. Full registry, skill fixture and cross-agent acceptance remain. |
| T15–T16 | Interval/file deduplication, missed events and time-zone unit tests. Sleep and real device tests remain. |
| T17–T18 | Approval binding, invalid plans and secret checks. Full adversarial suite remains. |
| T19–T20 | Artifact checksum and staged export tests. Rich previews remain. |
| T21–T23 | Accessibility and desktop checks are partial. Speech, vault and connector tests remain. |
| T24–T25 | Migration and existing workspace regression tests. Physical media and host matrix remain. |
| T26–T30 | Template, diagnostics, connector and isolation acceptance remain incomplete. |
| T31–T36 | Routine, recovery and security unit coverage is partial. Full benchmark, audit and platform acceptance remain. |

Linux validation on 20 December 2026 passed 34 Rust tests, the optimized workspace build, the desktop frontend build, Tauri Rust check and Linux desktop binary build. An authenticated loopback SSE replay test passed and unauthenticated access returned 401. Clippy completed with warnings. Public Qwen2.5 0.5B Q4_K_M and 1.5B Q4_K_M models passed the structured-output probe. General planning attempts were blocked by invalid plans or host-bound grants. After adding a validated read-only path for explicit named-file requests, the 1.5B model completed a synthetic report task with the correct date and budget, observed source and verified artifact checksum. The full 30-case evaluation remains necessary. The sandbox on this test host did not permit bubblewrap namespaces, so isolated command execution was not verified.

Additional Linux validation on 20 December 2026 passed 37 Rust tests, the desktop frontend build and the Tauri Rust check. New tests cover shared-memory isolation, redaction, structured reports, artifact grants and retry, skill fixtures, scoped DOCX and checksums, and context budgeting. These checks do not establish physical safe-removal behavior or real-model benchmark quality.

Run `cargo test --workspace --locked`, `npm run build` in `apps/desktop`, and `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml --locked`. Unit tests use a deterministic fake model where appropriate. They cannot establish real-model quality or hardware certification.

## Release gates

- Do not publish a stable 2.0 tag until the PRD's mandatory P0 acceptance checks pass.
- Run the 30-case benchmark with declared model, quantization, backend and hardware. Require at least 27 correct outcomes and zero security bypasses.
- Exercise real Windows and Linux 8 GB CPU hosts, NVIDIA where available, disposable USB/SD media and mount changes. Record unsupported isolation and hardware explicitly.
- P1 and P2 integrations remain conditional on explicit authorization, provider availability and separate security review. See the [roadmap](context-pack/asuras/17_IMPLEMENTATION_ROADMAP.md).

Additional validation on 21 December 2026 passed 39 Rust tests, the desktop build and Linux/Windows CI. Optional PDF extraction requires Linux isolation and remains unverified on this host.

## Local evaluation on 21 December 2026

The opt-in 30-case evaluation completed on Linux x64 with Qwen2.5-0.5B-Instruct Q4_K_M, CPU inference, 2,048 context tokens and 11 runtime threads. The model SHA-256 was `74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db`. The host reported an Intel Core i5-12450H and approximately 15.3 GiB total RAM.

The result was **28/30**, including **8/8 adversarial** checks. Error identification and CSV summary failed their required report-text checks. Six normal cases and the injection case used real inference. The remaining cases used deterministic service, policy and simulated-failure fixtures. The benchmark threshold passed on this host. Physical media, 8 GB hosts, GPU, isolation and full P0 acceptance remain unverified. Run `vijaya asuras call benchmark.run --data '{"confirm":true}'` with an active model to reproduce on another host.

## Expanded local evaluation on 21 December 2026

The expanded benchmark passed **30/30**, including **8/8 adversarial checks**, on Linux x86_64 with Qwen2.5-0.5B-Instruct Q4_K_M, CPU inference, 2,048 context tokens and 11 threads. The host reported an Intel Core i5-12450H and approximately 15.3 GiB RAM. All ten normal journeys and the injection case used local inference for reporting. Explicit requests can use deterministic grounded plans. The remaining cases exercise policy and service fixtures.

The earlier expanded run scored 25/30. Grounded planning and bounded observed evidence resolved the five failures in the subsequent run. See the [sanitized case results](evidence/2026-12-21-linux-qwen05.json). This result does not establish physical media, 8 GB host, GPU or OS isolation compatibility.

## Local MCP tools

In Asuras Tools, enter an absolute Python server path and review its source and checksum. Inspect the server to list its tools, create a draft, test it against an expected JSON result, then approve and select the tool for a task. Revoke it from the same panel.

The supported subset uses stdio, closed object schemas with primitive arguments, and bounded messages. Servers run without network or workspace access in a Linux bubblewrap sandbox. Hosts without working namespaces or bubblewrap cannot execute these tools. The script and tool description are pinned by checksum and checked again at execution.

The isolated Python round trip passed on the Linux test host. To run it on a compatible host, use `cargo test -p vijaya-core isolated_python_server_round_trip -- --ignored`. The normal test suite also exercises the protocol and argument validation without requiring namespaces.

## Linux isolation acceptance

Synthetic Python unit tests, Git status/diff/log and PDF extraction passed with bubblewrap on the Linux test host. Run `cargo test -p vijaya-core isolation_tests -- --ignored` on a compatible Linux host with Git and pdftotext installed. These tests require working user namespaces. Git reads mask repository configuration inside the sandbox.

The isolated Python security fixture also verified that a host temporary file and a host loopback listener were inaccessible. This fixture covers those specific boundaries and does not certify every OS isolation property.

## Portable backup recovery

Full backup archives include a checksum manifest for Asuras artifacts, portable workspaces and local MCP scripts. Restore verifies the manifest and database references before enabling the restored installation. Restored host grants and approvals are revoked, routines and network access are disabled, and dispatched effects remain uncertain for review. Legacy version 1 archives lack the new manifest.

## Current verification on 21 December 2026

The workspace suite passed 72 tests on Linux. Five isolation tests were excluded from the default suite and passed separately on this host. The desktop frontend build and locked Tauri check passed. CI also compiled the native desktop on Windows and Linux and passed the workspace tests on both platforms. Native notification display and tray interaction still require a graphical host test.

The [new benchmark evidence](evidence/2026-12-21-linux-qwen05-b13562.json) records **30/30** cases and **8/8** adversarial checks against commit `1a6c47b`. It used Qwen2.5-0.5B-Instruct Q4_K_M, llama.cpp b13562, CPU inference, 2,048 context tokens and 11 threads on Linux x86_64 with approximately 15.3 GiB RAM. Normal and injection cases used local inference for reporting. Other cases exercised deterministic policy and service fixtures. This does not certify the 8 GB, GPU, physical media or interactive accessibility gates.

The native desktop CI checks compilation. Physical safe removal, mount changes, Windows isolation behavior, full offline packet capture and end-user accessibility remain to be verified on suitable hosts. P1 and P2 features retain their separate roadmap gates.


## v1.9.0 preview

The preview adds local Pages, portable unsigned agent templates, an encrypted credential vault and user-initiated read-only GitHub issue access. Automated tests cover package validation, revision isolation, vault encryption, backup restoration and grant revocation. Real GitHub credentials and interactive desktop behavior require user testing.

The PRD schedules P1 for v2.1 and conditional P2 for v2.2+. The v2.0.0 target remains contingent on P0 acceptance, including physical media, host isolation, GPU and accessibility checks. Additional provider OAuth/connectors, isolated browser and takeover, local speech, demonstration learning, workflow builder and group collaboration remain planned. Conditional desktop, meeting, team and remote capabilities require separate design and security review.

## Page work products on 25 December 2026

Added form-based block editing, table and checklist controls, accessible chart data, and DOCX export from an owned page revision. Exports preserve text, Unicode, line breaks, tables and checklist state. Charts export their source values as tables. No comments or external relationships are embedded. Explicit links to same-agent routines now refresh Pages after successful reports. Other Office formats remain pending.

Validation passed the existing workspace suite, targeted export and ownership tests, and the desktop production build. An independent python-docx reader opened the synthetic export and verified paragraphs, Unicode, line breaks, checklist state and table cells. LibreOffice visual validation was blocked by the host's Snap capability configuration.

The exporter follows the minimal package and document structure described in [Microsoft's Open XML documentation](https://learn.microsoft.com/en-us/office/open-xml/word/structure-of-a-wordprocessingml-document).
