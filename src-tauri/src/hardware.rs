//! Reads memory, system pressure and disk.
//! A failed memory reading is 0 total, which policy treats as unsupported.
use std::path::Path;
use sysinfo::Disks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readings {
    pub total_memory: u64,
    pub available_memory: u64,
    pub disk_free: u64,
    /// The operating system itself reports critical memory pressure.
    pub os_critical: bool,
}

#[cfg(target_os = "macos")]
fn sysctl_u32(name: &str) -> Option<u32> {
    let c = std::ffi::CString::new(name).ok()?;
    let mut value: u32 = 0;
    let mut len = std::mem::size_of::<u32>();
    // SAFETY: the name is NUL-terminated and the buffer is exactly `len` bytes.
    let rc = unsafe {
        libc::sysctlbyname(c.as_ptr(), (&mut value as *mut u32).cast(), &mut len, std::ptr::null_mut(), 0)
    };
    (rc == 0 && len == std::mem::size_of::<u32>()).then_some(value)
}

/// sysinfo's available memory reads 0 on a Mac that is compressing memory,
/// so ask macOS for its own percentage and pressure level instead.
#[cfg(target_os = "macos")]
fn available(total: u64, fallback: u64) -> (u64, bool) {
    let avail = sysctl_u32("kern.memorystatus_level")
        .filter(|p| *p <= 100)
        .map(|p| total / 100 * u64::from(p))
        .unwrap_or(fallback);
    let critical = sysctl_u32("kern.memorystatus_vm_pressure_level") == Some(4);
    (avail, critical)
}

#[cfg(not(target_os = "macos"))]
fn available(_total: u64, fallback: u64) -> (u64, bool) {
    (fallback, false)
}

pub fn read(data_dir: &Path) -> Readings {
    let mut r = read_memory();
    let disks = Disks::new_with_refreshed_list();
    r.disk_free = disks
        .list()
        .iter()
        .filter(|d| data_dir.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
        .unwrap_or(0);
    r
}

pub fn read_memory() -> Readings {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let total_memory = sys.total_memory();
    let (available_memory, os_critical) = available(total_memory, sys.available_memory());
    Readings { total_memory, available_memory, disk_free: 0, os_critical }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_running_computer_never_reads_zero() {
        let r = read_memory();
        assert!(r.total_memory > 0);
        assert!(r.available_memory > 0, "this was the 'can't run safely' bug");
        assert!(r.available_memory <= r.total_memory);
    }
}
