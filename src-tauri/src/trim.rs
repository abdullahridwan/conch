//! Keeps the conversation inside the context window (LOCAL-AI-APP.md Step 8).
//! Trims oldest complete turns; keeps the system message and latest user message.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub role: &'static str,
    pub content: String,
}

/// Rough token estimate: about 4 characters per token, plus a little overhead.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count() / 4 + 4
}

/// Returns the turns to send. `history` excludes the system message.
pub fn fit(system: &str, history: &[Turn], context_tokens: usize, reserve_for_answer: usize) -> Vec<Turn> {
    let budget = context_tokens.saturating_sub(reserve_for_answer).saturating_sub(estimate_tokens(system));
    let mut kept: Vec<Turn> = Vec::new();
    let mut used = 0usize;
    for turn in history.iter().rev() {
        let cost = estimate_tokens(&turn.content);
        if used + cost > budget && !kept.is_empty() {
            break;
        }
        used += cost;
        kept.push(turn.clone());
    }
    kept.reverse();
    // Never open with half a turn.
    while kept.len() > 1 && kept[0].role == "assistant" {
        kept.remove(0);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(role: &'static str, n: usize) -> Turn {
        Turn { role, content: "a".repeat(n) }
    }

    #[test]
    fn keeps_everything_when_it_fits() {
        let h = vec![t("user", 40), t("assistant", 40)];
        assert_eq!(fit("sys", &h, 4096, 512), h);
    }

    #[test]
    fn drops_oldest_first_and_keeps_latest() {
        let h = vec![t("user", 4000), t("assistant", 4000), t("user", 40)];
        let out = fit("sys", &h, 1024, 256);
        assert_eq!(out.last().unwrap().content.len(), 40);
        assert!(out.len() < h.len());
    }

    #[test]
    fn latest_message_is_kept_even_if_huge() {
        let h = vec![t("user", 100_000)];
        assert_eq!(fit("sys", &h, 512, 128).len(), 1);
    }
}
