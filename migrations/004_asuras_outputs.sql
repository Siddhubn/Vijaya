CREATE TABLE asura_task_outputs(task_id TEXT PRIMARY KEY REFERENCES asura_tasks(id) ON DELETE CASCADE,format TEXT NOT NULL CHECK(format IN ('markdown','json','csv','diff')));
CREATE TABLE asura_artifact_metadata(artifact_id TEXT PRIMARY KEY REFERENCES asura_artifacts(id) ON DELETE CASCADE,format TEXT NOT NULL,sources_json TEXT NOT NULL);
CREATE TABLE asura_shared_memory(id TEXT PRIMARY KEY,body TEXT NOT NULL,source TEXT NOT NULL,expires_at TEXT,created_at TEXT NOT NULL);
CREATE TABLE asura_shared_memory_grants(memory_id TEXT NOT NULL REFERENCES asura_shared_memory(id) ON DELETE CASCADE,agent_id TEXT NOT NULL REFERENCES asura_agents(id) ON DELETE CASCADE,PRIMARY KEY(memory_id,agent_id));
CREATE TABLE asura_artifact_grants(artifact_id TEXT NOT NULL REFERENCES asura_artifacts(id) ON DELETE CASCADE,agent_id TEXT NOT NULL REFERENCES asura_agents(id) ON DELETE CASCADE,PRIMARY KEY(artifact_id,agent_id));
CREATE TABLE asura_task_artifacts(task_id TEXT NOT NULL REFERENCES asura_tasks(id) ON DELETE CASCADE,artifact_id TEXT NOT NULL REFERENCES asura_artifacts(id),PRIMARY KEY(task_id,artifact_id));
PRAGMA user_version=4;
