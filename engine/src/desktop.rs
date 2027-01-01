// SPDX-License-Identifier: AGPL-3.0-only
use crate::Result;
use enigo::{Axis, Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};
use image::{
    RgbImage,
    imageops::{FilterType, crop_imm, resize},
};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    process::{Command, Stdio},
};

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Click { x: u16, y: u16 },
    Scroll { amount: i32 },
    Type { text: String },
}

impl Action {
    pub fn preview(&self) -> Result<String> {
        match self {
            Self::Click { x, y } if *x <= 999 && *y <= 999 => Ok(format!(
                "Hacer clic al {:.0}% del ancho y {:.0}% del alto de la pantalla principal.",
                f64::from(*x) / 10.0,
                f64::from(*y) / 10.0
            )),
            Self::Scroll { amount } if (1..=6).contains(&amount.abs_diff(0)) => Ok(format!(
                "Desplazar {} pasos hacia {}.",
                amount.abs_diff(0),
                if *amount > 0 { "abajo" } else { "arriba" }
            )),
            Self::Type { text }
                if !text.trim().is_empty()
                    && text.chars().count() <= 600
                    && !text.chars().any(char::is_control) =>
            {
                Ok(format!("Escribir en el campo activo: {text}"))
            }
            _ => Err("El modelo propuso una acción fuera de los límites permitidos.".into()),
        }
    }
}

#[cfg(target_os = "macos")]
fn capture_command(path: &Path) -> Command {
    let mut command = Command::new("/usr/sbin/screencapture");
    command.args(["-x", "-D", "1", "-t", "png"]).arg(path);
    command
}

#[cfg(target_os = "linux")]
fn capture_command(path: &Path) -> Command {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        let mut command = Command::new("grim");
        command.arg(path);
        command
    } else {
        let mut command = Command::new("import");
        command.args(["-window", "root"]).arg(path);
        command
    }
}

#[cfg(target_os = "windows")]
fn capture_command(path: &Path) -> Command {
    let mut command = Command::new("powershell.exe");
    command.env("DEEPDIVE_CAPTURE_PATH", path).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $r=[Windows.Forms.Screen]::PrimaryScreen.Bounds; \
         $b=[Drawing.Bitmap]::new($r.Width,$r.Height); \
         $g=[Drawing.Graphics]::FromImage($b); \
         $g.CopyFromScreen($r.Location,[Drawing.Point]::Empty,$r.Size); \
         $b.Save($env:DEEPDIVE_CAPTURE_PATH,[Drawing.Imaging.ImageFormat]::Png); \
         $g.Dispose(); $b.Dispose()",
    ]);
    command
}

pub fn capture() -> Result<RgbImage> {
    let folder = tempfile::tempdir()?;
    let image = folder.path().join("screen.png");
    let status = capture_command(&image)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        return Err("El sistema no permitió capturar la pantalla.".into());
    }
    Ok(image::open(image)?.to_rgb8())
}

fn comparison(image: &RgbImage, action: &Action) -> RgbImage {
    if let Action::Click { x, y } = action {
        let (w, h) = image.dimensions();
        let px = w * u32::from(*x) / 1000;
        let py = h * u32::from(*y) / 1000;
        let radius = (w.min(h) / 30).max(1);
        let x0 = px.saturating_sub(radius);
        let y0 = py.saturating_sub(radius);
        let crop = crop_imm(
            image,
            x0,
            y0,
            (px + radius).min(w) - x0,
            (py + radius).min(h) - y0,
        )
        .to_image();
        resize(&crop, 32, 24, FilterType::Triangle)
    } else {
        resize(image, 32, 24, FilterType::Triangle)
    }
}

pub fn execute(action: Action, before: &RgbImage) -> Result<()> {
    action.preview()?;
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Err("El control de escritorio en Linux requiere X11. En Wayland puedes consultar capturas con grim.".into());
    }
    let now = capture()?;
    if before.dimensions() != now.dimensions() {
        return Err("La pantalla cambió durante la confirmación. Vuelve a pedir la acción.".into());
    }
    let old = comparison(before, &action);
    let new = comparison(&now, &action);
    let difference: usize = old
        .as_raw()
        .iter()
        .zip(new.as_raw())
        .map(|(a, b)| usize::from(a.abs_diff(*b)))
        .sum();
    if difference > 12 * old.as_raw().len() {
        return Err("El área cambió desde la captura. Vuelve a pedir la acción.".into());
    }
    let mut input = Enigo::new(&Settings::default())?;
    match action {
        Action::Click { x, y } => {
            let (w, h) = input.main_display()?;
            if w <= 0
                || h <= 0
                || (f64::from(w) / f64::from(h) - f64::from(now.width()) / f64::from(now.height()))
                    .abs()
                    > 0.1
            {
                return Err(
                    "La captura y la pantalla principal no coinciden. El clic se ha cancelado."
                        .into(),
                );
            }
            input.move_mouse(
                w * i32::from(x) / 1000,
                h * i32::from(y) / 1000,
                Coordinate::Abs,
            )?;
            input.button(Button::Left, Direction::Click)?;
        }
        Action::Scroll { amount } => input.scroll(amount, Axis::Vertical)?,
        Action::Type { text } => input.text(&text)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_rejects_out_of_bounds_actions_and_control_characters() {
        assert!(Action::Click { x: 1000, y: 0 }.preview().is_err());
        assert!(Action::Scroll { amount: i32::MIN }.preview().is_err());
        assert!(
            Action::Type {
                text: "texto\n".into()
            }
            .preview()
            .is_err()
        );
        assert!(Action::Click { x: 999, y: 0 }.preview().is_ok());
    }

    #[test]
    fn screenshot_comparison_checks_the_clicked_region_at_screen_edges() {
        let before = RgbImage::from_pixel(100, 100, image::Rgb([0, 0, 0]));
        let after = RgbImage::from_pixel(100, 100, image::Rgb([255, 255, 255]));
        let action = Action::Click { x: 999, y: 999 };
        assert_ne!(comparison(&before, &action), comparison(&after, &action));
    }
}
