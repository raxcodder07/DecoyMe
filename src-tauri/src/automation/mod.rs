//! Explicitly calibrated desktop input. Automatic sending is opt-in and only
//! used during a session the user started from the notch.
use crate::monitor::Calibration;
use enigo::{Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

pub fn send_reply(
    calibration: &Calibration,
    text: &str,
    running: &AtomicBool,
) -> Result<bool, String> {
    if text.trim().is_empty() || text.len() > 2000 {
        return Err("Reply is empty or exceeds the 2,000 character safety limit.".into());
    }

    let input_x = calibration
        .input_x
        .ok_or_else(|| "Mark the chat composer position in Settings → Calibration.".to_string())?;
    let input_y = calibration
        .input_y
        .ok_or_else(|| "Mark the chat composer position in Settings → Calibration.".to_string())?;
    let monitors = xcap::Monitor::all().map_err(|e| format!("Failed to get monitors: {e}"))?;
    let monitor = monitors
        .into_iter()
        .find(|m| m.id().ok() == Some(calibration.monitor_id))
        .ok_or_else(|| "The calibrated display is no longer connected.".to_string())?;
    let scale = monitor.scale_factor().ok().unwrap_or(1.0);
    let monitor_x = monitor.x().ok().unwrap_or(0);
    let monitor_y = monitor.y().ok().unwrap_or(0);
    let x = ((monitor_x as f32 * scale) as i32) + input_x as i32;
    let y = ((monitor_y as f32 * scale) as i32) + input_y as i32;

    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Could not access the clipboard: {e}"))?;
    let previous_clipboard = clipboard.get_text().ok();
    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| format!("Desktop input is unavailable: {e}"))?;
    clipboard
        .set_text(text.to_owned())
        .map_err(|e| format!("Could not stage the reply in the clipboard: {e}"))?;
    let result: Result<bool, String> = (|| {
        if !running.load(Ordering::SeqCst) {
            return Ok(false);
        }
        enigo
            .move_mouse(x, y, Coordinate::Abs)
            .map_err(|e| e.to_string())?;
        enigo
            .button(Button::Left, Direction::Click)
            .map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_millis(100));
        enigo
            .key(Key::Control, Direction::Press)
            .map_err(|e| e.to_string())?;
        if !running.load(Ordering::SeqCst) {
            let _ = enigo.key(Key::Control, Direction::Release);
            return Ok(false);
        }
        let paste = enigo
            .key(Key::Unicode('v'), Direction::Click)
            .map_err(|e| e.to_string());
        let release = enigo
            .key(Key::Control, Direction::Release)
            .map_err(|e| e.to_string());
        paste?;
        release?;
        thread::sleep(Duration::from_millis(400));
        if !running.load(Ordering::SeqCst) {
            return Ok(false);
        }
        enigo
            .key(Key::Return, Direction::Click)
            .map_err(|e| e.to_string())?;
        Ok(true)
    })();

    // Clipboard restoration is best-effort: some desktop environments deny reads.
    if let Some(previous) = previous_clipboard {
        let _ = clipboard.set_text(previous);
    }
    result.map_err(|e| format!("Could not send the reply: {e}"))
}