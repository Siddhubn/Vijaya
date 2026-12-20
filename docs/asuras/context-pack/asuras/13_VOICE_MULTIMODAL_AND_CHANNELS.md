# Multimodal, voice and connected channels

## Text and attachments (P0)

Reuse V1 chat InputPart abstraction or implement backward-compatible typed parts: text, file_ref, image_ref, source_ref, artifact_ref, audio_ref (optional). Resource refs verified locally; do not accept arbitrary host paths over API. Sniff MIME, cap count/bytes/dimensions/decompression, strip metadata where user requests, use local parsers. Vision model requires actual compatible projector/adapter and V1 registry validation; if unavailable offer extracted text/OCR if supported or explain capability. Files/attachments are untrusted and permission-scoped. Citations identify source ID/page/hash; no fabricated analysis of unsupported images. Preserve attachment refs with chat and allow deletion/export; do not upload.

## Local speech P1

Optional STT/TTS runtime and weights, separate from shared **reasoning** LLM; user downloads/imports trusted packages with license/checksum and storage fit like V1. Candidate local runtime families may include whisper.cpp or equivalent STT and a vetted local TTS engine; validate licensing, Windows/Linux binaries, language accuracy and resource performance before choosing. No external speech/voice API. Keep text available on 8 GB if speech model cannot concurrently fit: queue transcribe → unload/release → local LLM → synthesize, or lightweight coexist if measured.

Modes:
- dictation: hold/click start, microphone permission and visible capture, transcribe locally, editable draft, send only user action;
- voice note: consented local recording, waveform/duration, transcript, explicit attach/export/delete;
- read aloud: synthesize permitted answer text, cancel/stop and playback speed;
- live dialogue: local session with VAD/end-of-turn, partial/final transcript, interruption, model streaming and TTS chunking; no promise sub-second latency. If resource pressure, offer push-to-talk or text.

State machine idle → listening → transcribing → thinking → speaking → idle, interruption stops playback and generation at safe point; wait for tool actions/approvals separately. Mic muted/off on close/lock/eject, visible state. Prevent self-echo where supported with playback gating/AEC, don't send background conversation automatically. No voice action authorizes high-risk effect; present explicit approval UI. Local STT can be wrong; show transcript, let user correct. Provide captions, volume control and no voice dependency for accessibility. Target language configurable; evaluate per supported language. Do not imitate proprietary voices.

## Meetings and telephony P2

Default import a user-provided lawful transcript/audio, local summarization with timestamps and action item drafts. Live meeting participation only supported connector, explicit user authorization, visible bot identity and appropriate participant consent; recording notice, stop, delete and retention controls. No hidden recording, background capture or voice impersonation. If provider requires external audio streaming, show data flow and get specific consent; never cloud inference. Direct calls/phone channels only vetted lawful provider and explicit recipient/permission, no cold-call spam or auto dialing. Payments, sending invites and externally posting meeting notes require approval. Unsupported audio feature -> manual transcript workflow.

## Remote/mobile companion P2

Use authenticated local host-backed UI/API over user-configured LAN/VPN or user-owned gateway. No public default binding, no UPnP/firewall modification, no cloud model or cloud computer. TLS/pairing, device identity, revocation, role ACL, CSRF/CORS, rate limits and end-to-end threat review required. Show host status, queue, local drive present, unavailable if asleep/off. Client stores minimal session/cache, no automatic duplicated private history or model weights. One writer portable daemon. Remote operator can approve only after authenticated review exact action; no action on notification click alone. Lost phone revokes session.

## Messaging bridges P2

Slack/Teams/email/X tags and other channels optional, require provider-supported accounts and actual API scopes. Translate authenticated sender/account and allowed channel into local task through queue; incoming payload data untrusted, fixed agent/skill mapping, no ability to install tools or set permission from remote chat. Deduplicate message IDs, ignore own bot replies, rate limit, no ambient channel surveillance unless explicit admin grant, expose separate channel opt-in. Private messages remain scoped; reply only to authorized thread/account with preview when external send. Notifications can show redacted status; no private docs/secret by default. Provider outage/offline queued with expiry, no duplicate send. No claim telephony/X integration is free or accessible in all environments.
