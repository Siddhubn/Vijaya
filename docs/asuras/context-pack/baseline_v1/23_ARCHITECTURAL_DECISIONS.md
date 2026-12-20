# Architectural Decisions

## ADR-001: Local-first inference
**Decision:** All inference is local.

**Reason:** This is the defining privacy and portability requirement.

## ADR-002: llama.cpp as initial runtime
**Decision:** Use llama.cpp behind a runtime adapter.

**Reason:** Strong local GGUF support and broad CPU/GPU portability.

## ADR-003: Rust core
**Decision:** Rust for the application/system core.

**Reason:** Cross-platform systems programming, process control, filesystem safety and distribution.

## ADR-004: Tauri + React
**Decision:** Tauri desktop shell with React UI.

**Reason:** Rich UI with low desktop overhead while keeping systems logic native.

## ADR-005: SQLite
**Decision:** SQLite for local state.

**Reason:** Portable, transactional, zero-server, suitable for removable-device deployment.

## ADR-006: Data-driven model registry
**Decision:** Model compatibility and metadata are catalog data.

**Reason:** Models and quantizations evolve faster than application releases.

## ADR-007: Mounted-volume abstraction
**Decision:** USB, SSD, HDD and SD/card readers are handled through a common portable-storage abstraction.

**Reason:** Transport details should not leak into product logic.

## ADR-008: Host-specific adaptation
**Decision:** Store host profiles separately from portable state.

**Reason:** The same device must safely adapt to different machines.

## ADR-009: Loopback API
**Decision:** Local API binds to loopback by default.

**Reason:** Enables integrations without exposing a network service accidentally.

## ADR-010: Runtime process isolation
**Decision:** Inference runtime is restartable independently.

**Reason:** Runtime crashes must not corrupt application state.
