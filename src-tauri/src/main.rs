// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // launchd (and the user) can invoke a headless weekly download with
    // `fluent-spanish --fetch`, which never starts the GUI.
    if std::env::args().any(|a| a == "--fetch") {
        fluent_spanish_lib::run_fetch_cli();
        return;
    }
    fluent_spanish_lib::run()
}
