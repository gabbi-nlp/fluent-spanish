mod db;
mod paths;
mod schedule;
mod transcript;
mod translate;
mod ytdlp;

use std::sync::Mutex;

use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

use db::{Flashcard, NewFlashcard, Sermon, Settings};
use transcript::Phrase;
use translate::Translation;

pub struct AppState {
    pub db: Mutex<Connection>,
}

#[derive(Serialize, Clone)]
pub struct CheckResult {
    pub is_new: bool,
    pub sermon: Option<Sermon>,
    pub message: String,
}

#[derive(Serialize, Clone)]
pub struct SermonStudy {
    pub sermon: Sermon,
    pub phrases: Vec<Phrase>,
    /// Filesystem path to the audio; the frontend converts it with
    /// convertFileSrc() for playback.
    pub audio_path: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct ScheduleStatus {
    pub installed: bool,
}

/// Download a specific video id (audio + Spanish transcript) and index it into
/// the database. Shared by the weekly check, the `--fetch` CLI, and the
/// paste-a-link command.
fn download_and_index(conn: &Connection, id: &str) -> Result<CheckResult, String> {
    if db::sermon_exists(conn, id) {
        let existing = db::get_sermon(conn, id)?;
        if existing.status == "ready" {
            return Ok(CheckResult {
                is_new: false,
                sermon: Some(existing.clone()),
                message: format!("Already have: {}", existing.title),
            });
        }
    }

    // Mark as downloading so the UI can show progress right away.
    let now = Utc::now().to_rfc3339();
    db::upsert_sermon(
        conn,
        &Sermon {
            id: id.to_string(),
            title: "Downloading…".into(),
            upload_date: None,
            duration: None,
            audio_path: None,
            transcript_path: None,
            phrase_count: 0,
            status: "downloading".into(),
            error: None,
            created_at: now.clone(),
        },
    )?;

    match ytdlp::download(id) {
        Ok(res) => {
            let max_words = db::get_settings(conn)?.phrase_max_words as usize;
            let count = transcript::parse_file(
                std::path::Path::new(&res.transcript_path),
                max_words,
            )
            .map(|p| p.len() as i64)
            .unwrap_or(0);
            let sermon = Sermon {
                id: id.to_string(),
                title: res.meta.title.clone(),
                upload_date: res.meta.upload_date.clone(),
                duration: res.meta.duration,
                audio_path: Some(res.audio_path),
                transcript_path: Some(res.transcript_path),
                phrase_count: count,
                status: "ready".into(),
                error: None,
                created_at: now,
            };
            db::upsert_sermon(conn, &sermon)?;
            Ok(CheckResult {
                is_new: true,
                sermon: Some(sermon),
                message: format!("Downloaded: {}", res.meta.title),
            })
        }
        Err(e) => {
            if let Ok(mut sermon) = db::get_sermon(conn, id) {
                sermon.status = "error".into();
                sermon.error = Some(e.clone());
                let _ = db::upsert_sermon(conn, &sermon);
            }
            Err(e)
        }
    }
}

/// Find the newest completed sermon on the channel and index it if it's new.
/// Shared by the GUI command and the `--fetch` CLI.
fn check_and_download(conn: &Connection, channel_url: &str) -> Result<CheckResult, String> {
    let channel_url = channel_url.trim();
    if channel_url.is_empty() {
        return Err("Add a YouTube channel or playlist in Settings first.".into());
    }
    let meta = ytdlp::latest_completed(channel_url)?;
    download_and_index(conn, &meta.id)
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<Settings, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::get_settings(&conn)
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::save_settings(&conn, &settings)
}

#[tauri::command]
fn list_sermons(state: State<AppState>) -> Result<Vec<Sermon>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_sermons(&conn)
}

#[tauri::command]
fn check_for_new_sermon(state: State<AppState>) -> Result<CheckResult, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let channel = db::get_setting(&conn, "channel_url")?;
    let result = check_and_download(&conn, &channel)?;
    db::set_setting(&conn, "last_check", &Utc::now().to_rfc3339())?;
    Ok(result)
}

#[tauri::command]
fn add_sermon_by_url(state: State<AppState>, url: String) -> Result<CheckResult, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let id = ytdlp::resolve_id(&url)?;
    download_and_index(&conn, &id)
}

#[tauri::command]
fn delete_sermon(state: State<AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::delete_sermon(&conn, &id)
}

#[tauri::command]
fn get_sermon_study(state: State<AppState>, id: String) -> Result<SermonStudy, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let max_words = db::get_settings(&conn)?.phrase_max_words as usize;
    if id == "__sample_lesson__" {
        let phrases = transcript::parse_json3_phrases(
            include_str!("../examples/sample-caption.json"), max_words,
        )?;
        return Ok(SermonStudy {
            sermon: Sermon {
                id,
                title: "A walk after the rain (sample)".into(),
                upload_date: None,
                duration: None,
                audio_path: None,
                transcript_path: None,
                phrase_count: phrases.len() as i64,
                status: "ready".into(),
                error: None,
                created_at: String::new(),
            },
            phrases,
            audio_path: None,
        });
    }
    let sermon = db::get_sermon(&conn, &id)?;
    let phrases = match &sermon.transcript_path {
        Some(p) => transcript::parse_file(std::path::Path::new(p), max_words)?,
        None => Vec::new(),
    };
    Ok(SermonStudy {
        audio_path: sermon.audio_path.clone(),
        sermon,
        phrases,
    })
}

#[tauri::command]
fn translate_word(
    state: State<AppState>,
    word: String,
    context: String,
) -> Result<Translation, String> {
    let (key, model) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::get_settings(&conn)?;
        (s.anthropic_api_key, s.translate_model)
    };
    translate::translate_word(&key, &model, &word, &context)
}

#[tauri::command]
fn add_flashcard(state: State<AppState>, card: NewFlashcard) -> Result<Flashcard, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::add_flashcard(&conn, &card)
}

#[tauri::command]
fn list_flashcards(state: State<AppState>) -> Result<Vec<Flashcard>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_flashcards(&conn)
}

#[tauri::command]
fn list_due_flashcards(state: State<AppState>) -> Result<Vec<Flashcard>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::list_due_flashcards(&conn)
}

#[tauri::command]
fn review_flashcard(
    state: State<AppState>,
    id: i64,
    quality: i64,
) -> Result<Flashcard, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::review_flashcard(&conn, id, quality)
}

#[tauri::command]
fn delete_flashcard(state: State<AppState>, id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::delete_flashcard(&conn, id)
}

#[tauri::command]
fn get_schedule_status() -> ScheduleStatus {
    ScheduleStatus {
        installed: schedule::is_installed(),
    }
}

#[tauri::command]
fn install_schedule(state: State<AppState>) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    if db::get_setting(&conn, "channel_url")?.trim().is_empty() {
        return Err("Save a source channel or playlist before scheduling downloads.".into());
    }
    schedule::install()
}

#[tauri::command]
fn uninstall_schedule() -> Result<String, String> {
    schedule::uninstall()
}

/// Headless background download invoked by launchd via `fluent-spanish --fetch`.
pub fn run_fetch_cli() {
    println!("[{}] fluent-spanish --fetch starting", Utc::now().to_rfc3339());
    let conn = match db::open() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("DB error: {e}");
            std::process::exit(1);
        }
    };
    let channel = db::get_setting(&conn, "channel_url")
        .unwrap_or_default();
    match check_and_download(&conn, &channel) {
        Ok(r) => {
            let _ = db::set_setting(&conn, "last_check", &Utc::now().to_rfc3339());
            println!("{}", r.message);
        }
        Err(e) => {
            eprintln!("Fetch failed: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let conn = db::open().expect("failed to open database");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { db: Mutex::new(conn) })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            list_sermons,
            check_for_new_sermon,
            add_sermon_by_url,
            delete_sermon,
            get_sermon_study,
            translate_word,
            add_flashcard,
            list_flashcards,
            list_due_flashcards,
            review_flashcard,
            delete_flashcard,
            get_schedule_status,
            install_schedule,
            uninstall_schedule,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
