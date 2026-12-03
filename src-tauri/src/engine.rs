//! Starts, checks and stops the bundled llama-server (LOCAL-AI-APP.md Step 6).
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const CONTEXT_SMALL_MACHINE: u32 = 4096;
pub const CONTEXT_LARGE_MACHINE: u32 = 8192;
const SMALL_MACHINE_BYTES: u64 = 12 * 1024 * 1024 * 1024;

pub fn context_for(total_memory: u64) -> u32 {
    if total_memory < SMALL_MACHINE_BYTES {
        CONTEXT_SMALL_MACHINE
    } else {
        CONTEXT_LARGE_MACHINE
    }
}

pub fn free_port() -> std::io::Result<u16> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

/// The exact arguments from Step 6. Pure so the plan can be checked by test.
pub fn build_args(model: &Path, port: u16, api_key: &str, ctx: u32, threads: u32) -> Vec<String> {
    vec![
        "-m".into(),
        model.display().to_string(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        port.to_string(),
        "--api-key".into(),
        api_key.into(),
        "-c".into(),
        ctx.to_string(),
        "-np".into(),
        "1".into(),
        "-ngl".into(),
        "auto".into(),
        "-fit".into(),
        "on".into(),
        "-t".into(),
        threads.max(1).to_string(),
        "--no-ui".into(),
        "--reasoning-format".into(),
        "deepseek".into(),
        "--reasoning-budget".into(),
        "2048".into(),
        "--sleep-idle-seconds".into(),
        "600".into(),
    ]
}

pub fn pid_file(data_dir: &Path) -> PathBuf {
    data_dir.join("engine.pid")
}

/// One quick health check.
pub async fn is_healthy(client: &reqwest::Client, port: u16) -> bool {
    client
        .get(format!("http://127.0.0.1:{port}/health"))
        .timeout(Duration::from_millis(800))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_match_the_plan() {
        let a = build_args(Path::new("/m/x.gguf"), 9123, "key", 4096, 0);
        let joined = a.join(" ");
        for must in [
            "-m /m/x.gguf",
            "--host 127.0.0.1",
            "--port 9123",
            "--api-key key",
            "-c 4096",
            "-np 1",
            "-ngl auto",
            "-fit on",
            "-t 1",
            "--no-ui",
            "--reasoning-format deepseek",
            "--reasoning-budget 2048",
            "--sleep-idle-seconds 600",
        ] {
            assert!(joined.contains(must), "missing {must}: {joined}");
        }
        assert!(!joined.contains("0.0.0.0"));
    }

    #[test]
    fn context_depends_on_memory() {
        assert_eq!(context_for(8 * 1024 * 1024 * 1024), CONTEXT_SMALL_MACHINE);
        assert_eq!(context_for(16 * 1024 * 1024 * 1024), CONTEXT_LARGE_MACHINE);
    }

    #[test]
    fn free_port_is_usable() {
        assert!(free_port().unwrap() > 0);
    }
}
