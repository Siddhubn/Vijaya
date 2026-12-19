# Requirements Traceability

| Requirement | Primary subsystem | Acceptance |
|---|---|---|
| USB/SSD/HDD/SD/microSD/card reader | Storage Manager | Device is recognized through mounted filesystem |
| 8GB+ host support | Capability Engine | Small compatible model can run safely |
| Hardware detection | Capability Engine | CPU/RAM/GPU/VRAM/OS/backend reported |
| Storage detection | Storage Manager | Capacity/free space/filesystem/performance reported |
| Online model discovery | Model Catalog | Official source metadata displayed |
| Model import | Model Manager | File analyzed, validated and registered |
| Checksum verification | Download/Import | Invalid artifact rejected |
| Multiple models | Model Registry | Add/remove/activate/deactivate supported |
| Auto adaptation | Capability + Runtime | Settings recomputed per host |
| GUI | UI | Full chat/model/device management flow |
| CLI | CLI | Core operations available without GUI |
| Persistent conversations | Conversation Store | History survives host change |
| Multimodal | Model Router | Vision-capable model selected only when supported |
| Offline inference | Runtime | Works with network disabled |
| No cloud inference | Policy Layer | No remote inference path exists |
| Local RAG | Knowledge Layer | Local documents retrievable |
| Local API | API Layer | Local clients can call model |
| Safe disconnect | Storage Manager | Active writes are protected |
| Diagnostics | Doctor | Actionable subsystem health report |
| Replacement | Model Manager | Model can be safely removed and replaced |
| Cross-platform | Packaging | Windows/Linux x64 MVP |
| Benchmarking | Benchmark Service | Results persist per host/model |
| Fallback | Recommendation Engine | Too-heavy model results in compatible alternative |
