# Implementation Roadmap

## Phase 0 — Foundation
- repository scaffold
- CI
- Rust workspace
- React/Tauri shell
- SQLite migrations
- logging/config
- portable root detection
- process locking

## Phase 1 — Hardware & Storage
- host scanner
- GPU/backend detection
- portable storage scanner
- filesystem checks
- storage performance probe
- device ID
- hardware profile persistence

## Phase 2 — Model Management
- model registry
- GGUF metadata inspection
- checksum verification
- import wizard backend
- official catalog schema
- install/remove/activate
- storage safety

## Phase 3 — Runtime
- llama.cpp adapter
- CPU backend
- CUDA adapter
- Vulkan fallback
- runtime lifecycle
- streaming generation
- adaptive configuration
- fallback behavior

## Phase 4 — GUI
- first-run flow
- dashboard
- models
- chat
- hardware
- settings
- diagnostics
- conversations

## Phase 5 — CLI & API
- CLI commands
- OpenAI-compatible local API
- authentication/loopback controls
- JSON output

## Phase 6 — Persistence & RAG
- conversation search/export
- document ingestion
- embeddings
- vector index
- source references

## Phase 7 — Multimodal
- image attachment
- vision model routing
- image validation
- multimodal persistence

## Phase 8 — Hardening
- crash recovery
- disconnect recovery
- update/rollback
- security review
- benchmark suite
- packaging
- release signing

## Definition of phase completion

A phase is complete only when:
- implementation exists
- tests exist
- diagnostics exist where applicable
- documentation is updated
- no known critical regression exists
