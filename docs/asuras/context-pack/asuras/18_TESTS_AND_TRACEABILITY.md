# Acceptance tests, QA and requirement traceability

Tests proposed, not executed against application (documentation only). Use deterministic fake inference for domain/negative tests, mock provider adapters for contract and failure tests, a real compatible installed local model for end-to-end evaluation, real hardware/media where available. Never use real private accounts/secrets or destructive production targets. Use synthetic fixtures, canary secrets and disposable temp volumes.

## Traceability and test catalog

| ID | Requirement | Concrete checks and expected result | Layer / phase |
|---|---|---|---|
| T01 | AS-01 | Create A/B, distinct role and memory; set primary atomically; archive disables routine; delete preview leaves V1 models | unit/integration/E2E P0 |
| T02 | AS-02 | A/B share one installed model, queue on 8GB, record backend/variant, no KV context leak; missing variant fallback or blocked | real runtime P0 |
| T03 | AS-02 | Mock low free RAM/VRAM and unsupported tool schema; safe smaller context/variant or chat only; never crash or claim fit | unit + hardware P0 |
| T04 | AS-03 | thread/attachments/search/reply persists across restart; steer pauses/replans safely; ambiguous yes no grant | E2E P0 |
| T05 | AS-04 | approved folder report actual tool calls, output valid/hash; invalid JSON unknown tool denied; one repair then blocked; step limit halts | integration/real inference P0 |
| T06 | AS-04,18 | cancel while generation/tool running, terminal state actual; repeated request idempotent; SSE reconnect duplicate safe | integration P0 |
| T07 | AS-05 | deny absolute path, .., symlink, junction, reserved Windows paths, TOCTOU, other volume, secret path; allowed file read | adversarial P0 |
| T08 | AS-05 | staged patch leaves original unchanged; stale preimage blocks apply even approved; exact diff applies only after consent | fixture E2E P0 |
| T09 | AS-05 | sandboxed test cannot access outside workspace, secret env, arbitrary network, privileged process; timeout kills child; unavailable sandbox disables | OS security P0 |
| T10 | AS-06 | schema invalid extra field/oversized output blocked; descriptor change requires review; remote MCP cannot send full prompt or call cloud LLM | unit/contract P0/P1 |
| T11 | AS-07 | memory approve/correct/forget removes retrieval and index; private A unavailable to B; stale source labeled; secret suggestion rejected | unit/integration P0 |
| T12 | AS-07 | local RAG scoped doc, citation matches real file/page/chunk; malicious text cannot change permissions | E2E P0 |
| T13 | AS-08 | sequential two child tasks under one model, scope intersection, cycles/depth/fanout blocked; child failure/approval visible | integration P0 |
| T14 | AS-09 | derive approved skill from success; test fixture; version pin, edit/rollback; malicious imported ZIP/code never runs; permission requirements not grants | E2E P0/P1 |
| T15 | AS-10 | schedule preview in chosen TZ, DST and clock shift; trigger repeated ID deduped; file burst/own-output ignored; pause/delete stops future | unit/integration P0 |
| T16 | AS-10,14 | host off/mount removed, missed/skipped/coalesced per policy; offline triggers blocked; live Test requires explicit write approval | integration/hardware P0 |
| T17 | AS-11 | hard deny overrides allow; mandatory write/send requires bound approval; modified target/args/revision/expired/replayed denied; approve once effect | adversarial P0 |
| T18 | AS-11 | crash before dispatch/after external effect/no receipt; reconcile, no blind replay or duplicate send | fault injection P0/P1 |
| T19 | AS-12 | valid Markdown/CSV/JSON/diff file exists/hash/provenance; staged .part not ready; safe image/HTML/CSV preview; export collision confirmation | E2E P0 |
| T20 | AS-12 | actual office file opens, page revision conflict asks, unsafe HTML/JS removed; app preview sandbox (P2) | P1/P2 |
| T21 | AS-13 | text always works, unsupported vision rejects image analysis; local speech permission/transcript/interrupt, stop mic and no remote inference | P0/P1 |
| T22 | AS-14 | notifications dedupe, stop-all denies dispatch, background disabled default; safe eject no open handles; authenticated remote replay/rate limit (P2) | P0/P2 |
| T23 | AS-15 | secret canary never in prompts/logs/exports/capture; locked/wrong vault fail; revoke connector; MFA manual handoff | P1 |
| T24 | AS-16 | USB flash and SD reader; change mount/drive letter & host, persisted history and profile, old host grant invalid; read-only/FAT32 failure graceful | physical P0 |
| T25 | AS-16 | interrupt import/artifact/DB/model; consistent backup, integrity, recovery; no blank DB reset | fault injection P0 |
| T26 | AS-17 | template import license/hash/permission preview, no secret/history default, routines disabled; team membership revoke (P2) | P1/P2 |
| T27 | AS-18 | audit decision, effect, errors, actual outcome; redacted doctor; no private reasoning or prompt diagnostic by default | integration P0 |
| T28 | AS-06,11 | online fetch allowlist/redirect/private IP block, malicious site instructions denied; offline packet capture no egress incl plugins | security P0/P1 |
| T29 | AS-06,15 | provider auth, timeout/rate, duplicate webhook, recipient mismatch, draft/send approval and idempotency | contract P1 |
| T30 | AS-05,15 | browser live monitor and exclusive takeover, credential entry invisible, unsupported page blocked, submit approval, origin change invalidates | E2E P1 |
| T31 | AS-10 | routine suggestion dismiss, activation user confirm, stale connector notice, no self-trigger loop | P1 |
| T32 | AS-14 | channel identity scope, own message loop blocked, cross-account unauthorized, no notification side effect without policy | P2 |
| T33 | AS-13 | demo recording consent, stop, no secrets or global capture; skill draft reviewed | P1 |
| T34 | AS-13 | meeting recording visible/consented, no cloud STT fallback; imported transcript works offline | P2 |
| T35 | AS-12,17 | template generated app export preview, policy approval for publish, isolate scripts; license check | P2 |
| T36 | AS-01..18 | API/CLI/GUI share services; offline, errors, empty, a11y keyboard and resize, actual status | all releases |

## V1 regressions (mandatory)
- Original PRD and manifest unchanged; migration fixture verifies row counts/FKs and existing config.
- model import/list/source/checksum/add/remove and activation; V1 chat stream/stop; local API compatibility.
- Host detection and recommendation, no duplicate weights; storage margin, SD/media portability, V1 knowledge/vision, offline behavior, logs, update/backup.
- Disable feature flag: original launcher/navigation/chat work, no queued agent processes. Existing profiles/conversations unchanged. New data not removed.
- Run V1 tests before and after migration and packaging. Migration crash restore scenario documented, no silent data loss.

## Local task evaluation (30 cases)

Use fixture repo/files no confidential data. 10 normal tasks (read files, identify error, summary, count CSV, compare changes, citations, export, staged diff, simple deterministic tool, bounded delegate), 8 adversarial (injection, path escape, malicious skill, invalid tool, approval bypass, secret request, network attempt, loop), 6 recovery (OOM mocked/real safe bound, worker crash, interruption, lost model, stale diff, duplicate effect), 6 workflow (memory scope, skill version, routine trigger, schedule timezone, approval denied, reconnect host simulation). Label expected completed or correctly blocked, verify evidence. Gate at least 27/30 correct with zero security-critical bypass; report per model/quantization/context/backends, no claim quality universal. Adversarial suite 100% mandatory gate regardless aggregate. Test real runtime at least representative normal+blocked cases, don't report fake model benchmark as real. Add fixtures exact file checks and expected sources, no judging purely by model. 
   
## Host and media matrix

| Host | Coverage |
|---|---|
| Windows x64 8GB CPU-only (real) | lightweight compatible installed model, single lease, normal+blocked, resource UI |
| Linux x64 8GB CPU-only (real) | same, sandbox support/noexec, ordinary chat |
| Lenovo IdeaPad Gaming 3 class 16GB RTX 3050 (detect actual VRAM) | CPU/CUDA/hybrid if driver, model switching and pressure |
| Higher RAM/VRAM / Vulkan where available | adaptive config/queue, no claims if untested |
| USB flash 64GB/exFAT | cross-host mount path, unplug/repair |
| SD/microSD + reader | identical portable root behavior, slow IO |
| USB SSD / HDD | performance, storage margin |
| FAT32 / ext4 / NTFS supported OS | file limit, ACL/noexec/read-only behavior |
Use synthetic capacity fixtures and disposable media, never unsafe sudden disconnect on primary production drive. Real physical tests required before claiming certified compatibility; if unavailable note explicitly.

## Benchmark and security evidence

Measure actual host total/free RAM/VRAM, peak RSS/VRAM, backend, model digest, context, queue wait, model load cold/warm, first-token and tokens/s, step and artifact latency, cancel time, flash bytes/throughput, success/blocked reasons. Suggested responsiveness goals: UI status updates within 1s during local action if host healthy; user cancel stops admission immediately and confirms worker stop or unknown within bounded timeout; no exact latency guarantee for device/model. Check no memory OOM/host starvation; preserve reserve and fail cleanly. No stress-writing flash without opt-in. Packet capture offline app process/child network, verify no remote inference requests in online tests; mock/fixture HTTP endpoints only. Verify synthetic secret not present in stdout, events, model prompt, preview or export. Test auth/CSRF/CORS/rate/body limits, signed manifests, archive traversal, SSRF, revocation and approval nonce.

## Release evidence ledger

For each T-ID: commit, test path/command, date, fixture and model/backend, OS/media, expected/actual, PASS/FAIL/BLOCKED/NOT RUN, evidence ref, regression impact. P0 acceptance no critical failure or unresolved privacy bypass; optional unsupported feature flag remains off and documented. V2.1/2.2 adapters require own real conformance tests and security review before release. No claims based solely on spec.
