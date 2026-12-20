CREATE TABLE asura_workspaces (
 agent_id TEXT PRIMARY KEY REFERENCES asura_agents(id) ON DELETE CASCADE,
 resource_id TEXT REFERENCES asura_resources(id) ON DELETE SET NULL
);
PRAGMA user_version=12;
