CREATE TABLE asura_page_routines (
 page_id TEXT PRIMARY KEY REFERENCES asura_pages(id) ON DELETE CASCADE,
 routine_id TEXT NOT NULL REFERENCES asura_routines(id) ON DELETE CASCADE,
 created_at TEXT NOT NULL
);
PRAGMA user_version=16;
