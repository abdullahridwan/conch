//! One streamed answer from the engine. No Tauri here, so it runs in tests.
use crate::chat::request_body;
use crate::sse::parse_line;
use futures_util::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Conn {
    pub port: u16,
    pub key: String,
}

pub enum Event<'a> {
    ThinkingStarted,
    Answer(&'a str),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum End {
    Complete,
    Stopped,
    Failed,
}

pub struct Outcome {
    pub end: End,
    pub answer: String,
    pub thinking: String,
    pub thinking_ms: Option<i64>,
    pub speed: Option<f64>,
}

pub struct Limits {
    pub think_cap: Duration,
    pub answer_after_end: Duration,
    pub first_piece: Duration,
    pub silence: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            think_cap: Duration::from_secs(20),
            answer_after_end: Duration::from_secs(3),
            first_piece: Duration::from_secs(60),
            silence: Duration::from_secs(60),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run(
    client: &reqwest::Client,
    conn: &Conn,
    messages: &[(String, String)],
    think: bool,
    limits: &Limits,
    stop: &CancellationToken,
    answer_now: &AtomicBool,
    on_event: &mut (dyn FnMut(Event) + Send),
) -> Outcome {
    let mut out = Outcome { end: End::Failed, answer: String::new(), thinking: String::new(), thinking_ms: None, speed: None };
    let mut think = think;
    loop {
        let again = once(client, conn, messages, think, limits, stop, answer_now, on_event, &mut out).await;
        if !again {
            return out;
        }
        think = false; // thinking did not end in time: ask for a direct answer
    }
}

/// Returns true when the request should be repeated without thinking.
#[allow(clippy::too_many_arguments)]
async fn once(
    client: &reqwest::Client,
    conn: &Conn,
    messages: &[(String, String)],
    think: bool,
    limits: &Limits,
    stop: &CancellationToken,
    answer_now: &AtomicBool,
    on_event: &mut (dyn FnMut(Event) + Send),
    out: &mut Outcome,
) -> bool {
    let base = format!("http://127.0.0.1:{}", conn.port);
    let body = request_body(messages, think, if think { 2048 } else { 1024 });
    let send = client.post(format!("{base}/v1/chat/completions")).bearer_auth(&conn.key).json(&body).send();
    let resp = tokio::select! {
        _ = stop.cancelled() => { out.end = End::Stopped; return false; }
        r = tokio::time::timeout(limits.first_piece, send) => r,
    };
    let Ok(Ok(resp)) = resp else { return false };
    if !resp.status().is_success() {
        return false;
    }
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::new();
    let mut id: Option<String> = None;
    let mut think_from: Option<Instant> = None;
    let mut end_sent: Option<Instant> = None;
    let mut last_piece = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    loop {
        tokio::select! {
            _ = stop.cancelled() => { out.end = End::Stopped; return false; }
            _ = tick.tick() => {
                if last_piece.elapsed() >= limits.silence {
                    return false;
                }
                if !think || !out.answer.is_empty() {
                    continue;
                }
                if let Some(at) = end_sent {
                    if at.elapsed() >= limits.answer_after_end {
                        return true;
                    }
                } else if let Some(cid) = &id {
                    let capped = think_from.is_some_and(|t| t.elapsed() >= limits.think_cap);
                    if capped || answer_now.load(Ordering::SeqCst) {
                        end_sent = Some(Instant::now());
                        let req = client
                            .post(format!("{base}/v1/chat/completions/control"))
                            .bearer_auth(&conn.key)
                            .timeout(Duration::from_secs(2))
                            .json(&serde_json::json!({"id": cid, "action": "reasoning_end"}));
                        tokio::spawn(async move { req.send().await.ok(); });
                    }
                }
            }
            chunk = stream.next() => {
                let bytes = match chunk {
                    Some(Ok(b)) => b,
                    // The connection closed without a proper ending.
                    _ => return false,
                };
                last_piece = Instant::now();
                buf.extend_from_slice(&bytes);
                // Whole lines only, so a character is never split.
                while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=pos).collect();
                    let Some(d) = parse_line(String::from_utf8_lossy(&line).trim_end()) else { continue };
                    if id.is_none() {
                        id = d.id.clone();
                    }
                    if !d.thinking.is_empty() {
                        if think_from.is_none() {
                            think_from = Some(Instant::now());
                            on_event(Event::ThinkingStarted);
                        }
                        out.thinking.push_str(&d.thinking);
                    }
                    if !d.answer.is_empty() {
                        if let (Some(t), None) = (think_from, out.thinking_ms) {
                            out.thinking_ms = Some(t.elapsed().as_millis() as i64);
                        }
                        out.answer.push_str(&d.answer);
                        on_event(Event::Answer(&d.answer));
                    }
                    out.speed = d.speed.or(out.speed);
                    if d.done {
                        // All thought and no answer: ask once more, directly.
                        if out.answer.trim().is_empty() && think {
                            return true;
                        }
                        out.end = if out.answer.trim().is_empty() { End::Failed } else { End::Complete };
                        return false;
                    }
                }
            }
        }
    }
}

/// Runs against the real engine:
/// LOCALAI_ENGINE=... LOCALAI_MODEL=... cargo test real_engine -- --ignored --nocapture
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    struct Child(std::process::Child);
    impl Drop for Child {
        fn drop(&mut self) {
            self.0.kill().ok();
            self.0.wait().ok();
        }
    }

    #[tokio::test]
    #[ignore]
    async fn real_engine() {
        let port = crate::engine::free_port().unwrap();
        let model = std::env::var("LOCALAI_MODEL").unwrap();
        let args = crate::engine::build_args(Path::new(&model), port, "k", 4096, 4);
        let _child = Child(
            std::process::Command::new(std::env::var("LOCALAI_ENGINE").unwrap())
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
        let client = reqwest::Client::new();
        for _ in 0..300 {
            if crate::engine::is_healthy(&client, port).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let conn = Conn { port, key: "k".into() };
        let ask = |s: &str| vec![("user".to_string(), s.to_string())];
        let off = AtomicBool::new(false);
        let lim = Limits::default();

        let t = Instant::now();
        let mut first = None;
        let o = run(&client, &conn, &ask("What can I cook with eggs? One sentence."), false, &lim, &CancellationToken::new(), &off, &mut |e| {
            if let Event::Answer(_) = e { first.get_or_insert(t.elapsed()); }
        }).await;
        println!("plain: first word {first:?}: {}", o.answer);
        assert_eq!(o.end, End::Complete);
        assert!(o.thinking.is_empty());

        let t = Instant::now();
        let o = run(&client, &conn, &ask("Solve 3x + 7 = 22"), true, &Limits { think_cap: Duration::from_secs(2), ..Limits::default() }, &CancellationToken::new(), &off, &mut |_| {}).await;
        println!("capped: {:?} thought {:?}", t.elapsed(), o.thinking_ms);
        assert_eq!(o.end, End::Complete);
        assert!(!o.thinking.is_empty() && !o.answer.contains("<think>"));

        let now = AtomicBool::new(true);
        let o = run(&client, &conn, &ask("Prove there are infinitely many primes"), true, &lim, &CancellationToken::new(), &now, &mut |_| {}).await;
        println!("answer now: thought {:?}", o.thinking_ms);
        assert_eq!(o.end, End::Complete);

        let stop = CancellationToken::new();
        let s2 = stop.clone();
        let mut n = 0;
        let o = run(&client, &conn, &ask("Write a long story about the sea"), false, &lim, &stop, &off, &mut |_| { n += 1; if n == 20 { s2.cancel(); } }).await;
        println!("stopped after {} chars", o.answer.len());
        assert_eq!(o.end, End::Stopped);
        assert!(!o.answer.is_empty(), "partial answer is kept");
    }
}
