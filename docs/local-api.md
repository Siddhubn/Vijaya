# Local API

Start the daemon with `./Vijaya serve`. The default address is `http://127.0.0.1:8765`. Set a different port with `serve --port PORT`. Read `state/api-token` in the portable directory while the daemon runs. Send it as `Authorization: Bearer TOKEN` for every endpoint except `/health`. Keep the token private.

## Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| GET | /health | Health and version |
| GET | /v1/hardware | Host capability profile |
| GET | /v1/models | Installed models |
| GET | /v1/models/{id} | Model details |
| POST | /v1/models/{id}/activate | Activate a model |
| POST | /v1/recommendations | Compatibility ranking |
| POST | /v1/chat/completions | Local chat, optionally streamed |
| GET, POST | /v1/conversations | List or create conversations |
| GET, DELETE | /v1/conversations/{id} | Read or delete a conversation |
| POST | /v1/knowledge/search | Retrieve local sources |
| GET | /v1/doctor | Diagnostics |
| GET, DELETE | /v1/runtime | Inspect or stop the runtime |

Deletion requires `X-Confirm-Delete: true`. Chat accepts a model ID, a messages array and optional `stream`, `temperature`, `top_p`, `max_tokens` and `stop`. Image data URLs require a configured vision model.

```sh
curl http://127.0.0.1:8765/v1/chat/completions \
  -H "Authorization: Bearer $VIJAYA_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"model":"MODEL_ID","messages":[{"role":"user","content":"Hello"}]}'
```

The chat endpoint returns the local llama.cpp response. Browser cross-origin requests are restricted. See [Privacy](privacy.md).
