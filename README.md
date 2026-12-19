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

**Vijaya is an open-source portable local AI platform.** Carry models, conversations and knowledge on removable storage and run inference on the host computer. Network access is opt-in. No account or API key is required for local inference.

## Features

- Portable storage for USB drives, SSDs, HDDs and SD cards
- Host hardware detection, model recommendations and automatic runtime adaptation
- GGUF import, checksum verification, model catalog and management
- Local llama.cpp inference, streaming chat and vision input for compatible models
- Desktop workspace, CLI and authenticated loopback API
- Persistent conversations, local document retrieval and optional embedding models
- Storage diagnostics, host-specific benchmarks and staged portable updates

## Getting started

Download the portable ZIP for your OS from the repository’s Releases page when available. Extract the entire `Vijaya` directory to your drive, then run `Vijaya` on Linux or `Vijaya.exe` on Windows. The bundled CPU runtime works offline. Import a compatible GGUF model to begin chatting. The portable directory must be writable.

Linux desktop use requires WebKitGTK 4.1 and the usual system desktop libraries. Windows requires the WebView2 runtime. PDF indexing requires `pdftotext` on the host. Vision models also require a matching projector. Set `VIJAYA_VISION_MODEL` to the registry ID and `VIJAYA_MMPROJ` to the projector path before starting Vijaya.

Pass arguments to the launcher to use the CLI.

```sh
./Vijaya hardware
./Vijaya import /path/to/model.gguf
./Vijaya models
./Vijaya chat --model MODEL_ID
./Vijaya knowledge add /path/to/document.txt
```

Select an embedding GGUF in Settings or with `config --embedding-model MODEL_ID`, then reindex knowledge. Without an embedding model, retrieval uses keyword search. Online catalog, downloads and updates can be enabled in Settings. Updates stage verified releases and apply on the next launcher start. The previous application and runtime can be restored through rollback.

## Local API

Run `./Vijaya serve`. The API binds to 127.0.0.1:8765 by default. Read the generated `state/api-token` locally and use it as a Bearer token. See the [API specification](docs/context/11_API_SPECIFICATION.md).

## Development and packaging

Install stable Rust, Node.js 22, Python 3.11 or newer and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
npm --prefix apps/desktop ci
npm --prefix apps/desktop run build
cargo test --workspace --locked
cargo build --release --workspace --locked
cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml --features custom-protocol --target-dir target --locked
```

To stage a Linux CPU bundle, collect notices and fetch the pinned, checksum-verified runtime.

```sh
python3 scripts/collect_notices.py --target x86_64-unknown-linux-gnu --output build-portable/notices
python3 scripts/package_portable.py --platform linux-x64-cpu --binaries target/release --output build-portable/Vijaya --notices build-portable/notices --fetch-runtime
mkdir -p dist-portable
python3 scripts/archive_portable.py build-portable/Vijaya dist-portable/Vijaya-v0.1.0-linux-x64.zip
```

Use `windows-x64-cpu` on Windows, or a Vulkan platform from [the runtime catalog](catalog/llama-runtime.json) for a GPU-enabled build. Build output directories must be new. Models and personal data are never included in the bundle. Tagged releases matching the Cargo version are built by the portable release workflow.

For development, `VIJAYA_ROOT` selects the data directory and `VIJAYA_LLAMA_SERVER` can point to a compatible local server. Start the desktop app with `npm --prefix apps/desktop run tauri dev`.

The original requirements are in the [context pack](docs/context/01_CONTEXT_PACK_INDEX.md).

## License

[MIT License](LICENSE). Bundled components retain their own licenses in `third_party`.
