// SPDX-License-Identifier: AGPL-3.0-only
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod panel;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn main() -> eframe::Result {
    panel::run()
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod desktop {
    use std::{
        io::Write,
        process::{Child, Command, Stdio},
    };
    use tray_icon::{
        Icon, TrayIcon, TrayIconBuilder,
        menu::{Menu, MenuEvent, MenuItem},
    };

    pub struct Tray {
        _icon: TrayIcon,
        ask: MenuItem,
        quit: MenuItem,
        panel: Option<Child>,
    }

    impl Tray {
        pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
            let menu = Menu::new();
            let ask = MenuItem::new("Dar una orden…", true, None);
            let quit = MenuItem::new("Salir", true, None);
            menu.append(&ask)?;
            menu.append(&quit)?;
            let logo = image::load_from_memory(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../Assets/AppIcon.png"
            )))?
            .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
            let icon = TrayIconBuilder::new()
                .with_tooltip("Deepdive")
                .with_menu(Box::new(menu))
                .with_icon(Icon::from_rgba(logo.into_raw(), 32, 32)?)
                .build()?;
            Ok(Self {
                _icon: icon,
                ask,
                quit,
                panel: None,
            })
        }

        // Return true when the host event loop should exit.
        pub fn handle(&mut self, event: MenuEvent) -> bool {
            if &event.id == self.quit.id() {
                return true;
            }
            if &event.id == self.ask.id() {
                if let Err(error) = self.open() {
                    dialog(&error.to_string());
                }
            }
            false
        }

        fn open(&mut self) -> std::io::Result<()> {
            if let Some(child) = &mut self.panel {
                if child.try_wait()?.is_none() {
                    return child.stdin.as_mut().unwrap().write_all(b"focus\n");
                }
            }
            self.panel = Some(
                Command::new(std::env::current_exe()?)
                    .arg("--panel")
                    .stdin(Stdio::piped())
                    .spawn()?,
            );
            Ok(())
        }
    }

    #[cfg(target_os = "linux")]
    pub fn dialog(text: &str) {
        let _ = Command::new("zenity")
            .args(["--error", "--no-markup", "--title=Deepdive", "--text", text])
            .status();
    }

    #[cfg(target_os = "windows")]
    pub fn dialog(text: &str) {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("powershell.exe").creation_flags(0x08000000)
            .env("DEEPDIVE_DIALOG", text)
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show($env:DEEPDIVE_DIALOG,'Deepdive')"])
            .status();
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--panel")) {
        if let Err(error) = panel::run() {
            desktop::dialog(&error.to_string());
            return Err(error.into());
        }
        return Ok(());
    }
    tray()
}

#[cfg(target_os = "linux")]
fn tray() -> Result<(), Box<dyn std::error::Error>> {
    let mut tray = desktop::Tray::new()?;
    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().recv() {
        if tray.handle(event) {
            break;
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn tray() -> Result<(), Box<dyn std::error::Error>> {
    use tray_icon::menu::MenuEvent;
    use winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        window::WindowId,
    };

    #[derive(Default)]
    struct App(Option<desktop::Tray>);
    impl ApplicationHandler<MenuEvent> for App {
        fn resumed(&mut self, events: &ActiveEventLoop) {
            if self.0.is_none() {
                match desktop::Tray::new() {
                    Ok(tray) => self.0 = Some(tray),
                    Err(error) => {
                        desktop::dialog(&error.to_string());
                        events.exit();
                    }
                }
            }
        }

        fn user_event(&mut self, events: &ActiveEventLoop, event: MenuEvent) {
            if self.0.as_mut().is_some_and(|tray| tray.handle(event)) {
                events.exit();
            }
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
    let events = EventLoop::<MenuEvent>::with_user_event().build()?;
    let proxy = events.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
        let _ = proxy.send_event(event);
    })));
    events.run_app(&mut App::default())?;
    Ok(())
}
