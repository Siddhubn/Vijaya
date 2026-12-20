# PRD — PortaLLM: Portable Local AI Platform

**Working Name:** `PortaLLM`  
**Product Type:** Cross-platform portable local AI runtime + model manager + GUI + CLI  
**Primary Goal:** Run fully local LLMs from removable storage and automatically adapt model selection and runtime configuration to whatever computer the storage device is connected to.

---

## 1. Product Vision

Build a portable application that can be installed/configured on:

- USB flash drives
- USB SSDs
- External HDDs
- SD cards
- microSD cards
- SD cards connected through card readers
- Other removable storage devices

The storage device carries:

> **Application + models + configuration + conversation history + local knowledge + runtime**

When connected to a computer, the application detects the host's hardware and automatically determines the best way to run the available local models.

### Core Principle

> **No cloud LLM inference. No mandatory internet. No vendor account. No API key.**

Internet is used only when the user explicitly enables online functionality such as:

- Checking hardware compatibility
- Discovering models
- Retrieving official model metadata
- Downloading models
- Checking application updates

Inference remains local.

---

# 2. Core User Experience

The intended experience should be approximately:

```text
                    INSERT USB / SD
                          │
                          ▼
                 Portable AI Launcher
                          │
                          ▼
                 Detect Storage Device
                          │
                          ▼
                   Detect Host PC
                          │
              ┌───────────┴───────────┐
              │                       │
           Hardware                 Storage
           Detection                Detection
              │                       │
       CPU / RAM / GPU         Capacity / Format
       VRAM / OS / Arch        Free Space / Speed
              │                       │
              └───────────┬───────────┘
                          ▼
                   Capability Engine
                          │
             ┌────────────┴────────────┐
             │                         │
       Existing Models            Online Mode
             │                         │
             │                   Model Discovery
             │                         │
             └────────────┬────────────┘
                          ▼
                  Model Recommendation
                          │
                          ▼
                   Select / Import Model
                          │
                          ▼
                 Validate + Configure
                          │
                          ▼
                    Local AI Runtime
                          │
            ┌─────────────┼─────────────┐
            ▼             ▼             ▼
          GUI            CLI          API
            │             │             │
            └─────────────┼─────────────┘
                          ▼
                     Local LLM
```

---

# 3. Target Hardware

The application must support:

### Host Computers

Minimum target:

- **8 GB RAM**
- x86-64 CPU
- Windows / Linux initially
- GPU optional

Recommended:

- 16 GB+ RAM
- NVIDIA / AMD / Intel GPU where supported
- SSD storage

The system must remain functional on:

```text
8 GB RAM
No GPU
```

although model selection and context size should automatically be reduced.

---

# 4. Removable Storage Support

The application must **not** assume that the storage device is a pendrive.

Supported devices:

| Device | Required |
|---|---|
| USB flash drive | Yes |
| USB 3.x flash drive | Yes |
| USB SSD | Yes |
| External HDD | Yes |
| SD card | Yes |
| microSD | Yes |
| SD card + reader | Yes |
| USB card reader | Yes |
| External NVMe enclosure | Yes |

The application should identify the device using the OS storage APIs rather than simply looking for a USB drive.

---

# 5. Storage Detection

On startup the application should determine:

```text
Device:
HP USB 3.2

Capacity:
64 GB

Free:
41.7 GB

Filesystem:
exFAT

Connection:
USB 3.2

Read speed:
~XXX MB/s

Write speed:
~XXX MB/s

Device type:
Removable storage
```

The exact USB generation may not always be reliably exposed by the OS, so the application should distinguish between:

- Reported interface speed
- Measured read/write performance

rather than pretending the advertised USB speed is the actual storage performance.

---

# 6. Host Hardware Detection

The application must inspect the computer currently running it.

## 6.1 CPU

Detect:

- Vendor
- Architecture
- Model
- Cores
- Threads
- Supported instruction sets where relevant

Example:

```text
CPU:
Intel Core i5-12450H

Architecture:
x86_64

Threads:
12
```

## 6.2 RAM

Detect:

- Total RAM
- Available RAM
- Currently used RAM

Example:

```text
RAM
Total: 16 GB
Available: 9.8 GB
```

## 6.3 GPU

Detect:

- GPU vendor
- GPU model
- VRAM
- Driver availability
- Supported acceleration backend

For example:

```text
NVIDIA RTX 3050

VRAM:
4 GB

CUDA:
Available

Recommended acceleration:
CUDA
```

Also detect:

- AMD
- Intel
- Apple Silicon where applicable
- Integrated GPUs
- Multiple GPUs

---

# 7. Hardware Capability Profiles

Instead of simply saying:

> “You have 8 GB RAM.”

create a **Capability Profile**.

Example:

```json
{
  "ram_gb": 8,
  "gpu": false,
  "cpu_arch": "x86_64",
  "storage_free_gb": 42,
  "os": "linux",
  "acceleration": ["cpu"]
}
```

Another machine:

```json
{
  "ram_gb": 32,
  "gpu": "RTX 4060",
  "vram_gb": 8,
  "acceleration": ["cuda"],
  "storage_free_gb": 120
}
```

This profile drives model selection.

---

# 8. Model Recommendation Engine

This is one of the **most important components**.

The application must not blindly recommend one model.

It should calculate:

```text
Host capability
        +
Model requirements
        +
Available storage
        +
Runtime support
        +
Task requirements
        ↓
Compatibility score
```

Example:

### 8GB RAM / CPU Only

```text
Recommended

Qwen3 1.7B
██████████████████  Excellent

Qwen3 4B
███████████         Usable

Gemma 3 4B
█████████           Limited

8B model
███                 Not recommended
```

### RTX 3050 4GB

```text
Gemma 3 4B
██████████████████  Recommended

Qwen 4B
████████████████    Recommended

8B Q4
████████            Possible

14B
██                  Not recommended
```

---

# 9. Initial Model Strategy

The application should **not hard-code a single model as “the best model.”**

The application should maintain a model catalog.

For the first implementation, prioritize models such as:

### General Reasoning / Coding

- Qwen3 small variants
- Gemma 3 1B / 4B
- Llama 3.2 1B / 3B

### Vision / Multimodal

- Gemma 3 multimodal variants
- Other supported vision GGUF models as the ecosystem permits

### Lightweight Machines

1B–3B quantized models.

### Better Machines

4B–8B quantized models.

The catalog should evolve independently from the application.

---

# 10. Genuine Model Download Links

This requirement is extremely important.

The application should **not scrape random download websites**.

Instead, maintain a model registry containing:

```text
Model
Provider
Official repository
Official download URL
Format
Quantization
Size
RAM requirement
VRAM recommendation
Context length
Vision capability
Tool calling
License
Checksum
```

Example:

```text
Model:
Gemma 3 4B

Provider:
Google

Official source:
Hugging Face / official distribution

Format:
GGUF

Quantization:
Q4_K_M

Size:
~X GB

SHA256:
xxxxxxxx
```

The application should show:

> **Official source**

before downloading.

---

# 11. Download Verification

Every downloaded model should ideally be verified using:

```text
SHA-256
```

or the strongest checksum published by the official source.

Flow:

```text
Download
   ↓
Calculate checksum
   ↓
Compare with registry
   ↓
MATCH ──→ Install
   │
   └── MISMATCH → Reject
```

This prevents corrupted or tampered model files from being configured.

---

# 12. User-Selected Model Import

The application must support the following workflow.

After downloading:

```text
Model downloaded externally.
```

Application:

```text
┌─────────────────────────────────┐
│ Import Local Model              │
│                                 │
│ [ Browse ]                      │
│                                 │
│ Select model file               │
└─────────────────────────────────┘
```

User selects:

```text
gemma-3-4b-it-q4_k_m.gguf
```

Application:

```text
✓ File recognized
✓ Format: GGUF
✓ Model architecture detected
✓ Quantization detected
✓ Size validated
✓ Hardware compatibility checked
✓ Storage available
```

Then:

> **Add Model**

---

# 13. Multiple Models

The user must be able to maintain multiple models simultaneously.

Example:

```text
MODELS

● Gemma 3 4B
  General + Vision
  4.2 GB

● Qwen3 4B
  Coding + Reasoning
  3.8 GB

● Llama 3.2 3B
  General
  2.0 GB

● Tiny model
  Fast responses
  900 MB
```

The system should allow:

- Add
- Remove
- Rename/display alias
- Activate
- Deactivate
- Inspect
- Test
- Benchmark

---

# 14. Automatic Model Selection

When connected to a host:

```text
Host detected
      ↓
Capability profile
      ↓
Available models
      ↓
Compatibility ranking
      ↓
Best model
```

Example:

```text
CURRENT DEVICE

RTX 3050 4GB
16GB RAM

Recommended:
★ Gemma 3 4B

Alternative:
Qwen3 4B

Fast:
Llama 3.2 3B
```

The user should always be able to override the recommendation.

---

# 15. Runtime Configuration

The system should automatically configure:

- GPU offloading
- CPU threads
- Context size
- Batch size
- Memory limits
- GPU layers
- Flash attention where supported
- Quantization
- Inference parameters

For example:

```text
RTX 3050 4GB

GPU layers:
auto

CPU threads:
8

Context:
8192

Batch:
recommended

Backend:
CUDA
```

On an 8GB CPU-only machine:

```text
GPU:
None

Threads:
auto

Context:
4096

Backend:
CPU

Model:
1B
```

---

# 16. Portable Runtime

The runtime should live on the removable storage.

Possible architecture:

```text
PortaLLM/
│
├── app/
│
├── runtime/
│   ├── windows/
│   └── linux/
│
├── models/
│
├── conversations/
│
├── knowledge/
│
├── config/
│
├── cache/
│
├── logs/
│
└── launcher/
```

Avoid installing unnecessary components globally on the host.

---

# 17. GUI

The application needs a proper GUI.

## Main Dashboard

```text
┌──────────────────────────────────────────┐
│ PortaLLM                                 │
├──────────────────────────────────────────┤
│ Device                                   │
│ Lenovo IdeaPad Gaming 3                  │
│ RTX 3050 4GB | 16GB RAM                  │
│                                          │
│ Active Model                             │
│ Gemma 3 4B                               │
│                                          │
│ ● Local / Offline                        │
│                                          │
│ [ New Chat ]                             │
│ [ Models ]                               │
│ [ Hardware ]                             │
│ [ Settings ]                             │
└──────────────────────────────────────────┘
```

---

# 18. Chat Interface

Should support:

- Text
- Images
- Files
- Code
- Markdown
- Syntax highlighting
- Model switching
- Conversation history
- Regeneration
- Stop generation
- Copy
- Export

For multimodal models:

```text
Upload image
      ↓
Local vision model
      ↓
Analysis
```

No cloud upload.

---

# 19. Persistent Conversations

Conversations must remain on the removable device.

Suggested structure:

```text
conversations/
│
├── 2026/
│   ├── project-a/
│   └── project-b/
```

Store metadata such as:

```text
Conversation ID
Title
Created
Updated
Model used
Host used
Messages
Attachments
```

The user should be able to:

- Search conversations
- Rename
- Export
- Delete
- Delete all
- Continue previous conversation

---

# 20. Offline Mode

When there is no internet, the application should still provide:

- Hardware detection
- Model detection
- Model loading
- Inference
- Chat
- Conversation history
- Local file analysis
- Local RAG
- CLI
- GUI
- Model management
- Hardware-adaptive configuration

No internet should be required for normal AI operation.

---

# 21. Online Mode

When internet is available, optionally provide:

```text
Model discovery
Model metadata updates
Official source links
Download
Application updates
Runtime updates
Compatibility database updates
```

The application must clearly indicate:

```text
● ONLINE
```

or

```text
● OFFLINE
```

---

# 22. No Cloud LLM Requirement

This should be a hard architectural constraint.

Forbidden by default:

```text
OpenAI API
Claude API
Gemini API
OpenRouter
Cloud inference
```

The application can potentially access the internet for **model discovery/download**, but:

> User prompts and private documents must never be sent to a cloud AI service.

---

# 23. Model Management

The Models screen should provide:

```text
Installed Models

Gemma 3 4B
[Launch] [Info] [Delete]

Qwen3 4B
[Launch] [Info] [Delete]

Llama 3.2 3B
[Launch] [Info] [Delete]
```

Deletion must have confirmation.

For example:

> Delete Gemma 3 4B?

```text
Model size: 3.8 GB
Conversation history will NOT be deleted.

[Cancel] [Delete Model]
```

---

# 24. Replace Model

The user should be able to:

```text
Delete model
      ↓
Free storage
      ↓
Browse / Download new model
      ↓
Validate
      ↓
Configure
```

---

# 25. Storage Management

The application must continuously calculate:

```text
Total
Used
Free
Reserved
Models
Conversations
Cache
Runtime
```

Before adding a model:

```text
Model size: 4.1 GB

Free storage: 5.2 GB

Required safety margin: 500 MB

Available: ✓

[Install]
```

---

# 26. Storage Safety Margin

Do not allow the user to fill the storage completely.

For example:

```text
Minimum free space:
5–10%
```

or configurable.

This is important because flash storage performance and filesystem stability can suffer when nearly full.

---

# 27. CLI

Everything important should be accessible through CLI.

Example:

```bash
portallm status
```

Output:

```text
Device:
HP USB 3.2 64GB

Host:
Linux

RAM:
16GB

GPU:
RTX 3050 4GB

Recommended:
Gemma 3 4B
```

### Models

```bash
portallm models
```

```bash
portallm model add ./gemma.gguf
portallm model remove gemma
portallm model activate gemma
portallm model benchmark gemma
```

### Chat

```bash
portallm chat
```

### Hardware

```bash
portallm hardware
```

### Import

```bash
portallm import ./model.gguf
```

### Server

```bash
portallm serve
```

---

# 28. Local API

Expose a localhost API:

```text
http://127.0.0.1:<port>/v1/chat/completions
```

Prefer an OpenAI-compatible API schema.

This means:

```text
VS Code
Python scripts
Your applications
Custom agents
```

can all communicate with the local model.

---

# 29. Developer Mode

Given the intended use case, add:

```text
Developer Mode
```

Capabilities:

- Code generation
- Code explanation
- Repository analysis
- Git diff analysis
- Log analysis
- JSON processing
- SQL assistance
- API testing assistance
- Local documentation search

This can eventually become a major differentiator.

---

# 30. Multimodal Architecture

Do not make multimodal support dependent on the host having a particular model.

The model registry should declare:

```text
capabilities:
    text
    vision
    image
    document
    code
    tool_calling
```

Then the application knows:

```text
User uploads image
       ↓
Current model supports vision?
       │
   YES │ NO
       │
       ▼
 Analyze       Recommend
 image         vision model
```

---

# 31. Local RAG

Add local RAG as a core platform capability.

Users should be able to point the application at:

- Documents
- PDFs
- Markdown
- TXT
- Code
- DOCX

and build a local knowledge index.

Architecture:

```text
Documents
   ↓
Local parser
   ↓
Local embeddings
   ↓
Local vector database
   ↓
Local LLM
```

No cloud embedding API.

---

# 32. Security / Privacy

This must be a first-class feature.

### Never send by default

- Prompts
- Conversations
- Files
- Images
- Source code
- Local documents

outside the machine.

### Secrets

Do not store:

```text
Passwords
API keys
Tokens
```

inside conversations or logs unless explicitly enabled.

---

# 33. USB / Removable Storage Removal Protection

If the user removes the device while:

- Model is loading
- Conversation is being written
- Database is being updated

the application must gracefully handle it.

Example:

```text
⚠ Storage device disconnected.

AI session paused.

Reconnect the device to continue.
```

The application should avoid corrupting:

- Conversation database
- Model registry
- Configuration
- Indexes

---

# 34. Portable Identity

The application should identify the storage installation independently from the host.

For example:

```text
Device ID:
PORTALLM-7F92...
```

This allows the application to recognize:

> “This is the same PortaLLM installation.”

even when connected to another PC.

Do not rely only on the USB device serial number because some removable devices/readers do not expose stable serials.

---

# 35. SD Card Reader Requirement

The architecture must **not require the physical storage medium to be USB**.

For example:

```text
microSD
   ↓
USB card reader
   ↓
Linux
   ↓
/dev/sdb
```

The application should see the mounted storage volume and operate normally.

The distinction should be:

```text
Storage Medium
     │
     ├── USB Flash
     ├── SD
     ├── microSD
     └── SSD
          │
          ▼
    Mounted Filesystem
          │
          ▼
       PortaLLM
```

The card reader is just the transport layer.

---

# 36. Filesystem Compatibility

Initial target:

### Windows

- NTFS
- exFAT
- FAT32 where practical

### Linux

- ext4
- exFAT
- FAT32
- NTFS where supported

### Recommended Portable Filesystem

For maximum portability between Windows and Linux, **exFAT is the practical recommended filesystem**, while the application should still support whatever mounted filesystem it can safely use.

---

# 37. Cross-Platform Support

## Phase 1

```text
Windows x64
Linux x64
```

## Phase 2

```text
Linux ARM64
Windows ARM64
macOS Apple Silicon
```

macOS should be treated as a separate acceleration target because its GPU/Metal architecture differs significantly from NVIDIA CUDA.

---

# 38. Runtime Architecture

Recommended architecture:

```text
                 PortaLLM
                    │
          ┌─────────┴──────────┐
          │                    │
      GUI Application        CLI
          │                    │
          └─────────┬──────────┘
                    │
              Core Engine
                    │
       ┌────────────┼────────────┐
       │            │            │
 Hardware       Model          Storage
 Detector       Manager        Manager
       │            │            │
       └────────────┼────────────┘
                    │
              Runtime Manager
                    │
                 llama.cpp
                    │
          ┌─────────┼─────────┐
          │         │         │
        CUDA     Vulkan      CPU
```

---

# 39. Model Registry Architecture

The model registry should be **data-driven**, not hardcoded.

For example:

```json
{
  "id": "gemma-3-4b",
  "provider": "google",
  "format": "gguf",
  "capabilities": [
    "text",
    "vision"
  ],
  "variants": [
    {
      "quantization": "Q4_K_M",
      "size_bytes": 0,
      "source": "...",
      "sha256": "..."
    }
  ]
}
```

This allows models to be added later without rewriting the application.

---

# 40. Benchmarking

Add model benchmarking.

After detecting the host:

```text
Run benchmark?
```

It could measure:

```text
tokens/sec
time to first token
memory usage
GPU utilization
```

Then the user sees:

```text
Gemma 3 4B
24.3 tok/s

Qwen3 4B
21.7 tok/s

Llama 3.2 3B
34.2 tok/s
```

The application can use actual benchmark results to improve future recommendations.

---

# 41. Model Profiles

Each model should have:

```text
General
Coding
Reasoning
Vision
Fast
Memory Efficient
```

Then the user can choose:

```text
What do you want to do?

○ General assistant
○ Coding
○ Vision
○ Document analysis
○ Fast responses
```

The recommendation engine chooses accordingly.

---

# 42. Automatic Fallback

Suppose:

```text
Preferred model:
Gemma 3 4B
```

but the machine only has:

```text
8GB RAM
No GPU
```

The application should automatically say:

> Gemma 3 4B may run poorly on this machine.

Then:

> Recommended fallback: lightweight model.

This should never crash simply because the preferred model is not suitable.

---

# 43. Graceful Degradation

The platform should operate at multiple levels:

```text
LEVEL 1
GPU + high RAM
↓
Full model

LEVEL 2
GPU + limited VRAM
↓
GPU + CPU hybrid

LEVEL 3
CPU + 16GB RAM
↓
Small quantized model

LEVEL 4
CPU + 8GB RAM
↓
Tiny quantized model
```

---

# 44. Diagnostics

Add:

```bash
portallm doctor
```

It should report:

```text
✓ Storage accessible
✓ Runtime available
✓ Model registry valid
✓ Model checksum valid
✓ CPU supported
✓ GPU detected
✓ Driver available
✓ CUDA available
✓ Conversation DB healthy
```

And:

```text
⚠ GPU driver unavailable
```

with a useful explanation.

---

# 45. Logging

Logs should stay local:

```text
logs/
```

with:

- Application logs
- Runtime logs
- Model loading logs
- Hardware detection logs
- Crash logs

Logs should **not contain conversation contents by default**.

---

# 46. Updates

The application itself should be updateable.

Updates must not silently replace:

- Models
- Conversations
- User configuration

Use separate update concepts:

```text
Application update
Runtime update
Model update
```

---

# 47. Backup / Export

Add:

```text
Export Configuration
Export Conversations
Export Knowledge Base
```

Potentially:

```text
Backup PortaLLM
```

to another drive.

---

# 48. User Profiles

Optional but useful:

```text
Profiles

Developer
General
Student
Private
```

Each can have:

- Preferred model
- Context size
- System prompt
- Temperature
- Tools
- Directories

---

# 49. Resource Protection

The application must avoid consuming all host resources.

For example:

```text
RAM limit
GPU VRAM limit
CPU utilization target
```

If the host has 8GB RAM, it should not attempt to allocate 7.9GB to the model.

---

# 50. Model Safety

Model files should be treated as untrusted data.

The application should:

- Validate format
- Verify checksum
- Avoid executing arbitrary files
- Restrict model installation paths
- Never execute downloaded scripts automatically

Only model files and explicitly trusted runtime binaries should be loaded.

---

# 51. First-Run Experience

When the application starts for the first time:

```text
Welcome to PortaLLM

This device contains:
64GB storage
42GB available

Host:
16GB RAM
RTX 3050 4GB

Internet:
Available

Would you like to:

[Find Recommended Models]

[Import Existing Model]

[Continue Offline]
```

---

# 52. Online Model Discovery

The UI:

```text
Recommended for this PC

┌───────────────────────────────┐
│ Gemma 3 4B                    │
│ Vision + General              │
│                               │
│ Size: ~X GB                   │
│ RAM: Recommended              │
│ GPU: Recommended              │
│                               │
│ Source: Official              │
│                               │
│ [View Source] [Download]      │
└───────────────────────────────┘
```

The user should always be able to see the original source.

---

# 53. Import Wizard

The import process should be:

```text
Select file
     ↓
Detect format
     ↓
Read metadata
     ↓
Calculate checksum
     ↓
Check model registry
     ↓
Check storage
     ↓
Check host compatibility
     ↓
Choose runtime settings
     ↓
Install
     ↓
Test inference
     ↓
Register model
```

---

# 54. Acceptance Criteria — MVP

The first release should be considered successful if it can:

## Storage

- [ ] Detect removable storage
- [ ] Work from USB flash drive
- [ ] Work from SD card
- [ ] Work through card reader
- [ ] Detect capacity/free space

## Hardware

- [ ] Detect CPU
- [ ] Detect RAM
- [ ] Detect GPU
- [ ] Detect VRAM
- [ ] Detect OS/architecture

## Models

- [ ] Import GGUF
- [ ] Validate model
- [ ] Register model
- [ ] Run model
- [ ] Delete model
- [ ] Support multiple models

## AI

- [ ] Fully local inference
- [ ] GUI chat
- [ ] CLI chat
- [ ] Persistent conversations
- [ ] Basic multimodal support where model supports it

## Adaptation

- [ ] Automatically choose runtime backend
- [ ] Automatically configure model
- [ ] Recommend models based on hardware
- [ ] Fallback to smaller model

## Online

- [ ] Model discovery
- [ ] Official source links
- [ ] Download/import workflow

## Offline

- [ ] Run without internet
- [ ] Chat without internet
- [ ] Access history without internet
- [ ] Manage models without internet

---

# 55. V1.0 Definition

For V1.0:

```text
USB / SD
   │
   ▼
Portable Launcher
   │
   ├── Hardware Detection
   ├── Storage Detection
   ├── Model Manager
   ├── Model Recommendation
   ├── llama.cpp Runtime
   ├── GUI
   ├── CLI
   ├── Persistent Chat
   ├── Vision
   ├── Local RAG
   ├── Local API
   └── Diagnostics
```

The same storage device should be able to move from one supported computer to another and automatically reconfigure itself without requiring the user to understand:

- Models
- CUDA
- VRAM
- Context sizes
- Inference parameters

This should be the **north-star requirement**.

---

# 56. Key Architectural Decision

Separate the project into four layers:

```text
┌───────────────────────────────────────────┐
│                 UI Layer                  │
│       GUI + CLI + Local API               │
├───────────────────────────────────────────┤
│              AI Orchestrator              │
│ model selection / sessions / tools / RAG  │
├───────────────────────────────────────────┤
│              Runtime Layer                │
│ llama.cpp / CUDA / Vulkan / CPU           │
├───────────────────────────────────────────┤
│              Portable Layer               │
│ USB / SD / filesystem / persistence       │
└───────────────────────────────────────────┘
```

The model should not need to know that it is running from a pendrive.

The application knows.

---

# 57. Product Definition

The finished product should be described as:

> **A cross-platform, offline-first portable AI platform that stores local AI models, runtimes, conversations, and knowledge on removable storage and dynamically adapts inference to the hardware of the computer it is connected to, with support for USB drives, SSDs, SD cards and card readers.**

### Core Differentiator

> **One AI drive → many computers → automatic hardware adaptation → completely local inference.**

This is substantially more than “LLM on USB.” It is a portable AI systems platform involving:

- LLM inference
- Hardware detection
- Runtime orchestration
- Model management
- Storage management
- Cross-platform engineering
- Local RAG
- Multimodal AI
- Security
- Privacy
- Persistence
- UX

---

# 58. Initial Model Policy

Do **not** permanently choose one model.

The recommendation engine should initially evaluate:

- Gemma 3 1B / 4B
- Qwen3 small variants
- Llama 3.2 1B / 3B

and expand the registry over time.

Gemma 3 4B is particularly attractive for the intended IdeaPad-class hardware because it provides multimodal capability at a relatively small model size.

The model registry must remain dynamic so newer models can be introduced without rewriting the core application.

---

# 59. Recommended Context Pack After This PRD

The next project artifact should be a comprehensive **Context Pack**, containing:

1. Product requirements
2. Architecture
3. Module boundaries
4. Technology stack
5. Data models
6. Model registry schema
7. Hardware compatibility matrix
8. Runtime strategy
9. Model recommendation algorithm
10. Storage architecture
11. GUI architecture
12. CLI specification
13. Local API specification
14. Security model
15. Privacy model
16. Persistence model
17. RAG architecture
18. Multimodal architecture
19. Cross-platform strategy
20. MVP roadmap
21. V1 roadmap
22. V2 roadmap
23. Acceptance tests
24. Failure/recovery scenarios
25. Benchmarking strategy
26. Official model-source verification strategy
27. Implementation constraints
28. Development milestones
29. Repository structure
30. Agent/implementation rules

The Context Pack should be sufficiently detailed that an implementation agent can build the platform without making major architectural assumptions.
