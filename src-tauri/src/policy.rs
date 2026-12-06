//! Model choice. Sizes are llama.cpp's own measurements, not estimates of ours.
use crate::engine::{context_for, CONTEXT_SMALL_MACHINE};
use crate::hardware::Readings;
use crate::models::ModelSpec;

pub const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
/// llama.cpp's default safety margin (`--fit-target`, 1024 MiB).
pub const MARGIN: u64 = GIB;

pub fn need(m: &ModelSpec, total_memory: u64) -> u64 {
    let mib = if context_for(total_memory) == CONTEXT_SMALL_MACHINE { m.need_mib.0 } else { m.need_mib.1 };
    mib * MIB
}

/// Which model to keep: it and its margin may use at most half the computer.
pub fn eligible_install(m: &ModelSpec, r: &Readings) -> bool {
    comfortable(m, r) && r.disk_free >= m.bytes.saturating_add(2 * GIB)
}

/// Runs comfortably on this computer, whatever the disk holds.
pub fn comfortable(m: &ModelSpec, r: &Readings) -> bool {
    r.total_memory > 0 && need(m, r.total_memory) + MARGIN <= r.total_memory / 2
}

/// Whether it can load right now without squeezing other apps.
pub fn eligible_load(m: &ModelSpec, r: &Readings) -> bool {
    r.total_memory > 0 && need(m, r.total_memory) + MARGIN <= r.available_memory
}

/// Models are ordered largest first. None means nothing is safe.
pub fn choose_install(models: &[ModelSpec], r: &Readings) -> Option<ModelSpec> {
    models.iter().find(|m| eligible_install(m, r)).copied()
}

pub fn choose_load(downloaded: &[ModelSpec], r: &Readings) -> Option<ModelSpec> {
    downloaded.iter().find(|m| eligible_load(m, r)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MODELS;

    fn r(total: u64, avail_mib: u64, disk: u64) -> Readings {
        Readings { total_memory: total * GIB, available_memory: avail_mib * MIB, disk_free: disk * GIB, os_critical: false }
    }
    fn install(total: u64, disk: u64) -> Option<&'static str> {
        choose_install(&MODELS, &r(total, 0, disk)).map(|m| m.id)
    }
    fn load(avail_mib: u64) -> Option<&'static str> {
        choose_load(&MODELS, &r(8, avail_mib, 0)).map(|m| m.id)
    }

    #[test]
    fn install_by_total_memory() {
        assert_eq!(install(0, 100), None);
        assert_eq!(install(4, 100), None);
        assert_eq!(install(6, 100), Some("small"));
        assert_eq!(install(8, 100), Some("medium"));
        assert_eq!(install(16, 100), Some("large"));
    }
    #[test]
    fn low_disk_picks_smaller_or_nothing() {
        assert_eq!(install(16, 4), Some("medium"));
        assert_eq!(install(16, 3), Some("small"));
        assert_eq!(install(16, 2), None);
    }
    #[test]
    fn load_uses_what_is_free_now() {
        assert_eq!(load(0), None);
        assert_eq!(load(2300), None);
        assert_eq!(load(2400), Some("small"));
        // The founder's busy 8 GB Mac at 43% free, which the first build refused.
        assert_eq!(load(8192 * 43 / 100), Some("medium"));
        assert_eq!(load(5000), Some("large"));
    }
}
