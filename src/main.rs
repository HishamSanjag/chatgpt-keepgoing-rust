#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpt_keepgoing::{
    actor, autostart,
    config::{Config, default_app_dir},
    engine::{EngineCmd, EngineEvent, Scheduler, SnapshotPayload},
    i18n::{self, LanguageInfo},
    log_fields,
    logbook::{LogBook, LogRecord},
    notify::Notifier,
    sidebar::ConversationGroup,
    updater::{self, DownloadUpdateResult, UpdateCheckResult},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::{
    AppHandle, Emitter, Manager, State, Theme, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

struct AppState {
    scheduler: Arc<Scheduler>,
    log: Arc<LogBook>,
}

#[derive(Serialize)]
struct InitialState {
    app_version: String,
    config: Config,
    autostart_enabled: bool,
    languages: Vec<LanguageInfo>,
    snapshot: Option<SnapshotPayload>,
    logs: Vec<LogRecord>,
}

#[tauri::command]
fn get_initial_state(state: State<'_, AppState>) -> InitialState {
    let view = state.scheduler.view();
    InitialState {
        app_version: updater::APP_VERSION.to_string(),
        config: view.config,
        autostart_enabled: autostart::is_enabled(),
        languages: i18n::languages(),
        snapshot: view.snapshot,
        logs: state.log.recent_records(),
    }
}

#[tauri::command]
fn set_auto_resume(enabled: bool, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::SetEnabled(enabled));
    state.scheduler.view().config
}

#[tauri::command]
fn set_target(project: String, thread: String, state: State<'_, AppState>) -> Config {
    state
        .scheduler
        .send(EngineCmd::SetTarget { project, thread });
    state.scheduler.view().config
}

#[tauri::command]
fn add_watched(project: String, thread: String, state: State<'_, AppState>) -> Config {
    state
        .scheduler
        .send(EngineCmd::AddWatched { project, thread });
    state.scheduler.view().config
}

#[tauri::command]
fn remove_watched(thread: String, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::RemoveWatched { thread });
    state.scheduler.view().config
}

#[tauri::command]
fn toggle_watched(thread: String, enabled: bool, state: State<'_, AppState>) -> Config {
    state
        .scheduler
        .send(EngineCmd::ToggleWatched { thread, enabled });
    state.scheduler.view().config
}

#[tauri::command]
fn act_thread(thread: String, state: State<'_, AppState>) {
    state.scheduler.send(EngineCmd::ActThread { thread });
}

#[tauri::command]
fn check_thread(thread: String, state: State<'_, AppState>) {
    state.scheduler.send(EngineCmd::CheckThread { thread });
}

#[tauri::command]
fn set_follow_open(follow: bool, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::SetFollow(follow));
    state.scheduler.view().config
}

#[tauri::command]
fn set_autostart(enabled: bool, state: State<'_, AppState>) -> Result<bool, String> {
    if enabled {
        autostart::enable()?;
    } else {
        autostart::disable()?;
    }
    state.scheduler.send(EngineCmd::SetAutostart(enabled));
    Ok(enabled)
}

#[tauri::command]
fn set_language(lang: String, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::SetLanguage(lang));
    state.scheduler.view().config
}

#[tauri::command]
fn set_continue_text(text: String, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::SetContinueText(text));
    state.scheduler.view().config
}

#[tauri::command]
fn set_update_manifest_url(url: String, state: State<'_, AppState>) -> Config {
    state.scheduler.send(EngineCmd::SetUpdateManifestUrl(url));
    state.scheduler.view().config
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<UpdateCheckResult, String> {
    let url = state.scheduler.view().config.update_manifest_url;
    tauri::async_runtime::spawn_blocking(move || updater::check_for_updates(&url))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_update(
    download_url: String,
    expected_sha256: String,
) -> Result<DownloadUpdateResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        updater::download_and_verify_update(&download_url, &expected_sha256)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_updates_folder() -> Result<(), String> {
    let dir = updater::updates_dir();
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn apply_update(
    saved_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    updater::spawn_apply_and_restart(&saved_path)?;
    state.scheduler.send(EngineCmd::Stop);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn act_now(state: State<'_, AppState>) {
    state.scheduler.send(EngineCmd::ActNow);
}

#[tauri::command]
fn check_now(state: State<'_, AppState>) {
    state.scheduler.send(EngineCmd::CheckNow);
}

#[tauri::command]
async fn refresh_threads() -> Vec<ConversationGroup> {
    tauri::async_runtime::spawn_blocking(actor::list_conversations)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn open_log_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.log.dir().to_path_buf();
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(windows)]
fn acquire_single_instance() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::PCWSTR;

    let name: Vec<u16> = "Global\\GPTKeepGoingRustInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

#[cfg(not(windows))]
fn acquire_single_instance() -> bool {
    true
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn main() {
    if !acquire_single_instance() {
        return;
    }

    let cfg = Config::load();
    let log = Arc::new(LogBook::new(cfg.log_retention_days));

    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();

            // Enforce dark window theme so the native Windows title bar matches the dark UI
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_theme(Some(Theme::Dark));
            }

            // Stream log writes to the frontend
            let log_handle = handle.clone();
            log.set_on_write(move |rec| {
                let _ = log_handle.emit("keepgoing://log", rec);
            });

            // Acquire HWND for Windows balloon notifications
            let hwnd: isize = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0 as isize)
                .unwrap_or(0);
            let notifier = Arc::new(Notifier::new(hwnd));

            // System tray icon & menu
            let show_item = MenuItem::with_id(app, "show", "Show Dashboard", true, None::<&str>)?;
            let act_item = MenuItem::with_id(app, "act", "Continue Now", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &act_item, &quit_item])?;

            let tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("GPT KeepGoing")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "act" => {
                        show_main_window(app);
                        if let Some(st) = app.try_state::<AppState>() {
                            st.scheduler.send(EngineCmd::ActNow);
                        }
                    }
                    "quit" => {
                        if let Some(st) = app.try_state::<AppState>() {
                            st.scheduler.send(EngineCmd::Stop);
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            let _tray = if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder.icon(icon).build(app)?
            } else {
                tray_builder.build(app)?
            };

            // Emit engine events to frontend + update tray tooltip (lock-free)
            let ev_handle = handle.clone();
            let emit = Arc::new(move |ev: EngineEvent| {
                if let EngineEvent::Snapshot(ref snap) = ev {
                    let tip = {
                        let st = i18n::state_text(&snap.language, &snap.state);
                        let watched_count = snap.watched_statuses.iter().filter(|w| w.enabled).count();
                        if watched_count > 1 {
                            format!("GPT KeepGoing · {st} · {watched_count} chats")
                        } else if snap.target.is_empty() {
                            format!("GPT KeepGoing · {st}")
                        } else {
                            format!("GPT KeepGoing · {st} · {}", snap.target)
                        }
                    };
                    let tip_handle = ev_handle.clone();
                    let _ = ev_handle.run_on_main_thread(move || {
                        if let Some(tray) = tip_handle.tray_by_id("main-tray") {
                            let _ = tray.set_tooltip(Some(tip));
                        }
                    });
                }
                let _ = ev_handle.emit("keepgoing://event", &ev);
            });

            let scheduler = Scheduler::start(cfg.clone(), Arc::clone(&log), emit, Some(notifier));

            log.write(
                "info",
                "app_start",
                log_fields!(
                    "dir" => default_app_dir().display().to_string(),
                    "auto_resume" => cfg.auto_resume,
                    "locked" => if cfg.locked_thread.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(cfg.locked_thread.clone()) }
                ),
            );

            app.manage(AppState {
                scheduler,
                log: Arc::clone(&log),
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window minimizes it to the system tray
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_state,
            set_auto_resume,
            set_target,
            add_watched,
            remove_watched,
            toggle_watched,
            act_thread,
            check_thread,
            set_follow_open,
            set_autostart,
            set_language,
            set_continue_text,
            set_update_manifest_url,
            check_for_updates,
            download_update,
            apply_update,
            open_updates_folder,
            act_now,
            check_now,
            refresh_threads,
            open_log_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GPT KeepGoing");
}
