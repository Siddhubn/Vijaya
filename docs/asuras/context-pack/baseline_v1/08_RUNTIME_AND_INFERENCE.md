# Runtime & Inference

## Primary runtime

llama.cpp is the initial runtime abstraction.

The product must not expose llama.cpp command-line flags directly throughout the codebase. Use an internal normalized `RuntimeConfig`.

## RuntimeConfig

```json
{
  "model_path": "",
  "backend": "cpu|cuda|vulkan",
  "threads": 0,
  "gpu_layers": 0,
  "context_tokens": 8192,
  "batch_size": 512,
  "temperature": 0.7,
  "top_p": 0.9,
  "seed": -1
}
```

Values are resolved in this order:

1. safety limits
2. host capability profile
3. model profile
4. task profile
5. saved host override
6. user session override

## Runtime lifecycle

```text
unloaded
 -> preparing
 -> loading
 -> ready
 -> generating
 -> idle
 -> unloading
 -> unloaded
```

Failure transitions to `error`, then can restart independently.

## Model switching

- Do not unload the active model until the replacement is validated.
- Preserve conversation state before switching.
- Show expected memory impact.
- Prevent simultaneous model loading when it would exceed resource budget.

## Streaming

Tokens should stream through the orchestrator to GUI/CLI/API.

Cancellation must:
- stop generation,
- preserve completed assistant output if valid,
- release runtime resources.

## Context management

Implement:
- context budget
- truncation strategy
- conversation summarization only when explicitly configured
- system prompt budget
- RAG context budget
- attachment budget

Never silently exceed model context.

## Runtime health

Expose:
- process status
- loaded model
- backend
- memory usage if available
- generation state
- last error
- uptime
