# Local API Specification

## Transport

HTTP on loopback only by default.

Default example:
`http://127.0.0.1:PORT`

No LAN binding unless the user explicitly enables it.

## Authentication

Default local mode may use a generated local session token for API clients. The token must never be exposed in logs or chat history.

## Endpoints

### Health
`GET /health`

Returns service status and version.

### Hardware
`GET /v1/hardware`

Returns normalized capability profile.

### Models
`GET /v1/models`

Lists installed/available models.

### Model details
`GET /v1/models/{id}`

### Chat
`POST /v1/chat/completions`

OpenAI-compatible request shape where practical.

Required:
- model
- messages

Optional:
- temperature
- top_p
- stream
- max_tokens
- stop

### Conversation
`GET /v1/conversations`
`POST /v1/conversations`
`GET /v1/conversations/{id}`
`DELETE /v1/conversations/{id}`

### Model activation
`POST /v1/models/{id}/activate`

### Diagnostics
`GET /v1/doctor`

### Recommendation
`POST /v1/recommendations`

Input includes task/capability preferences.

## Streaming

Use Server-Sent Events for OpenAI-compatible streaming unless a future requirement justifies another transport.

## API principles

- Same orchestration path as GUI/CLI.
- Validate all inputs.
- Never allow arbitrary filesystem access through API.
- Model paths are registry references, not arbitrary executable paths.
- Loopback-only by default.
