# Asuras V2 development status

The original specification was prepared before repository inspection. The current implementation and acceptance evidence are tracked in the [implementation ledger](../../IMPLEMENTATION_STATUS.md). V2.0 remains an alpha until the mandatory P0 gates pass.

## Milestones

| Milestone | State | Evidence and remaining work |
|---|---|---|
| 0 audit | IMPLEMENTED | Repository and V1 integration mapped in the ledger and architecture documentation |
| 1 foundation | IMPLEMENTED | Agent persistence and shared local runtime, with host acceptance outstanding |
| 2 task/tool/approval/artifacts | IMPLEMENTED | Bounded task engine, tool policies, approval binding and artifact revisions |
| 3 memory/skills/RAG | IMPLEMENTED | Scoped memory, document grants, skill review and packages |
| 4 routines/delegation | IMPLEMENTED | Durable scheduling, bounded delegation and local inbox |
| 5 release hardening | PARTIAL | Recovery, backup and Linux isolation checked. Physical media and supported host matrix remain |
| V2.1 | PARTIAL | Local Pages, unsigned templates, vault and user-initiated GitHub issue reads added. Browser, voice and additional connectors remain |
| V2.2+ | PLANNED | Conditional remote, team, desktop and media features |

## Requirement ledger

| ID | Priority | Implementation status | Test refs | Evidence and limitations |
|---|---|---|---|---|
| AS-01 | P0 | Partial | T01 | Agent lifecycle, revisions and templates. Full desktop acceptance pending |
| AS-02 | P0 | Partial | T02,T03 | Shared broker, bounded queue and model checks. Hardware matrix pending |
| AS-03 | P0 | Partial | T04 | Persistent chat, scoped references and clarification. Full UI acceptance pending |
| AS-04 | P0 | Partial | T05,T06,T18 | Plans, checkpoints, bounded recovery and reports |
| AS-05 | P0/P1/P2 | Partial | T07,T08,T09,T30 | Scoped files and Linux sandbox. Windows isolation and browser remain |
| AS-06 | P0/P1 | Partial | T10,T28,T29 | Built-in tools, local MCP, opt-in HTTPS and user-initiated GitHub issue reads. Other connectors remain |
| AS-07 | P0 | Partial | T11,T12 | Scoped memory and document grants. Full acceptance pending |
| AS-08 | P0/P1 | Partial | T13 | Bounded sequential delegation. Full graph acceptance pending |
| AS-09 | P0/P1 | Partial | T14,T33 | Reviewed skills, packages and fixtures. Broader fixture acceptance pending |
| AS-10 | P0/P1 | Partial | T15,T16,T31 | Local routines, deduplication and reviewed suggestions |
| AS-11 | P0 | Partial | T17,T18,T28 | Bound approvals, policies and effect recovery. Host isolation and eject matrix pending |
| AS-12 | P0/P1/P2 | Partial | T19,T20,T35 | Text, structured and source artifacts plus local Pages. Office exporters remain |
| AS-13 | P0/P1/P2 | Partial | T21,T34 | Text, vision and accessibility controls. Speech and full accessibility audit remain |
| AS-14 | P0/P2 | Partial | T22,T32 | Opt-in scheduler, tray, local inbox and native notifications where supported |
| AS-15 | P1 | Partial | T23,T29,T30 | Encrypted portable vault. Provider sign-in remains |
| AS-16 | P0 | Partial | T24,T25 | Migration, backup and recovery checks. Physical media and host matrix remain |
| AS-17 | P1/P2 | Partial | T26,T35 | Local starter roles, skill packages and unsigned agent templates. Signatures and teams remain |
| AS-18 | P0 | Partial | T27,T36 | Local audit, doctor and redacted diagnostics. Full acceptance pending |

## Record after each task

- Date / commit / phase:
- Goal and requirement IDs:
- Real repo V1 symbols reused:
- Files changed:
- DB migration/config/feature flags:
- Commands and actual result:
- Test IDs/evidence and hardware/model/backend:
- Security/privacy review and offline behavior:
- Known problems and untested combinations:
- Decisions/ADR:
- Next smallest task:

Mark PASS only on executed passing test with evidence, BLOCKED if prerequisite missing. Status of real product distinct from proposed scope. Track regressions and don't remove existing V1 requirements. 
