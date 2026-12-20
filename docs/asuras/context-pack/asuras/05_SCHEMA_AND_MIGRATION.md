# Persistent schema and migration contract

Use V1 SQLite state/portallm.sqlite3 through the existing storage service. These are proposed logical DDL contracts, adapt actual V1 table names/types after discovery. All new tables use prefix asura_; no duplicate models/hosts/conversations. All ids opaque random strings (UUID or equivalent), timestamps UTC ISO-8601 or existing consistent V1 convention; durations ms and bytes explicit. JSON fields validated at application boundary; schema_version included where shape evolves. Use bound parameters, foreign keys on, indexed queries, single writer and transactions. Do not store model blobs, raw secrets or arbitrary absolute host paths in DB.

## Core relations

Notation: PK key; FK destination; UQ uniqueness; fields mandatory unless marked ?. Tables use created_at/updated_at and revision integer where mutable, default revision=1. Enforce enum/checks in migrations or domain validation; constrain max text/JSON size. Use ON DELETE RESTRICT unless explicitly described; archival/tombstone preserves history; purge with explicit preview.

| Table | Fields / constraints |
|---|---|
| asura_agents | id PK, name, description, avatar_key, status(active/archived/deleted), is_primary, profile_revision, created_at, updated_at; unique partial primary active; casefold name uniqueness within workspace optional |
| asura_agent_versions | (agent_id FK, revision) PK, standing_brief, language, tone, boundaries_json, model_mode(inherit/pinned), preferred_variant_id? FK V1 model_variants or historical soft ref, defaults_json, tool_policy_ref, created_at; immutable |
| asura_threads | id PK, agent_id? FK, group_id? FK, conversation_id FK V1 conversations UQ, kind(direct/group/task), status; exactly one owner agent or group |
| asura_messages_meta | message_id PK FK V1 messages, thread_id FK, speaker_agent_id? FK, run_id? FK, reply_to_message_id?, content_parts_json, event_refs_json; existing V1 role retained |
| asura_tasks | id PK, agent_id FK, thread_id? FK, objective, expected_json, task_mode(chat/plan/dry_run/live), input_refs_json, request_key?, requester_ref, revision, status, created_at; UQ requester_ref+request_key for non-null key |
| asura_task_versions | (task_id FK, revision) PK, objective, expected_json, input_refs_json, budget_json, change_reason, created_at |
| asura_runs | id PK, task_id FK, task_revision, parent_run_id?, retry_of_run_id?, host_id? FK V1 hosts, profile_revision, skill_version_id?, policy_revision, model_variant_id? soft/historical ref, model_snapshot_json, runtime_snapshot_json, status, plan_revision, state_version, lease_owner?, lease_expires_at?, heartbeat_at?, budget_json, usage_json, last_error_code?, last_error_summary?, started_at?, finished_at?, created_at |
| asura_plans | (run_id FK, revision) PK, plan_json, digest, created_at |
| asura_steps | id PK, run_id FK, plan_revision, step_key, kind, state, tool_id?, tool_version?, args_ref?, observation_ref?, attempt_count, effect_id?, error_code?, created_at, finished_at?; UQ run_id+plan_revision+step_key |
| asura_events | seq INTEGER PK AUTOINCREMENT, event_id UQ, run_id?, agent_id?, event_type, safe_payload_json, artifact_ref?, created_at; append-only except explicit retention purge |
| asura_effects | id PK, effect_key UQ, run_id FK, step_id FK, tool_id, tool_version, action_digest, status(reserved/dispatched/observed/verified/failed/uncertain), approval_id?, external_idempotency_key?, external_ref?, precondition_json, receipt_ref?, dispatched_at?, reconciled_at?, created_at |
| asura_approvals | id PK, run_id FK, step_id FK, agent_id FK, tool_id, tool_version, action_digest, target_ref, policy_revision, host_binding?, nonce UQ, request_preview_json, state(pending/approved/denied/expired/consumed/revoked), decision_by?, decision_at?, expires_at, consumed_at?, created_at |
| asura_policies | id PK, owner_scope, revision, rules_json, created_at, active; immutable revision rows (UQ scope+revision) |
| asura_grants | id PK, policy_id FK, principal_ref, resource_ref, action_class, scope_json, permitted_host_id?, expires_at?, revoked_at?, created_at; no wildcard privilege default |
| asura_resources | id PK, kind(portable_dir/host_mapping/connector/account/browser_profile/artifact), owner_scope, relative_root?, host_binding_ref?, connector_ref?, constraints_json, state, created_at; host paths only within separately reviewed host mapping metadata |
| asura_memory | id PK, scope_type(shared/agent), agent_id? FK, kind(preference/rule/fact/work_summary), body, source_ref, status(suggested/approved/rejected/forgotten), confidence?, sensitivity, observed_at?, expires_at?, supersedes_id?, created_at, updated_at; shared scope explicit, no secret |
| asura_knowledge_grants | id PK, principal_ref, document_id FK V1 documents, expires_at?, revoked_at?; UQ active principal+document |
| asura_skills | id PK, name, owner_scope, status, latest_approved_revision?, created_at, updated_at |
| asura_skill_versions | id PK, skill_id FK, revision, manifest_json, digest, state(draft/tested/approved/retired), test_evidence_ref?, created_at; UQ skill_id+revision |
| asura_skill_files | id PK, skill_version_id FK, artifact_revision_id FK, logical_path; UQ skill_version_id+logical_path |
| asura_skill_assignments | agent_id FK, skill_id FK, enabled, pinned_version_id?, PK(agent_id,skill_id) |
| asura_routines | id PK, agent_id FK, name, enabled, trigger_kind, time_zone, schedule_json, event_source_ref?, skill_version_id? FK, task_template_json, policy_ref, limits_json, misfire_policy, next_due_at?, cursor_json, revision, deleted_at?, created_at, updated_at |
| asura_trigger_events | id PK, routine_id FK, event_source, event_key, scheduled_at?, payload_ref?, status, created_at; UQ routine_id+event_source+event_key |
| asura_routine_runs | id PK, routine_id FK, trigger_event_id FK UQ, run_id FK?, status, scheduled_at?, started_at?, finished_at?, reason_code? |
| asura_groups | id PK, name, leader_agent_id FK, scope_json, status, created_at |
| asura_group_members | (group_id FK, agent_id FK) PK, role, joined_at |
| asura_delegations | id PK, parent_run_id FK, child_run_id FK UQ, task_key, objective, input_refs_json, effective_scope_json, status, result_refs_json, created_at; UQ(parent_run_id,task_key) |
| asura_artifacts | id PK, owner_scope, title, media_type, state, created_at, latest_revision_id? |
| asura_artifact_revisions | id PK, artifact_id FK, revision, blob_relpath, sha256, size_bytes, provenance_json, parent_revision_id?, state(staged/committed/missing/quarantined), created_at; UQ artifact_id+revision |
| asura_artifact_refs | id PK, revision_id FK, run_id?, thread_id?, skill_version_id?, page_id?, access_scope; retain references during purge |
| asura_pages | id PK, owner_scope, title, artifact_id FK, status, refresh_routine_id?, created_at, updated_at |
| asura_connections | id PK, provider_key, display_name, account_alias, scope_json, credential_handle?, allowed_origins_json, status, host_binding?, config_revision, last_checked_at?, created_at |
| asura_tool_installs | id PK, descriptor_id, version, manifest_digest, source, enabled, review_state, installed_at; UQ descriptor_id+version |
| asura_notifications | id PK, principal_ref, event_seq? FK, kind, title, safe_body, action_ref?, dedupe_key UQ, seen_at?, created_at |
| asura_audit | seq INTEGER PK AUTOINCREMENT, event_key UQ, principal_ref, action, object_ref, decision, redacted_metadata_json, created_at |

P0 create only needed tables, introduce P1/P2 migrations when enabled. Avoid circular insertion (latest pointers nullable until revision commits). Store large observations/source chunks as artifacts instead of DB blobs; no raw external credentials. Artifact files are relative to a trusted root, never resolve path from model text.

## Example indexes and constraints

```sql
CREATE UNIQUE INDEX asura_one_primary_active
  ON asura_agents(is_primary) WHERE is_primary = 1 AND status = 'active';
CREATE INDEX asura_runs_queue ON asura_runs(status, created_at);
CREATE INDEX asura_events_replay ON asura_events(run_id, seq);
CREATE INDEX asura_approvals_due ON asura_approvals(state, expires_at);
CREATE INDEX asura_routines_due ON asura_routines(enabled, next_due_at);
CREATE INDEX asura_memory_scope ON asura_memory(scope_type, agent_id, status);
CREATE INDEX asura_effects_reconcile ON asura_effects(status, dispatched_at);
```

Exact DDL must follow repo migration tool; review nullable constraints, transaction support and indexes on all join FKs. Use FTS only if supported and privacy-scoped; vector indexes via V1 store, filter permissions before retrieval and after scoring.

## Atomic operations

- Submit task + version + run + created event + request dedupe in one transaction.
- Approve/deny with state CAS and deadline; authorizer consumes once and reserves effect atomically. Policy changes invalidate pending grants.
- Trigger ingest + dedupe row + associated run/outbox transaction; retry safe.
- Artifact write: reserve disk → write .part → fsync/verify/checksum → rename final inside root → commit revision/ref transaction. Recovery detects orphans and missing files; do not delete until explicit retention policy. Never commit DB pointer to incomplete blob.
- Memory correction creates superseding record, marks old excluded from retrieval; forget removes content and derived index entries; disclose backup retention.
- Model deletion via V1 can null/tombstone model FK; keep display snapshot and historical run evidence. Removed skills/agents disable routines but do not cascade delete shared artifacts.

## Migration and export

1. Stop jobs, verify free space and SQLite integrity; take consistent backup using SQLite backup API with journal checkpoint as appropriate.
2. Detect actual schema version; apply next numbered additive migrations under maintenance lock; verify row counts, FK checks, integrity_check, V1 chat access.
3. Feature flag initially off; activate only after successful migration. Preserve V1 schema/paths, no destructive ALTER/drop.
4. On migration failure, do not initialize a blank DB or silently reset. Restore backup only after preserving original and user decision where new data might be lost.
5. Downgrade compatibility: old executable may not understand new tables; block if schema unsafe, export V2 data and restore known V1 backup explicitly. No automatic destructive down migration.
6. Exports include manifest, schema versions, artifact digests, optional histories; exclude secrets/host mappings by default; import as new IDs/scopes with collision map, disabled routines and no grants.

Store audit retention separately from personal messages. User deletion previews referenced outputs, backups and logs; unlink/remove content where feasible, don't promise forensic secure deletion on flash.
