mod automation;
mod commands;
mod config;
mod llm;
mod monitor;
mod vision;

use std::sync::{atomic::AtomicBool, Arc};
use tauri::{Manager, WebviewWindow};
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
            let (show, hide) = if configured {
                ("notch", "setup")
            } else {
                ("setup", "notch")
            };
            if let Some(w) = app.get_webview_window(hide) {
                w.hide()?;
            }
            if let Some(w) = app.get_webview_window(show) {
                if show == "notch" {
                    commands::place_notch(&w)?;
                }
                w.show()?;
                w.set_focus()?;
            }
            commands::install_tray(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                    if let Some(notch) = window.app_handle().get_webview_window("notch") {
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

#[allow(dead_code)]
fn _window_type(_: WebviewWindow) {}
