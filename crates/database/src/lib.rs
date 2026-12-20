//! Capa SQLite con migraciones versionadas (PRAGMA user_version).
use himiko_core::{DashboardStats, HimikoError, Project, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const MIGRATIONS: &[&str] = &[
    // v1
    "CREATE TABLE providers (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, endpoint TEXT NOT NULL,
        enabled INTEGER NOT NULL DEFAULT 1
     );
     CREATE TABLE api_keys (
        id TEXT PRIMARY KEY, provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
        label TEXT NOT NULL, secret_ref TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1,
        last_checked_at TEXT
     );
     CREATE TABLE models (
        id TEXT PRIMARY KEY, provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
        name TEXT NOT NULL, is_free INTEGER, available INTEGER
     );
     CREATE TABLE projects (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
        language TEXT NOT NULL DEFAULT '', path TEXT NOT NULL
     );
     CREATE TABLE conversations (
        id TEXT PRIMARY KEY, project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
        title TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
     );
     CREATE TABLE messages (
        id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
        role TEXT NOT NULL, content TEXT NOT NULL, provider TEXT, model TEXT,
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
     );",
    // v2
    "ALTER TABLE models ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE models ADD COLUMN latency_ms INTEGER;
     ALTER TABLE models ADD COLUMN context_length INTEGER;
     CREATE UNIQUE INDEX models_unique ON models(provider_id, name);
     CREATE TABLE custom_providers (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, base_url TEXT NOT NULL, protocol TEXT NOT NULL
     );",
];

pub struct Database {
    conn: Connection,
}

fn db_err(e: rusqlite::Error) -> HimikoError {
    HimikoError::Database(e.to_string())
}

impl Database {
    pub fn open(path: &str) -> Result<Self> {
        Self::init(Connection::open(path).map_err(db_err)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory().map_err(db_err)?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(db_err)?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    pub fn schema_version(&self) -> Result<u32> {
        self.conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db_err)
    }

    fn migrate(&self) -> Result<()> {
        let current = self.schema_version()? as usize;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
            let tx = format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", i + 1);
            self.conn.execute_batch(&tx).map_err(db_err)?;
        }
        Ok(())
    }

    pub fn create_project(
        &self,
        name: &str,
        description: &str,
        language: &str,
        path: &str,
    ) -> Result<Project> {
        let id = uuid::Uuid::new_v4().to_string();
        self.conn
            .execute(
                "INSERT INTO projects (id, name, description, language, path) VALUES (?1,?2,?3,?4,?5)",
                params![id, name, description, language, path],
            )
            .map_err(db_err)?;
        Ok(Project {
            id,
            name: name.into(),
            description: description.into(),
            language: language.into(),
            path: path.into(),
        })
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, description, language, path FROM projects ORDER BY name")
            .map_err(db_err)?;
        let rows = st
            .query_map([], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    language: r.get(3)?,
                    path: r.get(4)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn stats(&self) -> Result<DashboardStats> {
        let count = |sql: &str| -> Result<u32> {
            self.conn.query_row(sql, [], |r| r.get(0)).map_err(db_err)
        };
        Ok(DashboardStats {
            providers: count("SELECT COUNT(*) FROM providers")?,
            models: count("SELECT COUNT(*) FROM models")?,
            free_models: count("SELECT COUNT(*) FROM models WHERE is_free = 1")?,
            api_keys: count("SELECT COUNT(*) FROM api_keys")?,
            projects: count("SELECT COUNT(*) FROM projects")?,
            conversations: count("SELECT COUNT(*) FROM conversations")?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyRow {
    pub id: String,
    pub provider_id: String,
    pub label: String,
    pub secret_ref: String,
    pub active: bool,
    pub last_checked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRow {
    pub id: String,
    pub provider_id: String,
    pub name: String,
    pub is_free: Option<bool>,
    pub available: Option<bool>,
    pub favorite: bool,
    pub latency_ms: Option<u32>,
    pub context_length: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationRow {
    pub id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRow {
    pub id: String,
    pub role: String,
    pub content: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomProvider {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub protocol: String,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn opt_bool(v: Option<i64>) -> Option<bool> {
    v.map(|x| x != 0)
}

impl Database {
    pub fn ensure_provider(&self, id: &str, name: &str, endpoint: &str) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO providers (id, name, endpoint) VALUES (?1,?2,?3)",
                params![id, name, endpoint],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn add_key(&self, provider_id: &str, label: &str, secret_ref: &str) -> Result<String> {
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO api_keys (id, provider_id, label, secret_ref) VALUES (?1,?2,?3,?4)",
                params![id, provider_id, label, secret_ref],
            )
            .map_err(db_err)?;
        Ok(id)
    }

    pub fn list_keys(&self) -> Result<Vec<KeyRow>> {
        let mut st = self
            .conn
            .prepare("SELECT id, provider_id, label, secret_ref, active, last_checked_at FROM api_keys ORDER BY provider_id, label")
            .map_err(db_err)?;
        let rows = st
            .query_map([], |r| {
                Ok(KeyRow {
                    id: r.get(0)?,
                    provider_id: r.get(1)?,
                    label: r.get(2)?,
                    secret_ref: r.get(3)?,
                    active: r.get::<_, i64>(4)? != 0,
                    last_checked_at: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn get_key(&self, id: &str) -> Result<KeyRow> {
        self.list_keys()?
            .into_iter()
            .find(|k| k.id == id)
            .ok_or_else(|| HimikoError::NotFound(format!("clave {id}")))
    }

    /// Primera clave activa del proveedor (para cambiar automáticamente entre claves válidas).
    pub fn active_key_for(&self, provider_id: &str) -> Result<Option<KeyRow>> {
        Ok(self
            .list_keys()?
            .into_iter()
            .find(|k| k.provider_id == provider_id && k.active))
    }

    pub fn set_key_status(&self, id: &str, active: bool) -> Result<()> {
        self.conn
            .execute("UPDATE api_keys SET active = ?2, last_checked_at = CURRENT_TIMESTAMP WHERE id = ?1", params![id, active as i64])
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn delete_key(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM api_keys WHERE id = ?1", params![id])
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn upsert_model(
        &self,
        provider_id: &str,
        name: &str,
        is_free: Option<bool>,
        ctx: Option<u64>,
    ) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO models (id, provider_id, name, is_free, context_length) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(provider_id, name) DO UPDATE SET is_free = excluded.is_free, context_length = excluded.context_length",
                params![format!("{provider_id}/{name}"), provider_id, name, is_free.map(|b| b as i64), ctx.map(|c| c as i64)],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn set_model_availability(
        &self,
        provider_id: &str,
        name: &str,
        available: bool,
        latency_ms: Option<u32>,
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE models SET available = ?3, latency_ms = ?4 WHERE provider_id = ?1 AND name = ?2",
                params![provider_id, name, available as i64, latency_ms],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn toggle_favorite(&self, model_id: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE models SET favorite = 1 - favorite WHERE id = ?1",
                params![model_id],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn list_models(&self, provider_id: Option<&str>) -> Result<Vec<ModelRow>> {
        let mut st = self
            .conn
            .prepare("SELECT id, provider_id, name, is_free, available, favorite, latency_ms, context_length FROM models WHERE (?1 IS NULL OR provider_id = ?1) ORDER BY provider_id, name")
            .map_err(db_err)?;
        let rows = st
            .query_map(params![provider_id], |r| {
                Ok(ModelRow {
                    id: r.get(0)?,
                    provider_id: r.get(1)?,
                    name: r.get(2)?,
                    is_free: opt_bool(r.get(3)?),
                    available: opt_bool(r.get(4)?),
                    favorite: r.get::<_, i64>(5)? != 0,
                    latency_ms: r.get(6)?,
                    context_length: r.get::<_, Option<i64>>(7)?.map(|c| c as u64),
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn create_conversation(
        &self,
        title: &str,
        project_id: Option<&str>,
    ) -> Result<ConversationRow> {
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO conversations (id, project_id, title) VALUES (?1,?2,?3)",
                params![id, project_id, title],
            )
            .map_err(db_err)?;
        self.get_conversation(&id)
    }

    pub fn get_conversation(&self, id: &str) -> Result<ConversationRow> {
        self.conn
            .query_row(
                "SELECT id, project_id, title, created_at FROM conversations WHERE id = ?1",
                params![id],
                |r| {
                    Ok(ConversationRow {
                        id: r.get(0)?,
                        project_id: r.get(1)?,
                        title: r.get(2)?,
                        created_at: r.get(3)?,
                    })
                },
            )
            .map_err(|_| HimikoError::NotFound(format!("conversación {id}")))
    }

    pub fn list_conversations(&self, search: Option<&str>) -> Result<Vec<ConversationRow>> {
        let like = search.map(|s| format!("%{s}%"));
        let mut st = self
            .conn
            .prepare("SELECT id, project_id, title, created_at FROM conversations WHERE (?1 IS NULL OR title LIKE ?1 OR id IN (SELECT conversation_id FROM messages WHERE content LIKE ?1)) ORDER BY created_at DESC, rowid DESC")
            .map_err(db_err)?;
        let rows = st
            .query_map(params![like], |r| {
                Ok(ConversationRow {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    title: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE conversations SET title = ?2 WHERE id = ?1",
                params![id, title],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM conversations WHERE id = ?1", params![id])
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn add_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        provider: Option<&str>,
        model: Option<&str>,
    ) -> Result<String> {
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO messages (id, conversation_id, role, content, provider, model) VALUES (?1,?2,?3,?4,?5,?6)",
                params![id, conversation_id, role, content, provider, model],
            )
            .map_err(db_err)?;
        Ok(id)
    }

    pub fn list_messages(&self, conversation_id: &str) -> Result<Vec<MessageRow>> {
        let mut st = self
            .conn
            .prepare("SELECT id, role, content, provider, model, created_at FROM messages WHERE conversation_id = ?1 ORDER BY rowid")
            .map_err(db_err)?;
        let rows = st
            .query_map(params![conversation_id], |r| {
                Ok(MessageRow {
                    id: r.get(0)?,
                    role: r.get(1)?,
                    content: r.get(2)?,
                    provider: r.get(3)?,
                    model: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn delete_last_assistant_message(&self, conversation_id: &str) -> Result<()> {
        self.conn
            .execute(
                "DELETE FROM messages WHERE rowid = (SELECT MAX(rowid) FROM messages WHERE conversation_id = ?1 AND role = 'assistant')",
                params![conversation_id],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    /// Borra el mensaje indicado y todos los posteriores de la conversación (editar un mensaje).
    pub fn truncate_from_message(&self, conversation_id: &str, message_id: &str) -> Result<()> {
        self.conn
            .execute(
                "DELETE FROM messages WHERE conversation_id = ?1 AND rowid >= (SELECT rowid FROM messages WHERE id = ?2 AND conversation_id = ?1)",
                params![conversation_id, message_id],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn add_custom_provider(&self, p: &CustomProvider) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO custom_providers (id, name, base_url, protocol) VALUES (?1,?2,?3,?4)",
                params![p.id, p.name, p.base_url, p.protocol],
            )
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn list_custom_providers(&self) -> Result<Vec<CustomProvider>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, base_url, protocol FROM custom_providers ORDER BY name")
            .map_err(db_err)?;
        let rows = st
            .query_map([], |r| {
                Ok(CustomProvider {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    base_url: r.get(2)?,
                    protocol: r.get(3)?,
                })
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>().map_err(db_err)
    }

    pub fn delete_custom_provider(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM custom_providers WHERE id = ?1", params![id])
            .map_err(db_err)
            .map(|_| ())
    }

    pub fn get_project(&self, id: &str) -> Result<Project> {
        self.list_projects()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| HimikoError::NotFound(format!("proyecto {id}")))
    }

    pub fn delete_project(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM projects WHERE id = ?1", params![id])
            .map_err(db_err)
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_from_message_deletes_that_message_and_the_following() {
        let db = Database::open_in_memory().unwrap();
        let c = db.create_conversation("t", None).unwrap();
        db.add_message(&c.id, "user", "uno", None, None).unwrap();
        db.add_message(&c.id, "assistant", "respuesta", None, None)
            .unwrap();
        db.add_message(&c.id, "user", "dos", None, None).unwrap();
        let msgs = db.list_messages(&c.id).unwrap();
        db.truncate_from_message(&c.id, &msgs[2].id).unwrap();
        assert_eq!(db.list_messages(&c.id).unwrap().len(), 2);
        db.truncate_from_message(&c.id, &msgs[0].id).unwrap();
        assert!(db.list_messages(&c.id).unwrap().is_empty());
    }

    #[test]
    fn migrates_to_latest() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap() as usize, MIGRATIONS.len());
    }

    #[test]
    fn project_roundtrip_and_stats() {
        let db = Database::open_in_memory().unwrap();
        db.create_project("demo", "d", "rust", "/tmp/demo").unwrap();
        assert_eq!(db.list_projects().unwrap().len(), 1);
        assert_eq!(db.stats().unwrap().projects, 1);
    }

    #[test]
    fn keys_models_and_chat_persistence() {
        let db = Database::open_in_memory().unwrap();
        db.ensure_provider("groq", "Groq", "u").unwrap();
        let k = db.add_key("groq", "principal", "ref1").unwrap();
        assert!(db.active_key_for("groq").unwrap().is_some());
        db.set_key_status(&k, false).unwrap();
        assert!(db.active_key_for("groq").unwrap().is_none());

        db.upsert_model("groq", "m1", Some(true), Some(8000))
            .unwrap();
        db.upsert_model("groq", "m1", Some(false), None).unwrap();
        let m = db.list_models(None).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].is_free, Some(false));
        db.toggle_favorite("groq/m1").unwrap();
        assert!(db.list_models(Some("groq")).unwrap()[0].favorite);

        let c = db.create_conversation("hola", None).unwrap();
        db.add_message(&c.id, "user", "pregunta única", None, None)
            .unwrap();
        db.add_message(&c.id, "assistant", "respuesta", Some("groq"), Some("m1"))
            .unwrap();
        assert_eq!(db.list_messages(&c.id).unwrap().len(), 2);
        assert_eq!(db.list_conversations(Some("única")).unwrap().len(), 1);
        db.delete_last_assistant_message(&c.id).unwrap();
        assert_eq!(db.list_messages(&c.id).unwrap().len(), 1);
        db.delete_conversation(&c.id).unwrap();
        assert!(db.get_conversation(&c.id).is_err());
    }
}
