CREATE TABLE asura_task_outputs_new (
 task_id TEXT PRIMARY KEY REFERENCES asura_tasks(id) ON DELETE CASCADE,
 format TEXT NOT NULL CHECK(format IN ('markdown','json','csv','diff','text','python','rust','typescript','javascript','sql'))
);
INSERT INTO asura_task_outputs_new SELECT task_id,format FROM asura_task_outputs;
DROP TABLE asura_task_outputs;
ALTER TABLE asura_task_outputs_new RENAME TO asura_task_outputs;
ALTER TABLE asura_routines RENAME COLUMN output_format TO old_output_format;
ALTER TABLE asura_routines ADD COLUMN output_format TEXT NOT NULL DEFAULT 'markdown'
 CHECK(output_format IN ('markdown','json','csv','diff','text','python','rust','typescript','javascript','sql'));
UPDATE asura_routines SET output_format=old_output_format;
ALTER TABLE asura_routines DROP COLUMN old_output_format;
PRAGMA user_version=13;
