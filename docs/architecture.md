# Architecture

Vijaya separates the desktop, CLI and loopback API from the Rust core. The core owns portable state and local runtime orchestration.

- **Desktop** — React and Tauri provide the workspace and native commands.
- **Core** — Rust modules manage hardware scanning, model registration, runtime processes, retrieval, backups and updates.
- **Runtime** — A local llama.cpp server handles inference and embeddings over authenticated loopback connections.
- **Persistence** — SQLite stores registry records, conversations, chunks, embeddings and benchmarks. Model and document files live alongside the database.
- **Portable launcher** — Starts the desktop or CLI and applies verified staged updates before opening the application.

The original design documents are preserved in the [context pack](context/01_CONTEXT_PACK_INDEX.md). Current behavior is defined by the code and the guides in this directory.
