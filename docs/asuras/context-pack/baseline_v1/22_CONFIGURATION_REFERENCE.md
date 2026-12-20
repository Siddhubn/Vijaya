# Configuration Reference

Configuration is split into portable defaults, user preferences, and host-specific overrides.

## Example

```toml
[app]
version = 1

[storage]
safety_margin_percent = 10
min_free_bytes = 2147483648

[inference]
default_context_tokens = 8192
max_context_tokens = 32768
temperature = 0.7
top_p = 0.9

[network]
model_catalog_enabled = true
model_downloads_enabled = true
updates_enabled = false

[api]
enabled = true
bind = "127.0.0.1"
port = 8765

[privacy]
send_telemetry = false
log_prompt_content = false

[rag]
enabled = true
top_k = 8
```

## Configuration rules

- Defaults must be safe.
- Offline mode must not require network configuration.
- Host overrides must be isolated from portable defaults.
- Configuration migrations must be versioned.
- Invalid configuration falls back to safe defaults and reports a diagnostic.
