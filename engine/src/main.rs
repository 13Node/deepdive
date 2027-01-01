// SPDX-License-Identifier: AGPL-3.0-only
mod chatgpt;
mod desktop;
mod models;

#[cfg(feature = "tray")]
mod microphone;
mod voice;
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request {
    #[cfg(feature = "tray")]
    Dictate {
        language: String,
    },
    Prompt {
        text: String,
        capture: bool,
        #[serde(default)]
        connection: models::Connection,
        image: Option<String>,
        window: Option<String>,
        language: Option<String>,
        #[serde(default)]
        read_only: bool,
    },
    Account {
        logout: bool,
    },
    Approve,
    Stop,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Event<'a> {
    #[cfg(feature = "tray")]
    Recording,
    #[cfg(feature = "tray")]
    Transcribing,
    #[cfg(feature = "tray")]
    Transcript {
        text: &'a str,
    },
    Ready,
    Running,
    Delta {
        text: &'a str,
    },
    Text {
        text: &'a str,
    },
    Approval {
        text: &'a str,
        action: &'a desktop::Action,
    },
    Notice {
        text: &'a str,
    },
    Finished,
    Error {
        text: &'a str,
    },
}

fn emit(event: Event<'_>) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &event)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

fn session() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut profile = None;
    while let Some(option) = args.next() {
        match option.to_str() {
            Some("--dictate") => {
                let lang = args.next().ok_or("Missing language")?;
                let wav = args.next().ok_or("Missing recording")?;
                let out = args.next().ok_or("Missing output")?;
                return voice::dictate(
                    lang.to_str().ok_or("Invalid language")?,
                    wav.as_ref(),
                    out.as_ref(),
                );
            }
            Some("--config") => {
                profile = Some(args.next().ok_or("Falta la ruta de configuración.")?)
            }
            Some("--env") => {
                dotenvy::from_path(args.next().ok_or("Falta la ruta del .env.")?).map_err(
                    |_| "No se pudo leer el archivo .env. Revisa su formato y permisos.",
                )?;
            }
            Some("--version") => {
                println!(
                    "deepdive-engine {}",
                    option_env!("DEEPDIVE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
                );
                return Ok(());
            }
            _ => return Err("Opción desconocida. Usa --config archivo.toml o --env .env.".into()),
        }
    }

    emit(Event::Ready)?;
    let mut lines = io::stdin().lock().lines();
    let Some(line) = lines.next().transpose()? else {
        return Ok(());
    };
    let request: Request = serde_json::from_str(&line)?;
    #[cfg(feature = "tray")]
    if let Request::Dictate { language } = request {
        drop(lines);
        return microphone::run(&language);
    }
    if let Request::Account { logout } = request {
        emit(Event::Running)?;
        let text = chatgpt::account(logout)?;
        emit(Event::Text { text: &text })?;
        return emit(Event::Finished);
    }
    let Request::Prompt {
        text,
        capture,
        connection,
        image,
        window,
        language,
        read_only,
    } = request
    else {
        return Ok(());
    };
    emit(Event::Running)?;
    let settings =
        models::Settings::load(profile.as_deref().map(std::path::Path::new), connection)?;
    let mut screenshot = None;
    let encoded = if let Some(image) = image {
        Some(models::prepare_image(image)?)
    } else if capture {
        match desktop::capture() {
            Ok(image) => {
                let jpeg = models::encode_image(&image)?;
                screenshot = Some(image);
                Some(jpeg)
            }
            Err(error) => {
                emit(Event::Notice {
                    text: &format!(
                        "Captura no disponible. Deepdive responderá solo por texto, sin hacer clic ni escribir. {error}"
                    ),
                })?;
                None
            }
        }
    } else {
        None
    };
    let can_act = encoded.is_some() && !read_only;
    let decision = settings.plan(
        &text,
        encoded,
        window.as_deref(),
        language.as_deref(),
        read_only,
    )?;
    if !decision.reply.is_empty() {
        emit(Event::Text {
            text: &decision.reply,
        })?;
    }
    if let Some(action) = decision.action {
        if !can_act {
            return Err(
                "La acción requiere una captura de pantalla válida y permiso para actuar.".into(),
            );
        }
        let label = action.preview()?;
        emit(Event::Approval {
            text: &label,
            action: &action,
        })?;
        let Some(line) = lines.next().transpose()? else {
            return Ok(());
        };
        if matches!(serde_json::from_str(&line)?, Request::Approve)
            && let Some(screenshot) = screenshot
        {
            desktop::execute(action, &screenshot)?;
            emit(Event::Notice {
                text: "Acción ejecutada.",
            })?;
        }
    }
    emit(Event::Finished)
}

fn main() -> std::process::ExitCode {
    if let Err(error) = session() {
        let _ = emit(Event::Error {
            text: &error.to_string(),
        });
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
