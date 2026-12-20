# Testing, Acceptance & Benchmarks

## Test layers

### Unit
- capability normalization
- recommendation scoring
- config resolution
- path validation
- checksum verification
- migrations
- registry state transitions

### Integration
- model import
- model activation
- runtime lifecycle
- API streaming
- conversation persistence
- RAG ingestion/retrieval
- safe removal

### End-to-end
- fresh portable device
- existing device on second host
- offline boot
- online discovery
- model download
- model import
- chat
- model switch
- disconnect/reconnect

## Hardware matrix

Minimum test matrix:
- Windows x64 8GB CPU-only
- Windows x64 16GB CPU-only
- NVIDIA GPU with 4GB VRAM
- NVIDIA GPU with 8GB+ VRAM
- Linux x64 CPU-only
- Linux x64 NVIDIA
- removable USB flash
- USB SSD
- SD card
- microSD through reader

## Acceptance examples

### Portable
Insert device into a second supported machine and application detects the host without reinstalling models.

### Offline
Disable network and still:
- open GUI
- list models
- chat
- view history
- inspect hardware
- run local RAG on existing index

### Recommendation
Given a low-memory host, the engine must not recommend a model whose estimated budget exceeds safety limits.

### Integrity
Corrupted model file is never activated.

### Privacy
No inference request is sent to a remote service.

### Persistence
Conversation created on host A is visible on host B when the portable device is moved.

## Benchmark metrics

- time to model load
- time to first token
- tokens/sec
- peak RAM
- peak VRAM
- context capacity
- CPU utilization
- GPU utilization where available
- storage read throughput during load

Benchmark results must be associated with host + model variant + runtime configuration.

## Regression policy

A performance optimization is not accepted if it breaks:
- portability
- offline mode
- privacy boundary
- persistence
- model integrity
