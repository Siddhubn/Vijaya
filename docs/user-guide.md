# User guide

## Models and chat

Import GGUF files, inspect the installed library, rename entries, activate a model or remove one with confirmation. Benchmark a model on the current host to record load time, first-token latency, throughput and available process memory measurements. Use task recommendations for general, coding, vision, document and fast-response workloads.

Chat supports Markdown, highlighted code, local text attachments, configured vision input, copying, stopping and regeneration. Conversations are stored on the portable drive. Search titles or message content, rename, export or delete conversations from the workspace.

## Developer Mode

Choose a task and optionally load a project directory or Git diff. Context is bounded and read locally. Hidden files, common build directories and obvious secret files are skipped. Review your project for sensitive content before loading it. Clear context when finished.

## Knowledge and backups

Index local documents in Knowledge. Reindex after changing embedding models. Retrieved sources include the document name and page when available.

Settings exports configuration, conversations, knowledge or a full backup. Export destinations must be outside the portable directory. Full backups include private data and may be large. Restore a full backup into a new directory. Existing installations are never overwritten.

## Updates

Enable updates in Settings to check the official GitHub release. Application and runtime updates can be staged separately and applied by the launcher after other Vijaya processes close. Rollback restores the previous staged component. Model replacement downloads and verifies a selected catalog file while retaining the old model.

## CLI examples

```sh
./Vijaya model rename MODEL_ID "My model"
./Vijaya model benchmark MODEL_ID
./Vijaya conversations search "project"
./Vijaya conversations rename CONVERSATION_ID "Project notes"
./Vijaya backup knowledge /outside/drive/knowledge.zip
./Vijaya update runtime
./Vijaya storage --probe
```

Run `./Vijaya COMMAND --help` for arguments and confirmation options. The Windows launcher is `Vijaya.exe`.
