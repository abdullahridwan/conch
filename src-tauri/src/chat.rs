//! Request building and the thinking decision (LOCAL-AI-APP.md Step 8).
use serde_json::{json, Value};

pub const SYSTEM: &str = "You are a helpful assistant. Answer clearly and briefly. Say when you are not sure.";

/// Sampling values from the Qwen3.5 model card: non-thinking and thinking modes.
pub fn request_body(messages: &[(String, String)], think: bool, max_tokens: u32) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": SYSTEM})];
    for (role, content) in messages {
        msgs.push(json!({"role": role, "content": content}));
    }
    let (temperature, top_p, presence) = if think { (1.0, 0.95, 1.5) } else { (0.7, 0.8, 1.5) };
    json!({
        "messages": msgs,
        "stream": true,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "top_p": top_p,
        "top_k": 20,
        "presence_penalty": presence,
        "chat_template_kwargs": { "enable_thinking": think },
        "reasoning_control": think,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinking_is_off_by_default_in_the_request() {
        let body = request_body(&[("user".into(), "hi".into())], false, 512);
        assert_eq!(body["chat_template_kwargs"]["enable_thinking"], json!(false));
        assert_eq!(body["reasoning_control"], json!(false));
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][1]["content"], "hi");
    }

    #[test]
    fn thinking_request_arms_early_stop() {
        let body = request_body(&[("user".into(), "2+2?".into())], true, 2048);
        assert_eq!(body["chat_template_kwargs"]["enable_thinking"], json!(true));
        assert_eq!(body["reasoning_control"], json!(true));
        assert_eq!(body["temperature"], json!(1.0));
    }
}
