use std::path::PathBuf;
use std::process::Command;

/// Bundle identifier — must match `identifier` in tauri.conf.json so that the
/// data directory we compute here lines up with Tauri's `$APPDATA` scope.
pub const APP_IDENTIFIER: &str = "com.bibliostechnologies.fluentspanish.portfolio";

/// Root data directory for the app, e.g.
/// ~/Library/Application Support/com.bibliostechnologies.fluentspanish.portfolio
pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(APP_IDENTIFIER);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn db_path() -> PathBuf {
    data_dir().join("fluent.db")
}

/// Per-sermon directory: <data>/sermons/<video_id>/
pub fn sermon_dir(video_id: &str) -> PathBuf {
    let dir = data_dir().join("sermons").join(video_id);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// A PATH that includes the usual locations for Homebrew, pyenv user installs,
/// and system binaries. GUI apps and launchd jobs inherit a minimal PATH, so we
/// must spell these out for yt-dlp / ffmpeg / deno to be discoverable.
fn augmented_path() -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        parts.push(home.join(".local/bin").to_string_lossy().to_string());
    }
    for p in [
        "/opt/homebrew/bin",
        "/opt/homebrew/sbin",
        "/usr/local/bin",
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
    ] {
        parts.push(p.to_string());
    }
    if let Ok(existing) = std::env::var("PATH") {
        parts.push(existing);
    }
    parts.join(":")
}

/// Candidate yt-dlp invocations, in order of preference. Each entry is
/// (program, leading_args). The first that reports a version wins.
fn ytdlp_candidates() -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        let local = home.join(".local/bin/yt-dlp");
        out.push((local.to_string_lossy().to_string(), vec![]));
    }
    out.push(("yt-dlp".to_string(), vec![]));
    // Fall back to the Python module form if a standalone binary is missing.
    out.push((
        "python3".to_string(),
        vec!["-m".to_string(), "yt_dlp".to_string()],
    ));
    out
}

/// Resolve a working yt-dlp invocation, preferring a recent (>= 2024) build so
/// we don't pick up a stale system binary that YouTube has since broken.
pub fn resolve_ytdlp() -> Result<(String, Vec<String>), String> {
    let mut fallback: Option<(String, Vec<String>)> = None;
    for (prog, args) in ytdlp_candidates() {
        let mut cmd = Command::new(&prog);
        cmd.args(&args).arg("--version").env("PATH", augmented_path());
        if let Ok(output) = cmd.output() {
            if output.status.success() {
                let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let year: i32 = ver.split('.').next().and_then(|y| y.parse().ok()).unwrap_or(0);
                if year >= 2024 {
                    return Ok((prog, args));
                }
                fallback.get_or_insert((prog, args));
            }
        }
    }
    fallback.ok_or_else(|| {
        "yt-dlp not found. Install it with: python3 -m pip install -U yt-dlp".to_string()
    })
}

/// Build a Command for yt-dlp with the augmented PATH already applied.
pub fn ytdlp_command() -> Result<Command, String> {
    let (prog, args) = resolve_ytdlp()?;
    let mut cmd = Command::new(prog);
    cmd.args(args).env("PATH", augmented_path());
    Ok(cmd)
}
