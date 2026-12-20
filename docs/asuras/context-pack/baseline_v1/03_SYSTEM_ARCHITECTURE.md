# PortaLLM System Architecture

## High-level architecture

```text
+-------------------------------------------------------------+
|                         USER EXPERIENCE                     |
| GUI | CLI | Local OpenAI-Compatible API | Launcher         |
+-----------------------------+-------------------------------+
                              |
+-----------------------------v-------------------------------+
|                       AI ORCHESTRATOR                       |
| Session | Model Manager | Capability Engine | RAG | Tools |
| Conversation | Prompting | Context | Policy | Routing      |
+-----------------------------+-------------------------------+
                              |
+-----------------------------v-------------------------------+
|                       RUNTIME LAYER                         |
| Runtime Adapter | llama.cpp | CPU | CUDA | Vulkan | ...   |
+-----------------------------+-------------------------------+
                              |
+-----------------------------v-------------------------------+
|                     PORTABLE DEVICE LAYER                   |
| Models | Config | Conversations | Knowledge | Cache | Logs |
| Registry | Runtime binaries | Migrations | Backups         |
+-------------------------------------------------------------+
                              ^
                              |
                    HOST CAPABILITY SCAN
                    CPU / RAM / GPU / OS
                    Filesystem / Storage
```

## Core components

### 1. Launcher
Responsible for:
- finding the portable installation root
- validating platform
- selecting the correct runtime binary
- acquiring a process lock
- starting the local daemon/API
- opening GUI
- clean shutdown

### 2. Hardware Capability Engine
Produces a normalized `HardwareCapabilityProfile`.

Inputs:
- OS
- architecture
- CPU
- RAM
- GPU(s)
- VRAM
- driver/backend support
- available system resources
- storage performance

### 3. Storage Manager
Responsible for:
- portable-root discovery
- device identity
- filesystem checks
- free-space checks
- read/write probes
- safe-path handling
- atomic writes
- disconnect protection

### 4. Model Registry
Tracks:
- installed model identity
- source
- format
- quantization
- capabilities
- checksum
- file location
- compatibility
- activation state
- benchmark results

### 5. Recommendation Engine
Ranks compatible model variants using:
- hardware fit
- memory fit
- task fit
- performance expectation
- storage cost
- runtime support
- measured benchmark history

### 6. Runtime Manager
Responsible for:
- runtime discovery
- runtime selection
- model loading
- adaptive parameters
- process lifecycle
- health checks
- unload/switch
- graceful cancellation

### 7. Conversation Store
Persists:
- sessions
- messages
- attachments
- model used
- host profile
- timestamps
- export metadata

### 8. Knowledge/RAG
Handles:
- document ingestion
- parsing
- chunking
- embeddings
- local vector index
- retrieval
- citation/source tracking

### 9. Multimodal Adapter
Normalizes:
- image input
- document/image extraction
- vision-capable model selection
- capability checks

### 10. Local API
OpenAI-compatible where practical:
- chat completions
- model listing
- health
- embeddings/local retrieval endpoints as appropriate

## Process model

Prefer a single local orchestrator service with child inference runtime processes.

The GUI and CLI should communicate with the orchestrator rather than loading models independently.

## Data flow

```text
User input
  -> UI/CLI/API
  -> Session Manager
  -> Policy/Capability check
  -> Model Router
  -> Context Builder
  -> RAG (optional)
  -> Runtime Adapter
  -> llama.cpp process
  -> streamed tokens
  -> persistence
  -> UI/CLI/API
```

## Isolation

The runtime process should be restartable independently from the orchestrator. A runtime crash must not destroy conversation state.

## Design constraint

No component should depend on a particular removable-media transport. USB flash, SSD, HDD and SD/card readers are all represented as mounted portable storage volumes.
