# Asuras UI/UX experience and original design system

## Design goal

Integrate with existing PortaLLM as an original local agent workspace, not a clone of Grok. Use existing Tauri/React typography/theme tokens where available; proposed default neutral graphite/soft warm-gray surfaces, restrained indigo accent, teal success, amber attention, red destructive, accessible light/dark themes. Original geometric glyphs for agents, no reference brand imagery. Avoid decorative badges, redundant headings, excessive explanation and fake metrics. Prioritize work status, evidence and next action.

### Tokens (proposed fallback)
- Font system sans UI; mono for paths/commands. Type 13/14 body, 16 section, 20 page, 26 prominent title; minimum comfortable contrast.
- Spacing 4, 8, 12, 16, 24, 32 px; cards radius 8–12; consistent 1px borders.
- Light: bg #F5F6F8, surface #FFFFFF, text #172033, muted #546174, accent #4F46E5. Dark: bg #131722, surface #1B2230, text #E7ECF4, muted #A6B0C2, accent #A5B4FC. Validate actual contrast rather than assume colors pass. Warning/error icon+label not color alone.
- Buttons: primary action, secondary, quiet, destructive with confirmation. Focus ring high contrast, keyboard accessible. Preserve existing V1 settings. Motion subtle, reduced-motion preference. Responsive desktop min practical 720px wide; smaller windows use collapsed rail and drawer, no clipping.

## Information architecture

V1 navigation remains. Add **Asuras** with subnavigation:
- Overview (directory, primary agent, active work and attention)
- Agent desk (chat + task and workspace)
- Work queue / history
- Approvals & inbox
- Skills
- Routines
- Memory & knowledge
- Connections & tools (availability/status)
- Artifacts / Pages (P1)
- Settings (policy, network, resources, retention and diagnostics).
Keep V1 Models/Hardware/Chat available; link to existing manager, not duplicate. Feature flags hide or clearly mark unsupported features.

## Desktop layout wireframes

```text
┌ PortaLLM ─ Device: Portable AI • Local / Offline ─ Model: [installed] ─ Stop all ┐
│ V1 Nav   │ Asuras                                  [+ Create Asura]            │
│ Chat     │ Primary: Coordinator                     Work: 2 queued             │
│ Models   │ ┌ Dev Asura ─────┐ ┌ Research Asura ──┐ ┌ Data Asura ─────┐         │
│ Hardware │ │ repo review    │ │ document brief   │ │ idle            │         │
│ Asuras   │ │ Await approval │ │ Running          │ │ [Open]          │         │
│          │ └───────────────┘ └──────────────────┘ └─────────────────┘         │
│ Settings │ Attention: [1 action to review]     Recent outputs and routines     │
└───────────────────────────────────────────────────────────────────────────────┘
```

```text
┌ Asuras / Yantra (Developer) ─ [Profile] [Permissions] ─ Model / backend ─┐
│ Threads / Runs  │ Conversation / Task                            │ Work panel │
│ Repo review     │ User: inspect this repo                         │ Plan       │
│ Draft report    │ Asura: plan file inspection, tests, report      │ 1 read ✓   │
│ + thread        │ [Preview plan] [Start approved task]            │ 2 test ⏸   │
│                 │ Activity: read 3 files [sources]                │ 3 report   │
│                 │ [Review test command]                           │ Artifacts  │
│                 │ [OUTPUT: findings.md]                           │ Resources  │
│                 │ [ + Attach ] [@] [Chat | Task | Plan only]      │ CPU/RAM     │
│                 │ Type objective...                      [Send]   │ Stop run   │
└──────────────────────────────────────────────────────────────────────────┘
```

At narrow resize collapse sidebar and work panel into drawers/tabs; approval banner remains reachable. Avoid duplicate model controls; model selector links V1 list, shows compatible installed choices. Model loading and queue state precise. Agent chat should not display private chain-of-thought; show plan, action, evidence, concise explanation. Status chips labeled queued/loading/running/waiting/blocked/paused/interrupted/done/partial/failed/cancelled. Show source and revision links for artifacts.

## Screen contracts

| Screen | Content and actions | Empty/error/success |
|---|---|---|
| First run | Feature intro, existing model and hardware, offline status, create starter or blank, choose scope | No model → V1 import; incompatible → recommendation; skip → V1 remains |
| Create/Edit | Name, icon, purpose, language, brief, model inherit/pin, allowed tools/resources, review | Inline required validation; preview effective scope; save profile version |
| Overview | Agent cards, primary, recent work, alerts, queue and resource status | Empty create CTA; archived filter; unsupported host status |
| Agent desk | Conversation, task mode, attachments, @mentions, reply, model, step events, plan, workspace refs, controls | Missing inputs ask; queue position; stream; cancel status; output/partial |
| Work queue | Filters by agent/status/time, run detail, dependencies, progress and logs | Retry creates new attempt; resume reconciles; no silent restart |
| Approvals | Pending/list/history, explicit action/target, account, diff, outgoing content and risk | Approve once/deny/edit, expiry; stale refresh and reconfirm; blocked |
| Skills | Draft/tested/approved revisions, assign, edit/compare/test/export | Missing tool/permission disabled with reason; no auto execute |
| Routines | trigger, timezone/next times, owner, input, delivery, enabled history | Schedule preview and test/dry run; missed host/offline; pause/delete |
| Memory | shared/agent/suggested/approved, source, edit/forget/export, retention | Empty explain memory; reveal provenance; no secret fields |
| Connections | local tools, online toggle, account scope, capabilities, revoke/test | offline disabled; secure login elsewhere; scope change review |
| Workspace/artifacts | allowed root refs, staged diff, actual file revisions, export | file missing/quarantined; recover, show size/format/origin |
| Pages | editor/preview, source refs, revisions, routine refresh | feature-dependent; conflict compare; export |
| Diagnostics/settings | queue, model/host, privacy, offline, runner, permissions, budgets, backups/eject | doctor actionable error, disable all, update preview; redacted exports |

## Important flows

Create: directory → blank/template → profile → model fit + modality → resource grant picker/read-only defaults → confirm → agent chat. Default no host root permission and no online access. Setup never requires model download if existing model fits.

Run: choose Task (vs Chat/Plan-only) → enter goal/attachments → preflight and ask missing context → proposed plan and effect previews → approved allowed steps → progress/activity → blocked approval/answer → verify → show outputs and limitations. User can steer with updated objective; show interruption pending. On small host explain sequential agents and queue rather than showing fake concurrency.

Approval drawer:
```text
Action: Apply patch to selected repository
Requested by: Yantra • Run #...
Target: approved repo / branch
Changes: 2 files [View exact diff] [Source hash]
Risk: writes host files. No git push.
Expires: [date/time]   Policy: Ask first
[Reject] [Edit proposal] [Approve once]
```
For send show exact recipient, subject/content and attachment size/data destination; for command show executable/argv, workspace/isolation, network and timeout. Approval binary action with revalidation; changed payload invalidates and shows stale. Never hide pending approvals. Confirm deletes with preview and impact; never delete models when removing agent.

Routine: choose approved skill/goal → trigger and schedule zone → preview next 5 → resource & expected output → test safe fixture → enable explicitly → history. Background service indicator states running, will stop on quit, asleep/missed after restart. Suggestion cards accept/dismiss; no silent activation.

Memory/skill: save candidate → provenance/review → approve → visible scope; "forget" displays indexed data removed and backup caveat. Teach flow recording indicator, pause, stop, credential protection, draft review.

Browser P1: live surface and action log, origin/account, stop/take control, secret input state, explicit return control. User can operate manually, agent paused. Voice P1: start/stop mic, visible listening, editable transcript, captions, interrupt playback, failed device recovery.

## Accessibility and copy

Keyboard shortcuts: Ctrl/Cmd+K command search (if existing convention), Esc close dialog/stop voice as context appropriate, Tab/Shift+Tab focus, Enter send only when configured, Shift+Enter newline. Confirm destructive via button not accidental Enter. Screen-reader names for controls, aria-live polite status without token spam, status icon+text, no focus loss on streamed messages, high contrast and reduced motion. Unicode names, locale formats, IANA time zone labels; support text-only voice alternatives. Copy examples: "Model is busy. Your task is queued." "Storage disconnected. Work paused; reconnect and review interrupted actions." "This action sends data to [service]. Review what will leave this device." Build responsive screens and validate long strings, 125/150/200% scale and missing capability states.

## UI completion rule

Functional controls connect to real application contracts, not mock arrays. Optimistic UI only when rollback possible; approval/run success based on actual backend state. Preview documents/images safely. No placeholder active integrations. Include empty, loading, disabled, error, permission denied, offline, low RAM, stale, partial, interrupted, success and recovery states for every flow.
