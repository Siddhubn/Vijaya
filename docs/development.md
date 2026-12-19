# Development and packaging

## Prerequisites

Install stable Rust, Node.js 22, Python 3.11 or newer and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. Linux builds need WebKitGTK 4.1 development packages.

## Build and test

```sh
npm --prefix apps/desktop ci
npm --prefix apps/desktop run build
cargo fmt --all -- --check
cargo test --workspace --locked
cargo build --release --workspace --locked
cargo build --release --manifest-path apps/desktop/src-tauri/Cargo.toml --features custom-protocol --target-dir target --locked
```

Run the desktop in development with `npm --prefix apps/desktop run tauri dev`. Set `VIJAYA_ROOT` to a disposable data directory and `VIJAYA_LLAMA_SERVER` to a compatible local runtime if needed.

## Portable bundle

```sh
python3 scripts/collect_notices.py --target x86_64-unknown-linux-gnu --output build-portable/notices
python3 scripts/package_portable.py --platform linux-x64-cpu --binaries target/release --output build-portable/Vijaya --notices build-portable/notices --fetch-runtime
mkdir -p dist-portable
python3 scripts/archive_portable.py build-portable/Vijaya dist-portable/Vijaya-v1.0.0-linux-x64.zip
```

Use `windows-x64-cpu` with target `x86_64-pc-windows-msvc` on Windows. The [runtime catalog](../catalog/llama-runtime.json) also lists pinned Vulkan bundles. GPU operation requires a compatible runtime and host drivers. Runtime downloads are checksum-verified.

## Repository layout

- `crates/core` — Shared application logic and integration tests
- `crates/cli`, `crates/api`, `crates/launcher` — Entry points
- `apps/desktop` — React and Tauri desktop
- `catalog` — Curated model and runtime sources
- `migrations` — SQLite schema migrations
- `scripts` — Portable packaging and notices
- `docs` — Guides and original context pack
