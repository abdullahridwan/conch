//! One supervisor owns the engine. Everything else asks for it and waits.
use crate::download::{download_model, final_path, DownloadError};
use crate::engine::{build_args, context_for, free_port, is_healthy, pid_file};
use crate::gen::{self, Conn, End, Event, Limits};
use crate::guard::{Guard, Level};
use crate::models::{ModelSpec, MODELS};
use crate::policy::{choose_install, choose_load, eligible_install, need};
use crate::store::{title_from, Message, Store};
use crate::thinking::should_think;
use crate::{chat, errors, hardware, trim};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::process::{CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;
use tokio_util::sync::CancellationToken;

/// Tokens per second. Below this, text arrives slower than people read.
pub const COMFORTABLE_SPEED: f64 = 8.0;
pub const MAX_MESSAGE_CHARS: usize = 8000;

pub struct Engine {
    pub conn: Conn,
    pub model: ModelSpec,
    pub ctx: u32,
    pub child: CommandChild,
    pub ready: bool,
    pub since: Instant,
}

pub struct Generation {
    pub id: String,
    pub stop: CancellationToken,
    pub answer_now: Arc<AtomicBool>,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub store: Mutex<Store>,
    pub status: Mutex<String>,
    pub engine: Mutex<Option<Engine>>,
    pub generation: Mutex<Option<Generation>>,
    pub hold: AtomicBool,
    pub slow: AtomicU32,
    pub level: Mutex<Level>,
    pub client: reqwest::Client,
}

#[derive(Serialize, Clone)]
struct StatusEvent {
    status: String,
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
}

fn running_marker(data_dir: &Path) -> PathBuf {
    data_dir.join("running")
}

/// Tells the screen only when something actually changed.
fn set_status(app: &AppHandle, st: &AppState, status: &str) {
    {
        let mut current = st.status.lock().unwrap();
        if *current == status {
            return;
        }
        *current = status.to_string();
    }
    app.emit("status_changed", StatusEvent { status: status.to_string() }).ok();
}

pub fn downloaded(data_dir: &Path) -> Vec<ModelSpec> {
    let dir = models_dir(data_dir);
    MODELS
        .iter()
        .copied()
        .filter(|m| std::fs::metadata(final_path(&dir, m)).map(|f| f.len() == m.bytes).unwrap_or(false))
        .collect()
}

fn spawn_engine(app: &AppHandle, st: &Arc<AppState>, model: ModelSpec, total_memory: u64) -> Result<(), String> {
    let port = free_port().map_err(|e| e.to_string())?;
    let key = new_id();
    let ctx = context_for(total_memory);
    let threads = (sysinfo::System::new().physical_core_count().unwrap_or(2) as u32 / 2).max(1);
    let args = build_args(&final_path(&models_dir(&st.data_dir), &model), port, &key, ctx, threads);
    let cmd = app.shell().sidecar("llama-server").map_err(|e| e.to_string())?;
    let (mut rx, child) = cmd.args(args).spawn().map_err(|e| e.to_string())?;
    let pid = child.pid();
    std::fs::write(pid_file(&st.data_dir), pid.to_string()).ok();
    std::fs::write(running_marker(&st.data_dir), model.id).ok();
    *st.engine.lock().unwrap() =
        Some(Engine { conn: Conn { port, key }, model, ctx, child, ready: false, since: Instant::now() });
    let st2 = st.clone();
    // Engine output can contain chat text, so it is drained and never logged.
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            if matches!(event, CommandEvent::Terminated(_)) {
                break;
            }
        }
        let mut e = st2.engine.lock().unwrap();
        if e.as_ref().is_some_and(|e| e.child.pid() == pid) {
            *e = None;
        }
    });
    Ok(())
}

pub fn stop_engine(st: &AppState) {
    let engine = st.engine.lock().unwrap().take();
    if let Some(e) = engine {
        e.child.kill().ok();
    }
    std::fs::remove_file(pid_file(&st.data_dir)).ok();
    std::fs::remove_file(running_marker(&st.data_dir)).ok();
}

/// After a crash, end a leftover engine, but only if it is our own program.
fn clean_up_leftover(st: &AppState) {
    let file = pid_file(&st.data_dir);
    let pid = std::fs::read_to_string(&file).ok().and_then(|s| s.trim().parse::<u32>().ok());
    if let (Some(pid), Ok(me)) = (pid, std::env::current_exe()) {
        let pid = sysinfo::Pid::from_u32(pid);
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        let ours = me.parent().map(|d| d.to_path_buf());
        if let Some(p) = sys.process(pid) {
            let is_engine = p.exe().is_some_and(|e| {
                e.parent().map(|d| d.to_path_buf()) == ours
                    && e.file_name().is_some_and(|n| n.to_string_lossy().starts_with("llama-server"))
            });
            if is_engine {
                p.kill();
            }
        }
    }
    std::fs::remove_file(file).ok();
}

async fn fetch(app: &AppHandle, st: &AppState, pick: ModelSpec) -> bool {
    let (a, b) = (app.clone(), app.clone());
    let result = download_model(
        &st.client,
        &pick,
        &models_dir(&st.data_dir),
        &move |done, total| {
            a.emit("setup_progress", (done, total)).ok();
        },
        &move |e| {
            if matches!(e, DownloadError::Offline) {
                b.emit("setup_failed", errors::OFFLINE).ok();
            }
        },
    )
    .await;
    match result {
        Ok(_) => true,
        Err(DownloadError::DiskFull) => {
            app.emit("setup_failed", errors::DISK_FULL).ok();
            false
        }
        Err(_) => {
            app.emit("setup_failed", errors::FAILED).ok();
            false
        }
    }
}

/// Largest model allowed this session, as an index into MODELS.
fn index_of(id: &str) -> usize {
    MODELS.iter().position(|m| m.id == id).unwrap_or(MODELS.len() - 1)
}

pub fn step_down(cap: usize) -> usize {
    (cap + 1).min(MODELS.len() - 1)
}

pub async fn supervise(app: AppHandle) {
    let st = app.state::<Arc<AppState>>().inner().clone();
    clean_up_leftover(&st);
    let mut cap = 0;
    // A marker left behind means the last run did not end cleanly: go smaller.
    if let Ok(id) = std::fs::read_to_string(running_marker(&st.data_dir)) {
        cap = step_down(index_of(id.trim()));
        std::fs::remove_file(running_marker(&st.data_dir)).ok();
    }

    while downloaded(&st.data_dir).is_empty() {
        let r = hardware::read(&st.data_dir);
        let Some(pick) = choose_install(&MODELS[cap..], &r) else {
            // Either the disk is short or this computer is too small.
            let fits = choose_install(&MODELS, &hardware::Readings { disk_free: u64::MAX, ..r }).is_some();
            if fits {
                app.emit("setup_failed", errors::DISK_FULL).ok();
            } else {
                set_status(&app, &st, "unsupported");
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
            continue;
        };
        set_status(&app, &st, "setup");
        if !fetch(&app, &st, pick).await {
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    }

    let mut guard = Guard::new();
    let clock = Instant::now();
    let mut retry_at = Instant::now();
    let mut fails = 0u32;
    let mut tried_smaller = false;
    let mut had_engine = false;
    let mut switch_after = Instant::now() + Duration::from_secs(60);
    loop {
        let r = hardware::read_memory();
        let level =
            guard.observe(r.available_memory, r.total_memory, r.os_critical, clock.elapsed().as_millis() as u64);
        *st.level.lock().unwrap() = level;
        // Between messages, move up to a better model once there is room for it. Never down.
        let better = |now: ModelSpec| -> bool {
            let room = hardware::Readings { available_memory: r.available_memory + need(&now, r.total_memory), ..r };
            let above: Vec<ModelSpec> = downloaded(&st.data_dir)
                .into_iter()
                .filter(|m| index_of(m.id) >= cap && index_of(m.id) < index_of(now.id))
                .collect();
            choose_load(&above, &room).is_some()
        };
        let engine = st
            .engine
            .lock()
            .unwrap()
            .as_ref()
            .map(|e| (e.conn.port, e.model, e.ready, e.since));

        match engine {
            Some((_, model, _, _)) if level == Level::Critical => {
                stop_current(&st);
                stop_engine(&st);
                had_engine = false;
                cap = cap.max(step_down(index_of(model.id)));
                if guard.repeated_critical() {
                    st.hold.store(true, Ordering::SeqCst);
                }
                set_status(&app, &st, "waiting");
            }
            Some((port, model, false, since)) => {
                had_engine = true;
                if is_healthy(&st.client, port).await {
                    if let Some(e) = st.engine.lock().unwrap().as_mut() {
                        e.ready = true;
                    }
                    fails = 0;
                    set_status(&app, &st, "ready");
                } else if since.elapsed() > Duration::from_secs(90) {
                    stop_engine(&st);
                    had_engine = false;
                    cap = cap.max(step_down(index_of(model.id)));
                }
            }
            Some((_, model, true, _))
                if st.slow.load(Ordering::SeqCst) >= 2
                    && st.generation.lock().unwrap().is_none()
                    && downloaded(&st.data_dir).iter().any(|m| index_of(m.id) > index_of(model.id)) =>
            {
                st.slow.store(0, Ordering::SeqCst);
                cap = cap.max(step_down(index_of(model.id)));
                stop_engine(&st);
                had_engine = false;
            }
            Some((_, model, true, _))
                if Instant::now() >= switch_after
                    && level != Level::Critical
                    && st.generation.lock().unwrap().is_none()
                    && better(model) =>
            {
                // Give the old one a moment to let go, and never flip back and forth.
                switch_after = Instant::now() + Duration::from_secs(60);
                retry_at = Instant::now() + Duration::from_secs(2);
                stop_engine(&st);
                had_engine = false;
            }
            Some(_) => {
                had_engine = true;
                set_status(&app, &st, "ready");
            }
            None => {
                if had_engine {
                    // It exited by itself: retry once at the same size, then smaller.
                    had_engine = false;
                    fails += 1;
                    if fails > 1 {
                        cap = step_down(cap);
                    }
                    retry_at = Instant::now() + Duration::from_secs(u64::from(fails.min(5)) * 2);
                }
                let held = st.hold.load(Ordering::SeqCst);
                if !held && level != Level::Critical && Instant::now() >= retry_at {
                    let have: Vec<ModelSpec> = downloaded(&st.data_dir);
                    let mut allowed: Vec<ModelSpec> =
                        have.iter().copied().filter(|m| index_of(m.id) >= cap).collect();
                    if allowed.is_empty() {
                        allowed = have.last().copied().into_iter().collect();
                    }
                    if let Some(pick) = choose_load(&allowed, &r) {
                        set_status(&app, &st, "loading");
                        if spawn_engine(&app, &st, pick, r.total_memory).is_err() {
                            fails += 1;
                            retry_at = Instant::now() + Duration::from_secs(5);
                        }
                    } else {
                        set_status(&app, &st, "waiting");
                        retry_at = Instant::now() + Duration::from_secs(3);
                        // Nothing here fits right now: quietly get a smaller one, once.
                        let smallest = have.last().map(|m| index_of(m.id)).unwrap_or(0);
                        let next = step_down(smallest);
                        let disk = hardware::read(&st.data_dir);
                        if !tried_smaller && next > smallest && eligible_install(&MODELS[next], &disk) {
                            tried_smaller = true;
                            let (a, s) = (app.clone(), st.clone());
                            tauri::async_runtime::spawn(async move {
                                fetch(&a, &s, MODELS[next]).await;
                            });
                        }
                    }
                } else {
                    set_status(&app, &st, "waiting");
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

pub fn stop_current(st: &AppState) {
    if let Some(g) = st.generation.lock().unwrap().as_ref() {
        g.stop.cancel();
    }
}

pub fn stop(st: &AppState, gen_id: &str) {
    if let Some(g) = st.generation.lock().unwrap().as_ref().filter(|g| g.id == gen_id) {
        g.stop.cancel();
    }
}

pub fn answer_now(st: &AppState, gen_id: &str) {
    if let Some(g) = st.generation.lock().unwrap().as_ref().filter(|g| g.id == gen_id) {
        g.answer_now.store(true, Ordering::SeqCst);
    }
}

fn new_message(chat_id: &str, role: &str, content: &str, status: &str) -> Message {
    Message {
        id: new_id(),
        chat_id: chat_id.to_string(),
        role: role.to_string(),
        content: content.to_string(),
        thinking_ms: None,
        status: status.to_string(),
        created_at: now_ms(),
    }
}

/// Saves the question and starts answering. Returns (chat, generation).
pub fn send(app: &AppHandle, st: &Arc<AppState>, chat_id: Option<String>, text: String) -> Result<(String, String), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(errors::FAILED.into());
    }
    if text.chars().count() > MAX_MESSAGE_CHARS {
        return Err(errors::TOO_LONG.into());
    }
    st.hold.store(false, Ordering::SeqCst);
    stop_current(st);

    let fail = |_| errors::FAILED.to_string();
    let store = st.store.lock().unwrap();
    let chat = match chat_id {
        Some(id) => id,
        None => {
            let id = new_id();
            store.create_chat(&id, &title_from(&text), now_ms()).map_err(fail)?;
            id
        }
    };
    store.add_message(&new_message(&chat, "user", &text, "complete"), None).map_err(fail)?;
    let history = store.history(&chat).map_err(fail)?;
    let reply = new_message(&chat, "assistant", "", "streaming");
    store.add_message(&reply, None).map_err(fail)?;
    drop(store);

    let gen_id = new_id();
    let g = Generation { id: gen_id.clone(), stop: CancellationToken::new(), answer_now: Arc::new(AtomicBool::new(false)) };
    let (stop, now) = (g.stop.clone(), g.answer_now.clone());
    *st.generation.lock().unwrap() = Some(g);
    let (app, st, id) = (app.clone(), st.clone(), gen_id.clone());
    tauri::async_runtime::spawn(async move {
        answer(app, st, id, reply.id, text, history, stop, now).await;
    });
    Ok((chat, gen_id))
}

#[allow(clippy::too_many_arguments)]
async fn answer(
    app: AppHandle,
    st: Arc<AppState>,
    gen_id: String,
    message_id: String,
    text: String,
    history: Vec<(String, String)>,
    stop: CancellationToken,
    now: Arc<AtomicBool>,
) {
    // Wait for the engine instead of failing; Stop still works while waiting.
    let found = loop {
        let ready = st.engine.lock().unwrap().as_ref().filter(|e| e.ready).map(|e| (e.conn.clone(), e.ctx));
        if ready.is_some() || stop.is_cancelled() {
            break ready;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    };
    let mut out = gen::Outcome { end: End::Stopped, answer: String::new(), thinking: String::new(), thinking_ms: None, speed: None };
    if let (Some((conn, ctx)), false) = (found, stop.is_cancelled()) {
        let turns: Vec<trim::Turn> = history
            .into_iter()
            .map(|(role, content)| trim::Turn { role: if role == "user" { "user" } else { "assistant" }, content })
            .collect();
        let kept: Vec<(String, String)> = trim::fit(chat::SYSTEM, &turns, ctx as usize, 1536)
            .into_iter()
            .map(|t| (t.role.to_string(), t.content))
            .collect();
        let think = should_think(&text, *st.level.lock().unwrap());
        let mut sent = Instant::now() - Duration::from_secs(1);
        let mut saved = Instant::now();
        let (a, s, g, m) = (app.clone(), st.clone(), gen_id.clone(), message_id.clone());
        let mut on_event = |e: Event| {
            if let Event::Answer(text) = e {
                if sent.elapsed() >= Duration::from_millis(33) {
                    sent = Instant::now();
                    a.emit("answer_text", (&g, text)).ok();
                }
                if saved.elapsed() >= Duration::from_secs(1) {
                    saved = Instant::now();
                    s.store.lock().unwrap().finish_message(&m, text, "streaming", None, None).ok();
                }
            }
        };
        out = gen::run(&st.client, &conn, &kept, think, &Limits::default(), &stop, &now, &mut on_event).await;
    }
    // Slower than reading speed twice in a row: use a smaller model next time.
    if let Some(speed) = out.speed {
        let slow = if speed < COMFORTABLE_SPEED { st.slow.fetch_add(1, Ordering::SeqCst) + 1 } else { 0 };
        if slow == 0 {
            st.slow.store(0, Ordering::SeqCst);
        }
    }
    let status = match out.end {
        End::Complete => "complete",
        End::Stopped => "stopped",
        End::Failed if !out.answer.trim().is_empty() => "stopped",
        End::Failed => "failed",
    };
    // Thinking is never stored.
    st.store.lock().unwrap().finish_message(&message_id, &out.answer, status, None, None).ok();
    {
        let mut g = st.generation.lock().unwrap();
        if g.as_ref().is_some_and(|g| g.id == gen_id) {
            *g = None;
        }
    }
    if status == "failed" {
        app.emit("message_failed", (&gen_id, errors::FAILED)).ok();
    } else {
        app.emit("message_finished", (&gen_id, &message_id, status)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stepping_down_stops_at_the_smallest() {
        assert_eq!(step_down(0), 1);
        assert_eq!(step_down(MODELS.len() - 1), MODELS.len() - 1);
    }
}
