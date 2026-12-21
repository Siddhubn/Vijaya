CREATE TABLE asura_pages (
 id TEXT PRIMARY KEY, agent_id TEXT NOT NULL REFERENCES asura_agents(id) ON DELETE CASCADE,
 revision INTEGER NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE asura_page_revisions (
 page_id TEXT NOT NULL REFERENCES asura_pages(id) ON DELETE CASCADE,
 revision INTEGER NOT NULL, title TEXT NOT NULL, blocks_json TEXT NOT NULL,
 source_json TEXT NOT NULL, created_at TEXT NOT NULL, PRIMARY KEY(page_id,revision)
);
CREATE TABLE asura_page_comments (
 id TEXT PRIMARY KEY, page_id TEXT NOT NULL REFERENCES asura_pages(id) ON DELETE CASCADE,
 revision INTEGER NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL,
 FOREIGN KEY(page_id,revision) REFERENCES asura_page_revisions(page_id,revision) ON DELETE CASCADE
);
PRAGMA user_version=15;
