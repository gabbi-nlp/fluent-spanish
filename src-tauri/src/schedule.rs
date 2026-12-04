use std::path::PathBuf;
use std::process::Command;

use crate::paths;

const LABEL: &str = "com.bibliostechnologies.fluentspanish.portfolio.fetch";

fn plist_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

/// Whether the weekly LaunchAgent is currently installed.
pub fn is_installed() -> bool {
    plist_path().exists()
}

/// Install (or refresh) a LaunchAgent that runs `<this binary> --fetch` every
/// Monday at 9am, downloading the newest sermon in the background.
pub fn install() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy().to_string();
    let log = paths::data_dir().join("fetch.log");
    let log = log.to_string_lossy().to_string();

    let path_env = format!(
        "{}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin",
        dirs::home_dir().unwrap_or_default().to_string_lossy()
    );

    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--fetch</string>
    </array>
    <key>EnvironmentVariables</key>
    <dict>
        <key>PATH</key>
        <string>{path_env}</string>
    </dict>
    <key>StartCalendarInterval</key>
    <dict>
        <key>Weekday</key>
        <integer>1</integer>
        <key>Hour</key>
        <integer>9</integer>
        <key>Minute</key>
        <integer>0</integer>
    </dict>
    <key>RunAtLoad</key>
    <false/>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#
    );

    let path = plist_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, plist).map_err(|e| e.to_string())?;

    // Reload so changes take effect. Ignore unload errors (may not be loaded).
    let _ = Command::new("launchctl").arg("unload").arg(&path).output();
    let load = Command::new("launchctl")
        .arg("load")
        .arg("-w")
        .arg(&path)
        .output()
        .map_err(|e| format!("launchctl failed: {e}"))?;
    if !load.status.success() {
        return Err(format!(
            "Could not load the schedule: {}",
            String::from_utf8_lossy(&load.stderr).trim()
        ));
    }
    Ok("Weekly download scheduled for Mondays at 9:00 AM.".to_string())
}

/// Remove the LaunchAgent.
pub fn uninstall() -> Result<String, String> {
    let path = plist_path();
    if path.exists() {
        let _ = Command::new("launchctl").arg("unload").arg(&path).output();
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok("Weekly schedule removed.".to_string())
}
