# Portable packaging, lifecycle and recovery

## Directory additions

```text
PortaLLM/
  app/ runtime/ models/ conversations/ knowledge/ config/ state/ logs/ backups/  # V1 unchanged
  asuras/
    workspaces/<agent-id>/runs/<run-id>/staging/
    artifacts/<artifact-id>/<revision-id>.<ext>
    skills/ templates/ cache/ quarantine/
    optional-runtime/<platform>/<component>/
    vault/                  # encrypted only, opt-in P1
    recovery/              # operation manifests, no secrets
```

DB stays V1 state/portallm.sqlite3; references root-relative. IDs not drive serial; SD reader transport irrelevant. No fixed drive letter or absolute paths stored for portable assets. Host-specific mapping and encrypted credential handles separated, regrant when host changes. Preserve original V1 safety margin, filesystem constraints and diagnostics. FAT32 per-file maximum 4 GiB minus 1 byte; reject oversized artifacts/model pieces. exFAT cross-platform practical, but no POSIX ACL/symlink assumptions; unsupported permissions and noexec mount guide safe manual launch from trusted host without changing media. Do not format media or silently install drivers/apps. Removable device can present fixed disk; rely on mounted volume selection/identity with explicit root. Read-only mode status/history where DB read-only safe; no task writes/runner.

## OS matrix

Windows x64 and Linux x64 initial target; test actual V1 launcher/Tauri dependencies (host WebView libraries, Linux libc/system libs, supported CPU instructions). Inference CPU/CUDA/Vulkan if runtime+drivers verified. Browser/sandbox worker feature availability separately detected; no GPU required. Linux/macOS ARM and Windows ARM follow V1 roadmap. Bundle approved platform-specific optional workers with hashes/licenses; no universal binary claim. FAT/exFAT symlink restrictions and writable/execute capability probed. Use portable temp or minimally scoped host cache only with explicit option, privacy+cleanup warning; don't write private data in global caches without consent. Model weights never copied by default. For slow SD/flash, cap indexing and log writes, use batched transactions, optional bounded read benchmark, avoid wear-inducing write stress.

## Boot and restart

1. Resolve portable root, acquire single daemon lock with device/install ID and process instance; check actual OS lock not just stale PID.
2. Verify storage writable, integrity/migrations/backups, manifest and resource limits; if invalid use safe maintenance mode.
3. Recover journal: detect stale run leases, reconcile committed local artifacts via hash, mark dispatched external effects uncertain; no automatic retry of uncertain actions.
4. Refresh host profile/model support, revalidate host grants/approval digests, mark missing model/tool/host mappings blocked.
5. Start Asuras services only if flag enabled; background routines disabled by default until user opts in. Check missed schedule policy and record misses.
6. UI/CLI resume with latest snapshot and cursor; no stale process executing from prior host.

## Shutdown/eject

State ready → quiescing (reject new runs/triggers) → pause generation and workers at safe boundaries → revoke outbound dispatch, persist run/step/effect state → close runtime mapped model files, worker/browser and DB handles → checkpoint/flush according to filesystem and SQLite settings → close logs and release lock → "Ready to eject" only after verified. OS eject via user/system supported API if requested; if lock remains show which worker and offer safe stop. No guarantee sudden removal won't corrupt; avoid pretending session auto-resumes while absent. If drive removed mid-run, no further writes to stale mount (mount path may now belong to another drive); stop workers, retain volatile status only, mark interruption/reconcile at next boot. Reconnect verify installation ID/root and integrity; user reviews uncertain actions.

## Backup/restore/update

Consistent backup with SQLite backup API and immutable artifact manifest; include selected chats/memory/skills/routines/files; verify checksums and data counts. Secrets excluded by default; encrypted vault export separate explicit workflow. Restore into staging/new root, validate schema, preserve current copy, user preview conflicts; avoid sync live SQLite across machines. Routines imported disabled, grants invalidated, no automatic effect replay. Versioned V1+V2 app/runtime/optional workers independent of models. Update download user enabled, verify signature/source/hash/license, stage, stop worker, migrate with backup, rollback application files if safe; data rollback separate restore consent. No remote code download+execute silently. Keep previous verified executable and migration notes.

## Doctor and telemetry

Run offline health checks: portable root ID, lock, filesystem free/format, migration, DB integrity, model runtime/tool capabilities, journal uncertainty, pending approvals, route/auth, schedule cursor, sandbox, browser/vault status, artifact hash sample, worker children, host resources. Redacted diagnostic export includes versions/status only, no prompt/secrets/paths unless consent. Distinguish warnings vs hard failures. Logs local, rotation/retention, avoid frequent flash fsync for noncritical streaming telemetry while critical transaction durability prioritized. User can disable optional metrics. No analytics server.
