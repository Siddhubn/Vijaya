use crate::storage::PortableRoot;
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub fn id() -> String {
    Uuid::new_v4().to_string()
}
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
pub struct Store {
    pub conn: Connection,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub model_variant_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}
impl Store {
    pub fn open(root: &PortableRoot) -> Result<Self> {
        root.validate_identity()?;
        let path = root.path.join("state/vijaya.sqlite3");
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=DELETE;")?;
        let initial: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let _migration_lock = if initial < 16 {
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(root.path.join("state/migration.lock"))?;
            file.lock()?;
            Some(file)
        } else {
            None
        };
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        anyhow::ensure!(version <= 16, "Database was created by a newer version");
        if (1..16).contains(&version) {
            let backup = root
                .path
                .join("backups")
                .join(format!("pre-asuras-{}.sqlite3", id()));
            conn.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])
                .context("Could not create pre-migration database backup")?;
        }
        if version == 0 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/001_initial.sql"))?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/002_document_sources.sql"))?;
            tx.commit()?;
        }
        if version < 3 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/003_asuras.sql"))?;
            tx.commit()?;
        }
        if version < 4 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/004_asuras_outputs.sql"))?;
            tx.commit()?;
        }
        if version < 5 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/005_routine_limits.sql"))?;
            tx.commit()?;
        }
        if version < 6 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/006_task_criteria.sql"))?;
            tx.commit()?;
        }
        if version < 7 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/007_chat_mentions.sql"))?;
            tx.commit()?;
        }
        if version < 8 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/008_custom_tools.sql"))?;
            tx.commit()?;
        }
        if version < 9 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!(
                "../../../migrations/009_delegation_budgets.sql"
            ))?;
            tx.commit()?;
        }
        if version < 10 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!(
                "../../../migrations/010_artifact_revisions.sql"
            ))?;
            tx.commit()?;
        }
        if version < 11 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/011_suggestions.sql"))?;
            tx.commit()?;
        }
        if version < 12 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/012_workspaces.sql"))?;
            tx.commit()?;
        }
        if version < 13 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/013_source_formats.sql"))?;
            tx.commit()?;
        }
        if version < 14 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!(
                "../../../migrations/014_notification_delivery.sql"
            ))?;
            tx.commit()?;
        }
        if version < 15 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/015_pages.sql"))?;
            tx.commit()?;
        }
        if version < 16 {
            let tx = conn.transaction()?;
            tx.execute_batch(include_str!("../../../migrations/016_page_routines.sql"))?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }
    pub fn checkpoint(&self) -> Result<()> {
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        anyhow::ensure!(result == "ok", "Database integrity check failed: {result}");
        Ok(())
    }
    pub fn save_host(&self, h: &crate::hardware::HardwareProfile) -> Result<String> {
        let id = h.fingerprint.clone();
        let t = now();
        self.conn.execute("INSERT INTO hosts VALUES (?1,?1,?2,?3,?4,?5,?5) ON CONFLICT(fingerprint) DO UPDATE SET profile_json=excluded.profile_json,updated_at=excluded.updated_at",params![id,h.os,h.architecture,serde_json::to_string(h)?,t])?;
        Ok(id)
    }
    pub fn create_conversation(&self, title: &str, model: Option<&str>) -> Result<Conversation> {
        anyhow::ensure!(
            !title.trim().is_empty() && title.len() <= 500,
            "Invalid title"
        );
        let c = Conversation {
            id: id(),
            title: title.into(),
            model_variant_id: model.map(str::to_owned),
            created_at: now(),
            updated_at: now(),
        };
        self.conn.execute("INSERT INTO conversations(id,title,model_variant_id,created_at,updated_at) VALUES (?1,?2,?3,?4,?5)",params![c.id,c.title,c.model_variant_id,c.created_at,c.updated_at])?;
        Ok(c)
    }
    pub fn conversations(&self) -> Result<Vec<Conversation>> {
        let mut s=self.conn.prepare("SELECT id,title,model_variant_id,created_at,updated_at FROM conversations ORDER BY updated_at DESC")?;
        let rows = s.query_map([], |r| {
            Ok(Conversation {
                id: r.get(0)?,
                title: r.get(1)?,
                model_variant_id: r.get(2)?,
                created_at: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn conversation(&self, id: &str) -> Result<(Conversation, Vec<Message>)> {
        let c = self
            .conversations()?
            .into_iter()
            .find(|c| c.id == id)
            .context("Conversation not found")?;
        let mut s = self
            .conn
            .prepare("SELECT role,content FROM messages WHERE conversation_id=?1 ORDER BY rowid")?;
        let rows = s.query_map([id], |r| {
            Ok(Message {
                role: r.get(0)?,
                content: r.get(1)?,
            })
        })?;
        Ok((c, rows.collect::<rusqlite::Result<Vec<_>>>()?))
    }
    pub fn add_message(&self, id_: &str, role: &str, content: &str) -> Result<()> {
        anyhow::ensure!(
            ["system", "user", "assistant"].contains(&role) && content.len() <= 4 * 1024 * 1024,
            "Invalid message"
        );
        self.conn.execute(
            "INSERT INTO messages VALUES (?1,?2,?3,?4,'[]',NULL,?5)",
            params![id(), id_, role, content, now()],
        )?;
        self.conn.execute(
            "UPDATE conversations SET updated_at=?1 WHERE id=?2",
            params![now(), id_],
        )?;
        Ok(())
    }
    pub fn attach_image(&self, conversation: &str, url: &str) -> Result<()> {
        self.conn.execute("UPDATE messages SET attachments_json=?1 WHERE rowid=(SELECT MAX(rowid) FROM messages WHERE conversation_id=?2)", params![serde_json::json!([url]).to_string(),conversation])?;
        Ok(())
    }
    pub fn message_payloads(&self, conversation: &str) -> Result<Vec<serde_json::Value>> {
        let mut stmt=self.conn.prepare("SELECT role,content,attachments_json FROM messages WHERE conversation_id=?1 ORDER BY rowid")?;
        let rows = stmt.query_map([conversation], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (role, content, attachments) = row?;
            let images: Vec<String> = serde_json::from_str(&attachments).unwrap_or_default();
            let body = if images.is_empty() {
                serde_json::json!(content)
            } else {
                let mut parts = vec![serde_json::json!({"type":"text","text":content})];
                for url in images {
                    parts.push(serde_json::json!({"type":"image_url","image_url":{"url":url}}));
                }
                serde_json::json!(parts)
            };
            result.push(serde_json::json!({"role":role,"content":body}));
        }
        Ok(result)
    }
    pub fn delete_conversation(&self, id: &str, confirmed: bool) -> Result<()> {
        anyhow::ensure!(confirmed, "Confirmation required");
        self.conn
            .execute("DELETE FROM conversations WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn search_conversations(&self, query: &str) -> Result<Vec<Conversation>> {
        let q = query.to_lowercase();
        let mut found = Vec::new();
        for c in self.conversations()? {
            let (_, messages) = self.conversation(&c.id)?;
            if c.title.to_lowercase().contains(&q)
                || messages
                    .iter()
                    .any(|m| m.content.to_lowercase().contains(&q))
            {
                found.push(c);
            }
        }
        Ok(found)
    }
    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        anyhow::ensure!(
            !title.trim().is_empty() && title.len() <= 500,
            "Invalid title"
        );
        let n = self.conn.execute(
            "UPDATE conversations SET title=?1,updated_at=?2 WHERE id=?3",
            params![title, now(), id],
        )?;
        anyhow::ensure!(n == 1, "Conversation not found");
        Ok(())
    }
    pub fn delete_all_conversations(&self, confirmed: bool) -> Result<usize> {
        anyhow::ensure!(confirmed, "Confirmation required");
        Ok(self.conn.execute("DELETE FROM conversations", [])?)
    }
    /// Remove only the most recent assistant reply, keeping the user message and attachments.
    pub fn remove_last_reply(&self, id: &str) -> Result<()> {
        let n = self.conn.execute("DELETE FROM messages WHERE rowid=(SELECT rowid FROM messages WHERE conversation_id=?1 AND role='assistant' AND rowid=(SELECT MAX(rowid) FROM messages WHERE conversation_id=?1))", [id])?;
        anyhow::ensure!(n == 1, "No final assistant reply to regenerate");
        Ok(())
    }
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT INTO settings VALUES (?1,?2,'portable') ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
        Ok(())
    }
}
