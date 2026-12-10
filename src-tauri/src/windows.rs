use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, deep_link};

pub const MAIN: &str = "main";
pub const QUICK_ENTRY: &str = "quick-entry";

const SAFE_PROTOCOLS: &[&str] = &[
    "http", "https", "mailto", "ftp", "git", "obsidian", "notion", "message",
];

const QUICK_ENTRY_WIDTH: f64 = 680.0;
const QUICK_ENTRY_COLLAPSED_HEIGHT: f64 = 56.0;
const QUICK_ENTRY_BLUR_DELAY: Duration = Duration::from_millis(100);

const ZOOM_STEP: f64 = 0.5;
const ZOOM_MIN: f64 = -7.5;
const ZOOM_MAX: f64 = 8.5;
const ZOOM_CONFIG_FILE: &str = "zoom.json";

const MAIN_BRIDGE: &str = include_str!("bridge-main.js");
const QUICK_ENTRY_BRIDGE: &str = include_str!("bridge-quick-entry.js");

fn builder<'a>(
    app: &'a AppHandle,
    label: &'a str,
    url: Url,
    bridge: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let state = app.state::<AppState>();
    let origin = state.server_url.origin();
    let opener = app.clone();
    WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .initialization_script(bridge.replace("__VIKUNJA_ORIGIN__", &origin.ascii_serialization()))
        .disable_drag_drop_handler()
        .on_navigation(move |url| url.origin() == origin)
        .on_new_window(move |url, _| {
            if SAFE_PROTOCOLS.contains(&url.scheme())
                && let Err(err) = opener.opener().open_url(url.as_str(), None::<&str>)
            {
                eprintln!("Failed to open {url}: {err}");
            }
            NewWindowResponse::Deny
        })
}

pub fn create_main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let url = app.state::<AppState>().server_url.clone();
    let window = builder(app, MAIN, url, MAIN_BRIDGE)
        .title("Vikunja")
        .inner_size(1680.0, 960.0)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let level = *window.state::<AppState>().zoom_level.lock().unwrap();
                if let Err(err) = window.set_zoom(zoom_factor(level)) {
                    eprintln!("Failed to restore zoom: {err}");
                }
                deep_link::flush(window.app_handle());
            }
        })
        .build()?;

    let main = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = main.hide();
        }
    });
    Ok(window)
}

pub fn show_main_window(app: &AppHandle) {
    let window = match app.get_webview_window(MAIN) {
        Some(window) => window,
        None => match create_main_window(app) {
            Ok(window) => window,
            Err(err) => {
                eprintln!("Failed to create main window: {err}");
                return;
            }
        },
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn quick_entry_url(app: &AppHandle) -> Url {
    let mut url = app.state::<AppState>().server_url.clone();
    url.set_query(Some("mode=quick-add"));
    url
}

fn create_quick_entry_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = builder(app, QUICK_ENTRY, quick_entry_url(app), QUICK_ENTRY_BRIDGE)
        .inner_size(QUICK_ENTRY_WIDTH, QUICK_ENTRY_COLLAPSED_HEIGHT)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .on_page_load(|window, payload| {
            let state = window.state::<AppState>();
            if payload.event() == PageLoadEvent::Finished
                && state.quick_entry_show_pending.swap(false, Ordering::SeqCst)
            {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(focused) = event {
            let state = app_handle.state::<AppState>();
            let generation = state
                .quick_entry_focus_generation
                .fetch_add(1, Ordering::SeqCst)
                + 1;
            if !focused {
                let app_handle = app_handle.clone();
                thread::spawn(move || {
                    thread::sleep(QUICK_ENTRY_BLUR_DELAY);
                    let state = app_handle.state::<AppState>();
                    if state.quick_entry_focus_generation.load(Ordering::SeqCst) == generation {
                        hide_quick_entry(&app_handle);
                    }
                });
            }
        }
    });
    Ok(window)
}

fn position_quick_entry(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let cursor = app.cursor_position()?;
    let Some(monitor) = app
        .monitor_from_point(cursor.x, cursor.y)?
        .or(app.primary_monitor()?)
    else {
        return Ok(());
    };
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let x =
        f64::from(area.position.x) + (f64::from(area.size.width) - QUICK_ENTRY_WIDTH * scale) / 2.0;
    let y = f64::from(area.position.y) + f64::from(area.size.height) / 3.0
        - QUICK_ENTRY_COLLAPSED_HEIGHT * scale / 2.0;
    window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32))
}

pub fn show_quick_entry(app: &AppHandle) -> tauri::Result<()> {
    app.state::<AppState>()
        .quick_entry_show_pending
        .store(true, Ordering::SeqCst);

    match app.get_webview_window(QUICK_ENTRY) {
        None => {
            let window = create_quick_entry_window(app)?;
            position_quick_entry(app, &window)
        }
        Some(window) => {
            window.set_size(LogicalSize::new(
                QUICK_ENTRY_WIDTH,
                QUICK_ENTRY_COLLAPSED_HEIGHT,
            ))?;
            position_quick_entry(app, &window)?;
            // Reloading resets the Vue state so the previous input is cleared.
            window.navigate(quick_entry_url(app))
        }
    }
}

pub fn hide_quick_entry(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(QUICK_ENTRY)
        && window.is_visible().unwrap_or(false)
    {
        let _ = window.hide();
    }
}

pub fn toggle_quick_entry(app: &AppHandle) {
    let visible = app
        .get_webview_window(QUICK_ENTRY)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    if visible {
        hide_quick_entry(app);
    } else if let Err(err) = show_quick_entry(app) {
        eprintln!("Failed to show quick entry: {err}");
    }
}

pub fn resize_quick_entry(app: &AppHandle, width: f64, height: f64) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(QUICK_ENTRY) else {
        return Ok(());
    };
    if !width.is_finite() || !height.is_finite() {
        return Ok(());
    }
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };
    let area = monitor
        .work_area()
        .size
        .to_logical::<f64>(monitor.scale_factor());
    let width = width.round().min(area.width).max(100.0);
    let height = height.round().min(area.height).max(40.0);
    window.set_size(LogicalSize::new(width, height))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZoomAction {
    In,
    Out,
    Reset,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ZoomConfig {
    zoom_level: f64,
}

/// Each zoom level scales by 20%, like Chromium zoom levels.
fn zoom_factor(level: f64) -> f64 {
    1.2_f64.powf(level)
}

pub fn load_zoom_level(app: &AppHandle) -> f64 {
    app.path()
        .app_data_dir()
        .ok()
        .and_then(|dir| std::fs::read_to_string(dir.join(ZOOM_CONFIG_FILE)).ok())
        .and_then(|raw| serde_json::from_str::<ZoomConfig>(&raw).ok())
        .map(|config| config.zoom_level)
        .filter(|level| level.is_finite())
        .unwrap_or(0.0)
}

fn save_zoom_level(app: &AppHandle, level: f64) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|err| err.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    let config =
        serde_json::to_string(&ZoomConfig { zoom_level: level }).map_err(|err| err.to_string())?;
    std::fs::write(dir.join(ZOOM_CONFIG_FILE), config).map_err(|err| err.to_string())
}

pub fn zoom(app: &AppHandle, window: &WebviewWindow, action: ZoomAction) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut level = state.zoom_level.lock().unwrap();
    *level = match action {
        ZoomAction::In => (*level + ZOOM_STEP).min(ZOOM_MAX),
        ZoomAction::Out => (*level - ZOOM_STEP).max(ZOOM_MIN),
        ZoomAction::Reset => 0.0,
    };
    window
        .set_zoom(zoom_factor(*level))
        .map_err(|err| err.to_string())?;
    save_zoom_level(app, *level)
}
