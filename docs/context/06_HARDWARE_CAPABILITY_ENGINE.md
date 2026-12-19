# Hardware Capability Engine

## Goal

Normalize any supported host into a deterministic capability profile used by model recommendation and runtime configuration.

## Profile

```json
{
  "schema_version": 1,
  "os": "windows|linux|macos",
  "architecture": "x86_64|arm64",
  "cpu": {
    "vendor": "",
    "model": "",
    "cores": 0,
    "threads": 0,
    "features": []
  },
  "memory": {
    "total_bytes": 0,
    "available_bytes": 0
  },
  "gpus": [
    {
      "vendor": "nvidia|amd|intel|apple|unknown",
      "model": "",
      "vram_bytes": 0,
      "driver": "",
      "backends": ["cuda"]
    }
  ],
  "storage": {
    "portable_free_bytes": 0,
    "portable_total_bytes": 0,
    "filesystem": "",
    "read_mbps": 0,
    "write_mbps": 0
  },
  "runtime": {
    "cpu_supported": true,
    "cuda_supported": false,
    "vulkan_supported": false
  }
}
```

## Detection rules

- Distinguish total RAM from available RAM.
- Detect all GPUs, not only the primary GPU.
- Do not infer VRAM from system RAM.
- Detect backend support independently from GPU vendor.
- Record detection confidence and errors.
- Never fail the whole application because one sensor is unavailable.
- Storage throughput measurements are optional and must be bounded to avoid excessive writes.
- Hardware scan must be safe on machines where elevated privileges are unavailable.

## Capability tiers

### Tier A
GPU acceleration + sufficient RAM/VRAM for medium models.

### Tier B
GPU available but VRAM constrained; hybrid CPU/GPU execution.

### Tier C
CPU-only with 16GB+ RAM; small quantized models.

### Tier D
CPU-only with 8GB RAM; very small quantized models.

These are recommendation tiers, not hardcoded hardware classifications.

## Resource budget

Reserve memory for:
- operating system
- GUI
- orchestrator
- runtime overhead
- model
- KV cache/context
- RAG/embedding process

Never allocate the full reported RAM/VRAM.
