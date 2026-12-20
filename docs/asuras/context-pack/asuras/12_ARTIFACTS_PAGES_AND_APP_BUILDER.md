# Artifacts, Pages and local app builder

## Product contract

Asuras' value is doing verifiable work. A chat answer is not proof of file creation. Deliverables should appear in the run and agent library with actual status, file format/size, revision, source provenance, timestamp, owning scope, hash and accessible preview/export. Reuse V1 storage and local document utilities. All generators operate in staging, validate and commit through ArtifactService.

## Supported formats by release

P0 Markdown/TXT/JSON/CSV, source files, diff, local report and validated structured results. P1 optional actual PDF/DOCX/XLSX/PPTX creation and preview using vetted local libraries, charts/tables and editable files when supported; verify file opens, page/slide/sheet count and actual contents. Do not merely rename extension, use cloud rendering or claim unsupported editor. Media clips/transcripts from explicit local source and optional FFmpeg/media utilities, safe output limits. 3D/media previews and link cards P2 when supported local renderers exist; no untrusted scripts in preview. Image/video generation is separate optional local model/pipeline (not generic chat model); record model and inputs, hardware requirements and storage budget.

## Artifact contract

```json
{"artifact_id":"opaque","revision_id":"opaque","title":"Repository review","mime":"text/markdown","size_bytes":1352,"sha256":"computed","status":"committed","source_refs":[{"kind":"file","ref":"resource/file","digest":"computed","section":"function name"}],"producer":{"run_id":"ref","step_id":"ref","agent_id":"ref","model_variant_id":"ref"},"parent_revision_id":null,"created_at":"UTC"}
```

Reference revision IDs, never untrusted path URLs. File open resolves through ACL and digest. Large content streamed with size caps; safe MIME sniff, avoid HTML/JS execution and spreadsheet formula injection; sanitize Markdown links, block remote image autoload/private source leakage. Local preview no remote fonts/images by default. For external URLs show hostname and user action. Draft/committed/missing/quarantined statuses; partial .part never visible as ready. Reuse immutable blob only when ownership and reference lifecycle safe. User edits create new revision, comparison and restore; deletion preview includes references, requires ownership and confirmation. Export via picker with safe duplicate/overwrite prompt; external share goes through policy. External file paths remain host-scoped.

## Pages (P1)

Persistent local document/dashboard/tracker tied to artifact revisions. Create from chat or blank, choose document or dashboard template, add rich blocks: paragraph, heading, table, code, checklist, chart from validated numeric data, source link, local image and status. Model returns declarative structured block JSON; validate type/size, render safe local components only. No script injection. Editable title/content, comments/annotations, revision compare, restore, source list, last refresh/next run, owner and share scope. Page may be updated by pinned routine, but write uses separate revision and precondition; if user edited since plan, conflict and ask instead of overwrite. Export Markdown/PDF/HTML as supported; no public hosting by default. Preview stale data clearly, no fabricated metrics.

## Local app builder (P2)

Create requirements -> propose plan -> generate staged source tree -> inspect diff -> run isolated build/test if supported and approved -> local preview -> export package. Use allowlisted template assets and local dependencies installed with user approval; no automatic remote package fetch. Build worker isolated, no access to vault/private files, bounded network, CPU/RAM/output. Preview isolated origin/sandbox, no host file access, no privileged IPC, scripts cannot call Asura broker except explicit capability. No arbitrary generated executable in host context. User reviews external publish destination, exposed data, secrets and exact artifact digest; optional provider-specific deployment adapter separate, never default. No cloud agent, AI API or implicit cloud persistence. Always label draft/prototype and test status.

## Quality checks

Verify content checksum, producer attribution, format validity, sources, file count, parser metadata and artifact access. Show partial results and error if generator failed. Safe export avoids overwriting existing user files without confirmation. Validate generated spreadsheet cells beginning =,+,-,@ intended as literal and sanitize CSV formula injection. Inspect office/PDF render in testing if feature claimed. Include source/page references for reports and clearly distinguish facts and interpretation.
