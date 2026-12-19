# Definition of Done

A feature is complete only when all applicable items are satisfied.

## Product
- [ ] Requirement matches PRD.
- [ ] User flow is complete.
- [ ] Offline behavior is defined.
- [ ] Error states are defined.
- [ ] Destructive actions are protected.

## Architecture
- [ ] Correct subsystem owns the behavior.
- [ ] No circular dependency introduced.
- [ ] Existing contracts preserved.
- [ ] Architecture document updated if needed.

## Data
- [ ] Schema/migration added if required.
- [ ] Migration tested.
- [ ] Data survives restart.
- [ ] Portable vs host-specific state is correct.

## Security
- [ ] No secrets logged.
- [ ] No unintended network calls.
- [ ] Paths validated.
- [ ] Untrusted files handled safely.

## Testing
- [ ] Unit tests.
- [ ] Integration tests where applicable.
- [ ] E2E coverage for user-critical flows.
- [ ] Failure path tested.
- [ ] Offline path tested if relevant.

## UX
- [ ] Loading state.
- [ ] Empty state.
- [ ] Error state.
- [ ] Success state.
- [ ] Accessibility basics.
- [ ] Responsive/resizable behavior.

## Performance
- [ ] No unnecessary polling.
- [ ] No duplicate model loads.
- [ ] Resource limits respected.
- [ ] Benchmark added if performance-sensitive.

## Release
- [ ] Diagnostics can identify common failures.
- [ ] Documentation updated.
- [ ] No unrelated changes.
