<div align="center">
  <img src="assets/hero.svg" width="100%" alt="Vijaya — Portable Local AI" />
</div>
<div align="center">
  <a href="https://github.com/Siddhubn/Vijaya/releases/latest"><img src="https://img.shields.io/github/v/release/Siddhubn/Vijaya?style=for-the-badge&color=DC143C" alt="Latest stable release" /></a>
  <a href="https://github.com/Siddhubn/Vijaya/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Siddhubn/Vijaya/ci.yml?style=for-the-badge&label=CI&color=111111" alt="CI status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/LICENSE-MIT-111111?style=for-the-badge" alt="MIT license" /></a>
  <img src="https://img.shields.io/badge/INFERENCE-LOCAL-DC143C?style=for-the-badge" alt="Local inference" />
  <img src="https://img.shields.io/badge/PLATFORM-WINDOWS%20%7C%20LINUX-111111?style=for-the-badge" alt="Windows and Linux" />
</div>

## About

**Vijaya is an open-source, portable local AI platform.** Carry your models, conversations and knowledge on a removable drive and run inference on the host computer. Local inference needs no account, API key or internet connection.

## Vijaya v1.9.0 Asuras preview

The [v1.9.0 preview](https://github.com/Siddhubn/Vijaya/releases/tag/v1.9.0) adds optional local agents, scoped tools, task runs, reviewed approvals, memory, routines, local Pages and portable templates. It also includes an encrypted credential vault and opt-in read-only GitHub issue access. The [Asuras guide](docs/asuras/README.md) and [implementation ledger](docs/asuras/IMPLEMENTATION_STATUS.md) describe current limits, testing and the planned v2.0.0 release gates. The latest stable release remains 1.0.0.

## Download

Get the Windows x64 or Linux x64 CPU ZIP from [the latest stable release](https://github.com/Siddhubn/Vijaya/releases/latest). Extract the entire `Vijaya` directory to a writable drive.

- **Windows** — Run `Vijaya.exe`. The desktop requires Microsoft Edge WebView2.
- **Linux** — Run `./Vijaya`. The desktop requires WebKitGTK 4.1 and system desktop libraries.
- Import a compatible GGUF model to start chatting. Models are downloaded or imported separately.
- For portability across both systems, exFAT is a practical choice. Keep enough free space for models and the safety reserve.

See the [Getting started guide](docs/getting-started.md) for setup, vision and troubleshooting.

## Features

- **Portable workspace** — Store models, settings, conversations and knowledge on mounted USB drives, SSDs, HDDs or SD cards.
- **Hardware adaptation** — Detect host resources, rank compatible models and configure the local runtime.
- **Model management** — Import, verify, benchmark, rename, activate, replace and remove GGUF models.
- **Local chat** — Stream responses, render Markdown and code, attach files or supported images, and regenerate replies.
- **Knowledge retrieval** — Index text, code, Markdown, DOCX and PDF with local embeddings or keyword search.
- **Developer Mode** — Load bounded project or Git diff context for code, log, JSON, SQL and API assistance.
- **Asuras** — Create scoped agents, review plans and effects, maintain memory and skills, schedule local routines and edit revisioned Pages.
- **Connections** — Store credentials in an encrypted portable vault and explicitly authorize GitHub issue reads.
- **Data controls** — Search and export conversations, back up configuration or knowledge, and restore full backups to a new directory.
- **Local integration** — Use the desktop, CLI or authenticated loopback API.
- **Updates and diagnostics** — Stage application or runtime updates, replace models separately, roll back and inspect storage health.

## CLI

Pass arguments to the portable launcher.

```sh
./Vijaya hardware
./Vijaya import /path/to/model.gguf
./Vijaya models
./Vijaya chat --model MODEL_ID
./Vijaya knowledge add /path/to/document.txt
./Vijaya recommend --task coding
```

On Windows use `.\Vijaya.exe` with the same arguments. Run `./Vijaya --help` for all commands.

## Privacy and security

Network access is opt-in for catalog discovery, downloads, updates and Asuras online tools. Inference and embeddings run locally. The API binds to loopback and requires a generated bearer token. Full backups contain private data. See [Security](SECURITY.md) and the [privacy guide](docs/privacy.md).

## Documentation

- [Getting started](docs/getting-started.md) · [User guide](docs/user-guide.md)
- [Local API](docs/local-api.md) · [Architecture](docs/architecture.md)
- [Development and builds](docs/development.md) · [Release process](docs/releasing.md)
- [Original context pack](docs/context/01_CONTEXT_PACK_INDEX.md) · [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md) · [Support](SUPPORT.md) · [Code of conduct](CODE_OF_CONDUCT.md)

## License

Vijaya is released under the [MIT License](LICENSE). Models and bundled components retain their own licenses.
