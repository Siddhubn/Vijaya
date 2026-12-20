CREATE TABLE asura_artifact_revisions (
 artifact_id TEXT PRIMARY KEY REFERENCES asura_artifacts(id) ON DELETE CASCADE,
 root_id TEXT NOT NULL REFERENCES asura_artifacts(id) ON DELETE CASCADE,
 parent_id TEXT REFERENCES asura_artifacts(id) ON DELETE CASCADE,
 revision INTEGER NOT NULL,
 UNIQUE(root_id,revision)
);
INSERT INTO asura_artifact_revisions(artifact_id,root_id,parent_id,revision)
 SELECT id,id,NULL,1 FROM asura_artifacts;
PRAGMA user_version=10;
