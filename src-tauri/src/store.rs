//! Local chat storage (LOCAL-AI-APP.md Step 9). Chats never leave the computer.
#[cfg(test)]
use rusqlite::OptionalExtension;
use rusqlite::{params, Connection};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS chats (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS messages (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  content TEXT NOT NULL,
  thinking TEXT,
  thinking_ms INTEGER,
  status TEXT NOT NULL CHECK (status IN ('complete','streaming','stopped','failed')),
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS messages_by_chat ON messages(chat_id, created_at);
";

#[derive(Debug, Clone, serde::Serialize)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub role: String,
    pub content: String,
    pub thinking_ms: Option<i64>,
    pub status: String,
    pub created_at: i64,
}

pub struct Store {
    conn: Connection,
}

pub fn title_from(text: &str) -> String {
    let t: String = text.trim().chars().take(40).collect();
    if t.is_empty() { "New chat".into() } else { t }
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn create_chat(&self, id: &str, title: &str, now: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO chats (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![id, title, now],
        )?;
        Ok(())
    }

    pub fn list_chats(&self) -> rusqlite::Result<Vec<Chat>> {
        let mut s = self.conn.prepare("SELECT id, title, updated_at FROM chats ORDER BY updated_at DESC")?;
        let rows = s.query_map([], |r| Ok(Chat { id: r.get(0)?, title: r.get(1)?, updated_at: r.get(2)? }))?;
        rows.collect()
    }

    pub fn add_message(&self, m: &Message, thinking: Option<&str>) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO messages (id, chat_id, role, content, thinking, thinking_ms, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![m.id, m.chat_id, m.role, m.content, thinking, m.thinking_ms, m.status, m.created_at],
        )?;
        self.conn.execute("UPDATE chats SET updated_at = ?2 WHERE id = ?1", params![m.chat_id, m.created_at])?;
        Ok(())
    }

    pub fn finish_message(&self, id: &str, content: &str, status: &str, thinking: Option<&str>, thinking_ms: Option<i64>) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE messages SET content = ?2, status = ?3, thinking = COALESCE(?4, thinking), thinking_ms = COALESCE(?5, thinking_ms) WHERE id = ?1",
            params![id, content, status, thinking, thinking_ms],
        )?;
        Ok(())
    }

    /// On launch, anything still streaming was cut off by a crash or quit.
    pub fn mark_interrupted(&self) -> rusqlite::Result<usize> {
        self.conn.execute("UPDATE messages SET status = 'stopped' WHERE status = 'streaming'", [])
    }

    pub fn messages(&self, chat_id: &str) -> rusqlite::Result<Vec<Message>> {
        let mut s = self.conn.prepare(
            "SELECT id, chat_id, role, content, thinking_ms, status, created_at FROM messages
             WHERE chat_id = ?1 ORDER BY created_at, rowid",
        )?;
        let rows = s.query_map(params![chat_id], |r| {
            Ok(Message {
                id: r.get(0)?,
                chat_id: r.get(1)?,
                role: r.get(2)?,
                content: r.get(3)?,
                thinking_ms: r.get(4)?,
                status: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    /// Full history for the model, oldest first. Thinking is never included.
    pub fn history(&self, chat_id: &str) -> rusqlite::Result<Vec<(String, String)>> {
        Ok(self
            .messages(chat_id)?
            .into_iter()
            .filter(|m| matches!(m.status.as_str(), "complete" | "stopped") && !m.content.is_empty())
            .map(|m| {
                let text = crate::gen::visible(&m.content).to_string();
                (m.role, text)
            })
            .collect())
    }

    #[cfg(test)]
    pub fn thinking(&self, message_id: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row("SELECT thinking FROM messages WHERE id = ?1", params![message_id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .map(|o| o.flatten())
    }

    pub fn delete_chat(&self, id: &str) -> rusqlite::Result<()> {
        self.conn.execute("DELETE FROM chats WHERE id = ?1", params![id])?;
        Ok(())
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, chat: &str, role: &str, text: &str, status: &str, at: i64) -> Message {
        Message { id: id.into(), chat_id: chat.into(), role: role.into(), content: text.into(), thinking_ms: None, status: status.into(), created_at: at }
    }

    #[test]
    fn title_is_first_forty_characters() {
        assert_eq!(title_from("  hello  "), "hello");
        assert_eq!(title_from("").as_str(), "New chat");
        assert_eq!(title_from(&"x".repeat(100)).chars().count(), 40);
    }

    #[test]
    fn history_skips_thinking_and_unfinished_messages() {
        let s = Store::in_memory().unwrap();
        s.create_chat("c1", "t", 1).unwrap();
        s.add_message(&msg("m1", "c1", "user", "hi", "complete", 1), None).unwrap();
        s.add_message(&msg("m2", "c1", "assistant", "", "streaming", 2), Some("secret reasoning")).unwrap();
        s.finish_message("m2", "hello", "complete", Some("secret reasoning"), Some(1200)).unwrap();
        s.add_message(&msg("m3", "c1", "user", "", "stopped", 3), None).unwrap();
        let h = s.history("c1").unwrap();
        assert_eq!(h, vec![("user".into(), "hi".into()), ("assistant".into(), "hello".into())]);
        assert!(!h.iter().any(|(_, c)| c.contains("secret")));
        assert_eq!(s.thinking("m2").unwrap().as_deref(), Some("secret reasoning"));
    }

    #[test]
    fn deleting_a_chat_removes_its_messages() {
        let s = Store::in_memory().unwrap();
        s.create_chat("c1", "t", 1).unwrap();
        s.add_message(&msg("m1", "c1", "user", "hi", "complete", 1), Some("x")).unwrap();
        s.delete_chat("c1").unwrap();
        assert!(s.messages("c1").unwrap().is_empty());
        assert!(s.thinking("m1").unwrap().is_none());
    }

    #[test]
    fn interrupted_messages_are_marked_stopped_on_launch() {
        let s = Store::in_memory().unwrap();
        s.create_chat("c1", "t", 1).unwrap();
        s.add_message(&msg("m1", "c1", "assistant", "partial", "streaming", 1), None).unwrap();
        assert_eq!(s.mark_interrupted().unwrap(), 1);
        assert_eq!(s.messages("c1").unwrap()[0].status, "stopped");
    }
}
