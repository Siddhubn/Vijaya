# PortaLLM Context Pack

## Purpose

This directory is the implementation baseline for PortaLLM. It is intended to be loaded into Cursor before implementation begins and treated as the canonical product, architecture, UX, engineering, security, testing, and delivery context.

## Document authority

1. `00_PRD.md` — product requirements baseline. Do not silently change its requirements.
2. `02_PRODUCT_PRINCIPLES.md` — non-negotiable product and engineering principles.
3. `03_SYSTEM_ARCHITECTURE.md` — target architecture and component boundaries.
4. `04_REQUIREMENTS_TRACEABILITY.md` — requirement-to-component and acceptance mapping.
5. `05_TECHNOLOGY_STACK.md` — implementation stack and technology choices.
6. `06_HARDWARE_CAPABILITY_ENGINE.md` — host/storage detection and capability scoring.
7. `07_MODEL_REGISTRY_AND_RECOMMENDATION.md` — model metadata, compatibility, recommendation, verification.
8. `08_RUNTIME_AND_INFERENCE.md` — llama.cpp/runtime lifecycle and adaptive inference.
9. `09_PORTABLE_STORAGE_AND_PERSISTENCE.md` — removable-storage layout, databases, persistence, safe removal.
10. `10_DATA_SCHEMA.md` — local schemas and relationships.
11. `11_API_SPECIFICATION.md` — localhost API contract.
12. `12_CLI_SPECIFICATION.md` — CLI contract.
13. `13_UI_UX_SPECIFICATION.md` — information architecture and interaction design.
14. `14_RAG_AND_MULTIMODAL.md` — local RAG and multimodal architecture.
15. `15_SECURITY_PRIVACY_THREAT_MODEL.md` — security/privacy requirements and threat model.
16. `16_CROSS_PLATFORM_AND_PACKAGING.md` — OS, filesystem, packaging and launcher strategy.
17. `17_FAILURE_RECOVERY_DIAGNOSTICS.md` — failure modes, recovery and diagnostics.
18. `18_TESTING_ACCEPTANCE_BENCHMARKS.md` — test strategy and acceptance criteria.
19. `19_IMPLEMENTATION_ROADMAP.md` — staged build plan and milestones.
20. `20_CURSOR_IMPLEMENTATION_RULES.md` — rules for AI-assisted implementation.
21. `21_REPOSITORY_STRUCTURE.md` — target monorepo/repository structure.
22. `22_CONFIGURATION_REFERENCE.md` — configuration contracts and examples.
23. `23_ARCHITECTURAL_DECISIONS.md` — important decisions and rationale.
24. `24_DEFINITION_OF_DONE.md` — quality gate before declaring features complete.

## How to use

Read `00_PRD.md` first, then this index, then architecture and implementation rules. Cursor agents must consult the relevant specialist document before changing a subsystem.

## Core invariant

**One AI drive → many computers → automatic hardware adaptation → completely local inference.**

No feature may violate the no-cloud-inference requirement.
