mod app;
mod chat;
mod download;
mod engine;
mod errors;
mod gen;
mod guard;
mod hardware;
mod models;
mod policy;
mod sse;
mod store;
mod thinking;
mod trim;

use app::AppState;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Mutex};
use tauri::{Manager, RunEvent, State};

type Shared<'a> = State<'a, Arc<AppState>>;

#[derive(serde::Serialize)]
pub struct Status {
    status: String,
    installed: bool,
    /// Shown only in Settings.
    model: Option<String>,
}

#[tauri::command]
fn get_status(st: Shared) -> Status {
    let model = st.engine.lock().unwrap().as_ref().map(|e| e.model.file.trim_end_matches("-Q4_K_M.gguf").replace('-', " "));
    Status { model, status: st.status.lock().unwrap().clone(), installed: !app::downloaded(&st.data_dir).is_empty() }
}

#[tauri::command]
fn list_chats(st: Shared) -> Result<Vec<store::Chat>, String> {
    st.store.lock().unwrap().list_chats().map_err(|_| errors::FAILED.into())
}

#[tauri::command]
fn get_messages(chat_id: String, st: Shared) -> Result<Vec<store::Message>, String> {
    st.store.lock().unwrap().messages(&chat_id).map_err(|_| errors::FAILED.into())
}

#[tauri::command]
fn get_thinking(message_id: String, st: Shared) -> Result<Option<String>, String> {
    st.store.lock().unwrap().thinking(&message_id).map_err(|_| errors::FAILED.into())
}

#[derive(serde::Serialize)]
pub struct Sent {
    chat_id: String,
    generation_id: String,
}

#[tauri::command]
fn send_message(app: tauri::AppHandle, chat_id: Option<String>, text: String, st: Shared) -> Result<Sent, String> {
    let shared = st.inner().clone();
    let (chat_id, generation_id) = app::send(&app, &shared, chat_id, text)?;
    Ok(Sent { chat_id, generation_id })
}

#[tauri::command]
fn stop(generation_id: String, st: Shared) {
    app::stop(&st, &generation_id);
}

#[tauri::command]
fn answer_now(generation_id: String, st: Shared) {
    app::answer_now(&st, &generation_id);
}

#[tauri::command]
fn delete_chat(chat_id: String, st: Shared) -> Result<(), String> {
    st.store.lock().unwrap().delete_chat(&chat_id).map_err(|_| errors::FAILED.into())
}

#[tauri::command]
fn delete_all_chats(st: Shared) -> Result<(), String> {
    st.store.lock().unwrap().delete_all().map_err(|_| errors::FAILED.into())
}

/// Shows or hides the Mac window buttons together with the sidebar.
#[tauri::command]
fn set_window_buttons(visible: bool, window: tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        window
            .run_on_main_thread(move || {
                use objc2_app_kit::{NSWindow, NSWindowButton};
                let Ok(ptr) = w.ns_window() else { return };
                // SAFETY: Tauri returns this window's live NSWindow, and we are on the main thread.
                let ns: &NSWindow = unsafe { &*ptr.cast() };
                for b in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
                    if let Some(button) = ns.standardWindowButton(b) {
                        button.setHidden(!visible);
                    }
                }
            })
            .ok();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (visible, window);
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    pub appearance: String,
}

fn settings_path(data: &std::path::Path) -> PathBuf {
    data.join("settings.json")
}

fn read_settings(data: &std::path::Path) -> Settings {
    std::fs::read_to_string(settings_path(data))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Settings { appearance: "system".into() })
}

#[tauri::command]
fn get_settings(st: Shared) -> Settings {
    read_settings(&st.data_dir)
}

#[tauri::command]
fn set_settings(settings: Settings, st: Shared) -> Result<(), String> {
    if !["system", "light", "dark"].contains(&settings.appearance.as_str()) {
        return Err(errors::FAILED.into());
    }
    let json = serde_json::to_string(&settings).map_err(|_| errors::FAILED.to_string())?;
    std::fs::write(settings_path(&st.data_dir), json).map_err(|_| errors::FAILED.into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
            let store = store::Store::open(&data_dir.join("chats.sqlite")).map_err(|e| e.to_string())?;
            // Anything still streaming when the app last closed is marked stopped.
            store.mark_interrupted().ok();
            let state = Arc::new(AppState {
                data_dir: data_dir.clone(),
                store: Mutex::new(store),
                status: Mutex::new("setup".into()),
                engine: Mutex::new(None),
                generation: Mutex::new(None),
                hold: AtomicBool::new(false),
                slow: AtomicU32::new(0),
                level: Mutex::new(guard::Level::Normal),
                client: reqwest::Client::new(),
            });
            app.manage(state);
            tauri::async_runtime::spawn(app::supervise(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            list_chats,
            get_messages,
            get_thinking,
            send_message,
            stop,
            answer_now,
            delete_chat,
            delete_all_chats,
            set_window_buttons,
            get_settings,
            set_settings
        ])
        .build(tauri::generate_context!())
        .expect("error while building localai");

    app.run(|handle, event| match event {
        // On a Mac, closing the window hides it; Cmd+Q quits.
        #[cfg(target_os = "macos")]
        RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { api, .. }, .. } => {
            api.prevent_close();
            if let Some(w) = handle.get_webview_window(&label) {
                w.hide().ok();
            }
        }
        // Dock click, or opening the app again, always brings the window back.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(handle),
        RunEvent::Ready => show_window(handle),
        RunEvent::Exit => {
            let st = handle.state::<Arc<AppState>>();
            app::stop_current(&st);
            app::stop_engine(&st);
        }
        _ => {}
    });
}

/// Shows the window, making a new one if it is gone.
fn show_window(handle: &tauri::AppHandle) {
    let window = handle.get_webview_window("main").or_else(|| {
        let config = handle.config().app.windows.first()?;
        tauri::WebviewWindowBuilder::from_config(handle, config).ok()?.build().ok()
    });
    if let Some(w) = window {
        w.unminimize().ok();
        w.show().ok();
        w.set_focus().ok();
    }
}
