use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::AppState;
use crate::windows;

const TRAY_ID: &str = "main";

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let shortcut = app.state::<AppState>().shortcut.lock().unwrap().clone();
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", "Show Vikunja", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "quick-add",
                "Quick Add Task",
                true,
                shortcut.as_deref(),
            )?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Vikunja")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => windows::show_main_window(app),
            "quick-add" => {
                if let Err(err) = windows::show_quick_entry(app) {
                    eprintln!("Failed to show quick entry: {err}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                windows::show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn refresh_menu(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Err(err) = menu(app).and_then(|menu| tray.set_menu(Some(menu))) {
        eprintln!("Failed to rebuild tray menu: {err}");
    }
}

pub fn register_quick_entry_shortcut(app: &AppHandle, shortcut: &str) {
    let global_shortcut = app.global_shortcut();
    let state = app.state::<AppState>();
    let mut current = state.shortcut.lock().unwrap();

    if let Some(previous) = current.take() {
        let _ = global_shortcut.unregister(previous.as_str());
    }
    if shortcut.is_empty() {
        return;
    }

    let registered = global_shortcut.on_shortcut(shortcut, |app, _, event| {
        if event.state == ShortcutState::Pressed {
            windows::toggle_quick_entry(app);
        }
    });
    match registered {
        Ok(()) => *current = Some(shortcut.to_string()),
        Err(err) => eprintln!(
            "Failed to register global shortcut {shortcut}, it may be in use by another application: {err}"
        ),
    }
}
