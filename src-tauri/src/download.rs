//! Resumable model download with SHA-256 verification (LOCAL-AI-APP.md Step 5).
use crate::models::ModelSpec;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("offline")]
    Offline,
    #[error("disk full")]
    DiskFull,
    #[error("failed: {0}")]
    Other(String),
}

pub fn final_path(dir: &Path, spec: &ModelSpec) -> PathBuf {
    dir.join(format!("{}.gguf", spec.id))
}

pub fn part_path(dir: &Path, spec: &ModelSpec) -> PathBuf {
    dir.join(format!("{}.gguf.part", spec.id))
}

/// Retry delays: 1, 2, 4, 8 seconds, then every 15 seconds.
pub fn retry_delay(attempt: u32) -> Duration {
    match attempt {
        0 => Duration::from_secs(1),
        1 => Duration::from_secs(2),
        2 => Duration::from_secs(4),
        3 => Duration::from_secs(8),
        _ => Duration::from_secs(15),
    }
}

pub fn sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut f, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn classify(e: &reqwest::Error) -> DownloadError {
    if e.is_connect() || e.is_timeout() || e.is_body() || e.is_request() {
        DownloadError::Offline
    } else {
        DownloadError::Other(e.to_string())
    }
}

fn io_error(e: std::io::Error) -> DownloadError {
    if e.kind() == ErrorKind::StorageFull {
        DownloadError::DiskFull
    } else {
        DownloadError::Other(e.to_string())
    }
}

/// One attempt: resume from the part file when the server supports ranges.
async fn attempt(
    client: &reqwest::Client,
    spec: &ModelSpec,
    part: &Path,
    on_progress: &(dyn Fn(u64, u64) + Send + Sync),
) -> Result<(), DownloadError> {
    let mut have = tokio::fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    if have > spec.bytes {
        tokio::fs::remove_file(part).await.ok();
        have = 0;
    }
    if have == spec.bytes {
        return Ok(()); // complete; only the check is left
    }
    let mut req = client.get(spec.url());
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = req.send().await.map_err(|e| classify(&e))?;
    let status = resp.status();
    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        tokio::fs::remove_file(part).await.ok();
        return Err(DownloadError::Other("range refused; restarting".into()));
    }
    if !status.is_success() {
        return Err(DownloadError::Other(format!("http {status}")));
    }
    // 200 means the server ignored the range: start over.
    let resuming = have > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resuming {
        have = 0;
    }
    let mut file = if resuming {
        tokio::fs::OpenOptions::new().append(true).open(part).await
    } else {
        tokio::fs::File::create(part).await
    }
    .map_err(io_error)?;

    let mut done = have;
    on_progress(done, spec.bytes);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| classify(&e))?;
        file.write_all(&chunk).await.map_err(io_error)?;
        done += chunk.len() as u64;
        on_progress(done, spec.bytes);
    }
    file.flush().await.map_err(io_error)?;
    Ok(())
}

/// Download until the file is verified. Returns the final path.
/// Retries forever on network errors; a failed hash gets one restart from zero.
pub async fn download_model(
    client: &reqwest::Client,
    spec: &ModelSpec,
    dir: &Path,
    on_progress: &(dyn Fn(u64, u64) + Send + Sync),
    on_problem: &(dyn Fn(&DownloadError) + Send + Sync),
) -> Result<PathBuf, DownloadError> {
    tokio::fs::create_dir_all(dir).await.map_err(io_error)?;
    let final_file = final_path(dir, spec);
    let part = part_path(dir, spec);
    if final_file.exists() && sha256_hex(&final_file).ok().as_deref() == Some(spec.sha256) {
        return Ok(final_file);
    }

    let mut hash_failures = 0;
    let mut attempt_no: u32 = 0;
    loop {
        match attempt(client, spec, &part, on_progress).await {
            Ok(()) => {
                let size = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
                if size == spec.bytes {
                    let part_for_hash = part.clone();
                    let hash = tokio::task::spawn_blocking(move || sha256_hex(&part_for_hash))
                        .await
                        .map_err(|e| DownloadError::Other(e.to_string()))?
                        .map_err(io_error)?;
                    if hash == spec.sha256 {
                        tokio::fs::rename(&part, &final_file).await.map_err(io_error)?;
                        return Ok(final_file);
                    }
                    tokio::fs::remove_file(&part).await.ok();
                    hash_failures += 1;
                    if hash_failures >= 2 {
                        return Err(DownloadError::Other("checksum mismatch".into()));
                    }
                }
            }
            Err(DownloadError::DiskFull) => return Err(DownloadError::DiskFull),
            Err(e) => on_problem(&e),
        }
        tokio::time::sleep(retry_delay(attempt_no)).await;
        attempt_no = attempt_no.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_schedule_matches_plan() {
        assert_eq!(retry_delay(0).as_secs(), 1);
        assert_eq!(retry_delay(1).as_secs(), 2);
        assert_eq!(retry_delay(2).as_secs(), 4);
        assert_eq!(retry_delay(3).as_secs(), 8);
        assert_eq!(retry_delay(4).as_secs(), 15);
        assert_eq!(retry_delay(99).as_secs(), 15);
    }

    #[test]
    fn sha256_of_known_bytes() {
        let dir = std::env::temp_dir().join(format!("localai-sha-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_hex(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// LOCALAI_DIR=... cargo test real_resume -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_resume() {
        let dir = PathBuf::from(std::env::var("LOCALAI_DIR").unwrap());
        for spec in &crate::models::MODELS[1..] {
            let before = std::fs::metadata(part_path(&dir, spec)).map(|m| m.len()).unwrap_or(0);
            let first = std::sync::Mutex::new(None);
            let path = download_model(
                &reqwest::Client::new(), spec, &dir,
                &|done, _| { first.lock().unwrap().get_or_insert(done); },
                &|e| println!("problem: {e}"),
            ).await.unwrap();
            println!("{} resumed at {before}, first progress {:?}", spec.id, first.lock().unwrap());
            assert_eq!(sha256_hex(&path).unwrap(), spec.sha256);
        }
    }
}
