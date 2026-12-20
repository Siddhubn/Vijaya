CREATE TABLE asura_custom_tools (
 id TEXT PRIMARY KEY,
 agent_id TEXT NOT NULL REFERENCES asura_agents(id),
 name TEXT NOT NULL,
 revision INTEGER NOT NULL,
 base_tool TEXT NOT NULL,
 description TEXT NOT NULL,
 fixture_json TEXT NOT NULL,
 status TEXT NOT NULL,
 test_result TEXT,
 created_at TEXT NOT NULL,
 UNIQUE(agent_id,name,revision)
);
CREATE TABLE asura_task_custom_tools (
 task_id TEXT NOT NULL REFERENCES asura_tasks(id) ON DELETE CASCADE,
 tool_id TEXT NOT NULL REFERENCES asura_custom_tools(id),
 PRIMARY KEY(task_id,tool_id)
);
PRAGMA user_version=8;
