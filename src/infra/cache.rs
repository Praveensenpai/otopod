use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const CACHE_DIR: &str = "otopod";
const CACHE_FILE: &str = "cache.json";
const CACHE_VERSION: u32 = 1;
const SAMPLE_CHUNK_BYTES: usize = 1024 * 1024;
const STREAM_BUF_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheManifest {
    pub version: u32,
    pub entries: BTreeMap<String, CacheEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CacheEntry {
    pub video_path: PathBuf,
    pub video_size: u64,
    pub video_sample_hash: String,
    pub subtitle_hash: String,
    pub settings: String,
    pub output_path: PathBuf,
    pub output_size: u64,
    pub output_hash: String,
    pub line_count: usize,
    pub segment_count: usize,
    pub condensed_secs: f64,
    pub total_secs: Option<f64>,
    pub subtitle_source: String,
    pub condensed_at: u64,
}

pub struct CacheLookup<'a> {
    pub video_path: &'a Path,
    pub output_path: &'a Path,
    pub subtitle_hash: &'a str,
    pub settings: &'a str,
}

impl Default for CacheManifest {
    fn default() -> Self {
        Self {
            version: CACHE_VERSION,
            entries: BTreeMap::new(),
        }
    }
}

impl CacheManifest {
    /// Returns the default cache manifest path: `~/.cache/otopod/cache.json`.
    pub fn cache_path() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("~/.cache"))
            .join(CACHE_DIR)
            .join(CACHE_FILE)
    }

    /// Loads the cache manifest from the default XDG cache path.
    pub fn load() -> Self {
        Self::load_at(&Self::cache_path())
    }

    /// Loads a cache manifest from `path`, falling back to empty if missing or invalid.
    pub fn load_at(path: &Path) -> Self {
        let Ok(content) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(manifest) = serde_json::from_str::<Self>(&content) else {
            return Self::default();
        };
        if manifest.version != CACHE_VERSION {
            return Self::default();
        }
        manifest
    }

    /// Persists the cache manifest to the default XDG cache path.
    pub fn save(&self) -> Result<()> {
        self.save_at(&Self::cache_path())
    }

    /// Atomically writes the cache manifest to `path`.
    pub fn save_at(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create cache dir: {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self).context("Failed to serialize cache")?;
        let tmp_name = format!(
            ".{}.{}.tmp",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| CACHE_FILE.to_string()),
            std::process::id()
        );
        let tmp_path = path.with_file_name(tmp_name);
        std::fs::write(&tmp_path, json)
            .with_context(|| format!("Failed to write temp cache: {}", tmp_path.display()))?;
        std::fs::rename(&tmp_path, path)
            .with_context(|| format!("Failed to replace cache file: {}", path.display()))
    }

    /// Fast metadata-only check used for displaying `[DONE]` badges in the TUI.
    pub fn is_cached_output_valid(
        &self,
        video_path: &Path,
        output_path: &Path,
        settings: &str,
    ) -> bool {
        let Some(entry) = self.entries.get(&cache_key(video_path)) else {
            return false;
        };
        if entry.settings != settings || entry.output_path != output_path {
            return false;
        }
        let out_ok =
            std::fs::metadata(output_path).is_ok_and(|meta| meta.len() == entry.output_size);
        let vid_ok = std::fs::metadata(video_path).is_ok_and(|meta| meta.len() == entry.video_size);
        out_ok && vid_ok
    }

    /// Verifies input fingerprint, subtitle hash, settings, and existing output hash.
    pub fn find_valid_hit(&self, lookup: &CacheLookup<'_>) -> Option<&CacheEntry> {
        let entry = self.entries.get(&cache_key(lookup.video_path))?;
        if entry.settings != lookup.settings
            || entry.subtitle_hash != lookup.subtitle_hash
            || entry.output_path != lookup.output_path
        {
            return None;
        }
        let (out_size, out_hash) = hash_file_full(lookup.output_path).ok()?;
        if out_size != entry.output_size || out_hash != entry.output_hash {
            return None;
        }
        let (vid_size, vid_hash) = hash_file_sampled(lookup.video_path).ok()?;
        if vid_size != entry.video_size || vid_hash != entry.video_sample_hash {
            return None;
        }
        Some(entry)
    }

    /// Inserts or replaces the cache entry for a video file.
    pub fn record(&mut self, entry: CacheEntry) {
        self.entries.insert(cache_key(&entry.video_path), entry);
    }
}

/// Returns a canonicalized key string for indexing cache entries.
pub fn cache_key(video_path: &Path) -> String {
    std::fs::canonicalize(video_path)
        .unwrap_or_else(|_| video_path.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

/// Computes a fast SHA-256 fingerprint using file size plus head, middle, and tail chunks.
pub fn hash_file_sampled(path: &Path) -> Result<(u64, String)> {
    let mut file =
        File::open(path).with_context(|| format!("Failed to open file: {}", path.display()))?;
    let len = file
        .metadata()
        .with_context(|| format!("Failed to stat file: {}", path.display()))?
        .len();
    if len <= (SAMPLE_CHUNK_BYTES as u64) * 3 {
        return hash_reader_full(&mut file, len);
    }

    let mut hasher = Sha256::new();
    hasher.update(len.to_le_bytes());
    let mid_offset = (len / 2).saturating_sub((SAMPLE_CHUNK_BYTES as u64) / 2);
    let tail_offset = len.saturating_sub(SAMPLE_CHUNK_BYTES as u64);

    for offset in [0u64, mid_offset, tail_offset] {
        hash_chunk_at(&mut file, offset, SAMPLE_CHUNK_BYTES, &mut hasher)?;
    }
    Ok((len, format_hex(&hasher.finalize())))
}

/// Computes the full SHA-256 hash of a file (used for small `.opus` outputs).
pub fn hash_file_full(path: &Path) -> Result<(u64, String)> {
    let mut file =
        File::open(path).with_context(|| format!("Failed to open file: {}", path.display()))?;
    let len = file
        .metadata()
        .with_context(|| format!("Failed to stat file: {}", path.display()))?
        .len();
    hash_reader_full(&mut file, len)
}

/// Computes the lowercase hex SHA-256 digest of an in-memory byte slice.
pub fn hash_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format_hex(&hasher.finalize())
}

/// Returns the current UNIX timestamp in seconds.
pub fn unix_timestamp_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hash_reader_full(file: &mut File, len: u64) -> Result<(u64, String)> {
    let mut hasher = Sha256::new();
    hasher.update(len.to_le_bytes());
    let mut buf = vec![0u8; STREAM_BUF_BYTES];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok((len, format_hex(&hasher.finalize())))
}

fn hash_chunk_at(file: &mut File, offset: u64, size: usize, hasher: &mut Sha256) -> Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    let mut remaining = size;
    let mut buf = vec![0u8; STREAM_BUF_BYTES];
    while remaining > 0 {
        let to_read = remaining.min(buf.len());
        let read = file.read(&mut buf[..to_read])?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        remaining -= read;
    }
    Ok(())
}

fn format_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn make_entry(video: &Path, output: &Path, sub_hash: &str, settings: &str) -> CacheEntry {
        let (video_size, video_sample_hash) = hash_file_sampled(video).expect("hash video");
        let (output_size, output_hash) = hash_file_full(output).expect("hash output");
        CacheEntry {
            video_path: video.to_path_buf(),
            video_size,
            video_sample_hash,
            subtitle_hash: sub_hash.to_string(),
            settings: settings.to_string(),
            output_path: output.to_path_buf(),
            output_size,
            output_hash,
            line_count: 10,
            segment_count: 5,
            condensed_secs: 42.0,
            total_secs: Some(120.0),
            subtitle_source: "External (test.srt)".to_string(),
            condensed_at: 1_700_000_000,
        }
    }

    #[test]
    fn test_cache_roundtrip_hit_and_invalidations() {
        let dir = tempdir().expect("tempdir");
        let video = dir.path().join("ep01.mkv");
        let output = dir.path().join("ep01.opus");
        let cache_file = dir.path().join("cache.json");
        std::fs::write(&video, b"fake video payload").expect("write video");
        std::fs::write(&output, b"fake opus payload").expect("write output");

        let sub_hash = hash_bytes(b"subtitle content");
        let settings = "pad=0.3;libopus;64k";
        let mut manifest = CacheManifest::default();
        manifest.record(make_entry(&video, &output, &sub_hash, settings));
        manifest.save_at(&cache_file).expect("save cache");

        let loaded = CacheManifest::load_at(&cache_file);
        let lookup = CacheLookup {
            video_path: &video,
            output_path: &output,
            subtitle_hash: &sub_hash,
            settings,
        };
        assert!(loaded.find_valid_hit(&lookup).is_some());
        assert!(loaded.is_cached_output_valid(&video, &output, settings));

        let wrong_sub = CacheLookup {
            subtitle_hash: "different",
            ..lookup
        };
        assert!(loaded.find_valid_hit(&wrong_sub).is_none());

        let wrong_settings = CacheLookup {
            settings: "pad=0.5;libopus;64k",
            ..lookup
        };
        assert!(loaded.find_valid_hit(&wrong_settings).is_none());

        std::fs::write(&video, b"fake video payloaX").expect("tamper video same size");
        assert!(loaded.find_valid_hit(&lookup).is_none());
        std::fs::write(&video, b"fake video payload").expect("restore video");

        std::fs::write(&output, b"corrupted payload").expect("tamper output");
        assert!(loaded.find_valid_hit(&lookup).is_none());

        std::fs::remove_file(&output).expect("remove output");
        assert!(loaded.find_valid_hit(&lookup).is_none());
        assert!(!loaded.is_cached_output_valid(&video, &output, settings));
    }

    #[test]
    fn test_sampled_hash_large_file_detects_middle_change() {
        let dir = tempdir().expect("tempdir");
        let video = dir.path().join("big.mkv");
        let total_len = SAMPLE_CHUNK_BYTES * 4;
        let mut data = vec![0x11u8; total_len];
        std::fs::write(&video, &data).expect("write big video");
        let (size_a, hash_a) = hash_file_sampled(&video).expect("hash a");
        assert_eq!(size_a, total_len as u64);

        data[total_len / 2] = 0x22;
        std::fs::write(&video, &data).expect("write tampered big video");
        let (_, hash_b) = hash_file_sampled(&video).expect("hash b");
        assert_ne!(hash_a, hash_b);
    }
}
