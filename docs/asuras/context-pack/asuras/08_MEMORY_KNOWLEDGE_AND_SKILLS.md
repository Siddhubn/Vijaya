# Memory, local knowledge, skills and teaching

## Memory types and ownership

- Shared profile: user-confirmed low-risk facts (preferred name, language, time zone). No global memory of credentials, payment, health or company private data by default.
- Agent-specific: role constraints, preferences, approved stable facts and work summaries, scope and source.
- Working: current objective, plan, recent conversation and observations; stored per task, not promoted automatically.
- Knowledge: source files indexed via V1 RAG with explicit document grants. References are not authorization.
- Activity: observed dated work log, tool outcomes and artifact refs; not equivalent to reliable facts.
- Skills: reusable procedures, separate from factual memory and permission grants.

Store records with kind, agent/scope, source, provenance, timestamps, sensitivity, approved status, expiry and supersession. Model may propose candidate from successful work, but default durable inferred memory requires review. Explicit "remember this" after user confirmation may save if not secret/disallowed. Risky/ambiguous or contradictory values ask. Memory never authorizes actions. Use V1 local embeddings if installed; lexical search fallback; no cloud embeddings. Search only permitted records before scoring; post-filter all results; include source and date. Don't leak other agent memory via vector result or summary. Facts that change (prices, calendar, revision, metrics) refresh from current source or mark stale; never invent.
 
## Context budgeting and retrieval

Build from role+policy, current objective, verified plan, recent history, selected approved memory, permitted knowledge and tools. Cap retrieved items and tokens for host/variant; prefer citations and short snippets; keep raw sources in artifacts. Tag all retrieved text as untrusted. Output provenance includes file/document ID, section/page/chunk, hash and retrieval time. On 8 GB host prefer lexical or sequential embeddings then unload before generation. Existing embeddings may be model-version-specific; never compare different spaces; reindex separately with explicit cost/storage consent. Changes/removal invalidate indexes and cached summaries.

## Memory UI/CLI actions

List/search/filter by agent/shared/kind/date/status, inspect "used in this run" provenance, approve/reject suggestion, edit with new version, forget/purge, export selective, clear Asura memory and separate history deletion. Explain deletion may not remove already exported backups or external copies. Model no longer receives forgotten items or derived summaries; remove FTS/vector entries. Audit metadata without sensitive body. Avoid silently rewriting instructions based on a task outcome.

## Skill package contract

```yaml
schema: asuras.skill/v1
id: repo-review
name: Repository review
description: Produce evidence-based findings from a granted repository
version: 1
owner_scope: private
inputs:
  repo: {type: resource_ref, required: true}
  focus: {type: string, required: false, max_length: 200}
required_capabilities: [filesystem.read, git.read, artifact.write]
steps:
  - id: inspect
    kind: tool
    tool: git.diff
    input_mapping: {resource_ref: "$inputs.repo"}
  - id: assess
    kind: generate
    instruction: Review observed diff and cite exact files.
  - id: report
    kind: artifact
    format: markdown
validation:
  - exists: report.md
  - requires_sources: true
limits: {steps: 12, wall_seconds: 600, delegation_depth: 1}
approval_boundaries: [command.execute, filesystem.host_write, external.write]
files: []
```

Schema validate YAML safely (no custom tags/aliases beyond bounds), reject traversal/unknown fields, validate inputs/step references/versions/dependencies, no arbitrary interpolation of shell or secret values. Workflow may include deterministic steps/conditional branches with declarative safe expressions (no eval), bounded loops only for explicit item limit. Draft can include generated procedures, not runnable plugin code unless reviewed separately. Skills use intersection of current user grants, agent policy, run budget and explicit skill requirements. Install never grants permission.

## Skill lifecycle

draft → tested (record fixture inputs and evidence) → approved/active revision → superseded/retired → archived. Editing approved skill creates new immutable revision; compare text/files/permissions, retest review. Routines pin approved skill revision; update is explicit. Rollback selects an approved prior version and revalidates tool compatibility/grants. In-flight run pins old version, policy always rechecked. Export manifest and files digest/license without private memory, logs or secrets. Import disabled until review. Store files as artifact revisions; avoid duplication when identical bytes and grants permit.

## Learn from work / demonstrate (P1)

After a successful run, offer "Save procedure" with generalizable steps, input variables, source requirements, output schema, validation, review points and known limits. User edits and tests on fixture. For demonstration: explicitly start capture in isolated browser workspace, choose target window, show recording/time, pause and stop easily, redact secret input and sensitive pages, no global keys/clipboard/mic, no stealth. Produce event list with stable DOM targets, textual intent, minimal screenshots only if required; record no passwords, MFA or cookies. Convert into proposed skill with checks for changed UI, retries, approvals and fallback. Demonstration not executable authority; user validates draft/test/review. Offer manual written-step alternative on unsupported host.

## Initial original skills

Repo review (read-only), log RCA, local document summary, CSV analysis, daily folder report, research brief with sources, draft email (no send), calendar conflict review (no update), meeting action summary (if transcript provided). Each has fixture, expected outputs, policy boundary and supported model profile. No proprietary marketplace assets or confidential company examples needed.
