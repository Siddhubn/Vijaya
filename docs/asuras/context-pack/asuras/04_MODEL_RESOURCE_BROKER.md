# Shared local model broker and capacity

## Invariants

An Asura is a profile, not an LLM. Agent identity and instructions live in context/state, not weights. Reuse V1 installed model variant ID and runtime adapter; no additional model copies and no cloud fallback. One local loaded model default, ordinary chat and Asura jobs share resource arbitration. Embedding, vision projector, speech and media components consume independent resources but are scheduled within budget. Never claim tool-capability from parameter count alone.

## Selection algorithm

Hard filter: artifact ready and integrity status valid, architecture/runtime support, platform backend actually probed, task modality (vision requires supported projector), format/quantization, predicted peak including weights/offload buffers/KV/context/worker and OS reserve, disk/temp limits, actual free resources. Model task support is evaluated with fixtures; distinguish native tool format, constrained JSON, text only, incompatible. Unknown is NOT compatible for effects. Choose pinned variant if eligible else ask/auto choose existing suitable variant according to explicit preferences; record fallback. Prefer currently loaded compatible variant to avoid slow reload. Score candidates measured correctness (structured output/task), fit, context and speed, task modality, preferences. Never use guessed benchmark figures as actual.

```text
budget_ram = max(0, available_ram - host_headroom - coordinator_reserve - worker_reserve)
budget_vram = max(0, available_vram - display_safety_margin)
estimated_ram = resident_weights_on_cpu + CPU buffers + CPU KV + worker peak + app delta
estimated_vram = offloaded_weights + GPU KV + compute buffers
```

Use backend/model metadata for estimate; shared/unified memory counted once against system RAM, do not treat shared iGPU memory as dedicated. Free VRAM may be unavailable; use conservative estimate + probe. Storage size alone is not runtime memory. Respect V1 disk margin and filesystem limits. Prefer bounded context and small batch before switching model; don't allocate swap as planned normal operation; OOM stops, reduces once, then blocks. Record observed high-water marks and use them conservatively for similar host/model/backend context.

## Proposed initial policy (not benchmark claims)

| Host | Default | Context start | Tool scheduling |
|---|---|---|---|
| 8 GB CPU only, free RAM measured adequate | lightweight 1–3B Q4 GGUF with verified schema/tool behavior; if no eligible model chat/plan-only | 2048–4096 tokens subject to metadata | one LLM lease, one light worker, sequential agents |
| 16 GB CPU | eligible 3–4B Q4, optional bigger variant only if measured fit | 4096 | one LLM, up to 2 independent light tools if fit |
| 16 GB + RTX 3050 4/6 GB (detect actual VRAM) | eligible 3–4B Q4 partial/full offload; vision only after probe | 4096–8192 if fit | one LLM, limited tools |
| 32 GB or more + higher VRAM | best evaluated installed variant, hybrid as appropriate | 8192 initial, tune | one model by default, bounded tool parallelism; additional model load opt-in only after resource tests |

Use V1 catalog instead of baking current models in binary. Candidate families from V1: Qwen3 small, Llama 3.2 1B/3B, Gemma 3 1B/4B; verify publisher/download, actual chat template, tool reliability, license and projector availability. For small models run deterministic plans with short schema, few tools and external validation; no assumption of frontier reasoning. May prefer smaller instruction model with better tool accuracy. User's Lenovo has reported RTX 3050 6 GB and 16 GB RAM, but never hardcode those specs.

## Broker interface

- resolve(request: task capabilities + current host + settings) -> variant, backend, RuntimeConfig, alternatives, rationale.
- acquire(run_id, priority, resource_budget, cancellation_token) -> exclusive model generation lease or queue position.
- generate(lease, context, schema, max_tokens, stream) -> structured response and actual usage.
- release(lease), cancel(run/lease), unload_idle, on_host_change.
- preflight tool schema smoke probe (local test fixture, no side effects).

Queue interactive chats fair priority with starvation bound; cap background jobs per agent. Only one generation at a time on initial hosts; interleave at generation completion. Never mix prefix/KV caches across agents unless exact same trusted prompt and no private content (initially disable cross-agent KV reuse). Leases release while awaiting user/tool; model may stay resident for warm start subject to pressure. During model switching stop admissions, drain, unload and revalidate. Keep durable history but rebuild context; no portable GPU memory dump.

## Context composition

Reserve completion never below task minimum; policy/system and typed tool definitions fixed. Select relevant role, task/plan, recent messages, scoped memory and retrieved chunks; reduce number of tools or summarize older data using local model only. Maintain references for sources; preserve approval-relevant inputs outside truncation. JSON schema output constrained where runtime supports, parse strictly, reject unknown tools and arguments. Tool fallback must not parse arbitrary text as shell. If model can't produce reliable bounded actions, mark "conversation only" and offer manual selection.

## Monitoring

Track load cold/warm, prompt evaluation, tokens/s, time to first token, peak RAM/VRAM, worker peak, queue wait, cancellation/timeout, schema repair rates and completion/blocked outcomes. Sampling bounded (e.g. resource observations every 2s while active; stop when idle). Diagnostics show model and backend verified vs estimate. Gate tests on correct behavior and no resource exhaustion; record actual performance with hardware and context, no one-size speed.
