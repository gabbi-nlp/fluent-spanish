use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::paths;

/// Open the database and ensure the schema exists.
pub fn open() -> Result<Connection, String> {
    let conn = Connection::open(paths::db_path()).map_err(|e| e.to_string())?;
    // WAL + a busy timeout let the GUI and the background `--fetch` process
    // share the database without tripping over each other's locks.
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())?;
    conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
    seed_settings(&conn)?;
    Ok(conn)
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sermons (
    id           TEXT PRIMARY KEY,        -- youtube video id
    title        TEXT NOT NULL,
    upload_date  TEXT,                    -- YYYYMMDD
    duration     INTEGER,                 -- seconds
    audio_path   TEXT,
    transcript_path TEXT,
    phrase_count INTEGER DEFAULT 0,
    status       TEXT NOT NULL DEFAULT 'pending', -- pending|downloading|ready|error
    error        TEXT,
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS flashcards (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    spanish      TEXT NOT NULL,
    spanish_key  TEXT NOT NULL,           -- lowercased, for de-dup
    english      TEXT NOT NULL,
    lemma        TEXT,
    note         TEXT,
    context      TEXT,
    sermon_id    TEXT,
    sermon_title TEXT,
    created_at   TEXT NOT NULL,
    -- spaced repetition (SM-2 lite)
    ease         REAL NOT NULL DEFAULT 2.5,
    interval_days INTEGER NOT NULL DEFAULT 0,
    due_date     TEXT NOT NULL,           -- ISO date
    reps         INTEGER NOT NULL DEFAULT 0,
    last_reviewed TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_flashcards_key ON flashcards(spanish_key);
"#;

const DEFAULT_CHANNEL: &str = "";

fn seed_settings(conn: &Connection) -> Result<(), String> {
    let defaults = [
        ("anthropic_api_key", ""),
        ("default_wpm", "130"),
        ("channel_url", DEFAULT_CHANNEL),
        ("translate_model", "claude-haiku-4-5"),
        ("phrase_max_words", "10"),
        ("last_check", ""),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES (?1, ?2)",
            params![k, v],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub anthropic_api_key: String,
    pub default_wpm: i64,
    pub channel_url: String,
    pub translate_model: String,
    pub phrase_max_words: i64,
    pub last_check: String,
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<String, String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get::<_, String>(0),
    )
    .map_err(|e| e.to_string())
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_settings(conn: &Connection) -> Result<Settings, String> {
    Ok(Settings {
        anthropic_api_key: get_setting(conn, "anthropic_api_key").unwrap_or_default(),
        default_wpm: get_setting(conn, "default_wpm")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(130),
        channel_url: get_setting(conn, "channel_url")
            .unwrap_or_else(|_| DEFAULT_CHANNEL.to_string()),
        translate_model: get_setting(conn, "translate_model")
            .unwrap_or_else(|_| "claude-haiku-4-5".to_string()),
        phrase_max_words: get_setting(conn, "phrase_max_words")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10),
        last_check: get_setting(conn, "last_check").unwrap_or_default(),
    })
}

pub fn save_settings(conn: &Connection, s: &Settings) -> Result<(), String> {
    set_setting(conn, "anthropic_api_key", &s.anthropic_api_key)?;
    set_setting(conn, "default_wpm", &s.default_wpm.to_string())?;
    set_setting(conn, "channel_url", &s.channel_url)?;
    set_setting(conn, "translate_model", &s.translate_model)?;
    set_setting(conn, "phrase_max_words", &s.phrase_max_words.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Sermons
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sermon {
    pub id: String,
    pub title: String,
    pub upload_date: Option<String>,
    pub duration: Option<i64>,
    pub audio_path: Option<String>,
    pub transcript_path: Option<String>,
    pub phrase_count: i64,
    pub status: String,
    pub error: Option<String>,
    pub created_at: String,
}

pub fn sermon_exists(conn: &Connection, id: &str) -> bool {
    conn.query_row("SELECT 1 FROM sermons WHERE id = ?1", params![id], |_| Ok(()))
        .is_ok()
}

pub fn upsert_sermon(conn: &Connection, s: &Sermon) -> Result<(), String> {
    conn.execute(
        "INSERT INTO sermons(id, title, upload_date, duration, audio_path, transcript_path, phrase_count, status, error, created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(id) DO UPDATE SET
            title=excluded.title,
            upload_date=excluded.upload_date,
            duration=excluded.duration,
            audio_path=excluded.audio_path,
            transcript_path=excluded.transcript_path,
            phrase_count=excluded.phrase_count,
            status=excluded.status,
            error=excluded.error",
        params![
            s.id, s.title, s.upload_date, s.duration, s.audio_path,
            s.transcript_path, s.phrase_count, s.status, s.error, s.created_at
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn row_to_sermon(r: &rusqlite::Row) -> rusqlite::Result<Sermon> {
    Ok(Sermon {
        id: r.get(0)?,
        title: r.get(1)?,
        upload_date: r.get(2)?,
        duration: r.get(3)?,
        audio_path: r.get(4)?,
        transcript_path: r.get(5)?,
        phrase_count: r.get(6)?,
        status: r.get(7)?,
        error: r.get(8)?,
        created_at: r.get(9)?,
    })
}

pub fn list_sermons(conn: &Connection) -> Result<Vec<Sermon>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id,title,upload_date,duration,audio_path,transcript_path,phrase_count,status,error,created_at
             FROM sermons ORDER BY COALESCE(upload_date,'') DESC, created_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_sermon)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn get_sermon(conn: &Connection, id: &str) -> Result<Sermon, String> {
    conn.query_row(
        "SELECT id,title,upload_date,duration,audio_path,transcript_path,phrase_count,status,error,created_at
         FROM sermons WHERE id = ?1",
        params![id],
        row_to_sermon,
    )
    .map_err(|e| e.to_string())
}

pub fn delete_sermon(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM sermons WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(paths::sermon_dir(id));
    Ok(())
}

// ---------------------------------------------------------------------------
// Flashcards
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Flashcard {
    pub id: i64,
    pub spanish: String,
    pub english: String,
    pub lemma: Option<String>,
    pub note: Option<String>,
    pub context: Option<String>,
    pub sermon_id: Option<String>,
    pub sermon_title: Option<String>,
    pub created_at: String,
    pub ease: f64,
    pub interval_days: i64,
    pub due_date: String,
    pub reps: i64,
    pub last_reviewed: Option<String>,
}

#[derive(Deserialize)]
pub struct NewFlashcard {
    pub spanish: String,
    pub english: String,
    pub lemma: Option<String>,
    pub note: Option<String>,
    pub context: Option<String>,
    pub sermon_id: Option<String>,
    pub sermon_title: Option<String>,
}

pub fn add_flashcard(conn: &Connection, c: &NewFlashcard) -> Result<Flashcard, String> {
    let now = Utc::now();
    let today = now.format("%Y-%m-%d").to_string();
    let key = c.spanish.trim().to_lowercase();
    // De-dup on the lowercased Spanish surface form; refresh translation/context.
    conn.execute(
        "INSERT INTO flashcards(spanish, spanish_key, english, lemma, note, context, sermon_id, sermon_title, created_at, due_date)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(spanish_key) DO UPDATE SET
            english=excluded.english,
            lemma=excluded.lemma,
            note=excluded.note,
            context=excluded.context,
            sermon_id=excluded.sermon_id,
            sermon_title=excluded.sermon_title",
        params![
            c.spanish.trim(), key, c.english, c.lemma, c.note, c.context,
            c.sermon_id, c.sermon_title, now.to_rfc3339(), today
        ],
    )
    .map_err(|e| e.to_string())?;
    get_flashcard_by_key(conn, &key)
}

fn row_to_card(r: &rusqlite::Row) -> rusqlite::Result<Flashcard> {
    Ok(Flashcard {
        id: r.get(0)?,
        spanish: r.get(1)?,
        english: r.get(2)?,
        lemma: r.get(3)?,
        note: r.get(4)?,
        context: r.get(5)?,
        sermon_id: r.get(6)?,
        sermon_title: r.get(7)?,
        created_at: r.get(8)?,
        ease: r.get(9)?,
        interval_days: r.get(10)?,
        due_date: r.get(11)?,
        reps: r.get(12)?,
        last_reviewed: r.get(13)?,
    })
}

const CARD_COLS: &str = "id,spanish,english,lemma,note,context,sermon_id,sermon_title,created_at,ease,interval_days,due_date,reps,last_reviewed";

fn get_flashcard_by_key(conn: &Connection, key: &str) -> Result<Flashcard, String> {
    conn.query_row(
        &format!("SELECT {CARD_COLS} FROM flashcards WHERE spanish_key = ?1"),
        params![key],
        row_to_card,
    )
    .map_err(|e| e.to_string())
}

pub fn list_flashcards(conn: &Connection) -> Result<Vec<Flashcard>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {CARD_COLS} FROM flashcards ORDER BY created_at DESC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], row_to_card).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn list_due_flashcards(conn: &Connection) -> Result<Vec<Flashcard>, String> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {CARD_COLS} FROM flashcards WHERE due_date <= ?1 ORDER BY due_date ASC, created_at ASC"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![today], row_to_card)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn delete_flashcard(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM flashcards WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Apply an SM-2 lite update. `quality` is 0 (missed), 1 (hard), or 2 (good).
pub fn review_flashcard(conn: &Connection, id: i64, quality: i64) -> Result<Flashcard, String> {
    let card = conn
        .query_row(
            &format!("SELECT {CARD_COLS} FROM flashcards WHERE id = ?1"),
            params![id],
            row_to_card,
        )
        .map_err(|e| e.to_string())?;

    let mut ease = card.ease;
    let mut interval: i64;
    let mut reps = card.reps;

    if quality == 0 {
        reps = 0;
        interval = 0; // due again today
        ease = (ease - 0.2).max(1.3);
    } else {
        reps += 1;
        interval = match reps {
            1 => 1,
            2 => 6,
            _ => ((card.interval_days.max(1) as f64) * ease).round() as i64,
        };
        if quality == 1 {
            ease = (ease - 0.15).max(1.3);
            interval = (interval as f64 * 0.7).round().max(1.0) as i64;
        } else {
            ease += 0.1;
        }
    }

    let now = Utc::now();
    let due = (now + chrono::Duration::days(interval)).format("%Y-%m-%d").to_string();
    conn.execute(
        "UPDATE flashcards SET ease=?1, interval_days=?2, due_date=?3, reps=?4, last_reviewed=?5 WHERE id=?6",
        params![ease, interval, due, reps, now.to_rfc3339(), id],
    )
    .map_err(|e| e.to_string())?;

    conn.query_row(
        &format!("SELECT {CARD_COLS} FROM flashcards WHERE id = ?1"),
        params![id],
        row_to_card,
    )
    .map_err(|e| e.to_string())
}
