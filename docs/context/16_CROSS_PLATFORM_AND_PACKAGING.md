# Cross-Platform & Packaging

## MVP targets

- Windows x64
- Linux x64

## Later targets

- Linux ARM64
- Windows ARM64
- macOS Apple Silicon

## Portable architecture

The application root must contain platform-specific runtime bundles without mixing incompatible binaries.

Example:

```text
runtime/
  windows-x64/
  linux-x64/
```

## Launching

### Windows
Provide a launcher executable that resolves its own directory and starts the portable daemon.

### Linux
Provide a portable launcher script/binary that resolves its installation directory.

Do not assume the current working directory is the portable root.

## Path handling

All internal paths are relative to the detected portable root.

Never hardcode:
- drive letters
- `/home/user`
- `%APPDATA%`
- project developer paths

## Filesystem compatibility

Use UTF-8-safe path handling and platform-native APIs.

Warn on:
- FAT32 with large model files
- insufficient free space
- read-only media
- unsupported permissions
- network-mounted storage where reliability is uncertain

## Updates

Application updates must be independent from model updates.

Never replace the running executable unsafely. Use staged download, verification and atomic replacement/rollback.

## Distribution

A release should include:
- launcher
- GUI
- orchestrator
- runtime adapters
- required runtime binaries
- migration files
- licenses/notices

Model weights remain user-selected/downloaded artifacts unless a specific distribution includes them.
