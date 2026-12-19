# Cursor Implementation Rules

## Role

Cursor is an implementation assistant, not the product owner.

## Before changing code

1. Read `00_PRD.md`.
2. Read the relevant architecture document.
3. Search existing code before creating a new subsystem.
4. Identify the smallest safe change.
5. Check whether a requirement already has an implementation.
6. Preserve existing behavior unless the task explicitly changes it.

## Change discipline

- Do not rewrite unrelated files.
- Do not rename APIs casually.
- Do not introduce duplicate abstractions.
- Do not add cloud inference.
- Do not add dependencies without justification.
- Do not hardcode host paths.
- Do not hardcode a model as universally best.
- Do not bypass the model registry.
- Do not let frontend code own system-level logic.

## Implementation sequence

For each feature:
1. Define interface.
2. Define data/schema changes.
3. Implement backend/domain logic.
4. Add tests.
5. Connect CLI/API.
6. Connect GUI.
7. Add diagnostics.
8. Update relevant documentation.

## Agent behavior

If requirements conflict:
- prefer PRD requirements,
- then architectural invariants,
- then subsystem specification,
- document the conflict rather than silently choosing.

If a task is ambiguous:
- inspect the repository and existing contracts first,
- make the smallest reversible decision,
- document an ADR if the decision affects architecture.

## Testing rule

Never claim a feature is complete without running the relevant tests.

## Security rule

Treat downloaded model metadata, filenames, documents and RAG content as untrusted input.

## Performance rule

Do not optimize based on assumptions. Add a benchmark or measurement when performance is part of the requirement.

## Completion report

Every substantial Cursor task should report:
- files changed
- behavior changed
- tests run
- known limitations
- migrations/config changes
