//! Memory guard (LOCAL-AI-APP.md Step 7). Pure state machine; time is passed in.
use crate::policy::GIB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Caution,
    Critical,
}

const RECOVER_MS: u64 = 10_000;
/// Readings in a row before acting: short spikes are normal on a busy computer.
const CONFIRM: u32 = 3;

fn raw_level(available: u64, total: u64, os_critical: bool) -> Level {
    if total == 0 {
        // A failed reading is treated as critical, never as healthy.
        return Level::Critical;
    }
    let frac = available as f64 / total as f64;
    if os_critical || frac < 0.08 || available < GIB * 5 / 8 {
        Level::Critical
    } else if frac > 0.15 && available > GIB * 3 / 2 {
        Level::Normal
    } else {
        Level::Caution
    }
}

#[derive(Debug, Default)]
pub struct Guard {
    consecutive_critical: u32,
    normal_since: Option<u64>,
    in_critical: bool,
    critical_events: u32,
}

impl Guard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one reading. `now_ms` is a monotonic clock in milliseconds.
    pub fn observe(&mut self, available: u64, total: u64, os_critical: bool, now_ms: u64) -> Level {
        let raw = raw_level(available, total, os_critical);
        if raw == Level::Critical {
            self.consecutive_critical += 1;
            self.normal_since = None;
        } else {
            self.consecutive_critical = 0;
        }

        if !self.in_critical && self.consecutive_critical >= CONFIRM {
            self.in_critical = true;
            self.critical_events += 1;
        }

        if self.in_critical {
            if raw != Level::Critical {
                let since = *self.normal_since.get_or_insert(now_ms);
                if now_ms.saturating_sub(since) >= RECOVER_MS {
                    self.in_critical = false;
                    self.normal_since = None;
                    return raw;
                }
            } else {
                self.normal_since = None;
            }
            return Level::Critical;
        }
        if raw == Level::Critical { Level::Caution } else { raw }
    }

    /// Two or more critical events in one session: stop auto-restarting until
    /// the user sends another message.
    pub fn repeated_critical(&self) -> bool {
        self.critical_events >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: u64 = 8 * GIB;
    const OK: u64 = 4 * GIB;
    const LOW: u64 = GIB / 2;

    #[test]
    fn normal_and_caution() {
        let mut g = Guard::new();
        assert_eq!(g.observe(OK, T, false, 0), Level::Normal);
        assert_eq!(g.observe(GIB, T, false, 1), Level::Caution);
    }
    #[test]
    fn a_short_spike_never_stops_anything() {
        let mut g = Guard::new();
        assert_eq!(g.observe(OK, T, true, 0), Level::Caution);
        assert_eq!(g.observe(OK, T, true, 1000), Level::Caution);
        assert_eq!(g.observe(OK, T, false, 2000), Level::Normal);
    }
    #[test]
    fn sustained_pressure_is_critical_until_ten_calm_seconds() {
        let mut g = Guard::new();
        g.observe(LOW, T, false, 0);
        g.observe(LOW, T, false, 1000);
        assert_eq!(g.observe(LOW, T, false, 2000), Level::Critical);
        assert_eq!(g.observe(OK, T, false, 3000), Level::Critical);
        assert_eq!(g.observe(LOW, T, false, 5000), Level::Critical);
        assert_eq!(g.observe(OK, T, false, 6000), Level::Critical);
        assert_eq!(g.observe(OK, T, false, 16_000), Level::Normal);
    }
    #[test]
    fn a_failed_reading_counts_as_critical() {
        let mut g = Guard::new();
        for i in 0..2 { g.observe(0, 0, false, i); }
        assert_eq!(g.observe(0, 0, false, 3), Level::Critical);
    }
    #[test]
    fn second_episode_is_flagged() {
        let mut g = Guard::new();
        for i in 0..3 { g.observe(LOW, T, false, i); }
        g.observe(OK, T, false, 10);
        g.observe(OK, T, false, 10_010);
        assert!(!g.repeated_critical());
        for i in 0..3 { g.observe(LOW, T, false, 11_000 + i); }
        assert!(g.repeated_critical());
    }
}
