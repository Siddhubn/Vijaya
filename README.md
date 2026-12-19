<div align="center">
  <img src="assets/hero.svg" width="100%" alt="Vijaya — Portable Local AI" />
</div>
<div align="center">
  <img src="https://img.shields.io/badge/STATUS-IN%20DEVELOPMENT-DC143C?style=for-the-badge" alt="In development" />
  <img src="https://img.shields.io/badge/LICENSE-MIT-111111?style=for-the-badge" alt="MIT" />
  <img src="https://img.shields.io/badge/INFERENCE-LOCAL-DC143C?style=for-the-badge" alt="Local inference" />
  <img src="https://img.shields.io/badge/PLATFORM-WINDOWS%20%7C%20LINUX-111111?style=for-the-badge" alt="Windows and Linux" />
</div>

## About Vijaya

**Vijaya is an open-source portable local AI platform.** Keep models, conversations and knowledge on removable storage and run inference on the host computer. Network access is opt-in for the model catalog and downloads.

## Features

- Portable storage for USB drives, SSDs, HDDs and SD cards
- Host hardware detection and memory-based model recommendations
- GGUF import, checksum verification and model management
- Local llama.cpp runtime integration
- Desktop workspace, CLI and authenticated loopback API
- Persistent conversations and local document retrieval
- Storage diagnostics and host-specific benchmark records

## Getting started

Install Rust, Node.js and the Tauri platform prerequisites. Obtain a compatible official llama.cpp `llama-server` binary for your OS and place it in `<portable-root>/runtime/linux-x64/` or `windows-x64/` as appropriate. Review the runtime license and verify its checksum before use.

```sh
cargo test --workspace
cargo run -p vijaya -- --root ./app-data hardware
cargo run -p vijaya -- --root ./app-data import /path/to/model.gguf
cargo run -p vijaya -- --root ./app-data models
cargo run -p vijaya -- --root ./app-data chat --model MODEL_ID
```

Set `VIJAYA_ROOT` to the same portable directory for desktop use. Set `VIJAYA_LLAMA_SERVER` to an absolute binary path for development if desired.

```sh
cd apps/desktop
npm ci
npm run tauri dev
```

## Local API

Run `vijaya --root PATH serve`. The API binds to 127.0.0.1:8765 by default. Read the generated `state/api-token` locally and use it as a Bearer token. See [API specification](docs/context/11_API_SPECIFICATION.md).

## Development

The Rust workspace contains the core, CLI and API. The desktop app lives in `apps/desktop`. The original requirements are preserved in [the context pack](docs/context/01_CONTEXT_PACK_INDEX.md).

PDF indexing requires `pdftotext`. Model inference requires a separately installed llama.cpp runtime and a compatible GGUF model. Cross-platform packaging and real hardware acceptance testing remain in progress.

## License

[MIT License](LICENSE)

### Vision models

For a compatible multimodal GGUF, set `VIJAYA_VISION_MODEL` to its registry ID and `VIJAYA_MMPROJ` to the absolute path of its matching llama.cpp projector. Restart Vijaya after changing these variables. The desktop composer and local chat API accept PNG and JPEG images for that model. Projector compatibility depends on the runtime and model.
