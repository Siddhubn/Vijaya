# Technology Stack

## Target MVP

### Application
- Language: Rust
- Reason: strong cross-platform systems support, safe filesystem/process handling, efficient binaries, good CLI support.
- GUI: Tauri 2 + React + TypeScript.
- Styling: Tailwind CSS.
- Local API: Axum.
- Serialization: serde.
- Database: SQLite.
- Async runtime: Tokio.
- Logging: tracing.
- CLI: clap.
- HTTP client: reqwest.
- Hashing: sha2.
- File watching: notify where needed.

### AI runtime
- Primary: llama.cpp.
- CPU backend: native CPU.
- NVIDIA: CUDA when available.
- Cross-vendor fallback: Vulkan where practical.
- Runtime adapter isolates backend-specific details.

### Local embeddings/RAG
- Embedding runtime should be local and swappable.
- Initial implementation can use llama.cpp-compatible embedding models where suitable.
- Vector storage may begin in SQLite with a local vector extension or a dedicated local index abstraction.
- Do not couple the product to a hosted vector database.

## Why Rust

The product is fundamentally a portable systems application:
- hardware inspection
- process management
- filesystem safety
- removable media handling
- binary/runtime packaging
- cross-platform distribution
- low idle overhead

Rust provides a strong foundation for these concerns.

## Frontend boundary

React must not directly:
- inspect hardware
- manipulate model files
- spawn inference binaries
- write database files
- decide compatibility

Those actions belong behind typed application commands/API endpoints.

## Technology substitution rule

A component may be replaced only when:
1. behavior remains compatible,
2. no product requirement is weakened,
3. security/privacy is preserved,
4. portability is preserved,
5. tests are updated,
6. the decision is documented.
