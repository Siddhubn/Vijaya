CREATE TABLE asura_suggestion_preferences (
 agent_id TEXT NOT NULL REFERENCES asura_agents(id) ON DELETE CASCADE,
 suggestion_key TEXT NOT NULL,
 dismissed_until INTEGER NOT NULL,
 PRIMARY KEY(agent_id,suggestion_key)
);
PRAGMA user_version=11;
