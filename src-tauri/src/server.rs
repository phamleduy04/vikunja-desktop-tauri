use std::borrow::Cow;
use std::io::Cursor;
use std::thread;

use percent_encoding::percent_decode_str;
use rust_embed::RustEmbed;
use tiny_http::{Header, Request, Response, Server, StatusCode};

#[derive(RustEmbed)]
#[folder = "../frontend-dist/"]
struct Assets;

const PREFERRED_PORT: u16 = 45735;
const INDEX: &str = "index.html";

const CONTENT_SECURITY_POLICY: &str = concat!(
    "default-src 'self'; ",
    "script-src 'self'; ",
    "style-src 'self' 'unsafe-inline'; ",
    "img-src 'self' https: data: blob:; ",
    "font-src 'self'; ",
    "connect-src * ws: wss:; ",
    "frame-src blob:; ",
    "worker-src 'self'; ",
    "object-src 'none'; ",
    "base-uri 'self'; ",
    "form-action 'self'; ",
    "frame-ancestors 'none'",
);

/// Serves the embedded frontend on 127.0.0.1. Vikunja's default CORS config only
/// allows `http://127.0.0.1:*` origins, so the frontend must be loaded from here.
pub fn start() -> Result<u16, Box<dyn std::error::Error + Send + Sync>> {
    let server =
        Server::http(("127.0.0.1", PREFERRED_PORT)).or_else(|_| Server::http(("127.0.0.1", 0)))?;
    let port = server
        .server_addr()
        .to_ip()
        .ok_or("loopback server is not bound to an IP address")?
        .port();

    thread::spawn(move || {
        for request in server.incoming_requests() {
            respond(request);
        }
    });

    Ok(port)
}

fn respond(request: Request) {
    let (name, data) = resolve(request.url());
    let mime = mime_guess::from_path(&name).first_or_octet_stream();
    let is_html = mime == mime_guess::mime::TEXT_HTML;
    let content_type = if mime.type_() == mime_guess::mime::TEXT {
        format!("{}; charset=utf-8", mime.essence_str())
    } else {
        mime.essence_str().to_string()
    };

    let mut headers = vec![header("Content-Type", &content_type)];
    // Documents only: a service worker inherits the CSP of its own script response.
    if is_html {
        headers.push(header("Content-Security-Policy", CONTENT_SECURITY_POLICY));
    }

    let length = data.len();
    let response = Response::new(
        StatusCode(200),
        headers,
        Cursor::new(data),
        Some(length),
        None,
    );
    if let Err(err) = request.respond(response) {
        eprintln!("Failed to respond to request: {err}");
    }
}

fn resolve(raw_url: &str) -> (String, Cow<'static, [u8]>) {
    let path = raw_url.split(['?', '#']).next().unwrap_or_default();
    let path = percent_decode_str(path).decode_utf8_lossy();
    let path = path.trim_start_matches('/');

    if !path.is_empty()
        && !path.split('/').any(|segment| segment == "..")
        && let Some(file) = Assets::get(path)
    {
        return (path.to_string(), file.data);
    }

    let index = Assets::get(INDEX).expect("frontend-dist/index.html is missing");
    (INDEX.to_string(), index.data)
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("static header is valid")
}
