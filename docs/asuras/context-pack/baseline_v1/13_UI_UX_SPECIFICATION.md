# UI/UX Specification

## Product experience

The application should feel like a polished local AI workstation rather than a developer utility.

Primary mental model:

**Device → Hardware → Models → Chat → Knowledge → Settings**

## First-run flow

```text
Welcome
  ↓
Portable storage detected
  ↓
Host hardware scan
  ↓
Online/offline state
  ↓
Existing model scan
  ↓
Recommended models
  ↓
Install / Import / Continue Offline
  ↓
Model validation
  ↓
First local chat
```

## Main navigation

1. Home
2. Chat
3. Models
4. Hardware
5. Knowledge
6. Conversations
7. Diagnostics
8. Settings

## Home

Show:
- device name
- storage used/free
- current host
- CPU/RAM/GPU summary
- online/offline state
- active model
- recommended action
- recent conversations
- system health

## Chat

Header:
- conversation title
- active model
- hardware/backend indicator
- context usage
- stop button

Composer:
- text input
- attachment button
- model selector
- send
- optional generation controls

Message features:
- markdown
- code highlighting
- copy
- regenerate
- continue
- delete
- export

## Models

Cards/table should show:
- name
- capability
- quantization
- size
- compatibility
- active state
- verification state
- source
- benchmark

Actions:
- install
- import
- activate
- deactivate
- benchmark
- remove
- details

## Hardware

Show:
- CPU
- RAM
- GPU(s)
- VRAM
- acceleration
- OS
- architecture
- portable storage
- storage performance
- detected limitations

Include a plain-language summary:
"Your laptop can comfortably run X. Y will require CPU/GPU hybrid mode."

## Knowledge

Flow:
`Add files → scan → parse → index → ready`

Supported baseline:
- PDF
- Markdown
- TXT
- source code
- common office documents where parser support is reliable

Show indexing progress and source status.

## Settings

Sections:
- Appearance
- Storage
- Inference
- Privacy
- Network/Online features
- Updates
- API
- Advanced
- About

## Destructive interactions

Removing a model:
1. show model and size
2. show conversations that reference it
3. explain that conversations remain unless user deletes them
4. require confirmation

## Offline state

Use a persistent status indicator:
- Offline
- Online
- Online: model catalog available
- Online: update available

Do not imply cloud inference.

## Accessibility

- keyboard navigation
- visible focus states
- adequate contrast
- screen-reader labels
- reduced motion preference
- scalable text
- non-color-only status indicators

## Loading states

Every long-running operation has:
- progress
- current stage
- elapsed time
- cancel where safe
- recovery explanation on failure

## Error UX

Every error should answer:
1. What happened?
2. Why?
3. What can I do now?

Avoid raw stack traces in normal UI.
