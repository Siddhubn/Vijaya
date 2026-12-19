# Getting started

## Install

1. Download the appropriate x64 ZIP from [Releases](https://github.com/Siddhubn/Vijaya/releases/latest).
2. Optionally verify its provenance with `gh attestation verify FILE --repo Siddhubn/Vijaya`.
3. Extract the complete `Vijaya` folder to writable local or removable storage.
4. Start `Vijaya.exe` on Windows or `./Vijaya` on Linux.

Windows needs WebView2. Linux needs WebKitGTK 4.1 and the usual desktop libraries. The portable CPU runtime is included. No model weights are bundled.

## First model

Import a local GGUF file from **Models**, or enable catalog discovery and downloads in **Settings** and choose a catalog entry. Review the model's license and source before downloading. Select a compatible model in **Chat**.

For a vision model, import its matching GGUF projector through **Settings → Vision model**. Vijaya copies it to the portable library. Compatibility depends on the model and projector pair.

## Knowledge

Add documents in **Knowledge**. DOCX, text, Markdown and common source formats are read locally. PDF extraction requires `pdftotext`. Choose an embedding model in Settings and reindex for vector retrieval. Without one, search uses keywords.

## Moving the drive

Close Vijaya and use the operating system's safe-eject control before disconnecting storage. If storage disconnects while the desktop is open, reconnect the same installation at its original path. Vijaya checks the installation identity and database before resuming. Avoid unplugging during writes.

## Troubleshooting

- **No model loads** — Run `./Vijaya doctor`, verify the model checksum and check available RAM.
- **Desktop does not start** — Check WebView2 on Windows or WebKitGTK 4.1 on Linux. Use the CLI for diagnostics.
- **PDF import fails** — Install the host's `pdftotext` utility.
- **GPU unavailable** — The bundled release uses CPU inference. GPU acceleration requires a compatible llama.cpp runtime and drivers. See [Development](development.md).
- **Insufficient storage** — Free space or adjust the configured safety reserve in `config/settings.toml`.
