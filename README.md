<div align="center">
  <img src="assets/hero.svg" width="100%" alt="Vijaya — Portable Local AI, coming soon" />
</div>

<div align="center">
  <img src="https://img.shields.io/badge/STATUS-COMING%20SOON-DC143C?style=for-the-badge" alt="Coming soon" />
  <img src="https://img.shields.io/badge/LICENSE-MIT-111111?style=for-the-badge" alt="MIT license" />
  <img src="https://img.shields.io/badge/INFERENCE-LOCAL-DC143C?style=for-the-badge" alt="Local inference" />
  <img src="https://img.shields.io/badge/PLATFORM-WINDOWS%20%7C%20LINUX-111111?style=for-the-badge" alt="Windows and Linux" />
</div>

## About Vijaya

**Vijaya is an open-source portable local AI platform.** The planned application carries models, conversations, configuration and local knowledge on removable storage, adapting inference to the computer it connects to.

No cloud inference, mandatory internet, vendor account or API key is required. Optional online features will support model discovery, downloads and updates.

## Planned features

- **Portable AI** — Run from USB drives, external SSDs, HDDs and SD cards.
- **Hardware detection** — Inspect CPU, RAM, GPU, VRAM and storage to recommend compatible models.
- **Adaptive inference** — Configure llama.cpp for CPU, CUDA or Vulkan where supported.
- **Model management** — Import, verify, organize and switch GGUF models.
- **Desktop, CLI and local API** — Access the same local orchestration through each interface.
- **Persistent conversations** — Keep chat history and settings on the portable device.
- **Local knowledge** — Retrieve relevant document passages with source references.
- **Multimodal input** — Support images with compatible vision models.
- **Storage safety** — Plan for safe removal, integrity checks and recovery.
- **Diagnostics** — Inspect system health and record host-specific benchmarks.

## Planned technology

| Component | Technology |
| --- | --- |
| Core | Rust, Tokio |
| Desktop | Tauri 2, React, TypeScript |
| Inference | llama.cpp |
| Storage | SQLite |
| Local API | Axum |
| CLI | clap |

## Project status

**Coming soon.** Vijaya is in the specification and planning stage. The initial targets are Windows x64 and Linux x64. Features listed above are planned and are not yet implemented.

## License

Vijaya is available under the [MIT License](LICENSE).
