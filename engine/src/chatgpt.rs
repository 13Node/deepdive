// SPDX-License-Identifier: AGPL-3.0-only
//! Public client for Sign in with ChatGPT. Credentials stay in the engine.
use crate::Result;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::{Url, blocking::Client, redirect::Policy};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ISSUER: &str = "https://auth.openai.com";
const RESOURCE: &str = "https://api.openai.com/v1";
const DYNAMIC: &str = "dynamic_agent_client";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const CONNECT: &str = "Conecta tu cuenta de ChatGPT en Ajustes.";
const DENIED: &str = "La cuenta no autorizó el uso del plan de ChatGPT.";

#[derive(Deserialize, Serialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    scope: String,
    expires_in: u64,
    #[serde(default)]
    id_token: String,
}

#[derive(Deserialize, Serialize, Default)]
struct Profile {
    host: String,
    client: String,
    subject: String,
    expires: u64,
    tokens: Option<Tokens>,
}

struct Store {
    path: PathBuf,
    _lock: File,
    profile: Profile,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

impl Store {
    fn open() -> Result<Self> {
        let dir = dirs::data_local_dir()
            .ok_or("Falta la carpeta de datos local.")?
            .join("Deepdive")
            .join("auth");
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("session.lock"))?;
        lock.try_lock()
            .map_err(|_| "Hay otra conexión a ChatGPT en curso.")?;
        let path = dir.join("chatgpt.json");
        let profile = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| "No se pudo leer la sesión de ChatGPT.")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Profile {
                host: uuid::Uuid::new_v4().urn().to_string(),
                ..Default::default()
            },
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            path,
            _lock: lock,
            profile,
        })
    }

    fn save(&self) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        serde_json::to_writer(&mut file, &self.profile)?;
        file.as_file().sync_all()?;
        file.persist(&self.path)?;
        Ok(())
    }

    fn update(&mut self, tokens: Tokens) -> Result<()> {
        if !allowed(&tokens.scope)
            || tokens.access_token.is_empty()
            || tokens.refresh_token.is_empty()
        {
            return Err(DENIED.into());
        }
        self.profile.expires = now()?.saturating_add(tokens.expires_in);
        self.profile.tokens = Some(tokens);
        self.save()
    }
}

fn allowed(scope: &str) -> bool {
    scope
        .split_ascii_whitespace()
        .any(|s| s == "chatgpt.tokens.use.direct")
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(12))
        .build()?)
}

fn random() -> Result<String> {
    let mut bytes = [0; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "No se pudo iniciar OAuth.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn callback(target: &str, state: &str, expected: &str) -> Result<(String, String)> {
    if !target.starts_with("/auth/callback?") {
        return Err("Ruta de retorno incorrecta.".into());
    }
    let url = Url::parse(&format!("http://127.0.0.1{target}"))?;
    let mut params = std::collections::HashMap::new();
    for (name, value) in url.query_pairs() {
        if params.insert(name, value).is_some() {
            return Err("Parámetro de retorno repetido.".into());
        }
    }
    let get = |key: &str| params.get(key).map(|s| s.as_ref()).unwrap_or("");
    if state.is_empty() || get("state") != state {
        return Err("Estado OAuth incorrecto.".into());
    }
    if params.contains_key("error") || get("code").is_empty() {
        return Err(DENIED.into());
    }
    let id = get("client_id");
    if (!expected.is_empty() && !id.is_empty() && id != expected)
        || id == DYNAMIC
        || (id.is_empty() && expected.is_empty())
    {
        return Err("Registro de ChatGPT inválido.".into());
    }
    Ok((
        get("code").into(),
        if id.is_empty() { expected } else { id }.into(),
    ))
}

// Keep the browser response offline. Never insert callback parameters into HTML.
fn return_page(accepted: bool) -> Result<String> {
    let image = image::load_from_memory(include_bytes!("../../Assets/AppIcon.png"))?;
    let mut buffer = std::io::Cursor::new(Vec::new());
    image
        .thumbnail(176, 176)
        .write_to(&mut buffer, image::ImageFormat::Png)?;
    let icon = base64::engine::general_purpose::STANDARD.encode(buffer.into_inner());
    let nonce = random()?;
    let (status, message) = if accepted {
        (
            "200 OK",
            "Vuelve a Deepdive para comprobar la conexión con ChatGPT. Ya puedes cerrar esta pestaña.",
        )
    } else {
        (
            "400 Bad Request",
            "No se pudo completar el acceso a ChatGPT. Vuelve a Ajustes en Deepdive para intentarlo de nuevo.",
        )
    };
    let body = include_str!("signin.html")
        .replace("{{icon}}", &icon)
        .replace("{{nonce}}", &nonce)
        .replace("{{message}}", message);
    Ok(format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
        Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
        Content-Security-Policy: default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; frame-ancestors 'none'; base-uri 'none'\r\n\
        Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ))
}

fn wait(listener: TcpListener, state: &str, expected: &str) -> Result<(String, String)> {
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        let mut socket = match listener.accept() {
            Ok((socket, _)) => socket,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        socket.set_nonblocking(false)?;
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut line = String::new();
        if BufReader::new((&socket).take(16384))
            .read_line(&mut line)
            .is_err()
        {
            continue;
        }
        let Some(target) = line
            .strip_prefix("GET ")
            .and_then(|s| s.split_once(' '))
            .map(|p| p.0)
        else {
            continue;
        };
        if !target.starts_with("/auth/callback?") {
            continue;
        }
        let result = callback(target, state, expected);
        let page = return_page(result.is_ok()).unwrap_or_else(|_| {
            "HTTP/1.1 500 Internal Server Error\r\nConnection: close\r\n\r\nDeepdive".into()
        });
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        let _ = socket.write_all(page.as_bytes());
        return result;
    }
    Err("Se agotó el tiempo de inicio de sesión.".into())
}

#[derive(Deserialize)]
struct Identity {
    sub: String,
    nonce: String,
}

fn verify(http: &Client, id: &str, audience: &str, nonce: &str) -> Result<String> {
    let header = decode_header(id)?;
    let keys: JwkSet = http
        .get("https://auth.openai.com/.well-known/jwks.json")
        .send()?
        .error_for_status()?
        .json()?;
    let jwk = keys
        .find(header.kid.as_deref().ok_or(DENIED)?)
        .ok_or(DENIED)?;
    let mut checks = Validation::new(Algorithm::RS256);
    checks.set_issuer(&[ISSUER]);
    checks.set_audience(&[audience]);
    checks.set_required_spec_claims(&["iss", "aud", "exp", "sub"]);
    checks.leeway = 0;
    let identity = decode::<Identity>(id, &DecodingKey::from_jwk(jwk)?, &checks)?.claims;
    if identity.nonce != nonce || identity.sub.is_empty() {
        return Err(DENIED.into());
    }
    Ok(identity.sub)
}

pub fn account(logout: bool) -> Result<String> {
    let mut store = Store::open()?;
    let http = client()?;
    if logout {
        let Some(tokens) = store.profile.tokens.take() else {
            return Ok("Sesión cerrada.".into());
        };
        let revoked = || {
            http.post("https://auth.openai.com/api/accounts/oauth/revoke")
                .form(&[
                    ("client_id", store.profile.client.as_str()),
                    ("token", tokens.refresh_token.as_str()),
                    ("token_type_hint", "refresh_token"),
                ])
                .send()
                .is_ok_and(|r| r.status().as_u16() == 200)
        };
        let ok = revoked() || {
            std::thread::sleep(Duration::from_secs(1));
            revoked()
        };
        store.save()?;
        return Ok(if ok {"Sesión de ChatGPT cerrada."}else{"Sesión local cerrada. No se confirmó la revocación. Desconecta Deepdive en los ajustes de ChatGPT."}.into());
    }
    store.save()?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let redirect = format!(
        "http://127.0.0.1:{}/auth/callback",
        listener.local_addr()?.port()
    );
    let verifier = random()?;
    let challenge = URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, verifier.as_bytes()));
    let nonce = random()?;
    let state = random()?;
    let mut url = Url::parse("https://auth.openai.com/api/accounts/authorize")?;
    let profile = &store.profile;
    if profile.client.is_empty() {
        url.query_pairs_mut()
            .append_pair("client_id", DYNAMIC)
            .append_pair("agent_name_hint", "Deepdive");
    } else {
        url.query_pairs_mut()
            .append_pair("client_id", &profile.client);
    }
    url.query_pairs_mut().extend_pairs([
        ("ext_agent_host_id", profile.host.as_str()),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        (
            "scope",
            "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
        ),
        ("resource", RESOURCE),
        ("state", &state),
        ("nonce", &nonce),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ]);
    webbrowser::open(url.as_str()).map_err(|_| "No se pudo abrir el navegador.")?;
    let (code, id) = wait(listener, &state, &profile.client)?;
    let tokens: Tokens = http
        .post(TOKEN)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", &id),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect),
            ("resource", RESOURCE),
        ])
        .send()?
        .error_for_status()?
        .json()?;
    let sub = verify(&http, &tokens.id_token, &id, &nonce)
        .map_err(|_| "No se pudo verificar la identidad de ChatGPT.")?;
    if !profile.subject.is_empty() && profile.subject != sub {
        return Err("La cuenta no coincide con la registrada.".into());
    }
    store.profile.client = id;
    store.profile.subject = sub;
    store.update(tokens)?;
    Ok("Cuenta de ChatGPT conectada. Las consultas usan tu plan.".into())
}

pub fn credentials(selected: &str) -> Result<(String, String)> {
    let mut store = Store::open()?;
    let http = client()?;
    let p = &store.profile;
    let tokens = p.tokens.as_ref().ok_or(CONNECT)?;
    if !allowed(&tokens.scope) {
        return Err(DENIED.into());
    }
    if p.expires <= now()? + 60 {
        let mut next: Tokens = http
            .post(TOKEN)
            .form(&[
                ("grant_type", "refresh_token"),
                ("client_id", p.client.as_str()),
                ("refresh_token", tokens.refresh_token.as_str()),
                ("resource", RESOURCE),
            ])
            .send()?
            .error_for_status()
            .map_err(|_| CONNECT)?
            .json()?;
        if next.id_token.is_empty() {
            next.id_token.clone_from(&tokens.id_token);
        }
        store.update(next)?;
    }
    let key = store
        .profile
        .tokens
        .as_ref()
        .ok_or(CONNECT)?
        .access_token
        .clone();
    if !selected.is_empty() {
        return Ok((key, selected.into()));
    }
    let list: Value = http
        .get("https://api.openai.com/v1/models")
        .bearer_auth(&key)
        .send()?
        .error_for_status()?
        .json()?;
    let model = list["models"]
        .as_array()
        .and_then(|models| models.iter().find(|m| m["visibility"] == "list"))
        .and_then(|m| m["slug"].as_str())
        .ok_or("No hay modelos disponibles en el plan de ChatGPT.")?;
    Ok((key, model.into()))
}

pub fn completed(stream: impl BufRead) -> Result<Value> {
    for line in stream.lines() {
        let line = line?;
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        if data.trim() == "[DONE]" {
            break;
        }
        let mut event: Value = serde_json::from_str(data)?;
        match event["type"].as_str() {
            Some("response.completed") => return Ok(event["response"].take()),
            Some("response.failed" | "error" | "response.incomplete") => {
                return Err(
                    "ChatGPT no completó la respuesta. Revisa el modelo y los límites del plan."
                        .into(),
                );
            }
            _ => {}
        }
    }
    Err("ChatGPT interrumpió la respuesta.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_checks_state_and_client() {
        let url = "/auth/callback?state=a&code=b&client_id=c";
        assert!(callback(url, "x", "").is_err());
        assert!(callback(url, "a", "other").is_err());
        assert!(callback("/auth/callback?state=a&code=b", "a", "").is_err());
        assert!(callback("/auth/callback?state=a&error=access_denied", "a", "").is_err());
        assert_eq!(callback(url, "a", "").unwrap(), ("b".into(), "c".into()));
        assert!(!allowed("openid chatgpt.tokens.use.direct.fake"));
    }
    #[test]
    fn ignores_partial_streams() {
        assert!(completed(&b"data: [DONE]\n"[..]).is_err());
        assert!(completed(&b"data: {\"type\":\"response.failed\"}\n"[..]).is_err());
        assert_eq!(
            completed(&b"data: {\"type\":\"response.completed\",\"response\":{\"id\":1}}\n"[..])
                .unwrap()["id"],
            1
        );
    }

    #[test]
    fn stored_session_is_private_and_logout_removes_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store {
            path: dir.path().join("chatgpt.json"),
            _lock: File::create(dir.path().join("lock")).unwrap(),
            profile: Profile {
                client: "issued".into(),
                ..Default::default()
            },
        };
        store
            .update(Tokens {
                access_token: "temporary".into(),
                refresh_token: "renewable".into(),
                id_token: "identity".into(),
                scope: "openid chatgpt.tokens.use.direct".into(),
                expires_in: 3600,
            })
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&store.path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        store.profile.tokens = None;
        store.save().unwrap();
        let data = fs::read_to_string(&store.path).unwrap();
        assert!(!data.contains("renewable") && !data.contains("temporary"));
        assert!(data.contains("issued"));
    }

    #[test]
    fn callback_page_is_self_contained() {
        for accepted in [true, false] {
            let page = return_page(accepted).unwrap();
            let (headers, body) = page.split_once("\r\n\r\n").unwrap();
            assert!(headers.contains("Cache-Control: no-store"));
            assert!(headers.contains(&format!("Content-Length: {}", body.len())));
            assert!(headers.contains(if accepted {
                "200 OK"
            } else {
                "400 Bad Request"
            }));
            assert_eq!(body.matches("data:image/png;base64,iVBOR").count(), 2);
            assert!(!body.contains("https:") && !body.contains("{{"));
            assert!(body.contains("history.replaceState"));
        }
    }
}
