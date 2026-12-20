# Portable Storage & Persistence

## Supported media

The application treats all supported media as mounted portable volumes:
- USB flash
- USB SSD
- external HDD
- SD card
- microSD card
- SD/microSD via card reader
- external NVMe enclosure

## Recommended filesystem

exFAT is the preferred cross-platform filesystem for Windows/Linux portability where practical.

FAT32 has file-size limitations and should warn for large model artifacts.

## Portable layout

```text
PortaLLM/
├── app/
├── launcher/
├── runtime/
│   ├── windows-x64/
│   └── linux-x64/
├── models/
├── conversations/
├── knowledge/
├── config/
├── cache/
├── logs/
├── backups/
├── diagnostics/
└── state/
```

## Device-wide vs host-specific state

### Portable
- model registry
- model files
- conversations
- knowledge
- user preferences
- application configuration
- migrations
- backups

### Host-specific
- hardware profile
- runtime capability result
- benchmark results
- host overrides
- temporary caches
- process state

Host-specific state is keyed by a stable local host fingerprint, not a USB serial number.

## Device identity

Use a generated installation/device ID stored on the portable volume. Hardware serials may be unavailable or unstable through card readers.

## Database

SQLite is the baseline local persistence engine.

Use:
- WAL where safe
- foreign keys
- schema migrations
- transactions
- integrity checks
- backups before destructive migrations

## Atomic writes

For critical JSON/config files:

```text
write temporary file
 -> fsync when practical
 -> rename atomically
```

For model registry mutations, use a transaction.

## Safe removal

Before device removal:
- stop downloads
- stop writes
- stop model loading
- stop indexing
- flush DB
- mark state clean

If sudden removal occurs, startup runs integrity/recovery checks.

## Storage safety margin

Reserve 5–10% free space or a configured minimum, whichever is larger.

Never consume the last available space for model installation.
