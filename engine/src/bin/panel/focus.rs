// SPDX-License-Identifier: AGPL-3.0-only
use eframe::egui;
use std::{
    io, thread,
    time::{Duration, Instant},
};

#[cfg(target_os = "windows")]
pub fn current(_: &egui::Context) -> Option<usize> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
    }
    // The handle is an opaque identifier. Never dereference or close it.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_null()).then_some(window as usize)
}

#[cfg(target_os = "linux")]
pub fn current(ctx: &egui::Context) -> Option<usize> {
    use x11rb::protocol::xproto::ConnectionExt;
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // Wayland only exposes our own focus. Input injection is disabled.
        return Some(ctx.input(|i| usize::from(i.focused)));
    }
    let (connection, _) = x11rb::connect(None).ok()?;
    let window = connection.get_input_focus().ok()?.reply().ok()?.focus;
    (window > 1).then_some(window as usize)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn current(ctx: &egui::Context) -> Option<usize> {
    Some(ctx.input(|i| usize::from(i.focused)))
}

pub fn wait(ctx: &egui::Context, panel: usize, target: Option<usize>) -> io::Result<usize> {
    let deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < deadline {
        if let Some(window) = current(ctx)
            && window != panel
            && target.is_none_or(|id| id == window)
        {
            return Ok(window);
        }
        ctx.request_repaint();
        thread::sleep(Duration::from_millis(15));
    }
    Err(io::Error::other(
        "No se pudo recuperar el foco de la ventana. Vuelve a intentarlo.",
    ))
}
