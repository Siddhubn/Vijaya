CREATE TABLE asura_message_mentions(message_id TEXT PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,mentions_json TEXT NOT NULL);
PRAGMA user_version=7;
