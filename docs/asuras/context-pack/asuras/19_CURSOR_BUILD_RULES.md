# Cursor implementation rules and kickoff prompt

## Role

Implement Asuras as an add-on to the existing PortaLLM project. User owns product intent. Do not replace V1, copy proprietary UI, independently train/download a model, use a cloud inference API, or assume any planned feature exists. Read actual code and current PRD. Prefer smallest safe incremental change.

## Workflow for each task

1. Read baseline_v1/00_PRD.md, V2 PRD, architecture, roadmap and relevant subsystem docs. Resolve conflicts with product owner; hard privacy/policy constraints take precedence.
2. Inspect repository tree, git status/current branch, actual migrations, V1 interfaces/runtime and tests; preserve unrelated user changes.
3. Identify requirement IDs, reusable symbols, affected interfaces/schema, test cases and acceptance before edits.
4. Make concise plan, implement domain/persistence first, tool/policy adapters, tests, shared API/CLI, UI, diagnostics/docs. Avoid redundant abstraction/dependencies. Use existing styles/commands.
5. Run narrow unit/integration tests and real runtime smoke when available, then full regression at milestone. Never say tested when only inspected. Use synthetic fixtures and no real secrets/company data. Do not generate fake outputs or mark placeholder as implemented.
6. Report exact files, migrations/version, actual commands/results, flags/limitations, security impact, remaining scope. Update status tracker and ADRs.
7. Do not run broad destructive commands, auto-install unverified runtime/dependencies, change production, publish, commit/push or deploy without user request. No cloud calls for inference or embeddings. External data providers only within explicit allowed scope. Do not log raw credentials, prompts or confidential artifacts.
8. Stop when unsafe/unavailable, explain concrete prerequisite or ask minimal clarification. Do not use an unbounded autonomous loop in Cursor itself. Choose phased implementation to conserve context/credits.

## Copyable initial Cursor prompt

> Act as a senior software and AI systems engineer. Implement the Asuras V2 extension on top of my existing PortaLLM repository using the supplied context pack. Read the original V1 PRD and architecture as immutable baseline, then the Asuras V2 PRD and architecture, roadmap, security, schema and tests docs. The current repository is authoritative for real symbols/migrations; do not assume the implementation matches the plans. First inspect the project, existing feature status, actual model/runtime/service interfaces, Git status, existing tests and host constraints. Produce a concise compatibility audit and implementation plan mapped to AS-01..AS-18 and T-ID tests. Begin with the first unfinished P0 vertical slice only; preserve existing behavior, models and data.
>
> Asuras are persistent, proactive, tool-using local AI teammates with distinct profiles/memories using **the same installed PortaLLM local model/runtime**, one model lease by default, adaptive to 8GB+ supported PCs. Use V1 model registry, storage, hardware, GUI/CLI/API and local RAG. Enforce bounded plans, strict typed tool schemas, real tool outcomes, deterministic least-privilege approval broker, durable journal, checkpoint/recovery, scoped memory, skills, schedules, delegation and artifacts. No cloud LLM/embedding, no compulsory account, no hidden network, no automatic global install or unrestricted shell. Opt-in provider data tools are explicitly scoped; every consequential action requires exact review. Removable USB/SD/card-reader portability and safe eject remain mandatory. Background jobs run only while an authorized host/drive and runner are available; surface missed and uncertain states honestly.
>
> Work in small verified vertical slices. Implement real backend before UI, keep UI visually original and aligned with V1, no dummy functionality. Add additive migrations and backup, preserve V1 chats, use feature flags, write tests and diagnostics. Do not delete or modify the canonical PRD. Stop if a required unsafe capability cannot be isolated, and mark optional features unsupported. At the end of each slice provide changed files, requirement/test coverage, actual tests/commands/results, model/backend and host limitations, risks, next step. Update status tracker. Do not claim all planned V2.1/V2.2 capabilities complete; implement them after P0 gates and explicit direction. No unrelated refactoring or production deployment.

## Additional prompts

- P0 implementation follow-up: "Continue from recorded status; implement next smallest P0 vertical slice with AS/T IDs and regression tests. Do not restate entire context."
- Review: "Audit code against PRD, policy, same-model broker, path/secret safety, scheduler idempotency, portability and migration tests. Report concrete evidence and fixes without adding unrelated features."
- Connector: "Implement one selected provider adapter only after checking official docs and scopes; mock contract tests, opt-in and exact write approval. No plaintext secrets/remote inference. Leave unverified provider features disabled."
- Release: "Run actual supported OS/model/media checks and security suite, document untested matrix, package with licenses/hashes. Do not mark unsupported host as certified."
