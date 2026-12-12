//! Bounded LRU audio disk cache to avoid re-downloading looped/repeated tracks.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tokio::process::Command;

use crate::config::Config;
use crate::media::parser::ytdlp_base_args;

/// Disk-backed LRU cache keyed by deterministic 64-bit hash of the track query/URL.
#[derive(Clone, Debug)]
pub struct AudioCache {
    dir: PathBuf,
    max_bytes: u64,
}

impl AudioCache {
    /// Create a cache handle pointing at `dir` with capacity `max_bytes` (`0` disables caching).
    #[must_use]
    pub fn new(dir: PathBuf, max_bytes: u64) -> Self {
        Self { dir, max_bytes }
    }

    /// Return `true` if caching is enabled.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.max_bytes > 0
    }

    /// Compute the deterministic cache file path for `key`.
    #[must_use]
    pub fn path_for(&self, key: &str) -> PathBuf {
        let hash = fnv1a_64(key.as_bytes());
        self.dir.join(format!("{hash:016x}.webm"))
    }

    /// Check if `key` is already cached; updates its modification time on hit (LRU touch).
    pub async fn get(&self, key: &str) -> Option<PathBuf> {
        if !self.is_enabled() {
            return None;
        }
        let path = self.path_for(key);
        let meta = tokio::fs::metadata(&path).await.ok()?;
        if !meta.is_file() || meta.len() == 0 {
            return None;
        }
        touch_file(&path).await;
        Some(path)
    }

    /// Download audio for `query` into cache in the background and evict oldest entries if over budget.
    pub async fn populate(&self, config: &Config, query: &str) {
        if !self.is_enabled() {
            return;
        }
        if self.get(query).await.is_some() {
            return;
        }
        if let Err(err) = tokio::fs::create_dir_all(&self.dir).await {
            tracing::warn!(?err, "failed to create audio cache directory");
            return;
        }

        let target = self.path_for(query);
        let tmp_template = self
            .dir
            .join(format!("{:016x}.part.%(ext)s", fnv1a_64(query.as_bytes())));

        let mut args = ytdlp_base_args(config);
        args.extend([
            "-f".to_owned(),
            "bestaudio[ext=webm]/bestaudio".to_owned(),
            "--no-playlist".to_owned(),
            "--default-search".to_owned(),
            "ytsearch".to_owned(),
            "-o".to_owned(),
            tmp_template.to_string_lossy().into_owned(),
            "--remux-video".to_owned(),
            "webm".to_owned(),
            query.to_owned(),
        ]);

        let status = Command::new(&config.ytdlp_path).args(&args).output().await;
        match status {
            Ok(out) if out.status.success() => {
                // Find the `.part.*` output file and move it atomically to `target`.
                let prefix = format!("{:016x}.part.", fnv1a_64(query.as_bytes()));
                if let Ok(mut entries) = tokio::fs::read_dir(&self.dir).await {
                    while let Ok(Some(entry)) = entries.next_entry().await {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.starts_with(&prefix) {
                                let _ = tokio::fs::rename(entry.path(), &target).await;
                                break;
                            }
                        }
                    }
                }
                if let Err(err) = evict_lru_to_cap(&self.dir, self.max_bytes).await {
                    tracing::warn!(?err, "audio cache LRU eviction failed");
                }
            }
            Ok(out) => {
                tracing::debug!(
                    status = %out.status,
                    "background audio cache download skipped/failed"
                );
            }
            Err(err) => {
                tracing::debug!(?err, "failed to spawn yt-dlp for background audio cache");
            }
        }
    }
}

/// Evict least-recently-used files in `dir` until total byte size is `<= max_bytes`.
pub async fn evict_lru_to_cap(dir: &Path, max_bytes: u64) -> std::io::Result<()> {
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;

    let mut rd = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = rd.next_entry().await? {
        let path = entry.path();
        let meta = match entry.metadata().await {
            Ok(m) if m.is_file() => m,
            _ => continue,
        };
        let len = meta.len();
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        total = total.saturating_add(len);
        files.push((path, len, mtime));
    }

    if total <= max_bytes {
        return Ok(());
    }

    // Oldest modified time first (LRU).
    files.sort_by_key(|(_, _, mtime)| *mtime);
    for (path, len, _) in files {
        if total <= max_bytes {
            break;
        }
        if tokio::fs::remove_file(&path).await.is_ok() {
            total = total.saturating_sub(len);
        }
    }
    Ok(())
}

async fn touch_file(path: &Path) {
    if let Ok(file) = tokio::fs::OpenOptions::new().write(true).open(path).await {
        let std_file = file.into_std().await;
        let _ = std_file.set_modified(SystemTime::now());
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lru_evicts_oldest_files_when_over_budget() {
        let dir = std::env::temp_dir().join(format!("rdm_bot_cache_test_{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir)
            .await
            .expect("creates temp dir");

        let old_file = dir.join("old.webm");
        let new_file = dir.join("new.webm");
        tokio::fs::write(&old_file, vec![1u8; 60])
            .await
            .expect("writes old");
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        tokio::fs::write(&new_file, vec![2u8; 60])
            .await
            .expect("writes new");

        evict_lru_to_cap(&dir, 70).await.expect("evicts cleanly");

        assert!(!old_file.exists(), "oldest file should be evicted");
        assert!(new_file.exists(), "newest file should remain");

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
