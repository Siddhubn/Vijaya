CREATE TABLE asura_notification_delivery (
    notification_id TEXT PRIMARY KEY REFERENCES asura_notifications(id) ON DELETE CASCADE,
    delivered_at TEXT NOT NULL
);
PRAGMA user_version=14;
