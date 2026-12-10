use serde::Serialize;
use tauri::{AppHandle, Manager, Url};

use crate::windows::MAIN;
use crate::{AppState, oauth};

const SCHEME: &str = "vikunja-desktop";

/// Deep links that arrive before the main window has loaded are held until it has.
#[derive(Default)]
pub struct DeepLinkQueue {
    ready: bool,
    pending: Vec<Url>,
}

pub fn queue(app: &AppHandle, urls: Vec<Url>) {
    let state = app.state::<AppState>();
    let mut queue = state.deep_links.lock().unwrap();
    if !queue.ready {
        queue.pending.extend(urls);
        return;
    }
    drop(queue);
    urls.into_iter().for_each(|url| handle(app, url));
}

pub fn flush(app: &AppHandle) {
    let state = app.state::<AppState>();
    let pending = {
        let mut queue = state.deep_links.lock().unwrap();
        if queue.ready {
            return;
        }
        queue.ready = true;
        std::mem::take(&mut queue.pending)
    };
    pending.into_iter().for_each(|url| handle(app, url));
}

fn handle(app: &AppHandle, url: Url) {
    if url.scheme() != SCHEME || url.host_str() != Some("callback") {
        return;
    }
    let param = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let Some(code) = param("code") else {
        return;
    };

    let state = app.state::<AppState>();
    let login = {
        let mut pending = state.oauth.lock().unwrap();
        match pending.as_ref() {
            None => Err("No pending login session"),
            Some(login) if !login.state_matches(param("state").as_deref()) => {
                eprintln!("Ignoring OAuth callback with a stale or missing state");
                return;
            }
            Some(_) => Ok(pending.take().unwrap()),
        }
    };
    let login = match login {
        Ok(login) => login,
        Err(err) => return dispatch(app, "error", err),
    };

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match oauth::exchange_code(login, &code).await {
            Ok(tokens) => dispatch(&app, "tokens", tokens),
            Err(err) => dispatch(&app, "error", err),
        }
    });
}

fn dispatch(app: &AppHandle, name: &str, payload: impl Serialize) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let script = serde_json::to_string(&payload)
        .map(|payload| format!("window.__vikunjaDesktopDispatch?.('{name}', {payload})"));
    match script {
        Ok(script) => {
            if let Err(err) = window.eval(script) {
                eprintln!("Failed to deliver OAuth result: {err}");
            }
        }
        Err(err) => eprintln!("Failed to serialize OAuth result: {err}"),
    }
}
