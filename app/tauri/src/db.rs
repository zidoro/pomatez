//! Local SQLite database. Schema changes are numbered migrations tracked with
//! SQLite's `user_version`, so each runs exactly once per database file.

use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;

use crate::timer::engine::SessionRecord;

/// Each entry moves the schema up by one version. Never edit a shipped entry;
/// add a new one instead.
const MIGRATIONS: &[&str] = &[
    // 1: one row per focus or break phase that was started.
    "CREATE TABLE sessions (
        id            INTEGER PRIMARY KEY AUTOINCREMENT,
        phase         TEXT    NOT NULL,
        round         INTEGER NOT NULL,
        started_at_ms INTEGER NOT NULL,
        ended_at_ms   INTEGER NOT NULL,
        planned_secs  INTEGER NOT NULL,
        actual_secs   INTEGER NOT NULL,
        outcome       TEXT    NOT NULL
    );
    CREATE INDEX sessions_started_at ON sessions (started_at_ms);",
];

pub struct Db {
    conn: Connection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSession {
    pub id: i64,
    pub phase: String,
    pub round: i64,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub planned_secs: i64,
    pub actual_secs: i64,
    pub outcome: String,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    pub fn schema_version(&self) -> rusqlite::Result<i64> {
        self.conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
    }

    fn migrate(&mut self) -> rusqlite::Result<()> {
        let current = self.schema_version()? as usize;
        for (index, sql) in MIGRATIONS.iter().enumerate().skip(current) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (index + 1) as i64)?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn insert_session(&self, record: &SessionRecord) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO sessions
               (phase, round, started_at_ms, ended_at_ms, planned_secs, actual_secs, outcome)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                record.phase.as_str(),
                record.round,
                record.started_at_ms,
                record.ended_at_ms,
                record.planned_secs,
                record.actual_secs,
                record.outcome.as_str(),
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Sessions that started at or after `since_ms`, oldest first.
    pub fn sessions_since(&self, since_ms: i64) -> rusqlite::Result<Vec<StoredSession>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, phase, round, started_at_ms, ended_at_ms, planned_secs, actual_secs, outcome
               FROM sessions WHERE started_at_ms >= ?1 ORDER BY started_at_ms, id",
        )?;
        let rows = stmt.query_map(params![since_ms], |row| {
            Ok(StoredSession {
                id: row.get(0)?,
                phase: row.get(1)?,
                round: row.get(2)?,
                started_at_ms: row.get(3)?,
                ended_at_ms: row.get(4)?,
                planned_secs: row.get(5)?,
                actual_secs: row.get(6)?,
                outcome: row.get(7)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::engine::{Outcome, Phase};

    fn record(started: i64, outcome: Outcome) -> SessionRecord {
        SessionRecord {
            phase: Phase::StayFocus,
            round: 2,
            started_at_ms: started,
            ended_at_ms: started + 1_500_000,
            planned_secs: 1500,
            actual_secs: 1500,
            outcome,
        }
    }

    #[test]
    fn migrates_a_new_database_to_the_latest_version() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn migrating_twice_is_a_no_op() {
        let dir = std::env::temp_dir().join(format!("pl-db-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.db");
        let _ = std::fs::remove_file(&path);
        {
            let db = Db::open(&path).unwrap();
            db.insert_session(&record(1, Outcome::Completed)).unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.sessions_since(0).unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn stores_and_filters_sessions() {
        let db = Db::open_in_memory().unwrap();
        db.insert_session(&record(1_000, Outcome::Completed)).unwrap();
        db.insert_session(&record(5_000, Outcome::Skipped)).unwrap();
        let rows = db.sessions_since(2_000).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].phase, "STAY_FOCUS");
        assert_eq!(rows[0].outcome, "skipped");
        assert_eq!(rows[0].round, 2);
    }
}
