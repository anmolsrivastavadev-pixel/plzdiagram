#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .manage(plzdiagram_domains::BUILTINS)
        .run(tauri::generate_context!())
        .expect("could not start plzdiagram");
}
