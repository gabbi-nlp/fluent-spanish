use serde::Serialize;
use std::path::PathBuf;

use crate::paths;

#[derive(Serialize, Clone, Debug)]
pub struct VideoMeta {
    pub id: String,
    pub title: String,
    pub upload_date: Option<String>,
    pub duration: Option<i64>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DownloadResult {
    pub meta: VideoMeta,
    pub audio_path: String,
    pub transcript_path: String,
}

fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

fn looks_like_id(s: &str) -> bool {
    s.len() == 11
        && !s.contains('/')
        && !s.contains('.')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Pull an 11-char video id out of the common YouTube URL shapes.
fn extract_id_from_url(url: &str) -> Option<String> {
    let take11 = |s: &str| -> Option<String> {
        let id: String = s
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.len() == 11 {
            Some(id)
        } else {
            None
        }
    };
    if let Some(pos) = url.find("v=") {
        if let Some(id) = take11(&url[pos + 2..]) {
            return Some(id);
        }
    }
    for marker in ["youtu.be/", "/live/", "/embed/", "/shorts/", "/v/"] {
        if let Some(pos) = url.find(marker) {
            if let Some(id) = take11(&url[pos + marker.len()..]) {
                return Some(id);
            }
        }
    }
    None
}

/// Turn a pasted URL (or a bare id) into a canonical video id, asking yt-dlp to
/// resolve anything we can't parse ourselves.
pub fn resolve_id(input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("Please paste a YouTube link.".to_string());
    }
    if looks_like_id(s) {
        return Ok(s.to_string());
    }
    if let Some(id) = extract_id_from_url(s) {
        return Ok(id);
    }
    // Last resort: let yt-dlp figure it out.
    let out = paths::ytdlp_command()?
        .args([
            "--no-playlist",
            "--skip-download",
            "--no-warnings",
            "--print",
            "%(id)s",
            "--",
            s,
        ])
        .output()
        .map_err(|e| format!("failed to launch yt-dlp: {e}"))?;
    let id = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if !looks_like_id(&id) {
        return Err("That doesn't look like a YouTube video link.".to_string());
    }
    Ok(id)
}

/// The most recent IDs on a channel/playlist (newest first), without resolving
/// each video — fast, but `live_status` is not available here.
fn recent_ids(channel_url: &str, limit: usize) -> Result<Vec<String>, String> {
    let out = paths::ytdlp_command()?
        .args([
            "--flat-playlist",
            "--ignore-errors",
            "--no-warnings",
            "--playlist-end",
            &limit.to_string(),
            "--print",
            "%(id)s",
            "--",
            channel_url,
        ])
        .output()
        .map_err(|e| format!("failed to launch yt-dlp: {e}"))?;
    let ids: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| looks_like_id(s))
        .collect();
    if ids.is_empty() {
        return Err(format!(
            "No videos found for {channel_url}. {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(ids)
}

/// Resolve a single video's metadata. Returns Ok(None) when the video is an
/// upcoming or currently-live event (which we skip) and Err on real failures.
fn resolve_meta(id: &str) -> Result<Option<VideoMeta>, String> {
    let out = paths::ytdlp_command()?
        .args([
            "--skip-download",
            "--no-warnings",
            "--no-playlist",
            "--print",
            "%(title)s\t%(upload_date)s\t%(duration)s\t%(live_status)s",
            &watch_url(id),
        ])
        .output()
        .map_err(|e| format!("failed to launch yt-dlp: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("will begin") || err.contains("is_upcoming") || err.contains("live event") {
            return Ok(None); // scheduled premiere / upcoming live
        }
        return Err(err.trim().to_string());
    }

    let line = String::from_utf8_lossy(&out.stdout);
    let line = line.lines().next().unwrap_or("").trim();
    let fields: Vec<&str> = line.split('\t').collect();
    if fields.is_empty() || fields[0].is_empty() {
        return Ok(None);
    }
    let live_status = fields.get(3).copied().unwrap_or("");
    if live_status == "is_live" || live_status == "is_upcoming" {
        return Ok(None);
    }
    let upload_date = fields
        .get(1)
        .filter(|s| !s.is_empty() && **s != "NA")
        .map(|s| s.to_string());
    let duration = fields
        .get(2)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|d| d as i64);

    Ok(Some(VideoMeta {
        id: id.to_string(),
        title: fields[0].to_string(),
        upload_date,
        duration,
    }))
}

/// Find the newest *completed* sermon on the channel, skipping anything that is
/// upcoming or currently live.
pub fn latest_completed(channel_url: &str) -> Result<VideoMeta, String> {
    let ids = recent_ids(channel_url, 8)?;
    let mut last_err: Option<String> = None;
    for id in ids {
        match resolve_meta(&id) {
            Ok(Some(meta)) => return Ok(meta),
            Ok(None) => continue,
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| "No completed sermon found on the channel.".to_string()))
}

/// Download audio (mp3) and the Spanish transcript (json3) for a video.
pub fn download(id: &str) -> Result<DownloadResult, String> {
    let meta = resolve_meta(id)?
        .ok_or_else(|| "That video is upcoming or live and can't be downloaded yet.".to_string())?;
    let dir = paths::sermon_dir(id);
    let url = watch_url(id);

    // 1) Audio → audio.mp3
    let audio_out = dir.join("audio.%(ext)s");
    let audio_run = paths::ytdlp_command()?
        .args([
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "--no-playlist",
            "--no-warnings",
            "--no-part",
            "-o",
        ])
        .arg(&audio_out)
        .arg(&url)
        .output()
        .map_err(|e| format!("failed to launch yt-dlp (audio): {e}"))?;
    if !audio_run.status.success() {
        return Err(format!(
            "Audio download failed: {}",
            tail(&String::from_utf8_lossy(&audio_run.stderr))
        ));
    }
    let audio_path = dir.join("audio.mp3");
    if !audio_path.exists() {
        return Err("Audio download finished but audio.mp3 is missing.".to_string());
    }

    // 2) Spanish captions → <id>.es*.json3 (manual preferred, else auto)
    let sub_out = dir.join("%(id)s.%(ext)s");
    let sub_run = paths::ytdlp_command()?
        .args([
            "--skip-download",
            "--no-playlist",
            "--no-warnings",
            "--write-subs",
            "--write-auto-subs",
            "--sub-langs",
            "es.*,es,es-orig",
            "--sub-format",
            "json3",
            "-o",
        ])
        .arg(&sub_out)
        .arg(&url)
        .output()
        .map_err(|e| format!("failed to launch yt-dlp (subs): {e}"))?;
    if !sub_run.status.success() {
        return Err(format!(
            "Transcript download failed: {}",
            tail(&String::from_utf8_lossy(&sub_run.stderr))
        ));
    }

    let transcript_path = find_transcript(&dir)
        .ok_or_else(|| "No Spanish transcript was produced for this sermon.".to_string())?;

    Ok(DownloadResult {
        meta,
        audio_path: audio_path.to_string_lossy().to_string(),
        transcript_path: transcript_path.to_string_lossy().to_string(),
    })
}

/// Pick the best Spanish transcript file in a sermon dir, preferring a
/// manual/base `es` track over auto-translated variants.
fn find_transcript(dir: &std::path::Path) -> Option<PathBuf> {
    let pattern = dir.join("*.json3");
    let mut candidates: Vec<PathBuf> = glob::glob(&pattern.to_string_lossy())
        .ok()?
        .filter_map(|r| r.ok())
        .collect();
    if candidates.is_empty() {
        // Fall back to any vtt the user may have fetched.
        let vtt = dir.join("*.vtt");
        candidates = glob::glob(&vtt.to_string_lossy())
            .ok()?
            .filter_map(|r| r.ok())
            .collect();
    }
    candidates.sort_by_key(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Lower score = preferred.
        if name.contains(".es.") {
            0
        } else if name.contains(".es-orig.") {
            1
        } else {
            2
        }
    });
    candidates.into_iter().next()
}

fn tail(s: &str) -> String {
    let lines: Vec<&str> = s.lines().collect();
    let start = lines.len().saturating_sub(4);
    lines[start..].join(" ")
}
