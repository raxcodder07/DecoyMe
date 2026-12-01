use std::sync::Arc;
use std::{collections::VecDeque, sync::atomic::Ordering};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{
    config::{self, AppConfig},
    llm, RuntimeState,
};

#[tauri::command]
pub fn load_config(app: AppHandle) -> Result<Option<AppConfig>, String> {
    config::load(&app)
}

#[tauri::command]
pub fn save_config(app: AppHandle, config: AppConfig) -> Result<(), String> {
    config::save(&app, &config)?;
    if let Some(setup) = app.get_webview_window("setup") {
        setup.hide().map_err(|e| e.to_string())?;
    }
    let main_visible = app
        .get_webview_window("main")
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    if !main_visible {
        let notch = app
            .get_webview_window("notch")
            .or_else(|| crate::create_notch_window(&app).ok());
        if let Some(notch) = notch {
            place_notch(&notch).map_err(|e| e.to_string())?;
            notch.show().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn test_connection(config: AppConfig) -> Result<u64, String> {
    let started = std::time::Instant::now();
    llm::test_connection(&config).await?;
    Ok(started.elapsed().as_millis().min(u64::MAX as u128) as u64)
}

#[tauri::command]
pub async fn list_provider_models(config: AppConfig) -> Result<Vec<String>, String> {
    llm::list_models(&config).await
}

#[tauri::command]
pub fn list_displays() -> Result<Vec<crate::monitor::DisplayInfo>, String> {
    crate::monitor::displays()
}

#[tauri::command]
pub fn select_monitor(app: AppHandle, monitor_id: u32) -> Result<(), String> {
    let available = xcap::Monitor::all().map_err(|e| format!("Failed to get monitors: {e}"))?;
    if !available.iter().any(|monitor| crate::monitor::monitor_id(monitor) == monitor_id) {
        return Err("The selected display is no longer connected.".into());
    }
    if let Some(mut config) = config::load(&app)? {
        config.monitor_id = Some(monitor_id);
        config::save(&app, &config)?;
    }
    Ok(())
}

#[tauri::command]
pub fn capture_screen_preview(
    app: AppHandle,
    monitor_id: Option<u32>,
) -> Result<crate::monitor::ScreenPreview, String> {
    let main = app.get_webview_window("main");
    let notch = app.get_webview_window("notch");
    let main_was_visible = main
        .as_ref()
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    let notch_was_visible = notch
        .as_ref()
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    if let Some(window) = &main {
        let _ = window.hide();
    }
    if let Some(window) = &notch {
        let _ = window.hide();
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    let result = crate::monitor::preview(monitor_id);
    if main_was_visible {
        if let Some(window) = &main {
            let _ = window.show();
        }
    } else if notch_was_visible {
        if let Some(window) = &notch {
            let _ = window.show();
        }
    }
    result
}

#[tauri::command]
pub async fn detect_chat_region(
    app: AppHandle,
    data_url: String,
    width: u32,
    height: u32,
    monitor_id: u32,
) -> Result<Option<crate::monitor::Calibration>, String> {
    let mut config = config::load(&app)?.ok_or_else(|| {
        "Save and test your vision model before auto-detecting a chat region.".to_string()
    })?;
    let calibration =
        llm::locate_chat_region(&config, &data_url, width, height, monitor_id).await?;
    if let Some(calibration) = &calibration {
        config::save_calibration(&app, calibration)?;
        config.monitor_id = Some(calibration.monitor_id);
        config::save(&app, &config)?;
    }
    Ok(calibration)
}

#[tauri::command]
pub fn desktop_guidance() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let wayland = session.eq_ignore_ascii_case("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if wayland {
            return Some(
                "Wayland detected. Screen capture requires explicit permission.\n\n\
                To fix 'Screenshot failed or canceled':\n\
                1. Open Settings → Privacy & Security → Screen Recording\n\
                2. Enable 'DecoyMe' (or allow Screen Recording globally)\n\
                3. Restart DecoyMe\n\n\
                If DecoyMe isn't listed, click 'Auto-detect vision and capture screen' \
                in Calibration — a system portal dialog will appear. Click Allow → select screen → Share.\n\n\
                Requires: PipeWire + xdg-desktop-portal (install xdg-desktop-portal-gtk if missing).\n\
                Alternative: Log into an X11 session (Gear icon at login screen → Ubuntu on Xorg).".into()
            );
        }
    }
    None
}

#[tauri::command]
pub fn check_permissions() -> Result<PermissionStatus, String> {
    #[cfg(target_os = "linux")]
    {
        let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let wayland = session.eq_ignore_ascii_case("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if wayland {
            // Check if PipeWire is running
            let pipewire = std::process::Command::new("systemctl")
                .args(["--user", "is-active", "pipewire"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);

            // Check if portal is available
            let portal = std::process::Command::new("which")
                .arg("xdg-desktop-portal")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);

            return Ok(PermissionStatus {
                platform: "linux".into(),
                wayland: true,
                screen_capture: PermissionInfo {
                    required: true,
                    granted: false, // Can't detect reliably, assume not granted
                    description: "Screen Recording permission via GNOME Settings or XDG Desktop Portal".into(),
                    settings_url: Some("gnome-control-center privacy".into()),
                },
                input_automation: PermissionInfo {
                    required: true,
                    granted: false,
                    description: "Input automation may require X11/XWayland on Wayland".into(),
                    settings_url: None,
                },
                pipewire_running: pipewire,
                portal_available: portal,
            });
        } else {
            // X11 - no special permissions needed
            return Ok(PermissionStatus {
                platform: "linux".into(),
                wayland: false,
                screen_capture: PermissionInfo {
                    required: false,
                    granted: true,
                    description: "X11 screen capture works without special permissions".into(),
                    settings_url: None,
                },
                input_automation: PermissionInfo {
                    required: false,
                    granted: true,
                    description: "X11 input automation works without special permissions".into(),
                    settings_url: None,
                },
                pipewire_running: false,
                portal_available: false,
            });
        }
    }
    #[cfg(target_os = "windows")]
    {
        // Windows - check if running as admin for global hooks
        let is_admin = is_elevated().unwrap_or(false);
        return Ok(PermissionStatus {
            platform: "windows".into(),
            wayland: false,
            screen_capture: PermissionInfo {
                required: true,
                granted: true, // Windows screen capture works by default
                description: "Screen capture works by default on Windows".into(),
                settings_url: None,
            },
            input_automation: PermissionInfo {
                required: true,
                granted: is_admin,
                description: if is_admin {
                    "Input automation works (running as administrator)".into()
                } else {
                    "Input automation may require administrator privileges for global hooks".into()
                },
                settings_url: Some("ms-settings:privacy".into()),
            },
            pipewire_running: false,
            portal_available: false,
        });
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        return Ok(PermissionStatus {
            platform: "unknown".into(),
            wayland: false,
            screen_capture: PermissionInfo {
                required: false,
                granted: true,
                description: "Platform not specifically handled".into(),
                settings_url: None,
            },
            input_automation: PermissionInfo {
                required: false,
                granted: true,
                description: "Platform not specifically handled".into(),
                settings_url: None,
            },
            pipewire_running: false,
            portal_available: false,
        });
    }
}

#[tauri::command]
pub fn open_system_settings(section: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        match section.as_str() {
            "screen_capture" => {
                std::process::Command::new("gnome-control-center")
                    .arg("privacy")
                    .spawn()
                    .map_err(|e| format!("Failed to open GNOME Settings: {e}"))?;
            }
            "input_automation" => {
                // On Linux, input automation usually works without special settings
                // but we can open keyboard settings
                std::process::Command::new("gnome-control-center")
                    .arg("keyboard")
                    .spawn()
                    .map_err(|e| format!("Failed to open GNOME Settings: {e}"))?;
            }
            "pipewire" => {
                std::process::Command::new("systemctl")
                    .args(["--user", "start", "pipewire"])
                    .spawn()
                    .map_err(|e| format!("Failed to start PipeWire: {e}"))?;
            }
            _ => return Err("Unknown setting section".into()),
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        match section.as_str() {
            "screen_capture" => {
                // Windows screen capture works by default, no settings needed
                std::process::Command::new("cmd")
                    .args(["/C", "start", "ms-settings:privacy"])
                    .spawn()
                    .map_err(|e| format!("Failed to open Windows Settings: {e}"))?;
            }
            "input_automation" => {
                std::process::Command::new("cmd")
                    .args(["/C", "start", "ms-settings:privacy"])
                    .spawn()
                    .map_err(|e| format!("Failed to open Windows Settings: {e}"))?;
            }
            _ => return Err("Unknown setting section".into()),
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err("Unsupported platform".into())
    }
}

#[tauri::command]
pub fn start_pipewire() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("systemctl")
            .args(["--user", "start", "pipewire"])
            .spawn()
            .map_err(|e| format!("Failed to start PipeWire: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("PipeWire is only available on Linux".into())
    }
}

#[derive(serde::Serialize)]
pub struct PermissionStatus {
    pub platform: String,
    pub wayland: bool,
    pub screen_capture: PermissionInfo,
    pub input_automation: PermissionInfo,
    pub pipewire_running: bool,
    pub portal_available: bool,
}

#[derive(serde::Serialize)]
pub struct PermissionInfo {
    pub required: bool,
    pub granted: bool,
    pub description: String,
    pub settings_url: Option<String>,
}

#[cfg(target_os = "windows")]
fn is_elevated() -> Result<bool, String> {
    use std::process::Command;
    let output = Command::new("net")
        .args(["session"])
        .output()
        .map_err(|e| format!("Failed to check elevation: {e}"))?;
    Ok(output.status.success())
}

#[tauri::command]
pub fn save_screen_calibration(
    app: AppHandle,
    calibration: crate::monitor::Calibration,
) -> Result<(), String> {
    config::save_calibration(&app, &calibration)?;
    if let Some(mut config) = config::load(&app)? {
        config.monitor_id = Some(calibration.monitor_id);
        config::save(&app, &config)?;
    }
    Ok(())
}

#[tauri::command]
pub fn load_screen_calibration(
    app: AppHandle,
    monitor_id: u32,
) -> Result<Option<crate::monitor::Calibration>, String> {
    config::load_calibration(&app, monitor_id)
}

#[tauri::command]
pub fn set_notch_expanded(app: AppHandle, expanded: bool) -> Result<(), String> {
    let notch = app
        .get_webview_window("notch")
        .or_else(|| crate::create_notch_window(&app).ok())
        .ok_or_else(|| "Floating notch window is unavailable.".to_string())?;

    // Get monitor to check orientation
    let (width, height) = if let Some(monitor) = notch.primary_monitor().ok().flatten() {
        let monitor_size = monitor.size();
        let is_portrait = monitor_size.height > monitor_size.width;
        let notch_width = if is_portrait { 340.0 } else { 390.0 };
        let expanded_height = if is_portrait { 170.0 } else { 190.0 };
        (notch_width, if expanded { expanded_height } else { 60.0 })
    } else {
        (390.0, if expanded { 190.0 } else { 60.0 })
    };

    notch
        .set_size(LogicalSize::new(width, height))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn start_monitor(app: AppHandle, state: State<'_, RuntimeState>) -> Result<(), String> {
    start_monitor_inner(app, state.monitoring.clone())
}

fn start_monitor_inner(
    app: AppHandle,
    monitoring: Arc<std::sync::atomic::AtomicBool>,
) -> Result<(), String> {
    if monitoring.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let config = match config::load(&app) {
        Ok(Some(config)) => config,
        Ok(None) => {
            monitoring.store(false, Ordering::SeqCst);
            return Err("Save and test your AI provider settings before starting.".into());
        }
        Err(error) => {
            monitoring.store(false, Ordering::SeqCst);
            return Err(error);
        }
    };
    let monitor_id = match config.monitor_id {
        Some(id) => id,
        None => match crate::monitor::primary_monitor() {
            Ok(monitor) => crate::monitor::monitor_id(&monitor),
            Err(error) => {
                monitoring.store(false, Ordering::SeqCst);
                return Err(error);
            }
        },
    };
    let calibration = match config::load_calibration(&app, monitor_id) {
        Ok(Some(calibration)) => calibration,
        Ok(None) => {
            monitoring.store(false, Ordering::SeqCst);
            return Err(
                "Select and save a chat region in Settings → Calibration before starting.".into(),
            );
        }
        Err(error) => {
            monitoring.store(false, Ordering::SeqCst);
            return Err(error);
        }
    };
    if config.auto_send && (calibration.input_x.is_none() || calibration.input_y.is_none()) {
        monitoring.store(false, Ordering::SeqCst);
        return Err(
            "Mark the chat composer position in Settings → Calibration before enabling auto-send."
                .into(),
        );
    }
    let running = monitoring;
    tauri::async_runtime::spawn(async move {
        let _ = app.emit(
            "decoyme-status",
            if config.auto_send {
                "Monitoring the selected region. Auto-send is on."
            } else {
                "Monitoring the selected region. Replies are suggestions only."
            },
        );
        let mut previous = None;
        let mut recent_replies: VecDeque<String> = VecDeque::with_capacity(8);
        let mut last_model_call: Option<std::time::Instant> = None;
        while running.load(Ordering::SeqCst) {
            let result = (|| {
                let region = crate::monitor::capture_region(&calibration)?;
                let digest = crate::vision::region_digest(&region);
                Ok::<_, String>((region, digest))
            })();
            match result {
                Ok((region, digest))
                    if previous.is_none()
                        || crate::vision::changed(previous.as_ref().unwrap(), &digest) =>
                {
                    if last_model_call
                        .is_some_and(|last| last.elapsed() < std::time::Duration::from_secs(6))
                    {
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        continue;
                    }
                    previous = Some(digest);
                    let region = region.thumbnail(1280, 720);
                    let mut png = std::io::Cursor::new(Vec::new());
                    if let Err(error) = region.write_to(&mut png, image::ImageFormat::Png) {
                        let _ = app.emit(
                            "decoyme-status",
                            format!("Could not prepare screen region: {error}"),
                        );
                    } else {
                        last_model_call = Some(std::time::Instant::now());
                        let image_url =
                            format!("data:image/png;base64,{}", base64::encode(png.into_inner()));
                        let history: Vec<String> = recent_replies.iter().cloned().collect();
                        let analysis = llm::analyze_region(&config, &image_url, &history);
                        tokio::pin!(analysis);
                        let analyzed = tokio::select! {
                            result = &mut analysis => Some(result),
                            _ = wait_until_stopped(running.clone()) => None,
                        };
                        let Some(analyzed) = analyzed else {
                            break;
                        };
                        match analyzed {
                            Ok(decision) => {
                                if decision.new_incoming_message
                                    && decision.should_reply
                                    && !decision.needs_human_attention
                                {
                                    if config.auto_send {
                                        if contains_local_dev_details(&decision.reply_text) {
                                            running.store(false, Ordering::SeqCst);
                                            let reason = "Generated reply contains a local path or development command. Review the chat context and selected region before restarting.";
                                            let _ = app.emit("decoyme-human-attention", reason);
                                            let _ = app.emit("decoyme-status", "Auto-send paused: reply contains local development details.");
                                        } else {
                                            let _ = app.emit("decoyme-status", "Preparing a reply…");
                                            tokio::select! {
                                                _ = tokio::time::sleep(std::time::Duration::from_millis(config.typing_delay_ms)) => {},
                                                _ = wait_until_stopped(running.clone()) => break,
                                            }
                                            if !running.load(Ordering::SeqCst) {
                                                break;
                                            }
                                            match crate::automation::send_reply(
                                                &calibration,
                                                &decision.reply_text,
                                                running.as_ref(),
                                            ) {
                                                Ok(true) => {
                                                    recent_replies
                                                        .push_back(decision.reply_text.clone());
                                                    while recent_replies.len() > 8 {
                                                        recent_replies.pop_front();
                                                    }
                                                    let _ = app
                                                        .emit("decoyme-reply-sent", decision.clone());
                                                    let _ = app.emit("decoyme-status", "Reply sent.");
                                                    tokio::time::sleep(
                                                        std::time::Duration::from_millis(800),
                                                    )
                                                    .await;
                                                    if let Ok(after_send) =
                                                        crate::monitor::capture_region(&calibration)
                                                    {
                                                        previous = Some(crate::vision::region_digest(
                                                            &after_send,
                                                        ));
                                                    }
                                                }
                                                Ok(false) => {}
                                                Err(error) => {
                                                    let _ = app.emit(
                                                        "decoyme-status",
                                                        format!("Auto-send paused: {error}"),
                                                    );
                                                    running.store(false, Ordering::SeqCst);
                                                }
                                            }
                                        }
                                    } else {
                                        let _ = app.emit("decoyme-suggestion", decision);
                                    }
                                } else if decision.needs_human_attention {
                                    running.store(false, Ordering::SeqCst);
                                    let _ = app
                                        .emit("decoyme-human-attention", decision.reason.clone());
                                    let _ = app.emit(
                                        "decoyme-status",
                                        format!("Paused for human attention: {}", decision.reason),
                                    );
                                }
                            }
                            Err(error) => {
                                let _ = app.emit("decoyme-status", error);
                            }
                        }
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    let _ = app.emit("decoyme-status", error);
                    running.store(false, Ordering::SeqCst);
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        }
        let _ = app.emit("decoyme-stopped", ());
    });
    Ok(())
}

#[tauri::command]
pub fn stop_monitor(state: State<'_, RuntimeState>) {
    state.monitoring.store(false, Ordering::SeqCst);
}

async fn wait_until_stopped(running: Arc<std::sync::atomic::AtomicBool>) {
    while running.load(Ordering::SeqCst) {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

fn contains_local_dev_details(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "/home/",
        "/users/",
        "\\users\\",
        "npm run tauri dev",
        "cargo tauri dev",
        "cargo run --",
        "npm run dev",
        "bun run dev",
    ]
    .iter()
    .any(|marker| text.contains(marker))
}

#[tauri::command]
pub fn is_monitoring(state: State<'_, RuntimeState>) -> bool {
    state.monitoring.load(Ordering::SeqCst)
}

#[tauri::command]
pub fn emergency_shortcut(state: State<'_, RuntimeState>) -> String {
    state
        .emergency_shortcut
        .lock()
        .map(|shortcut| shortcut.clone())
        .unwrap_or_else(|_| "Unavailable".to_string())
}

#[tauri::command]
pub fn copy_reply_to_clipboard(text: String) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 2000 {
        return Err("Reply is empty or exceeds the 2,000 character safety limit.".into());
    }
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| format!("Could not open the system clipboard: {e}"))?;
    clipboard
        .set_text(text)
        .map_err(|e| format!("Could not copy reply to clipboard: {e}"))
}

#[tauri::command]
pub fn open_main(app: AppHandle, tab: String) -> Result<(), String> {
    let url = format!("index.html?view=main&tab={}", url_encode(&tab));
    if let Some(notch) = app.get_webview_window("notch") {
        notch.hide().map_err(|e| e.to_string())?;
    }
    match app.get_webview_window("main") {
        Some(w) => {
            // `navigate` needs an absolute URL. Parsing `index.html?...` as a
            // URL fails on subsequent opens, making the notch controls appear
            // dead after the main window has been created once.
            let target = w
                .url()
                .map_err(|e| e.to_string())?
                .join(&url)
                .map_err(|e| e.to_string())?;
            w.navigate(target).map_err(|e| e.to_string())?;
            w.show().map_err(|e| e.to_string())?;
            w.set_focus().map_err(|e| e.to_string())?;
        }
        None => {
            WebviewWindowBuilder::new(&app, "main", WebviewUrl::App(url.into()))
                .title("DecoyMe")
                .inner_size(480.0, 620.0)
                .resizable(false)
                .center()
                .build()
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn return_to_notch(app: AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        main.hide().map_err(|e| e.to_string())?;
    }
    let notch = app
        .get_webview_window("notch")
        .or_else(|| crate::create_notch_window(&app).ok())
        .ok_or_else(|| "Floating notch window is unavailable.".to_string())?;
    place_notch(&notch).map_err(|e| e.to_string())?;
    notch.show().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn place_notch(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.primary_monitor().ok().flatten() {
        let scale = monitor.scale_factor();
        let monitor_size = monitor.size();
        let monitor_position = monitor.position();

        // Adapt notch width for portrait mode (tall/narrow screens)
        let is_portrait = monitor_size.height > monitor_size.width;
        let notch_width = if is_portrait { 340.0 } else { 390.0 };
        let notch_height = 60.0;

        window.set_size(LogicalSize::new(notch_width, notch_height))?;

        let width = (notch_width * scale) as i32;
        let x = monitor_position.x + ((monitor_size.width as i32 - width) / 2).max(0);
        let y = monitor_position.y + (8.0 * scale) as i32;

        // Some Linux Wayland compositors intentionally ignore app-requested
        // placement. Keep startup healthy there and use the compositor's position.
        let _ = window.set_position(PhysicalPosition::new(x, y));
    } else {
        window.set_size(LogicalSize::new(390.0, 60.0))?;
    }
    Ok(())
}

fn url_encode(s: &str) -> String {
    s.replace(' ', "%20")
}

pub fn install_tray(app: &mut tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::TrayIconBuilder;
    let show = MenuItem::with_id(app, "show", "Show Notch", true, None::<&str>)?;
    let monitor = MenuItem::with_id(
        app,
        "monitor",
        "Start / Stop Monitoring",
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(app, "settings", "Open Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DecoyMe", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &monitor, &settings, &quit])?;
    TrayIconBuilder::new()
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                let _ = return_to_notch(app.clone());
            }
            "monitor" => {
                if let Some(state) = app.try_state::<RuntimeState>() {
                    if state.monitoring.load(Ordering::SeqCst) {
                        state.monitoring.store(false, Ordering::SeqCst);
                    } else if let Err(error) =
                        start_monitor_inner(app.clone(), state.monitoring.clone())
                    {
                        let _ = app.emit("decoyme-status", error);
                    }
                }
            }
            "settings" => {
                let _ = open_main(app.clone(), "AI connection".into());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
