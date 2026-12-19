# Privacy and storage

Local inference, embeddings and document parsing run on the host. Network features are disabled by default. Enabling catalog discovery, downloads or updates permits requests to the corresponding external sources.

Portable state includes conversations, model files, indexed documents, settings and host benchmark records. These files are not encrypted by Vijaya. Use a trusted drive and operating-system encryption when appropriate.

The local API binds to 127.0.0.1 and requires a generated bearer token. Do not share the token. Full backups contain private data. Knowledge-only exports exclude conversations.

Developer context is included in local inference only after loading it. Review sensitive project files before use. Logs should not be used to store secrets.
