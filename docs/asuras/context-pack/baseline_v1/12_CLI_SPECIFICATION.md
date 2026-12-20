# CLI Specification

Executable: `portallm`

## Commands

```text
portallm status
portallm hardware
portallm doctor
portallm models
portallm model add <file>
portallm model remove <id>
portallm model activate <id>
portallm model deactivate <id>
portallm model benchmark <id>
portallm recommend
portallm chat
portallm import <file>
portallm serve
portallm conversations list
portallm conversations export <id>
portallm storage
portallm update
```

## Principles

- Every command supports `--json` where practical.
- Human-readable output is concise.
- Errors use stable exit codes.
- Destructive commands require confirmation unless `--yes` is explicitly supplied.
- `doctor` is safe to run offline.
- CLI must work without GUI.

## Exit code categories

- 0 success
- 1 general failure
- 2 invalid arguments
- 3 unavailable resource
- 4 compatibility failure
- 5 integrity/checksum failure
- 6 storage failure
- 7 runtime failure
- 8 permission/security failure
