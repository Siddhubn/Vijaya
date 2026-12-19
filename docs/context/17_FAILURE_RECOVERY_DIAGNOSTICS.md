# Failure, Recovery & Diagnostics

## Doctor command

`portallm doctor`

Checks:
1. portable root
2. filesystem
3. free space
4. database integrity
5. runtime binaries
6. host capability detection
7. GPU backend
8. model registry
9. model checksums/status
10. local API
11. RAG index
12. permissions
13. interrupted operations

## Common failures

### Storage disconnected
- stop writes
- mark operation interrupted
- recover on next startup
- never delete registry records merely because device is temporarily absent

### Model checksum mismatch
- quarantine artifact
- do not register as usable
- show expected vs actual hash
- offer re-download

### Runtime crash
- persist conversation state
- capture exit status
- restart runtime
- suggest fallback backend/model

### Insufficient memory
- stop generation safely
- recommend smaller model/context
- reduce GPU layers or context when appropriate
- do not repeatedly retry the same configuration

### Corrupt SQLite DB
- attempt integrity check
- restore last known backup if available
- preserve corrupt copy for diagnostics

### Interrupted download
- support resume only when integrity semantics are safe
- otherwise restart
- never mark partial artifact installed

### Unsupported host
- still expose storage management and diagnostics
- explain which inference capability is unavailable

## Recovery philosophy

Recover automatically when deterministic and safe. Ask the user when data could be lost or a destructive action is required.
