mod automation;
mod commands;
mod config;
mod llm;
mod monitor;
mod vision;

use std::sync::{atomic::AtomicBool, Arc};
use tauri::{LogicalSize, Manager, WebviewWindow, WebviewWindowBuilder, webview::Color};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub struct RuntimeState {
    pub monitoring: Arc<AtomicBool>,
    pub emergency_shortcut: std::sync::Mutex<String>,
}

pub fn run() {
    configure_linux_rendering();
    let stop_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyX);
    let fallback_shortcut = Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::ALT),
        Code::KeyX,
    );
    let fallback_shortcuts = [
        fallback_shortcut,
        Shortcut::new(
            Some(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::ALT),
            Code::F12,
        ),
        Shortcut::new(
            Some(Modifiers::CONTROL | Modifiers::SHIFT | Modifiers::ALT),
            Code::F11,
        ),
    ];
    let setup_shortcut = stop_shortcut;
    let setup_fallbacks = fallback_shortcuts;
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if (shortcut == &stop_shortcut
                        || fallback_shortcuts
                            .iter()
                            .any(|fallback| shortcut == fallback))
                        && event.state() == ShortcutState::Pressed
                    {
                        if let Some(state) = app.try_state::<RuntimeState>() {
                            state
                                .monitoring
                                .store(false, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                })
                .build(),
        )
        .manage(RuntimeState {
            monitoring: Arc::new(AtomicBool::new(false)),
            emergency_shortcut: std::sync::Mutex::new("Ctrl + Shift + X".into()),
        })
        .setup(move |app| {
            let shortcut = if app.global_shortcut().register(setup_shortcut).is_ok() {
                "Ctrl + Shift + X"
            } else {
                let fallbacks = [
                    "Ctrl + Shift + Alt + X",
                    "Ctrl + Shift + Alt + F12",
                    "Ctrl + Shift + Alt + F11",
                ];
                let registered =
                    setup_fallbacks
                        .iter()
                        .zip(fallbacks)
                        .find_map(|(shortcut, label)| {
                            app.global_shortcut()
                                .register(*shortcut)
                                .is_ok()
                                .then_some(label)
                        });
                match registered {
                    Some(shortcut) => {
                        eprintln!(
                            "Ctrl+Shift+X is already in use; emergency stop uses {shortcut}."
                        );
                        shortcut
                    }
                    None => {
                        eprintln!("No emergency stop shortcut could be registered.");
                        "Unavailable"
                    }
                }
            };
            if let Ok(mut configured_shortcut) =
                app.state::<RuntimeState>().emergency_shortcut.lock()
            {
                *configured_shortcut = shortcut.to_string();
            }
            let configured = config::load(app.handle())?.is_some();

            // Hide setup window if configured
            if configured {
                if let Some(w) = app.get_webview_window("setup") {
                    w.hide()?;
                }
                // Create notch window dynamically with Wayland-aware settings
                let notch = create_notch_window(app.handle())?;
                commands::place_notch(&notch)?;
                notch.show()?;
                notch.set_focus()?;
            } else {
                // Not configured: show setup, ensure notch is hidden (if it exists)
                if let Some(w) = app.get_webview_window("notch") {
                    w.hide()?;
                }
                if let Some(w) = app.get_webview_window("setup") {
                    w.show()?;
                    w.set_focus()?;
                }
            }
            commands::install_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                    let app_handle = window.app_handle();
                    let notch = app_handle.get_webview_window("notch").or_else(|| {
                        create_notch_window(app_handle).ok()
                    });
                    if let Some(notch) = notch {
                        let _ = commands::place_notch(&notch);
                        let _ = notch.show();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_config,
            commands::save_config,
            commands::test_connection,
            commands::list_provider_models,
            commands::list_displays,
            commands::select_monitor,
            commands::capture_screen_preview,
            commands::detect_chat_region,
            commands::desktop_guidance,
            commands::check_permissions,
            commands::open_system_settings,
            commands::start_pipewire,
            commands::save_screen_calibration,
            commands::load_screen_calibration,
            commands::set_notch_expanded,
            commands::start_monitor,
            commands::stop_monitor,
            commands::is_monitoring,
            commands::emergency_shortcut,
            commands::copy_reply_to_clipboard,
            commands::open_main,
            commands::return_to_notch
        ])
        .run(tauri::generate_context!())
        .expect("error while running DecoyMe");
}

#[cfg(target_os = "linux")]
fn configure_linux_rendering() {
    // Force XWayland backend to avoid Wayland transparent window issues
    // Also force X11 for xcap screen capture to avoid "Cannot find required wayland protocol"
    if std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    // Ensure xcap uses X11 capture by making it think we're on X11
    if std::env::var_os("XDG_SESSION_TYPE").is_none() {
        std::env::set_var("XDG_SESSION_TYPE", "x11");
    }
    // Unset Wayland display to prevent xcap from trying Wayland protocols
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::remove_var("WAYLAND_DISPLAY");
    }
    // Also unset XDG_CURRENT_DESKTOP if it indicates Wayland
    if let Ok(desktop) = std::env::var("XDG_CURRENT_DESKTOP") {
        if desktop.to_lowercase().contains("wayland") {
            std::env::remove_var("XDG_CURRENT_DESKTOP");
        }
    }
    // Force xcap to use X11 backend explicitly
    std::env::set_var("XCAP_BACKEND", "x11");
    // Disable Wayland-specific features in xcap
    std::env::set_var("XCAP_DISABLE_WAYLAND", "1");

    let has_render_device = std::fs::read_dir("/dev/dri")
        .map(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
        })
        .unwrap_or(false);

    if !has_render_device {
        for (key, value) in [
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe"),
        ] {
            if std::env::var_os(key).is_none() {
                std::env::set_var(key, value);
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn configure_linux_rendering() {}

/// Detect if running on Wayland (not XWayland)
pub fn is_wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let wayland_display = std::env::var_os("WAYLAND_DISPLAY").is_some();
        // Check if we're forced to X11 via GDK_BACKEND
        let forced_x11 = std::env::var("GDK_BACKEND").unwrap_or_default().eq_ignore_ascii_case("x11");
        session.eq_ignore_ascii_case("wayland") && wayland_display && !forced_x11
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Create the notch window dynamically with appropriate settings for the display server
pub fn create_notch_window(app: &tauri::AppHandle) -> tauri::Result<WebviewWindow> {
    let is_wayland = is_wayland();
    // On Wayland, disable transparency to avoid rendering issues
    let transparent = !is_wayland;

    if is_wayland {
        eprintln!("Wayland detected: creating notch window without transparency to avoid rendering issues");
    }

    let window = WebviewWindowBuilder::new(app, "notch", tauri::WebviewUrl::App("index.html?view=notch".into()))
        .title("DecoyMe")
        .inner_size(390.0, 60.0)
        .decorations(false)
        .transparent(transparent)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()?;

    // Set background color for non-transparent mode on Wayland
    if !transparent {
        let _ = window.set_background_color(Some(Color(30, 30, 30, 230))); // Semi-transparent dark
    }

    Ok(window)
}

#[allow(dead_code)]
fn _window_type(_: WebviewWindow) {}
