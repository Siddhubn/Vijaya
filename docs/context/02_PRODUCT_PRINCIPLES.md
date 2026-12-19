# Product & Engineering Principles

## Non-negotiables

- Local inference only.
- No prompt, conversation, document, image, source code, or user file is sent to a cloud LLM.
- Internet is optional and used only for model discovery/download, metadata/checksum retrieval, and explicitly enabled application/runtime updates.
- The portable device is the source of truth for models, conversations, configuration, indexes and local knowledge.
- The same device must adapt to different supported host machines.
- Never assume advertised USB/SD speed equals real throughput.
- Never assume GPU VRAM alone determines compatibility; consider system RAM, CPU, backend, context, quantization and free storage.
- Never hardcode a single "best model".
- Model metadata must be data-driven.
- Official model sources and checksums must be verifiable.
- Existing valid models must be discovered and reused.
- A failed model recommendation must degrade to a lighter compatible model rather than crash.
- A removable-device disconnect must not corrupt persistent state.
- No destructive model/storage operation without explicit user confirmation.
- Secrets must not be written into prompts, chat history, diagnostics or ordinary logs.
- Configuration must be portable and host-specific overrides must be separated from device-wide state.
- GUI, CLI and localhost API must use the same orchestration layer.
- Runtime-specific details must not leak into UI business logic.

## UX principles

- Explain hardware decisions in plain language.
- Always show why a model is recommended.
- Show online/offline state clearly.
- Show what is stored locally.
- Never hide a model download behind an inference action.
- Prefer safe defaults over maximum performance.
- Advanced controls exist, but normal users should not need to understand CUDA, GPU layers, context windows or quantization.
- Every destructive action has a preview/confirmation.
- Long operations show progress, speed, ETA where reliable, and cancellability.
- Errors must be actionable.

## Engineering principles

- Strong module boundaries.
- Typed interfaces at subsystem boundaries.
- Deterministic configuration resolution.
- Idempotent discovery and registration.
- Atomic persistence writes.
- Migration-safe schemas.
- Structured logs.
- Reproducible builds.
- Tests before optimization.
- Benchmark before claiming performance.
- No unrelated file changes during focused work.
