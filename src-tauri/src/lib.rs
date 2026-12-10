mod deep_link;
mod oauth;
mod server;
mod tray;
mod windows;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};

use serde_json::Value;
use tauri::{AppHandle, Manager, State, Url, WebviewWindow};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;

use deep_link::DeepLinkQueue;
use windows::ZoomAction;

const QUICK_ENTRY_ARG: &str = "--quick-entry";
const DEFAULT_QUICK_ENTRY_SHORTCUT: &str = "CmdOrCtrl+Shift+A";

pub struct AppState {
    server_url: Url,
    oauth: Mutex<Option<oauth::PendingLogin>>,
    deep_links: Mutex<DeepLinkQueue>,
    shortcut: Mutex<Option<String>>,
    zoom_level: Mutex<f64>,
    quick_entry_show_pending: AtomicBool,
    quick_entry_focus_generation: AtomicU64,
}

#[tauri::command]
fn start_oauth_login(
    app: AppHandle,
    state: State<AppState>,
    api_url: String,
) -> Result<(), String> {
    let (login, url) = oauth::start_login(&api_url)?;
    *state.oauth.lock().unwrap() = Some(login);
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn refresh_token(api_url: String, refresh_token: String) -> Result<Value, String> {
    oauth::refresh_access_token(&api_url, &refresh_token).await
}

#[tauri::command]
fn update_quick_entry_shortcut(app: AppHandle, shortcut: String) {
    tray::register_quick_entry_shortcut(&app, &shortcut);
    tray::refresh_menu(&app);
}

#[tauri::command]
fn zoom(app: AppHandle, window: WebviewWindow, action: ZoomAction) -> Result<(), String> {
    windows::zoom(&app, &window, action)
}

#[tauri::command]
fn quick_entry_close(app: AppHandle) {
    windows::hide_quick_entry(&app);
}

#[tauri::command]
fn quick_entry_resize(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    windows::resize_quick_entry(&app, width, height).map_err(|err| err.to_string())
}

#[tauri::command]
fn quick_entry_show_main_window(app: AppHandle) {
    windows::show_main_window(&app);
}

fn on_second_instance(app: &AppHandle, args: Vec<String>, _cwd: String) {
    if args.iter().any(|arg| arg == QUICK_ENTRY_ARG) {
        windows::toggle_quick_entry(app);
    } else {
        windows::show_main_window(app);
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let port = server::start().map_err(|err| err.to_string())?;
    let server_url = Url::parse(&format!("http://127.0.0.1:{port}/"))?;
    let handle = app.handle().clone();

    app.manage(AppState {
        server_url,
        oauth: Mutex::default(),
        deep_links: Mutex::default(),
        shortcut: Mutex::default(),
        zoom_level: Mutex::new(windows::load_zoom_level(&handle)),
        quick_entry_show_pending: AtomicBool::default(),
        quick_entry_focus_generation: AtomicU64::default(),
    });

    #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
    if let Err(err) = app.deep_link().register_all() {
        eprintln!("Failed to register the vikunja-desktop:// scheme: {err}");
    }
    let deep_link_handle = handle.clone();
    app.deep_link()
        .on_open_url(move |event| deep_link::queue(&deep_link_handle, event.urls()));
    if let Some(urls) = app.deep_link().get_current()? {
        deep_link::queue(&handle, urls);
    }

    windows::create_main_window(&handle)?;
    tray::register_quick_entry_shortcut(&handle, DEFAULT_QUICK_ENTRY_SHORTCUT);
    tray::create(&handle)?;

    if std::env::args().any(|arg| arg == QUICK_ENTRY_ARG) {
        windows::show_quick_entry(&handle)?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(on_second_instance))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            start_oauth_login,
            refresh_token,
            update_quick_entry_shortcut,
            zoom,
            quick_entry_close,
            quick_entry_resize,
            quick_entry_show_main_window,
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("error while building the Vikunja desktop app")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                windows::show_main_window(_app);
            }
        });
}
