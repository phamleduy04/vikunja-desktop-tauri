use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

const CLIENT_ID: &str = "vikunja-desktop";
const REDIRECT_URI: &str = "vikunja-desktop://callback";

pub struct PendingLogin {
    api_url: String,
    verifier: String,
    state: String,
}

impl PendingLogin {
    pub fn state_matches(&self, state: Option<&str>) -> bool {
        state == Some(self.state.as_str())
    }
}

/// Prepares a PKCE login and returns it with the authorize URL to open in the browser.
/// `api_url` is the stored API base without an /api/vN suffix.
pub fn start_login(api_url: &str) -> Result<(PendingLogin, Url), String> {
    let mut url = parse_api_url(api_url.trim_end_matches('/'))?;
    let verifier = random_token()?;
    let state = random_token()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

    // The authorize page is served by the frontend, not the API.
    let path = format!("{}/oauth/authorize", url.path().trim_end_matches('/'));
    url.set_path(&path);
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", CLIENT_ID)
        .append_pair("redirect_uri", REDIRECT_URI)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state);

    let login = PendingLogin {
        api_url: api_url.to_string(),
        verifier,
        state,
    };
    Ok((login, url))
}

pub async fn exchange_code(login: PendingLogin, code: &str) -> Result<Value, String> {
    post_json(
        &token_endpoint(&login.api_url),
        json!({
            "grant_type": "authorization_code",
            "code": code,
            "client_id": CLIENT_ID,
            "redirect_uri": REDIRECT_URI,
            "code_verifier": login.verifier,
        }),
    )
    .await
}

pub async fn refresh_access_token(api_url: &str, refresh_token: &str) -> Result<Value, String> {
    parse_api_url(api_url)?;
    post_json(
        &token_endpoint(api_url),
        json!({
            "grant_type": "refresh_token",
            "refresh_token": refresh_token,
        }),
    )
    .await
}

fn parse_api_url(api_url: &str) -> Result<Url, String> {
    let url = Url::parse(api_url).map_err(|err| format!("Invalid API URL: {err}"))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        scheme => Err(format!("Invalid API URL scheme: {scheme}")),
    }
}

fn token_endpoint(api_url: &str) -> String {
    format!("{}/api/v2/oauth/token", api_url.trim_end_matches('/'))
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|err| err.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

async fn post_json(url: &str, body: Value) -> Result<Value, String> {
    let response = reqwest::Client::new()
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    let status = response.status();
    let text = response.text().await.map_err(|err| err.to_string())?;

    let parsed: Value = serde_json::from_str(&text).map_err(|_| {
        let snippet: String = text.chars().take(200).collect();
        format!("Invalid JSON response: {snippet}")
    })?;

    if status.is_success() {
        return Ok(parsed);
    }
    match parsed.get("message").and_then(Value::as_str) {
        Some(message) if !message.is_empty() => Err(message.to_string()),
        _ => Err(format!("HTTP {}", status.as_u16())),
    }
}
