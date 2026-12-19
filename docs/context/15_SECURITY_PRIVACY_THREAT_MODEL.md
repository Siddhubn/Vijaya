# Security, Privacy & Threat Model

## Privacy promise

Inference is local. User prompts, conversations, files and images must not be transmitted to cloud AI services.

## Threats

### T1: Malicious model artifact
Mitigations:
- checksum verification
- trusted-source catalog
- model metadata parsing in a constrained path
- never execute model files as code
- optional sandboxing of runtime process

### T2: Malicious document
Mitigations:
- parser isolation where practical
- size limits
- decompression limits
- no automatic execution of embedded content

### T3: Local API abuse
Mitigations:
- loopback binding
- local token
- strict CORS
- no arbitrary file paths
- rate/size limits

### T4: Removable device theft
Mitigations:
- optional at-rest encryption roadmap
- no secret storage by default
- clear privacy documentation

### T5: Prompt injection through documents
Mitigations:
- distinguish instructions from retrieved content
- retrieval content is untrusted
- model/tool policy remains higher priority
- do not allow documents to authorize external actions

### T6: Path traversal
Mitigations:
- canonicalize paths
- enforce portable-root boundaries
- reject `..` escapes
- never trust filenames from remote metadata

### T7: Supply-chain compromise
Mitigations:
- signed application releases
- checksum/signature verification
- pinned runtime versions
- reproducible build goal

### T8: Accidental cloud use
Mitigations:
- no cloud inference dependency
- network access isolated to explicitly permitted features
- offline mode must remain fully functional for installed capabilities

## Logging

Do not log:
- prompt bodies by default
- conversation contents
- document contents
- access tokens
- API tokens
- private keys
- environment secrets

Log:
- event type
- timestamp
- subsystem
- status
- non-sensitive identifiers

## Security boundary

The runtime model is untrusted input from a supply-chain perspective. The runtime process must not have broader permissions than necessary.
