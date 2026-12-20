CREATE TABLE asura_task_criteria(task_id TEXT PRIMARY KEY REFERENCES asura_tasks(id) ON DELETE CASCADE,criteria_json TEXT NOT NULL);
PRAGMA user_version=6;
