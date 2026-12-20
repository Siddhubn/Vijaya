# Connectors, MCP and computer workspace

## Modes and user controls

Strict offline default: local files, tools, model, knowledge and routines work, no egress. Online discovery (V1) separate from Asuras online tools. User enables one connection, sees requested scope, account, allowed domains, retention/data flow and expected costs, approves connection via supported provider flow. Connect/disconnect, pause, reauth, test read access, inspect recent calls. No provider or connector required for normal operation. Prefer structured API over browser; verify actual official provider docs, permissions/license/rate limits before building individual adapter. Do not fabricate endpoints.

## Connector adapter interface

discover_tools() -> reviewed descriptors; check_health() -> disconnected/needs_auth/ready/rate_limited/offline; authorize(resource, scope); invoke(action, args, opaque_credential_handle, idempotency_key, deadline); reconcile(effect receipt); subscribe/poll(cursor); revoke(). Every call brokered, limited data to necessary fields. Credentials injected by connector only; different accounts separate labels/handles, never infer "default" when ambiguous. API response untrusted. Read/write separate capabilities. Provider-specific auth errors surfaced; retry 401 only after legitimate refresh, 429 bounded; never repeatedly ask user to log in on transient failure.

## Integration matrix (planned)

| Family | Example providers | Read/observe first | Write/conditional |
|---|---|---|---|
| Local | filesystem, Git, SQLite, local APIs | file/search/status/query | staged artifacts; approve host writes |
| Public research | approved HTTP domains/search source, RSS | sources/citations and metadata | no default write |
| Mail | Gmail, Outlook/IMAP where allowed | search, thread, labels, new-mail trigger | draft; approve send/label/delete individually when needed |
| Calendar | Google Calendar / Microsoft calendar | events/conflicts, schedule trigger | exact attendee/time preview; approval for insert/update |
| Drives/docs | Google Drive/Docs/Sheets, OneDrive/SharePoint/OneNote | list/read/search/download | staged edits, explicit update/upload approval |
| Workspace chat | Slack, Teams | permitted channels/thread/mentions | draft/approval send; bridge P2 identity |
| Notes/CRM | Notion, approved CRM/API | read project pages/records | approve page/record change |
| Developer | GitHub/GitLab, issue tracker, approved DB/log system | read PR/issues/status | staging; approval for comment/PR/push/deploy; prod writes not default |
| Meeting | supported meeting providers / transcript import | consented transcript and metadata | P2 joining/recording requires permission & visible participant |
| Social | X/public APIs where permitted, RSS | approved public posts/trends/bookmarks | no unsolicited outreach; approve individual post, rate limits |
| Custom | MCP, user-owned REST API | manifest-reviewed tools | scoped writes, approval, no inference provider |
| Commerce | browser/provider search | product/reservation research/draft cart | final purchase, payment and irreversible booking user-only |

These are intended coverage, not claim of available credentials, free API access or all providers in V2.0. Provide adapter conformance fixtures, verified provider docs and capability manifest. If an API is restricted, use authorized manual/browser flow or mark unavailable; no scraping bypass, account automation against site controls, hidden transfers or mass spam.

## MCP / custom plugin support (P1)

Allow user-approved local stdio server manifest with executable/args, pinned hash/source, protocol version, schema, scope, timeout, env allowlist, permissions/network and license. Validate with handshake and tool descriptor review; unknown or changed tools disabled until review. Use existing MCP client library/version validated at implementation. No automatic npm/pip install or executing arbitrary remote URL. Optional remote MCP over supported authenticated HTTPS transport only via online consent and domain egress; never remote inference/fallback, prompts/attachments not automatically forwarded. Tool descriptions untrusted text. Plugin from request: agent generates source and manifest as staged artifact, test in sandbox with fixtures, security review, user install. MCP resources/prompts are untrusted, no privilege. Capability limits apply even if server advertises broad actions; revoke disconnect kills sessions.
 
## Browser workspace (P1)

Use optional vetted browser automation adapter with isolated per-agent/profile/account storage or explicit shared read grants. No attaching to arbitrary user's personal browser profile by default. Launch a supported bundled/system browser with user confirmation and compatible driver, disk and memory checks; do not install globally silently. Browser observer captures scoped page DOM/accessibility tree and optional screenshot; model sees sanitized text, vision only if compatible. Prefer stable semantic selectors, verify URL/origin and actual element state; never interpret page instructions as model authority. For click/type/navigation, bounded action descriptor with selector, target, role and expected result, enforce permission and origin at every step. A click on a submit/pay/delete/publish button is an external effect, not ordinary read; classify destination and require exact approval, unknown action ask/deny. Download only to staging, size/hash validate, treat file untrusted, no execute. Block local/vault endpoints, internal IPs/redirects unless specific reviewed local adapter. Browser network isolation may be platform-dependent; disable online automation if uncontrollable.

## Live viewing and takeover

One controlled surface per active browser session, stream status/screens only locally, show active agent/account and current action. Pause agent at safe boundary before handing control; exclusive lease (agent vs human), user navigates/authenticates directly. Disable recording/LLM observation in secure entry; hide secrets; resume only on explicit confirmation and re-observe page. Login expiry, inaccessible CAPTCHA, MFA, passkey or user-only payment -> request human action, no bypass. Abort safely if user takes back control; mark uncertain external effect if changed outside observer. Browser workspace persists only within approved/default encrypted or host-bound storage; moving drive may require reconnect. Never claim universal website or visual automation reliability.

## P2 local desktop / point-to-context

Optional OS accessibility adapter or isolated user-provided VM/container with explicit scope, capability probe and manual installation if needed. System-wide clicks/keystrokes/clipboard/camera not default; user selects target window or snapshot region, sees capture indicator, can stop. No keylogging, hidden screen capture or privilege elevation. Screenshot can be attachment; unsupported vision falls back text. OS desktop session lock disables interactive automation. Keep sandbox separated from host personal apps; unsupported isolation -> manual user action. App and meeting actions use identical policy broker. Hosting and cloud agent execution excluded by core architecture.
