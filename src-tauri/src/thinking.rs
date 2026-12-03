//! When to think (LOCAL-AI-APP.md Step 8). Off unless a simple rule matches.
use crate::guard::Level;

fn digit_runs(s: &str) -> usize {
    let mut runs = 0;
    let mut in_run = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !in_run {
                runs += 1;
            }
            in_run = true;
        } else {
            in_run = false;
        }
    }
    runs
}

fn joiners(s: &str) -> usize {
    s.matches(" and ").count() + s.matches(" but ").count() + s.matches(',').count()
}

pub fn should_think(text: &str, level: Level) -> bool {
    if level != Level::Normal {
        return false;
    }
    let t = text.to_lowercase();
    let numbers = digit_runs(&t);
    let math_marks = ['+', '*', '/', '=', '%'].iter().any(|c| t.contains(*c))
        || t.contains("calculate")
        || t.contains("how many")
        || t.contains("how much");
    if numbers >= 2 && math_marks {
        return true;
    }
    if ["solve", "prove", "equation", "probability", "step by step", "work through"]
        .iter()
        .any(|k| t.contains(k))
    {
        return true;
    }
    if t.contains("compare") && joiners(&t) >= 2 {
        return true;
    }
    if (t.contains("plan") || t.contains("schedule")) && numbers >= 2 {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyday_questions_do_not_think() {
        assert!(!should_think("What can I cook with eggs?", Level::Normal));
        assert!(!should_think("Help me write a short email to my landlord", Level::Normal));
        assert!(!should_think("Explain photosynthesis simply", Level::Normal));
    }

    #[test]
    fn math_and_multi_step_think() {
        assert!(should_think("Solve 3x + 7 = 22", Level::Normal));
        assert!(should_think("How many hours is 90 minutes times 14?", Level::Normal));
        assert!(should_think("Work through this step by step", Level::Normal));
        assert!(should_think("Compare plan A, plan B, and plan C", Level::Normal));
    }

    #[test]
    fn caution_or_critical_never_thinks() {
        assert!(!should_think("Solve 3x + 7 = 22", Level::Caution));
        assert!(!should_think("Solve 3x + 7 = 22", Level::Critical));
    }

    #[test]
    fn one_number_is_not_math() {
        assert!(!should_think("I have 3 eggs. What can I make?", Level::Normal));
    }
}
