use crate::domain::subtitle::merge_intervals;
use crate::infra::ffmpeg;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub const DIALOGUE_PADDING_SECS: f64 = 0.3;

/// Summary metrics produced after condensing a single video's dialogue audio.
#[derive(Debug, Clone)]
pub struct CondenseOutcome {
    pub output_path: PathBuf,
    pub subtitle_source: String,
    pub line_count: usize,
    pub segment_count: usize,
    pub condensed_secs: f64,
    pub total_secs: Option<f64>,
}

/// Condenses a video using an explicit subtitle path or auto-discovered external/embedded subtitle.
pub fn condense_video_with_phase<F>(
    video_path: &Path,
    explicit_sub: Option<&Path>,
    output_dir: &Path,
    mut on_phase: F,
) -> Result<CondenseOutcome>
where
    F: FnMut(&str),
{
    let (sub_path, subtitle_source, is_temp) =
        resolve_subtitle_source(video_path, explicit_sub, &mut on_phase)?;

    on_phase("Parsing subtitle timestamps...");
    let raw_intervals = ffmpeg::parse_subtitle(&sub_path);
    if is_temp {
        let _ = std::fs::remove_file(&sub_path);
    }
    let raw_intervals = raw_intervals?;
    if raw_intervals.is_empty() {
        anyhow::bail!(
            "No valid subtitle intervals found in {}",
            sub_path.display()
        );
    }

    let merged = merge_intervals(&raw_intervals, DIALOGUE_PADDING_SECS);
    let stem = video_path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| "audio".into());
    let output_path = output_dir.join(format!("{}.opus", stem));

    on_phase(&format!("Condensing {} dialogue segments...", merged.len()));
    let condensed_secs = ffmpeg::condense_audio(video_path, &merged, &output_path)?;
    let total_secs = ffmpeg::get_audio_duration(video_path);

    Ok(CondenseOutcome {
        output_path,
        subtitle_source,
        line_count: raw_intervals.len(),
        segment_count: merged.len(),
        condensed_secs,
        total_secs,
    })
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
