// SPDX-License-Identifier: AGPL-3.0-only
mod focus;
use eframe::egui::{self, Color32, RichText, ViewportCommand};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
};

fn engine() -> Result<Command, Box<dyn std::error::Error>> {
    let executable = std::env::current_exe()?.with_file_name(if cfg!(windows) {
        "deepdive-engine.exe"
    } else {
        "deepdive-engine"
    });
    let mut command = Command::new(&executable);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let folder = executable
        .parent()
        .ok_or("No se encontró la carpeta de Deepdive.")?;
    let location = if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("Deepdive"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|p| p.join(".config"))
            })
            .map(|p| p.join("deepdive"))
    };
    let configured_env = location
        .as_ref()
        .map(|p| p.join(".env"))
        .filter(|p| p.is_file());
    let local_env = folder.join(".env");
    if let Some(env) = configured_env.or_else(|| local_env.is_file().then_some(local_env)) {
        command.arg("--env").arg(env);
    }
    Ok(command)
}

struct Session {
    child: Child,
    recording: bool,
    dictating: bool,
    events: mpsc::Receiver<Value>,
    approve: mpsc::Sender<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn prompt(text: &str, capture: bool, inspect: bool) -> Value {
    json!({"type":"prompt","text":text,"capture":capture,"read_only":inspect || !capture})
}

impl Session {
    fn start(ctx: egui::Context, request: Value) -> Result<Self, Box<dyn std::error::Error>> {
        let capture = request["capture"] == true;
        let panel = if capture {
            Some(
                focus::current(&ctx)
                    .ok_or_else(|| io::Error::other("No se pudo identificar la ventana activa."))?,
            )
        } else {
            None
        };
        let mut child = engine()?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let dictating = request["type"] == "dictate";
        let mut input = if dictating { None } else { child.stdin.take() };
        let output = child.stdout.take().unwrap();
        let (tx, events) = mpsc::channel();
        let (approve, decision) = mpsc::channel();
        let mut session = Self {
            child,
            events,
            approve,
            dictating,
            recording: false,
        };
        if dictating {
            writeln!(session.child.stdin.as_mut().unwrap(), "{request}")?;
        }
        if capture {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        thread::spawn(move || {
            let publish = |event: Value| {
                if capture
                    && matches!(
                        event["type"].as_str(),
                        Some("approval" | "error" | "finished")
                    )
                {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                }
                let _ = tx.send(event);
                ctx.request_repaint();
            };
            let run = || -> io::Result<()> {
                let target = panel.map(|id| focus::wait(&ctx, id, None)).transpose()?;
                if let Some(pipe) = &mut input {
                    writeln!(pipe, "{request}")?;
                }
                for line in BufReader::new(output).lines() {
                    let event: Value = serde_json::from_str(&line?)?;
                    let review = event["type"] == "approval";
                    let done = event["type"] == "finished" || event["type"] == "error";
                    publish(event);
                    if done {
                        return Ok(());
                    }
                    if review {
                        if decision.recv().is_err() {
                            return Ok(());
                        }
                        if let Some(id) = panel {
                            focus::wait(&ctx, id, target)?;
                        }
                        let pipe = input.as_mut().ok_or_else(|| {
                            io::Error::other("Acción inesperada durante el dictado.")
                        })?;
                        writeln!(pipe, "{}", json!({"type":"approve"}))?;
                    }
                }
                Err(io::Error::other("El motor se cerró antes de responder."))
            };
            if let Err(error) = run() {
                publish(json!({"type":"error","text":error.to_string()}));
            }
        });
        Ok(session)
    }
}

struct Provider {
    id: &'static str,
    name: &'static str,
    model: String,
    key: String,
}

impl Provider {
    fn new(id: &'static str, name: &'static str, model: &str) -> Self {
        Self {
            id,
            name,
            model: model.into(),
            key: String::new(),
        }
    }
}

struct Connections {
    selected: usize,
    options: [Provider; 5],
    editing: bool,
}

impl Default for Connections {
    fn default() -> Self {
        Self {
            selected: 0,
            editing: false,
            options: [
                Provider::new("ollama", "Ollama", ""),
                Provider::new("chatgpt", "ChatGPT", ""),
                Provider::new("openai", "OpenAI API", "gpt-6.3-astra"),
                Provider::new("deepseek", "DeepSeek", "deepseek-flash"),
                Provider::new("anthropic", "Claude", "claude-sonnet-5-6"),
            ],
        }
    }
}

#[derive(Default)]
struct Panel {
    icon: Option<egui::TextureHandle>,
    connections: Connections,
    command: String,
    speech_language: usize,
    capture: bool,
    session: Option<Session>,
    approval: Option<String>,
    response: String,
    partial_start: Option<usize>,
    error: bool,
    focus: bool,
}

impl Panel {
    fn send(&mut self, ctx: &egui::Context, inspect: bool) {
        let text = if inspect {
            "Describe brevemente lo que se ve en la pantalla."
        } else {
            self.command.trim()
        };
        if self.session.is_some() || text.is_empty() {
            return;
        }
        let size = ctx.screen_rect().size();
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(egui::vec2(410., 380.)));
        if size.y < 420. {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(size.x, 460.)));
        }
        self.response.clear();
        self.partial_start = None;
        self.error = false;
        let provider = &self.connections.options[self.connections.selected];
        let mut request = prompt(text, self.capture || inspect, inspect);
        request["connection"] =
            json!({"provider":provider.id,"model":provider.model,"api_key":provider.key});
        match Session::start(ctx.clone(), request) {
            Ok(session) => {
                self.session = Some(session);
                if !inspect {
                    self.command.clear();
                }
            }
            Err(error) => {
                self.error = true;
                self.response = error.to_string();
            }
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Some(event) = self.session.as_ref().and_then(|s| s.events.try_recv().ok()) {
            let text = event["text"].as_str().unwrap_or_default();
            match event["type"].as_str() {
                Some("recording" | "transcribing") => {
                    if let Some(session) = self.session.as_mut() {
                        session.recording = event["type"] == "recording";
                    }
                    continue;
                }
                Some("transcript") => {
                    if !self.command.is_empty() {
                        self.command.push(' ');
                    }
                    self.command.push_str(text);
                    continue;
                }
                Some("approval") => self.approval = Some(text.to_owned()),
                Some("error" | "finished") => {
                    self.session = None;
                    self.approval = None;
                    self.focus = true;
                    self.error = event["type"] == "error";
                }
                Some("delta") => {
                    if self.partial_start.is_none() {
                        if !self.response.is_empty() {
                            self.response.push_str("\n\n");
                        }
                        self.partial_start = Some(self.response.len());
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    }
                    self.response.push_str(text);
                    continue;
                }
                Some("text") if self.partial_start.is_some() => {
                    if let Some(start) = self.partial_start.take() {
                        self.response.replace_range(start.., text);
                    }
                    continue;
                }
                Some("notice" | "text") => {}
                _ => continue,
            }
            if self.approval.is_none() && !text.is_empty() {
                if !self.response.is_empty() {
                    self.response.push_str("\n\n");
                }
                self.response.push_str(text);
            }
            if self.approval.is_some() || self.session.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
    }
}

fn primary(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(Color32::from_rgb(0, 102, 218))
            .corner_radius(9),
    )
    .clicked()
}

fn card(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(if ui.visuals().dark_mode {
            Color32::from_rgb(46, 47, 53)
        } else {
            Color32::WHITE
        })
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(14)
        .inner_margin(12)
}

impl eframe::App for Panel {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let busy = self.session.is_some();
        let dark = ctx.style().visuals.dark_mode;
        let secondary = if dark {
            Color32::from_gray(197)
        } else {
            Color32::from_gray(81)
        };
        let bg = if dark {
            Color32::from_rgb(32, 33, 38)
        } else {
            Color32::from_rgb(242, 244, 249)
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(18))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8., 12.);
                ui.spacing_mut().button_padding = egui::vec2(13., 8.);
                ui.horizontal(|ui| {
                    if let Some(icon) = &self.icon {
                        ui.image((icon.id(), egui::Vec2::splat(36.)));
                    }
                    ui.label(RichText::new("Deepdive").size(20.).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let status = if self.error {
                            "Error"
                        } else if self.approval.is_some() {
                            "Esperando confirmación"
                        } else if self.session.as_ref().is_some_and(|s|s.recording) {
                            "Grabando…"
                        } else if self.session.as_ref().is_some_and(|s|s.dictating) {
                            "Dictado local…"
                        } else if busy {
                            "Procesando…"
                        } else {
                            "Disponible"
                        };
                        ui.colored_label(secondary, status);
                        if busy && self.approval.is_none() {
                            ui.spinner();
                        } else {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::Vec2::splat(8.), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                4.,
                                if self.error {
                                    ui.visuals().error_fg_color
                                } else if busy {
                                    Color32::ORANGE
                                } else {
                                    Color32::from_rgb(32, 174, 108)
                                },
                            );
                        }
                    });
                });
                ui.add_enabled_ui(!busy, |ui| {
                    let connections = &mut self.connections;
                    ui.horizontal(|ui| {
                        let previous = connections.selected;
                        egui::ComboBox::from_id_salt("provider")
                            .width(173.)
                            .selected_text(connections.options[previous].name)
                            .show_ui(ui, |ui| {
                                for (index, provider) in connections.options.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut connections.selected,
                                        index,
                                        provider.name,
                                    );
                                }
                            });
                        if previous != connections.selected {
                            self.capture = false;
                            connections.editing = true;
                        }
                        if ui
                            .button(if connections.editing {
                                "Listo"
                            } else {
                                "Ajustes"
                            })
                            .clicked()
                        {
                            connections.editing = !connections.editing;
                        }
                    });
                    let mut logout = None;
                    if connections.editing {
                        let provider = &mut connections.options[connections.selected];
                        card(ui).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Modelo");
                                ui.add(
                                    egui::TextEdit::singleline(&mut provider.model)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(if provider.id == "chatgpt" {
                                            "Automático según tu plan"
                                        } else if provider.id == "ollama" {
                                            "Automático (.env)"
                                        } else {
                                            "ID"
                                        }),
                                );
                            });
                            if provider.id == "chatgpt" {
                                ui.horizontal(|ui| {
                                    if primary(ui, "Continuar con ChatGPT") {
                                        logout = Some(false);
                                    }
                                    if ui.button("Cerrar sesión").clicked() {
                                        logout = Some(true);
                                    }
                                });
                                ui.colored_label(
                                    secondary,
                                    "Las consultas usan tu plan de ChatGPT.",
                                );
                            } else if connections.selected != 0 {
                                ui.horizontal(|ui| {
                                    ui.label("Clave API");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut provider.key)
                                            .password(true)
                                            .id_salt(provider.id)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(match provider.id {
                                                "openai" => "OPENAI_API_KEY",
                                                "deepseek" => "DEEPSEEK_API_KEY",
                                                _ => "ANTHROPIC_API_KEY",
                                            }),
                                    );
                                });
                                ui.colored_label(
                                    secondary,
                                    "Clave temporal o variable de entorno.",
                                );
                            }
                        });
                    }
                    if let Some(logout) = logout {
                        self.capture = false;
                        self.response.clear();
                        self.partial_start = None;
                        self.error = false;
                        match Session::start(ctx.clone(), json!({"type":"account","logout":logout}))
                        {
                            Ok(session) => self.session = Some(session),
                            Err(e) => {
                                self.error = true;
                                self.response = e.to_string();
                            }
                        }
                    }
                    let cloud = connections.selected != 0;
                    let min_height = if connections.editing {
                        if busy || !self.response.is_empty() {
                            610.
                        } else {
                            455.
                        }
                    } else if busy || !self.response.is_empty() {
                        435.
                    } else {
                        300.
                    };
                    let min_height = min_height + 52.;
                    if ctx.screen_rect().height() < min_height {
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
                            ctx.screen_rect().width(),
                            min_height,
                        )));
                    }
                    card(ui).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(
                                &mut self.capture,
                                if cloud {
                                    "Enviar captura a la nube"
                                } else {
                                    "Incluir captura"
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(
                                            !cloud || self.capture,
                                            egui::Button::new("Inspeccionar"),
                                        )
                                        .on_hover_text(
                                            "Capturar una vez y describir sin ejecutar acciones",
                                        )
                                        .clicked()
                                    {
                                        self.send(ctx, true);
                                    }
                                },
                            );
                        });
                        ui.colored_label(
                            secondary,
                            if cloud && !self.capture {
                                "Solo texto. Activa la captura para inspeccionar."
                            } else if self.capture {
                                "Se incluirá una captura en cada orden."
                            } else {
                                "Solo texto. Inspeccionar captura la pantalla una vez."
                            },
                        );
                    });
                    card(ui).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let input = ui.add_sized(
                                [ui.available_width() - 85., 34.],
                                egui::TextEdit::singleline(&mut self.command)
                                    .frame(false)
                                    .vertical_align(egui::Align::Center)
                                    .hint_text(RichText::new("Escribe una orden").color(secondary)),
                            );
                            if self.focus && !busy {
                                input.request_focus();
                                self.focus = false;
                            }
                            let enter =
                                input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let enabled = !self.command.trim().is_empty();
                            if ui.add_enabled_ui(enabled, |ui| primary(ui, "Enviar")).inner || enter
                            {
                                self.send(ctx, false);
                            }
                        });
                    });
                    if !self.session.as_ref().is_some_and(|s|s.dictating) {
                        ui.horizontal(|ui| {
                            let languages = [("es","Español"),("en","English"),("pt","Português")];
                            egui::ComboBox::from_id_salt("speech_language")
                                .selected_text(languages[self.speech_language].1)
                                .show_ui(ui,|ui|{
                                    for (i,(_,name)) in languages.iter().enumerate() {
                                        ui.selectable_value(&mut self.speech_language,i,*name);
                                    }
                                });
                            if ui.button("Dictar con TinyASR").on_hover_text("Audio local · hasta 60 segundos").clicked() && self.session.is_none() {
                                self.response.clear();
                                self.partial_start=None;
                                self.error=false;
                                let request=json!({"type":"dictate","language":languages[self.speech_language].0});
                                match Session::start(ctx.clone(),request) {
                                    Ok(session)=>self.session=Some(session),
                                    Err(error)=>{self.error=true;self.response=error.to_string();}
                                }
                            }
                        });
                    }
                });
                if busy {
                    ui.horizontal(|ui| {
                        if let Some(session)=self.session.as_mut() && session.recording && primary(ui,"Terminar dictado") {
                            session.recording=false;
                            if let Some(mut pipe)=session.child.stdin.take(){let _=writeln!(pipe,"finish");}
                        }
                        if ui
                            .button(if self.approval.is_some() || self.session.as_ref().is_some_and(|s|s.dictating) {
                                "Cancelar"
                            } else {
                                "Detener"
                            })
                            .clicked()
                        {
                            self.session = None;
                            self.approval = None;
                            self.focus = true;
                            self.response.push_str("\nDetenido.");
                        }
                        if self.approval.is_some() && primary(ui, "Confirmar acción") {
                            self.approval = None;
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            let _ = self.session.as_ref().unwrap().approve.send(());
                        }
                    });
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(action) = &self.approval {
                            card(ui).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.strong("Acción propuesta");
                                ui.label(action);
                            });
                        }
                        if !self.response.is_empty() {
                            ui.horizontal(|ui| {
                                ui.strong(if self.error {
                                    "Error de Deepdive"
                                } else {
                                    "Respuesta"
                                });
                                if ui.small_button("Copiar").clicked() {
                                    ctx.copy_text(self.response.clone());
                                }
                            });
                            ui.label(&self.response);
                        }
                    });
            });
    }
}

pub fn run() -> eframe::Result {
    let logo = image::load_from_memory(include_bytes!("../../../../Assets/AppIcon.png"))
        .expect("Deepdive app icon")
        .thumbnail(128, 128)
        .to_rgba8();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([460., 352.])
            .with_min_inner_size([410., 352.])
            .with_icon(egui::IconData {
                rgba: logo.to_vec(),
                width: logo.width(),
                height: logo.height(),
            }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Deepdive",
        options,
        Box::new(move |cc| {
            // The tray owns the writer. Closing it also closes the panel and its session.
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            {
                let ctx = cc.egui_ctx.clone();
                thread::spawn(move || {
                    for line in io::stdin().lock().lines().map_while(Result::ok) {
                        if line == "focus" {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                        }
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                });
            }
            cc.egui_ctx.all_styles_mut(|style| {
                style
                    .text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
                style
                    .text_styles
                    .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
                let dark = style.visuals.dark_mode;
                style.visuals.widgets.noninteractive.fg_stroke.color = if dark {
                    Color32::from_gray(240)
                } else {
                    Color32::from_gray(32)
                };
                style.visuals.widgets.inactive.fg_stroke.color =
                    style.visuals.widgets.noninteractive.fg_stroke.color;
                style.visuals.widgets.inactive.corner_radius = 9.into();
                style.visuals.widgets.hovered.corner_radius = 9.into();
            });
            Ok(Box::new(Panel {
                icon: Some(cc.egui_ctx.load_texture(
                    "Deepdive",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [logo.width() as usize, logo.height() as usize],
                        logo.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                )),
                focus: true,
                ..Default::default()
            }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_screen_commands_allow_actions() {
        for (capture, inspect, read_only) in [
            (false, false, true),
            (true, true, true),
            (true, false, false),
        ] {
            let request = prompt("prueba", capture, inspect);
            assert_eq!(request["capture"], capture);
            assert_eq!(request["read_only"], read_only);
        }
    }
}
