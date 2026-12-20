# Local Data Schema

SQLite database: `state/portallm.sqlite3`

## Tables

### app_metadata
- key TEXT PRIMARY KEY
- value TEXT NOT NULL

### devices
- id TEXT PRIMARY KEY
- display_name TEXT
- created_at
- last_seen_at
- schema_version INTEGER

### hosts
- id TEXT PRIMARY KEY
- fingerprint TEXT UNIQUE
- os TEXT
- architecture TEXT
- profile_json TEXT
- created_at
- updated_at

### models
- id TEXT PRIMARY KEY
- publisher TEXT
- display_name TEXT
- capabilities_json TEXT
- source_json TEXT
- license TEXT
- created_at

### model_variants
- id TEXT PRIMARY KEY
- model_id TEXT REFERENCES models(id)
- format TEXT
- quantization TEXT
- path TEXT
- size_bytes INTEGER
- sha256 TEXT
- metadata_json TEXT
- status TEXT
- created_at
- verified_at

### model_activations
- id TEXT PRIMARY KEY
- host_id TEXT REFERENCES hosts(id)
- variant_id TEXT REFERENCES model_variants(id)
- active BOOLEAN
- created_at
- updated_at

### conversations
- id TEXT PRIMARY KEY
- title TEXT
- model_variant_id TEXT
- created_at
- updated_at
- archived BOOLEAN

### messages
- id TEXT PRIMARY KEY
- conversation_id TEXT REFERENCES conversations(id)
- role TEXT
- content TEXT
- attachments_json TEXT
- token_count INTEGER
- created_at

### benchmarks
- id TEXT PRIMARY KEY
- host_id TEXT
- variant_id TEXT
- runtime_json TEXT
- result_json TEXT
- created_at

### documents
- id TEXT PRIMARY KEY
- path TEXT
- sha256 TEXT
- mime_type TEXT
- size_bytes INTEGER
- status TEXT
- created_at
- updated_at

### chunks
- id TEXT PRIMARY KEY
- document_id TEXT REFERENCES documents(id)
- chunk_index INTEGER
- content TEXT
- metadata_json TEXT

### settings
- key TEXT PRIMARY KEY
- value TEXT NOT NULL
- scope TEXT NOT NULL

## Schema rules

- Use UTC timestamps.
- Never store raw secrets.
- Foreign keys enabled.
- Migrations are numbered and forward-only.
- Large model binaries are never stored inside SQLite.
