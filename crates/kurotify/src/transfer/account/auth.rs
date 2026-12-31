//! Browser authorization for read-only library migration. No cookies, playback or refresh-token storage.
use super::{Message, Service};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Client, Url};
use serde_json::Value;
use std::{sync::mpsc::Sender, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

const AUTH: &str = "Couldn’t sign in. Check app registration and try again.";
const CLOSED: &str = "Sign-in cancelled or timed out.";
type Result<T> = std::result::Result<T, &'static str>;

fn nonce() -> String {
    let bytes = [
        *uuid::Uuid::new_v4().as_bytes(),
        *uuid::Uuid::new_v4().as_bytes(),
    ]
    .concat();
    URL_SAFE_NO_PAD.encode(bytes)
}
fn config(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .or_else(|| {
            let file = kurotify_core::user_data::data_dir().join("import-services.json");
            let config: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
            config.get(name)?.as_str().map(str::to_owned)
        })
        .filter(|v| !v.trim().is_empty())
}
pub(super) struct Access {
    pub token: String,
    pub developer: Option<String>,
}

const PUBLIC_SETUP:&str = "SoundCloud profile import needs app credentials. Paste playlist links or open a saved HTML file instead.";
const PUBLIC_AUTH:&str = "SoundCloud rejected the app credentials. Check the locally configured app or open a saved HTML file.";
struct PublicToken {
    app: String,
    access: String,
    refresh: Option<String>,
    until: std::time::Instant,
}
static PUBLIC_TOKEN: tokio::sync::Mutex<Option<PublicToken>> = tokio::sync::Mutex::const_new(None);

// Only user-supplied app credentials; never ship a client secret or reuse a browser session.
pub(super) async fn public_soundcloud(client: &Client) -> Result<Access> {
    let id = config("KUROTIFY_SOUNDCLOUD_CLIENT_ID").ok_or(PUBLIC_SETUP)?;
    let secret = config("KUROTIFY_SOUNDCLOUD_CLIENT_SECRET").ok_or(PUBLIC_SETUP)?;
    let mut cache = PUBLIC_TOKEN.lock().await;
    let now = std::time::Instant::now();
    let token = if let Some(t) = cache.as_ref().filter(|t| t.app == id && t.until > now) {
        t.access.clone()
    } else {
        let refresh = cache
            .as_ref()
            .filter(|t| t.app == id)
            .and_then(|t| t.refresh.clone());
        let request = client
            .post("https://secure.soundcloud.com/oauth/token")
            .header(reqwest::header::ACCEPT, "application/json");
        let response = if let Some(ref r) = refresh {
            request.form(&[
                ("grant_type", "refresh_token"),
                ("client_id", &id),
                ("client_secret", &secret),
                ("refresh_token", r),
            ])
        } else {
            request
                .basic_auth(&id, Some(&secret))
                .form(&[("grant_type", "client_credentials")])
        }
        .send()
        .await
        .map_err(|_| "Couldn't reach SoundCloud. Try again or open a saved file.")?;
        let status = response.status();
        if status.as_u16() == 429 {
            return Err("SoundCloud rate limit reached. Wait and try the import again.");
        }
        if !status.is_success() {
            if refresh.is_some() && matches!(status.as_u16(), 400 | 401) {
                *cache = None;
            }
            return Err(PUBLIC_AUTH);
        }
        let data = super::profile::json_body(response).await?;
        let access = data["access_token"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 8192)
            .ok_or(PUBLIC_AUTH)?
            .to_string();
        let secs = data["expires_in"]
            .as_u64()
            .unwrap_or(3600)
            .min(24 * 3600)
            .saturating_sub(60);
        *cache = Some(PublicToken {
            app: id,
            access: access.clone(),
            refresh: data["refresh_token"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 8192)
                .map(str::to_owned),
            until: now + Duration::from_secs(secs),
        });
        access
    };
    Ok(Access {
        token,
        developer: None,
    })
}

pub(super) async fn authorize(
    service: Service,
    client: &Client,
    tx: &Sender<Message>,
) -> Result<Access> {
    let (id, secret, port) = match service {
        Service::YouTube => {
            let path = kurotify_core::user_data::data_dir().join("google-client.json");
            let credentials = std::fs::read(path)
                .ok()
                .and_then(|s| serde_json::from_slice::<Value>(&s).ok())
                .unwrap_or_default();
            let get = |key: &str| credentials["installed"][key].as_str().map(str::to_owned);
            (config("KUROTIFY_GOOGLE_CLIENT_ID").or_else(||get("client_id")).ok_or("YouTube requires a Google desktop client. Add google-client.json to the Kurotify data folder.")?,
             config("KUROTIFY_GOOGLE_CLIENT_SECRET").or_else(||get("client_secret")).unwrap_or_default(),0)
        }
        Service::SoundCloud => {
            let err = "Set up a SoundCloud application for Kurotify before signing in.";
            (
                config("KUROTIFY_SOUNDCLOUD_CLIENT_ID").ok_or(err)?,
                config("KUROTIFY_SOUNDCLOUD_CLIENT_SECRET").ok_or(err)?,
                43851,
            )
        }
        Service::Apple => {
            let developer = config("KUROTIFY_APPLE_DEVELOPER_TOKEN")
                .filter(|s| {
                    s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                })
                .ok_or("Apple Music requires a MusicKit developer token.")?;
            (developer, String::new(), 43852)
        }
    };
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|_| "Can’t open the local sign-in window. Try again.")?;
    let addr = listener.local_addr().map_err(|_| AUTH)?.to_string();
    let redirect = format!("http://{addr}/callback");
    let state = nonce();
    if service == Service::Apple {
        tx.send(Message::Open(format!("http://{addr}/apple/{state}")))
            .map_err(|_| CLOSED)?;
        let token = callback(&listener, &addr, &state, Some(&id)).await?;
        return Ok(Access {
            token,
            developer: Some(id),
        });
    }
    let (auth, exchange) = if service == Service::YouTube {
        (
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://oauth2.googleapis.com/token",
        )
    } else {
        (
            "https://secure.soundcloud.com/authorize",
            "https://secure.soundcloud.com/oauth/token",
        )
    };
    let verifier = nonce();
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(
        &ring::digest::SHA256,
        verifier.as_bytes(),
    ));
    let mut url = Url::parse_with_params(
        auth,
        &[
            ("client_id", id.as_str()),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ],
    )
    .map_err(|_| AUTH)?;
    if service == Service::YouTube {
        url.query_pairs_mut()
            .append_pair("scope", "https://www.googleapis.com/auth/youtube.readonly")
            .append_pair("prompt", "select_account");
    }
    tx.send(Message::Open(url.into())).map_err(|_| CLOSED)?;
    let code = callback(&listener, &addr, &state, None).await?;
    drop(listener);
    let mut params = vec![
        ("client_id", id.as_str()),
        ("redirect_uri", &redirect),
        ("code", &code),
        ("grant_type", "authorization_code"),
        ("code_verifier", &verifier),
    ];
    if !secret.is_empty() {
        params.push(("client_secret", &secret));
    }
    let data = client
        .post(exchange)
        .form(&params)
        .send()
        .await
        .map_err(|_| AUTH)?
        .error_for_status()
        .map_err(|_| AUTH)?
        .json::<Value>()
        .await
        .map_err(|_| AUTH)?;
    Ok(Access {
        token: data["access_token"].as_str().ok_or(AUTH)?.into(),
        developer: None,
    })
}

async fn callback(
    listener: &TcpListener,
    addr: &str,
    state: &str,
    apple: Option<&str>,
) -> Result<String> {
    timeout(Duration::from_secs(300), async {
        loop {
            let (mut stream, _) = listener.accept().await.map_err(|_| AUTH)?;
            if let Ok(Some(answer)) = timeout(
                Duration::from_secs(4),
                handle(&mut stream, addr, state, apple),
            )
            .await
            {
                return answer;
            }
        }
    })
    .await
    .map_err(|_| CLOSED)?
}

async fn handle(
    s: &mut TcpStream,
    addr: &str,
    state: &str,
    apple: Option<&str>,
) -> Option<Result<String>> {
    let mut data = Vec::new();
    let mut buf = [0; 1024];
    let end = loop {
        if data.len() > 16384 {
            return None;
        }
        let n = s.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break end + 4;
        }
    };
    let headers = std::str::from_utf8(&data[..end]).ok()?.to_owned();
    let get = |key: &str| {
        headers
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.trim())
    };
    if get("host")? != addr {
        return None;
    }
    let mut request = headers.lines().next()?.split_whitespace();
    let method = request.next()?;
    let target = request.next()?;
    let mut answer = None;
    let page = if let Some(developer) = apple {
        if target != format!("/apple/{state}") {
            return None;
        }
        if method == "GET" {
            include_str!("musickit.html").replace("$DEVELOPER", developer)
        } else if method == "POST"
            && get("origin")? == format!("http://{addr}")
            && get("content-type")? == "application/json"
        {
            let len = get("content-length")?.parse::<usize>().ok()?;
            if len > 16384 {
                return None;
            }
            let received = data.len();
            if received > end + len {
                return None;
            }
            data.resize(end + len, 0);
            s.read_exact(&mut data[received..]).await.ok()?;
            let payload: Value = serde_json::from_slice(&data[end..]).ok()?;
            let token = payload["token"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or(CLOSED)
                .map(str::to_owned);
            answer = Some(token);
            "OK".to_owned()
        } else {
            return None;
        }
    } else {
        if method != "GET" || !target.starts_with("/callback?") {
            return None;
        }
        let url = Url::parse(&format!("http://{addr}{target}")).ok()?;
        let param = |name: &str| {
            url.query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned())
        };
        if param("state")? != state {
            return None;
        }
        answer = Some(param("code").filter(|s| !s.is_empty()).ok_or(CLOSED));
        "<!doctype html><meta charset=utf-8><title>Kurotify</title><body style='background:#151519;color:white;font:18px system-ui;padding:8vh'>Kurotify<br><br>Вернитесь в приложение. Это окно можно закрыть.<br>Return to the app. You can close this window.</body>".into()
    };
    let response=format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",page.len(),page);
    let _ = s.write_all(response.as_bytes()).await;
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn only_the_matching_browser_session_completes_the_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let browser = async {
            for state in ["wrong", "right"] {
                let mut stream = TcpStream::connect(&addr).await.unwrap();
                stream.write_all(format!("GET /callback?code={state}&state={state} HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes()).await.unwrap();
            }
        };
        let (result, _) = tokio::join!(callback(&listener, &addr, "right", None), browser);
        assert_eq!(result.unwrap(), "right");
    }
}
