# Durable routines, triggers and proactive behavior

## Runtime reality

A portable drive is storage, not a computer. Jobs run only when compatible authorized host is awake, drive present/writable, daemon active, policy permits and necessary credentials unlocked. No automatic launch on insertion or sleeping/closed laptop promises. Optional tray/background runner starts only by explicit user action. P2 optional user-owned always-on machine can host same installation; enforce one writer and prevent conflicting copies. If asleep/offline/unplugged, schedules are missed/delayed, not executed magically.

## Routine definition

```json
{
 "name":"Weekday local log digest",
 "agent_id":"agent-ref",
 "skill_version_id":"approved-version",
 "enabled":false,
 "trigger":{"type":"cron","expression":"0 18 * * 1-5","timezone":"Asia/Kolkata"},
 "inputs":{"folder":"granted-log-dir"},
 "misfire":"coalesce_one",
 "max_lateness_seconds":86400,
 "cooldown_seconds":300,
 "max_concurrent":1,
 "limits":{"steps":10,"wall_seconds":600},
 "delivery":{"type":"local_inbox"},
 "write_policy":"workspace_only",
 "expected_output":"Markdown report with source files"
}
```

Validate expression and IANA zone; support once, interval, cron/calendar, file change (P0); P1 polling, provider webhook, message/PR/mail/event trigger. Preview next 5 occurrences in chosen zone including DST. Persist UTC due time and original zone; DST skipped times skip by default with event record; duplicated fall-back times run once per logical occurrence unless explicit policy. Clock changes recompute due using persisted cursor/unique occurrence, not monotonic timer alone. No schedule auto-enabled by agent suggestion. User confirms exact agent, skill, source, policy, cadence, budget, delivery and missed behavior.

## State and dispatch

Routine states draft/disabled/enabled/paused/degraded/deleted. Trigger events accepted/duplicate/debounced/queued/missed/blocked/processed. Routine run uses same TaskService and run states.
1. scheduler wake bounded; query due enabled routines indexed by next_due_at.
2. transaction compute occurrence key (routine ID + UTC occurrence or provider event ID + source account + revision as appropriate), persist dedupe + run enqueue + next due; unique key across retry/restart.
3. check cooldown/overlap/resource/network/vault. If unavailable, mark blocked or missed with reason and policy, no invisible lost event.
4. claim normal job; run with tighter routine limits and approvals.
5. write history and local notification; stop repeated failing routine after configured threshold, suggest fix.
6. On edit, invalidate future schedule from old revision, preserve existing audit, confirm whether cancel queued; never duplicate already accepted occurrence.

## Misfire policies

Default skip for external writes or irreversible actions; local report default coalesce_one within max lateness after restart, show original schedule and delayed status. Other options skip, run_next, catch_up_limited (max count and time, no sensitive actions). Do not automatically catch up old notifications or emails. Network unavailable: routine waiting with expiration/backoff, no silent provider call. Test mode uses fixtures or read-only preview by default; live test clearly labels possible effects and approval. Run now enqueues distinct manual occurrence.

## File trigger

Watch only granted directory, normalize events, debounce temp/write bursts (default 2s), verify file stable via size/mtime/digest where affordable, filter extensions and path, ignore own artifact/cache/staging paths to prevent self-trigger. Watcher unreliable on some removable FS; bounded polling fallback if user enables. Persist last cursor/hash without scanning whole drive repeatedly; report missed/unobservable changes after disconnect. Never monitor globally.

## App triggers and webhooks (P1)

Use provider cursor/checkpoint, verified subscription/auth scopes, dedupe event ID+account; bounded polling with exponential backoff, provider quota and explicit online consent. Gap/reconnect requires authorized backfill or marks source stale. Webhook bridge optional on user-configured reachable endpoint; default loopback only, never open port/firewall/UPnP automatically. HMAC/provider signature and replay/timestamp protection, size/rate limit, reject untrusted source, event payload untrusted. If external provider cannot reach local runner, use approved polling or user-owned relay, no guarantee of delivery while off. Do not enqueue arbitrary model instructions from incoming events; pass data to approved skill with fixed scope.

## Proactivity

Primary Asura can surface due reminders, failures, expiring grants or disconnected connector, and draft a proposed routine based on explicit user task history. Limit suggestion frequency, allow Dismiss/mute/quiet hours. No proactive scan of unrelated files or account activity. Suggestions do not create/enlarge schedules or permissions; alternative fix is a draft shown for user review. Notifications local by default; external channel delivery opt-in and policy-checked. No idle LLM polling unless user enables bounded analysis; deterministic checks preferred.

## CLI/UI acceptance

Create/edit preview next runs, enable/disable, Test (safe), Run now, pause/resume/delete, run history and failures, next due/missing host indicator, time zone, trigger source, approval backlog. Emergency stop suspends admissions; routine status reflects paused and requires explicit re-enable if revoked. Validate duplicate trigger, missed time, DST, file burst, own-output feedback, offline, restart and expiry.
