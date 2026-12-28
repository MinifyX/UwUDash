//! Everything kept: one SQLite file in the data directory.
//!
//! One connection behind a lock. There is one person using this, and every query is a lookup by
//! key that takes microseconds, so nothing waits long enough to matter.

use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

pub use rusqlite::Error;
pub type Result<T> = rusqlite::Result<T>;

pub struct Store {
    conn: Mutex<Connection>,
}

const SCHEMA: &[&str] = &[
    // 1: the first version.
    "create table meta (key text primary key, value text not null);
     create table sessions (hash blob primary key, created integer not null, seen integer not null,
                            agent text not null default '');
     create table passkeys (id blob primary key, name text not null, public_key blob not null,
                            counter integer not null, created integer not null, used integer);
     create table integrations (id text primary key, kind text not null, name text not null,
                                url text not null, secret text, insecure_tls integer not null default 0,
                                created integer not null);
     create table media (id text primary key, name text not null, content_type text not null,
                         bytes blob not null, created integer not null);",
    // 2: read-only API tokens, kept as hashes.
    "create table tokens (id text primary key, name text not null, hash blob not null unique,
                          created integer not null, used integer);",
];

#[derive(Debug, Clone)]
pub struct Passkey {
    pub id: Vec<u8>,
    pub name: String,
    pub public_key: Vec<u8>,
    pub counter: u32,
    pub created: i64,
    pub used: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Integration {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub url: String,
    /// Sealed: see [`crate::crypto::Sealer`].
    pub secret: Option<String>,
    pub insecure_tls: bool,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub created: i64,
    pub used: Option<i64>,
}

pub struct Media {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "secure_delete", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        migrate(&mut conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        migrate(&mut conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    // ── meta ──

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        self.conn.lock().query_row("select value from meta where key = ?", [key], |row| row.get(0)).optional()
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.conn.lock().execute(
            "insert into meta (key, value) values (?1, ?2) on conflict (key) do update set value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    // ── sessions ──

    pub fn add_session(&self, hash: &[u8], agent: &str) -> Result<()> {
        let now = now();
        self.conn.lock().execute(
            "insert into sessions (hash, created, seen, agent) values (?1, ?2, ?2, ?3)",
            params![hash, now, agent],
        )?;
        Ok(())
    }

    /// Whether the session is there and not older than `max_age` seconds. Notes it was seen, at
    /// most once an hour.
    pub fn touch_session(&self, hash: &[u8], max_age: i64) -> Result<bool> {
        let conn = self.conn.lock();
        let now = now();
        let found: Option<(i64, i64)> = conn
            .query_row("select created, seen from sessions where hash = ?", [hash], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        match found {
            Some((created, _)) if now - created > max_age => {
                conn.execute("delete from sessions where hash = ?", [hash])?;
                Ok(false)
            }
            Some((_, seen)) => {
                if now - seen > 3600 {
                    conn.execute("update sessions set seen = ?1 where hash = ?2", params![now, hash])?;
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn delete_session(&self, hash: &[u8]) -> Result<()> {
        self.conn.lock().execute("delete from sessions where hash = ?", [hash])?;
        Ok(())
    }

    /// Ends every session but `keep`.
    pub fn delete_other_sessions(&self, keep: &[u8]) -> Result<()> {
        self.conn.lock().execute("delete from sessions where hash != ?", [keep])?;
        Ok(())
    }

    // ── passkeys ──

    pub fn passkeys(&self) -> Result<Vec<Passkey>> {
        let conn = self.conn.lock();
        let mut query =
            conn.prepare("select id, name, public_key, counter, created, used from passkeys order by created")?;
        query
            .query_map([], |row| {
                Ok(Passkey {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    public_key: row.get(2)?,
                    counter: row.get(3)?,
                    created: row.get(4)?,
                    used: row.get(5)?,
                })
            })?
            .collect()
    }

    pub fn add_passkey(&self, id: &[u8], name: &str, public_key: &[u8], counter: u32) -> Result<()> {
        self.conn.lock().execute(
            "insert into passkeys (id, name, public_key, counter, created) values (?1, ?2, ?3, ?4, ?5)",
            params![id, name, public_key, counter, now()],
        )?;
        Ok(())
    }

    pub fn used_passkey(&self, id: &[u8], counter: u32) -> Result<()> {
        self.conn
            .lock()
            .execute("update passkeys set counter = ?1, used = ?2 where id = ?3", params![counter, now(), id])?;
        Ok(())
    }

    pub fn delete_passkey(&self, id: &[u8]) -> Result<bool> {
        Ok(self.conn.lock().execute("delete from passkeys where id = ?", [id])? > 0)
    }

    // ── tokens ──

    pub fn tokens(&self) -> Result<Vec<Token>> {
        let conn = self.conn.lock();
        let mut query = conn.prepare("select id, name, created, used from tokens order by created, id")?;
        query
            .query_map([], |row| {
                Ok(Token { id: row.get(0)?, name: row.get(1)?, created: row.get(2)?, used: row.get(3)? })
            })?
            .collect()
    }

    pub fn add_token(&self, id: &str, name: &str, hash: &[u8]) -> Result<()> {
        self.conn.lock().execute(
            "insert into tokens (id, name, hash, created) values (?1, ?2, ?3, ?4)",
            params![id, name, hash, now()],
        )?;
        Ok(())
    }

    /// Whether a token with this hash is there. Notes it was used, at most once a minute.
    pub fn touch_token(&self, hash: &[u8]) -> Result<bool> {
        let conn = self.conn.lock();
        let found: Option<(String, Option<i64>)> = conn
            .query_row("select id, used from tokens where hash = ?", [hash], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        let Some((id, used)) = found else { return Ok(false) };
        let now = now();
        if used.is_none_or(|used| now - used > 60) {
            conn.execute("update tokens set used = ?1 where id = ?2", params![now, id])?;
        }
        Ok(true)
    }

    pub fn delete_token(&self, id: &str) -> Result<bool> {
        Ok(self.conn.lock().execute("delete from tokens where id = ?", [id])? > 0)
    }

    // ── integrations ──

    pub fn integrations(&self) -> Result<Vec<Integration>> {
        let conn = self.conn.lock();
        let mut query =
            conn.prepare("select id, kind, name, url, secret, insecure_tls from integrations order by name, created")?;
        query.query_map([], integration)?.collect()
    }

    pub fn integration(&self, id: &str) -> Result<Option<Integration>> {
        self.conn
            .lock()
            .query_row(
                "select id, kind, name, url, secret, insecure_tls from integrations where id = ?",
                [id],
                integration,
            )
            .optional()
    }

    pub fn put_integration(&self, it: &Integration) -> Result<()> {
        self.conn.lock().execute(
            "insert into integrations (id, kind, name, url, secret, insecure_tls, created)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             on conflict (id) do update set kind = excluded.kind, name = excluded.name, url = excluded.url,
               secret = excluded.secret, insecure_tls = excluded.insecure_tls",
            params![it.id, it.kind, it.name, it.url, it.secret, it.insecure_tls, now()],
        )?;
        Ok(())
    }

    pub fn delete_integration(&self, id: &str) -> Result<bool> {
        Ok(self.conn.lock().execute("delete from integrations where id = ?", [id])? > 0)
    }

    // ── media ──

    pub fn media(&self, id: &str) -> Result<Option<Media>> {
        self.conn
            .lock()
            .query_row("select content_type, bytes from media where id = ?", [id], |row| {
                Ok(Media { content_type: row.get(0)?, bytes: row.get(1)? })
            })
            .optional()
    }

    pub fn put_media(&self, id: &str, name: &str, content_type: &str, bytes: &[u8]) -> Result<()> {
        self.conn.lock().execute(
            "insert into media (id, name, content_type, bytes, created) values (?1, ?2, ?3, ?4, ?5)
             on conflict (id) do update set name = excluded.name, content_type = excluded.content_type,
               bytes = excluded.bytes",
            params![id, name, content_type, bytes, now()],
        )?;
        Ok(())
    }

    pub fn delete_media(&self, id: &str) -> Result<bool> {
        Ok(self.conn.lock().execute("delete from media where id = ?", [id])? > 0)
    }

    pub fn media_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock();
        let mut query = conn.prepare("select id from media")?;
        query.query_map([], |row| row.get(0))?.collect()
    }
}

fn integration(row: &rusqlite::Row<'_>) -> Result<Integration> {
    Ok(Integration {
        id: row.get(0)?,
        kind: row.get(1)?,
        name: row.get(2)?,
        url: row.get(3)?,
        secret: row.get(4)?,
        insecure_tls: row.get(5)?,
    })
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (index, step) in SCHEMA.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(step)?;
        tx.pragma_update(None, "user_version", index as i64 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_end_when_they_are_too_old() {
        let store = Store::memory().unwrap();
        store.add_session(b"a", "test").unwrap();
        assert!(store.touch_session(b"a", 60).unwrap());
        assert!(!store.touch_session(b"a", -1).unwrap());
        assert!(!store.touch_session(b"a", 60).unwrap());
    }

    #[test]
    fn tokens_are_found_by_hash_until_deleted() {
        let store = Store::memory().unwrap();
        store.add_token("t1", "Mello", b"hash").unwrap();
        assert!(store.touch_token(b"hash").unwrap());
        assert!(!store.touch_token(b"other").unwrap());
        assert!(store.tokens().unwrap()[0].used.is_some());
        assert!(store.delete_token("t1").unwrap());
        assert!(!store.touch_token(b"hash").unwrap());
        assert!(!store.delete_token("t1").unwrap());
    }

    #[test]
    fn meta_values_are_replaced() {
        let store = Store::memory().unwrap();
        assert_eq!(store.get("k").unwrap(), None);
        store.set("k", "1").unwrap();
        store.set("k", "2").unwrap();
        assert_eq!(store.get("k").unwrap().as_deref(), Some("2"));
    }
}
