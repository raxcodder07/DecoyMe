//! Explicitly calibrated screen-region capture.
//!
//! Captures feed a suggestion flow or the opt-in auto-send flow after the user
//! starts monitoring and calibrates the target.
use image::{DynamicImage, ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use xcap::Monitor;

pub fn monitor_id(m: &Monitor) -> u32 {
    m.id().unwrap_or(0)
}

pub fn monitor_name(m: &Monitor) -> String {
    m.name().unwrap_or_default()
}

pub fn monitor_width(m: &Monitor) -> u32 {
    m.width().unwrap_or(0)
}

pub fn monitor_height(m: &Monitor) -> u32 {
    m.height().unwrap_or(0)
}

pub fn monitor_is_primary(m: &Monitor) -> bool {
    m.is_primary().unwrap_or(false)
}

pub fn monitor_scale_factor(m: &Monitor) -> f32 {
    m.scale_factor().unwrap_or(1.0)
}

pub fn monitor_x(m: &Monitor) -> i32 {
    m.x().unwrap_or(0)
}

pub fn monitor_y(m: &Monitor) -> i32 {
    m.y().unwrap_or(0)
}

pub fn monitor_capture_image(m: &Monitor) -> Result<image::RgbaImage, xcap::XCapError> {
    m.capture_image()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    pub monitor_id: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub screen_width: u32,
    pub screen_height: u32,
    #[serde(default)]
    pub input_x: Option<u32>,
    #[serde(default)]
    pub input_y: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenPreview {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    pub monitor_id: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

pub fn displays() -> Result<Vec<DisplayInfo>, String> {
    let monitors = Monitor::all().map_err(|e| format!("Failed to enumerate displays: {e}"))?;
    Ok(monitors
        .into_iter()
        .map(|monitor| DisplayInfo {
            id: monitor_id(&monitor),
            name: monitor_name(&monitor),
            width: monitor_width(&monitor),
            height: monitor_height(&monitor),
            is_primary: monitor_is_primary(&monitor),
        })
        .collect())
}

pub fn primary_monitor() -> Result<Monitor, String> {
    let monitors = Monitor::all().map_err(|e| format!("Failed to enumerate displays: {e}"))?;
    monitors
        .into_iter()
        .find(|m| monitor_is_primary(m))
        .or_else(|| monitors.into_iter().next())
        .ok_or_else(|| "No display is available for screen capture.".to_string())
}

pub fn preview(target_monitor_id: Option<u32>) -> Result<ScreenPreview, String> {
    let monitors = Monitor::all().map_err(|e| format!("Failed to enumerate displays: {e}"))?;
    let monitor = match target_monitor_id {
        Some(id) => monitors
            .into_iter()
            .find(|monitor| monitor_id(monitor) == id)
            .ok_or_else(|| {
                "The selected display is no longer connected. Choose another display.".to_string()
            })?,
        None => monitors
            .into_iter()
            .find(|m| monitor_is_primary(m))
            .or_else(|| monitors.into_iter().next())
            .ok_or_else(|| "No display is available for screen capture.".to_string())?,
    };
    let image = monitor_capture_image(&monitor).map_err(|e| format!("Screen capture failed: {e}"))?;
    Ok(ScreenPreview {
        data_url: png_data_url(&image)?,
        width: image.width(),
        height: image.height(),
        monitor_id: monitor_id(&monitor),
    })
}

pub fn capture_region(calibration: &Calibration) -> Result<DynamicImage, String> {
    let monitors = Monitor::all().map_err(|e| format!("Failed to enumerate displays: {e}"))?;
    let monitor = monitors
        .into_iter()
        .find(|m| monitor_id(m) == calibration.monitor_id)
        .ok_or_else(|| {
            "The calibrated display is no longer connected. Calibrate again.".to_string()
        })?;
    let screen = monitor_capture_image(&monitor).map_err(|e| format!("Screen capture failed: {e}"))?;
    validate(calibration, screen.width(), screen.height())?;
    let crop = image::imageops::crop_imm(
        &screen,
        calibration.x,
        calibration.y,
        calibration.width,
        calibration.height,
    )
    .to_image();
    Ok(DynamicImage::ImageRgba8(crop))
}

pub fn validate(c: &Calibration, screen_width: u32, screen_height: u32) -> Result<(), String> {
    const MIN_WIDTH: u32 = 60;
    const MIN_HEIGHT: u32 = 30;
    if c.width < MIN_WIDTH || c.height < MIN_HEIGHT {
        return Err(format!("Select a region at least {} × {} pixels.", MIN_WIDTH, MIN_HEIGHT));
    }
    if c.x.saturating_add(c.width) > screen_width || c.y.saturating_add(c.height) > screen_height {
        return Err("The selected region is outside the display. Calibrate again.".into());
    }
    // Allow composer position outside the region (for chat layouts where composer is below/beside messages)
    match (c.input_x, c.input_y) {
        (Some(x), Some(y)) => {
            if x >= screen_width || y >= screen_height {
                return Err("Click position is outside the display. Choose a point on the screen.".into());
            }
        }
        (None, None) => {}
        _ => return Err("Both input coordinates must be provided together.".into()),
    }
    Ok(())
}

pub fn png_data_url(image: &RgbaImage) -> Result<String, String> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|e| format!("Could not encode screen preview: {e}"))?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::encode(bytes.into_inner())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection() -> Calibration {
        Calibration {
            monitor_id: 1,
            x: 10,
            y: 20,
            width: 100,
            height: 50,
            screen_width: 800,
            screen_height: 600,
            input_x: None,
            input_y: None,
        }
    }

    #[test]
    fn rejects_tiny_regions() {
        let mut c = selection();
        c.width = 20;
        assert!(validate(&c, 800, 600).is_err());
    }

    #[test]
    fn rejects_selections_outside_the_display() {
        let mut c = selection();
        c.x = 790;
        assert!(validate(&c, 800, 600).is_err());
    }

    #[test]
    fn accepts_valid_region() {
        assert!(validate(&selection(), 800, 600).is_ok());
    }
}