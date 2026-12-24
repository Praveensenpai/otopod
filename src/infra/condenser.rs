use crate::domain::subtitle::{merge_intervals, parse_subtitle_str};
use crate::infra::cache::{
    hash_bytes, hash_file_full, hash_file_sampled, unix_timestamp_now, CacheEntry, CacheLookup,
    CacheManifest,
};
use crate::infra::ffmpeg;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub const DIALOGUE_PADDING_SECS: f64 = 0.3;

/// Options controlling subtitle selection, output location, and cache bypass.
#[derive(Debug, Clone, Copy)]
pub struct CondenseOptions<'a> {
    pub explicit_sub: Option<&'a Path>,
    pub output_dir: &'a Path,
    pub force: bool,
}

/// Summary metrics produced after condensing (or skipping a cached) video.
#[derive(Debug, Clone)]
pub struct CondenseOutcome {
    pub output_path: PathBuf,
    pub subtitle_source: String,
    pub line_count: usize,
    pub segment_count: usize,
    pub condensed_secs: f64,
    pub total_secs: Option<f64>,
    pub skipped: bool,
}

/// Returns the canonical settings signature stored in the cache manifest.
pub fn condense_settings() -> String {
    format!("pad={};libopus;64k", DIALOGUE_PADDING_SECS)
}

/// Computes the expected `.opus` output path for a given video and output directory.
pub fn expected_output_path(video_path: &Path, output_dir: &Path) -> PathBuf {
    let stem = video_path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| "audio".into());
    output_dir.join(format!("{}.opus", stem))
}

/// Condenses a video unless a valid cache entry matches video, subtitle, settings, and output.
pub fn condense_video_with_phase<F>(
    video_path: &Path,
    options: &CondenseOptions<'_>,
    mut on_phase: F,
) -> Result<CondenseOutcome>
where
    F: FnMut(&str),
{
    let (sub_path, subtitle_source, is_temp) =
        resolve_subtitle_source(video_path, options.explicit_sub, &mut on_phase)?;

    on_phase("Parsing subtitle timestamps...");
    let sub_content = read_and_cleanup_sub(&sub_path, is_temp)?;
    let subtitle_hash = hash_bytes(sub_content.as_bytes());
    let output_path = expected_output_path(video_path, options.output_dir);
    let settings = condense_settings();

    if !options.force {
        if let Some(cached) = try_cache_hit(video_path, &output_path, &subtitle_hash, &settings) {
            on_phase("Already condensed (cache verified) — skipping");
            return Ok(cached);
        }
    }

    let raw_intervals = parse_subtitle_str(&sub_content)?;
    if raw_intervals.is_empty() {
        anyhow::bail!(
            "No valid subtitle intervals found in {}",
            sub_path.display()
        );
    }

    let merged = merge_intervals(&raw_intervals, DIALOGUE_PADDING_SECS);
    on_phase(&format!("Condensing {} dialogue segments...", merged.len()));
    let condensed_secs = ffmpeg::condense_audio(video_path, &merged, &output_path)?;
    let total_secs = ffmpeg::get_audio_duration(video_path);

    let outcome = CondenseOutcome {
        output_path,
        subtitle_source,
        line_count: raw_intervals.len(),
        segment_count: merged.len(),
        condensed_secs,
        total_secs,
        skipped: false,
    };
    save_cache_entry(video_path, &subtitle_hash, &settings, &outcome)?;
    Ok(outcome)
}

fn read_and_cleanup_sub(sub_path: &Path, is_temp: bool) -> Result<String> {
    let result = std::fs::read_to_string(sub_path)
        .with_context(|| format!("Cannot read subtitle file: {}", sub_path.display()));
    if is_temp {
        let _ = std::fs::remove_file(sub_path);
    }
    result
}

fn try_cache_hit(
    video_path: &Path,
    output_path: &Path,
    subtitle_hash: &str,
    settings: &str,
) -> Option<CondenseOutcome> {
    let manifest = CacheManifest::load();
    let lookup = CacheLookup {
        video_path,
        output_path,
        subtitle_hash,
        settings,
    };
    let entry = manifest.find_valid_hit(&lookup)?;
    Some(CondenseOutcome {
        output_path: entry.output_path.clone(),
        subtitle_source: entry.subtitle_source.clone(),
        line_count: entry.line_count,
        segment_count: entry.segment_count,
        condensed_secs: entry.condensed_secs,
        total_secs: entry.total_secs,
        skipped: true,
    })
}

fn save_cache_entry(
    video_path: &Path,
    subtitle_hash: &str,
    settings: &str,
    outcome: &CondenseOutcome,
) -> Result<()> {
    let (video_size, video_sample_hash) = hash_file_sampled(video_path)?;
    let (output_size, output_hash) = hash_file_full(&outcome.output_path)?;
    let mut manifest = CacheManifest::load();
    manifest.record(CacheEntry {
        video_path: video_path.to_path_buf(),
        video_size,
        video_sample_hash,
        subtitle_hash: subtitle_hash.to_string(),
        settings: settings.to_string(),
        output_path: outcome.output_path.clone(),
        output_size,
        output_hash,
        line_count: outcome.line_count,
        segment_count: outcome.segment_count,
        condensed_secs: outcome.condensed_secs,
        total_secs: outcome.total_secs,
        subtitle_source: outcome.subtitle_source.clone(),
        condensed_at: unix_timestamp_now(),
    });
    manifest.save()
}

fn resolve_subtitle_source<F>(
    video_path: &Path,
    explicit_sub: Option<&Path>,
    on_phase: &mut F,
) -> Result<(PathBuf, String, bool)>
where
    F: FnMut(&str),
{
    if let Some(path) = explicit_sub {
        let name = display_filename(path, "subtitle");
        return Ok((path.to_path_buf(), format!("External ({})", name), false));
    }

    if let Some(external) = ffmpeg::find_subtitle(video_path) {
        let name = display_filename(&external, "subtitle");
        return Ok((external, format!("External ({})", name), false));
    }

    on_phase("Extracting embedded subtitle stream...");
    let embedded = ffmpeg::extract_embedded_subtitle(video_path).with_context(|| {
        format!(
            "No external or embedded subtitle found for {}",
            display_filename(video_path, "video")
        )
    })?;
    Ok((embedded, "Embedded track".to_string(), true))
}

fn display_filename(path: &Path, fallback: &str) -> String {
    path.file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback.to_string())
}
