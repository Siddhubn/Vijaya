# Model Registry & Recommendation

## Registry philosophy

Model metadata is data, not application logic. The catalog must evolve without rewriting the recommendation engine.

## Model record

```json
{
  "id": "example-model",
  "display_name": "Example Model",
  "publisher": "Official Publisher",
  "license": "license-id",
  "capabilities": ["text", "code"],
  "architectures": ["llama"],
  "variants": [
    {
      "id": "q4_k_m",
      "format": "gguf",
      "quantization": "Q4_K_M",
      "size_bytes": 0,
      "estimated_ram_bytes": 0,
      "estimated_vram_bytes": 0,
      "context_tokens": 8192,
      "source": {
        "type": "official",
        "url": "",
        "filename": ""
      },
      "sha256": "",
      "runtime_support": ["llama.cpp"]
    }
  ]
}
```

## Official-source policy

A model is eligible for one-click discovery/download only when its source can be verified as an official publisher/repository or a trusted official distribution channel.

The UI must display:
- publisher
- official source
- model license
- exact file
- quantization
- size
- checksum
- capabilities

Never fabricate a download URL.

## Import pipeline

```text
select file
 -> identify container/format
 -> parse model metadata
 -> detect architecture
 -> detect quantization
 -> calculate checksum
 -> compare expected checksum if known
 -> estimate memory
 -> check storage
 -> check host compatibility
 -> register
 -> smoke test
 -> activate
```

## Recommendation score

Use a weighted score, not a single hard threshold.

Example:

```text
score =
  0.30 * hardware_fit
+ 0.20 * memory_fit
+ 0.15 * task_fit
+ 0.10 * runtime_support
+ 0.10 * performance_estimate
+ 0.05 * storage_fit
+ 0.05 * benchmark_history
+ 0.05 * user_preference
```

Each component must be normalized to 0–1.

## Hard constraints

A model must be rejected if:
- required format/runtime is unsupported,
- artifact is corrupt,
- checksum is invalid when checksum is authoritative,
- storage cannot hold it with safety margin,
- estimated resource usage exceeds configured safety limits.

## Fallback

If the selected model is too heavy:
1. show why,
2. recommend the nearest compatible variant,
3. preserve the user's task choice,
4. allow explicit override with warning.

## Model lifecycle

`discovered -> downloading -> verifying -> installed -> tested -> active/inactive -> removed`

A failed download never becomes `installed`.

## Benchmark record

Store:
- host fingerprint
- model ID/variant
- runtime/backend
- context
- tokens/sec
- first-token latency
- peak RAM
- peak VRAM
- timestamp
