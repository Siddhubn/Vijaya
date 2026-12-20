ALTER TABLE asura_routines ADD COLUMN skill_id TEXT REFERENCES asura_skills(id);
ALTER TABLE asura_routines ADD COLUMN daily_limit INTEGER NOT NULL DEFAULT 10 CHECK(daily_limit BETWEEN 1 AND 100);
ALTER TABLE asura_routines ADD COLUMN output_format TEXT NOT NULL DEFAULT 'markdown' CHECK(output_format IN ('markdown','json','csv','diff'));
PRAGMA user_version=5;
