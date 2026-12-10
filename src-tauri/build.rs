fn main() {
    println!("cargo:rerun-if-changed=../frontend-dist");
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "start_oauth_login",
            "refresh_token",
            "update_quick_entry_shortcut",
            "zoom",
            "quick_entry_close",
            "quick_entry_resize",
            "quick_entry_show_main_window",
        ]),
    ))
    .expect("failed to run tauri-build");
}
