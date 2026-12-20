# Target Repository Structure

```text
portallm/
├── apps/
│   ├── desktop/
│   │   ├── src/
│   │   └── src-tauri/
│   └── cli/
├── crates/
│   ├── core/
│   ├── hardware/
│   ├── storage/
│   ├── models/
│   ├── runtime/
│   ├── inference/
│   ├── conversations/
│   ├── rag/
│   ├── multimodal/
│   ├── api/
│   ├── diagnostics/
│   ├── security/
│   └── config/
├── runtime/
│   ├── windows-x64/
│   └── linux-x64/
├── catalog/
│   └── models/
├── migrations/
├── tests/
│   ├── unit/
│   ├── integration/
│   ├── e2e/
│   └── fixtures/
├── docs/
├── scripts/
├── Cargo.toml
├── README.md
└── LICENSE
```

## Boundary rules

- `core` contains domain contracts and shared types.
- `hardware` owns host inspection.
- `storage` owns portable filesystem behavior.
- `models` owns registry/import/catalog.
- `runtime` owns process/backend integration.
- `inference` owns generation orchestration.
- `conversations` owns chat persistence.
- `rag` owns local document/index pipeline.
- `api` exposes local contracts.
- `desktop` consumes APIs; it does not bypass domain services.

## Dependency direction

```text
UI/CLI/API
   ↓
Application/Orchestration
   ↓
Domain services
   ↓
Infrastructure adapters
```

Avoid circular dependencies.
