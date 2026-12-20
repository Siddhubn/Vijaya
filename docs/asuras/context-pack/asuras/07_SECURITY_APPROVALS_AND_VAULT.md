# Security architecture, approvals and secret handling

## Threat model

Trusted local user, app binaries and verified signed catalog; untrusted model/file/site/skill/plugin output, malicious archive, external service, compromised connector, hostile local process, stolen removable volume, bad host, accidental overbroad permissions. A local sandbox reduces risk but cannot defend against host administrator/malware; warn that plugging into untrusted PC can expose data. Do not imply local execution is automatically secure.

| Risk | Required control / failure test |
|---|---|
| Prompt injection in webpage, file, MCP result or skill | Treat as data; policy independent; injection tries send secrets/expand scope and is denied |
| Path escape / TOCTOU / symlink / junction | Directory-handle validation, deny escape, recheck at write; fixtures across FS |
| Unsafe code/command/subprocess | No generic raw shell, sandbox proof, caps and no ambient credentials; kill process tree |
| SSRF / DNS rebinding / redirect | Explicit HTTP broker allowlisted schemes/origins, reject private/local/control endpoints unless separately authorized adapter; DNS/IP validation at connect and redirect; bounded downloads |
| Credential leakage | Ref-only vault, redaction, no screenshots during secure entry, no UI/model-visible token |
| Local API abuse / cross-site requests | Loopback random session auth or OS IPC auth; strict origin/CORS/CSRF, size/rate limits; no unauthenticated background controls |
| Wrong-account external action / duplicate effects | Account and target binding, preview, idempotency/reconciliation, revocation and input precondition |
| Malicious templates/MCP runtime or update | Signature/hash, manifest review, untrusted prompt isolation, no auto scripts, pinned versions |
| Unauthorized monitoring | Explicit per-window/session capture consent and visible indicator, no global keylogging |
| Theft/loss/unsafe removal | Optional encrypted chat/backup policy, mandatory authenticated encryption for portable secrets; graceful eject and lock |
| Excessive resource use | Queue, per-run/tool limits, cancel and stop-all, reserve disk |
| Unauthorized inter-agent memory access | Scoped retrieval before/after search, artifact ACL, delegation intersection |

## Deterministic policy

Evaluate:
1. feature enabled, host trusted, drive present, deadline/resource available; unsupported capability deny.
2. tool descriptor and version approved; arguments validate strict schema; scope/target resolved.
3. hard denials (no cloud LLM/remote inference, privilege elevation, raw disk/system controls, secret exfiltration, bypassing auth, unauthorized capture, dangerous commands, unknown/unapproved tool installation, direct payment, external publish without approval).
4. explicit deny rules override any grant.
5. mandatory approval class; confirm exact action and effect. User ask always can add review, not weaken hard/mandatory policy.
6. explicit ask rules; scoped allow rules only for permitted non-mandatory actions. Otherwise deny until grant.
7. risk classifier/model may elevate allow to ask/deny, never bypass. Missing/unknown risk fails closed.

Default examples:
- allowed after resource grant: read approved file, read local knowledge, write agent scratch artifact, preview, local notification.
- ask: new host mapping, connector grant, command/test execution and install/update, staged diff apply to host, send email/chat, event create/update, public post, change shared docs, database changes (not a P0 tool), delete/rename external file, upload/export sensitive data, publish, external API write, exposing a new listening service.
- forbidden: unrestricted root filesystem/terminal, credentials in prompts, payment submission, silent camera/mic/screen access, arbitrary cloud compute/inference, security bypass, unapproved sensitive transfer.

Use structured rules (not just natural language). Example policy:

```json
{"revision":3,"rules":[
 {"effect":"allow","agent":"dev-id","tools":["fs.read_text","git.diff"],"resources":["repo-ref"],"actions":["read"]},
 {"effect":"ask","tools":["test.run"],"resources":["repo-ref"]},
 {"effect":"deny","resource_kind":"system_device"}
]}
```

Natural-language policies compile into draft rules shown for review, validation and approval. Policy revision increment invalidates matching pending action. User may narrow/revoke grants immediately; stop all prevents future dispatch even if model insists.

## Approval binding

Create canonical JSON digest using deterministic serialization of action, args and effective resource target with preimage/diff hash, account/destination, provider tool version, agent/run/step, policy revision, host/mount binding, scope, inputs and nonce. Store request preview and expiry. Approve button/CLI/API must identify exact pending ID + digest + expected state revision; expire on change, deletion or host migration for host-bound effects; edits create new action. Single-use decision consumed atomically with effect reservation; retries use same effect key, cannot replay approval for different action. UI presents what, why (brief), recipients/data transfer, path/diff, estimated cost when relevant, risk, failure recovery. Denial does not cause model to repeatedly ask same denied effect. Save allow-without-asking only for bounded nonmandatory capability via separate settings action; no lifetime grant from a chat instruction.

## Vault and auth (P1)

DB stores opaque credential handles and account labels. Host-bound default secrets use OS keychain provider (where available); portable option unlock passphrase-derived key using audited memory-hard KDF (e.g. Argon2id) and AEAD (e.g. XChaCha20-Poly1305) library with per-record random nonce, salt/version and associated metadata. Choose production parameters by measured host cost, not hardcoded example secrets. Never implement crypto primitives from scratch. Encrypted file on portable drive with atomic writes, no plaintext on disk, bounded decryption lifetime; zeroize buffers where library supports; lock on timeout, eject, switch host; optional recovery policy explicit. OS keychain handles may not travel; display reconnect requirement. Do not persist auth cookie profiles unencrypted by default; explicitly disclose browser session storage risks and encrypt if supported; separate profiles/accounts per grant. No automated extraction of user browser credentials.

OAuth uses provider-supported auth flow, PKCE/state where applicable, secure redirect, least scopes; no embedded client secret in distributable public binary. Token refresh only granted connector, network enabled and vault unlocked. Revoke disconnect and disable routines. Secure entry belongs to native UI or controlled browser direct user control; pause recording/model screen observation; secret ref injected only by adapter for exact recipient. Redact headers, query tokens, sensitive DOM/output; can’t guarantee redaction for arbitrary websites, disable capture on sign-in. User takeover for OTP, MFA, CAPTCHA, passkey; no circumvent.

## Network and privacy

Strict offline means no app agent DNS/HTTP/network except local IPC/loopback. V1 online catalog separate. Online Asuras options per service: read-only web, allowed connectors read, approved write; never use any AI/cloud inference/embedding endpoint even via custom tool. Network-capable tools controlled by egress broker or verified worker isolation; if not enforceable do not enable. External tool prompt/attachment/share content requires explicit preview and user authorization; no automatic sending model context to MCP servers. URLs must come from real sources, do not invent official API links. Disable telemetry default permanently unless separate explicitly designed privacy approval; no analytics required.

## Audit and retention

Record request actor, action category, target label/ref, policy decision/rule, timestamp, run/step, digest, outcome, correlation ID. No raw secret, hidden chain-of-thought, full raw external payload or prompt in diagnostics by default. Private transcript is separate protected data; user export with redaction. Retention configurable, backups explicit, deletion previews references; no promise secure erasure on flash wear leveling. Security tests include synthetic fake secrets canary and packet capture. Emergency revoke all connectors stops queued actions and invalidates approvals; mark already-dispatched effect uncertain if cannot verify.
