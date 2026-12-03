//! Parses OpenAI-style server-sent events from llama-server (LOCAL-AI-APP.md Step 8).
use serde_json::Value;

#[derive(Debug, Default, PartialEq)]
pub struct Delta {
    pub id: Option<String>,
    pub thinking: String,
    pub answer: String,
    pub done: bool,
    /// Real speed, reported by the engine with the last piece.
    pub speed: Option<f64>,
}

/// Parse one SSE line. Returns None for lines that carry nothing.
pub fn parse_line(line: &str) -> Option<Delta> {
    let data = line.strip_prefix("data: ")?.trim();
    if data == "[DONE]" {
        return Some(Delta { done: true, ..Default::default() });
    }
    let v: Value = serde_json::from_str(data).ok()?;
    let id = v.get("id").and_then(|x| x.as_str()).map(str::to_string);
    let choice = v.get("choices")?.get(0)?;
    let delta = choice.get("delta");
    let thinking = delta
        .and_then(|d| d.get("reasoning_content"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let answer = delta
        .and_then(|d| d.get("content"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let done = choice.get("finish_reason").map(|f| !f.is_null()).unwrap_or(false);
    let speed = v
        .get("timings")
        .filter(|t| t.get("predicted_n").and_then(Value::as_u64).unwrap_or(0) >= 30)
        .and_then(|t| t.get("predicted_per_second"))
        .and_then(Value::as_f64);
    Some(Delta { id, thinking, answer, done, speed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_thinking_and_answer() {
        let d = parse_line(r#"data: {"id":"chatcmpl-1","choices":[{"delta":{"reasoning_content":"hmm"}}]}"#).unwrap();
        assert_eq!(d.id.as_deref(), Some("chatcmpl-1"));
        assert_eq!(d.thinking, "hmm");
        assert_eq!(d.answer, "");
        let a = parse_line(r#"data: {"choices":[{"delta":{"content":"Hi"}}]}"#).unwrap();
        assert_eq!(a.answer, "Hi");
        assert_eq!(a.thinking, "");
    }

    #[test]
    fn parses_real_engine_output() {
        // Captured from llama-server (Qwen3.5 0.8B, thinking on, Step 2 test).
        let fixture = include_str!("../tests/fixtures/real_stream.txt");
        let mut thinking = String::new();
        let mut answer = String::new();
        let mut saw_done = false;
        for line in fixture.lines() {
            if let Some(d) = parse_line(line) {
                thinking.push_str(&d.thinking);
                answer.push_str(&d.answer);
                saw_done |= d.done;
            }
        }
        assert!(!thinking.is_empty(), "reasoning must arrive separately");
        assert!(!answer.contains("<think>"), "reasoning must not leak into the answer");
        assert!(saw_done || !answer.is_empty());
    }

    #[test]
    fn detects_end_and_ignores_noise() {
        assert!(parse_line("data: [DONE]").unwrap().done);
        assert!(parse_line(": keep-alive").is_none());
        assert!(parse_line("data: not json").is_none());
    }
}
