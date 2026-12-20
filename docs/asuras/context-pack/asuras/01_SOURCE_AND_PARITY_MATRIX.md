# Reference research and functional parity map

Reviewed public first-party documentation on 20 December 2026. This is a capability taxonomy, not a replica of the competitor's interface or an exhaustive list of every changing release-note item. References are pointers to source material; implementation decisions below are original. The local-first architecture intentionally differs.

## Sources

| Ref | Official reference | Subject |
|---|---|---|
| G1 | https://docs.grok.com/grok-bot/overview | Core teammate model |
| G2 | https://docs.grok.com/grok-bot/how-grok-bot-works | Memory, apps, computer, secure input, approvals, collaboration |
| G3 | https://docs.grok.com/grok-bot/skills-routines-and-automations | Skills and schedules, demonstration |
| G4 | https://docs.grok.com/grok-bot/routine-triggers | Events |
| G5 | https://docs.grok.com/grok-bot/initiative | Proactive assistance |
| G6 | https://docs.grok.com/grok-bot/computer-and-apps | Computer/browser use |
| G7 | https://docs.grok.com/grok-bot/approvals-security-and-privacy | Review and permission controls |
| G8 | https://docs.grok.com/grok-bot/mcp | Custom connectors |
| G9 | https://docs.grok.com/grok-bot/files-and-results | Files, deliverables |
| G10 | https://docs.grok.com/grok-bot/pages | Persistent Pages |
| G11 | https://docs.grok.com/grok-bot/apps | Generated apps |
| G12 | https://docs.grok.com/grok-bot/meetings | Meeting support |
| G13 | https://docs.grok.com/grok-bot/chat-and-collaboration | Chat, voice, groups |
| G14 | https://grok.com/product/bot/changelog | Evolving functionality |
| G15 | https://help.x.com/en/using-x/about-bot | X tag-based handoff |
| G16 | https://docs.grok.com/grok-bot/faq | Distinguishes Bot from chat, limitations |
| G17 | https://x.ai/grok?q=thick+ai | General Grok chat capability context (distinct product) |
| G18 | https://learn.grok.com/learn/course/introduction-to-grok-bot/meet-grok-bot/meet-grok-bot?page=1 | Role-based bots, collaboration, computer and approval overview |

## Feature family mapping

| Reference family | Asuras design / adaptation | Release | IDs |
|---|---|---|---|
| Specialized named bots, role/brief, primary assistant, create by prompt/form, profile edits | Named local agents with versioned settings and primary agent | P0 | AS-01 |
| Agent templates and team sharing | Original starter packs, signed portable import/export; later roles | P1/P2 | AS-17 |
| Multi-turn chat, attachments, follow-up, replies/reactions, @mentions, search and notifications | Local persistent conversation + activity stream, message references, accessible UI | P0/P1 | AS-03,14 |
| Proactive work with plans and concrete outputs | Bounded tool execution, objective checks, visible progress | P0 | AS-04,18 |
| Personal/role-specific history, preferences, work log | Explicit/scoped memory, source, edits/forget/expiry; no weight retraining | P0 | AS-07 |
| Persistent computer, terminal, file tools | Portable workspace and sandboxed local worker, stage edits | P0 | AS-05 |
| Per-agent screens, browser sessions, watch work, human takeover | Isolated browser profiles; live view and manual control, separate account grants | P1 | AS-05,15 |
| Desktop apps, screen point/reference, installed tools and remote code agents | Authorized local window/screenshot, optional local isolated desktop; use local agent/worktree adapter, no cloud coding agents | P2 | AS-05,13 |
| Connected apps, multiple accounts, account status, custom MCP/API/plugins | Explicit scoped adapters; manifest trust, revocation and review | P1 | AS-06,15 |
| Secure forms, vault, SSO, passwords/passkeys/2FA and sign-in | Secret broker/secure UI, human takeover for MFA; no secret in prompt; no automatic payments | P1 | AS-15 |
| Approval requests, risk review, allow/deny rules, payment handoff | Deterministic deny/ask/allow; action-specific approval; purchase preparation and user-only payment | P0/P1 | AS-11 |
| Agent-to-agent messaging, group/leader and work handoffs | Sequential bounded delegation, then group and safe parallel tools; same local weights | P0/P1 | AS-08 |
| Skills, private/shared skill library, files, edits, rollback | Versioned local skill packages with test and approvals | P0/P1 | AS-09 |
| Learning by observing a workflow | Explicit opt-in browser demonstration with redacted draft and test | P1 | AS-09 |
| Routines, schedules, app triggers, test, pause/edit, run history/webhooks | Durable scheduler, file/time, then signed/local event and polling adapters | P0/P1 | AS-10 |
| Proactive suggestions, app disconnect notices, follow-ups | Suggest routines, surface failures locally; no unapproved activation or action | P1 | AS-10,14 |
| Background and always-on compute | Awake authorized host with optional background runner; missed jobs tracked; optional user-owned always-on host | P0/P2 | AS-14,16 |
| Voice typing, voice notes, live call/read aloud | Optional local STT/TTS, interruptible voice; no hosted speech | P1 | AS-13 |
| Meeting participation and transcripts, calls/telephony | Local recording/import with consent, meeting connector and remote call adapter only where supported | P2 | AS-13,14 |
| Files and rich results, PDFs, Office, clips, code, 3D previews, product/PR cards | Real artifact exports and safe preview; optional media/3D parsers, source-based link cards | P0/P1/P2 | AS-12 |
| Persistent Pages with sharing/updates | Local editable revisioned documents, dashboards, routine refresh and export | P1 | AS-12 |
| Build/publish apps | Local prototype artifact + sandbox preview; explicit reviewed external publishing optional | P2 | AS-12 |
| Marketplace and building connectors from a brief | Curated original offline packages and reviewed extension-generation workflow | P1/P2 | AS-06,17 |
| Desktop/mobile, Slack/Teams and X mentions, cross-device chats | Native existing UI, optional authenticated client to local runner, channel bridges, no default public endpoint | P0/P2 | AS-14 |
| Team identity/access, deployment/security, managed policies/audit/usage | Local owner access first; optional self-hosted role-based team, retention, quotas, audit, config | P2 | AS-17,18 |
| Online current web search, analysis/research and sources | Opt-in read-only HTTP/search adapter; citations from results; offline local knowledge | P0/P1 | AS-05,07 |
| General Grok chat's image/video generation/vision/creative work | V1 vision if capable; local separate media generation optional, hardware-dependent; no claim same text model generates images/video | P1/P2 | AS-12,13 |

## Representative workflow catalog (original)

- Dev Asura: inspect sources, run isolated tests, write patch and RCA; separate apply approval.
- Research Asura: read allowed folders, optionally approved web domains, verify citations and deliver brief.
- Operations Asura: monitor specified local logs; routine dedupes events; creates alert and triage draft, never modifies production.
- Scheduler Asura: read authorized calendar, find clash, propose updated invite; send/update after approval.
- Inbox Asura: read allowlisted mail, draft replies, show recipient/content, ask before send.
- Meeting Asura: ingest consensually recorded local audio, extract action items with timestamp references and report (local STT optional).
- Data Asura: inspect CSV/SQLite read-only, generate validated statistics and export report.
- Coordinator Asura: delegate report sources to specialists, check outputs, make source-grounded merged artifact and review.
- Media helper: identify clip ranges from local transcript; render via optional local media tool, verify output; no promise of generative video.

Grok subscriptions, private service internals, model quality, cloud desktop uptime, public sync/marketplace, proprietary integrations and product branding are not requirements. Accounts/API costs and limitations of external data providers must be exposed, not concealed.
