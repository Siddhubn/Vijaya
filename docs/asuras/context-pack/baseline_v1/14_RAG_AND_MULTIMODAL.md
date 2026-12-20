# Local RAG & Multimodal Architecture

## RAG principle

All document parsing, embeddings, indexing and retrieval are local.

## Ingestion

```text
file
 -> MIME detection
 -> parser
 -> normalized text
 -> metadata
 -> chunking
 -> local embedding
 -> local index
```

## Chunking

Chunking must be configurable and metadata-aware.

Store:
- document ID
- source path
- page/section where available
- chunk index
- text
- token estimate
- embedding ID

## Retrieval

```text
user query
 -> embedding
 -> local similarity search
 -> optional metadata filter
 -> top-k chunks
 -> rerank if configured
 -> context builder
 -> local LLM
```

## Source grounding

Responses should be able to expose local source references:
- file
- page/section
- chunk

The system should distinguish retrieved source text from generated text.

## Multimodal

Model capabilities are explicit:
- text
- vision
- image-understanding
- document-understanding
- code
- tool-calling

A vision request must route only to a compatible installed model.

## Images

Images are processed locally.

The app must validate:
- file type
- size
- dimensions
- model support

## Future extensibility

Keep multimodal inputs behind an `InputPart` abstraction so future audio/video support does not require redesigning chat persistence.
