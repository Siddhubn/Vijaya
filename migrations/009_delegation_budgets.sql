CREATE TABLE asura_run_budgets (
 root_run_id TEXT PRIMARY KEY REFERENCES asura_runs(id) ON DELETE CASCADE,
 tool_calls INTEGER NOT NULL DEFAULT 0,
 children INTEGER NOT NULL DEFAULT 0,
 started_at TEXT NOT NULL
);
PRAGMA user_version=9;
