use crate::domain::subtitle::{build_select_filter, parse_subtitle_str, SubtitleInterval};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const EMBEDDED_SUB_MIN_BYTES: u64 = 50;
const EMBEDDED_TRACK_MAPS: &[&str] = &["0:s:m:language:jpn", "0:s:m:language:ja", "0:s:0"];

/// Reads and parses subtitle intervals from an SRT or ASS file on disk.
pub fn parse_subtitle(sub_path: &Path) -> Result<Vec<SubtitleInterval>> {
    let content = std::fs::read_to_string(sub_path)
        .with_context(|| format!("Cannot read subtitle file: {}", sub_path.display()))?;
    parse_subtitle_str(&content)
}

/// Runs a single-pass ffmpeg audio condense directly to the output `.opus` file.
pub fn condense_audio(
    video_path: &Path,
    intervals: &[SubtitleInterval],
    output_path: &Path,
) -> Result<f64> {
    let filter = build_select_filter(intervals);
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Cannot create output directory: {}", parent.display()))?;
    }

    let output = Command::new("ffmpeg")
        .stdin(Stdio::null())
        .args([
            "-nostdin",
            "-y",
            "-i",
            &video_path.to_string_lossy(),
            "-af",
            &filter,
            "-vn",
            "-map_metadata",
            "-1",
            "-c:a",
            "libopus",
            "-b:a",
            "64k",
            &output_path.to_string_lossy(),
        ])
        .output()
        .context("Failed to spawn ffmpeg. Is ffmpeg installed and in PATH?")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!(
            "ffmpeg exited with non-zero status while condensing audio from: {}\nFFmpeg Error:\n{}",
            video_path.display(),
            stderr
        );
    }

    let total_secs: f64 = intervals.iter().map(|iv| iv.end_secs - iv.start_secs).sum();
    Ok(total_secs)
}

/// Finds an external subtitle file alongside a video file.
pub fn find_subtitle(video_path: &Path) -> Option<PathBuf> {
    crate::infra::subtitles::find_external_subtitle(video_path)
}

/// Probes embedded text subtitle tracks in a video container using `ffprobe`.
pub fn probe_embedded_subtitle(video_path: &Path) -> Option<String> {
    let output = Command::new("ffprobe")
        .stdin(Stdio::null())
        .args([
            "-v",
            "error",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=codec_name:stream_tags=language",
            "-of",
            "csv=p=0",
            &video_path.to_string_lossy(),
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    crate::infra::subtitles::parse_embedded_probe_output(&stdout)
}

fn try_extract_track(video_path: &Path, map: &str, tmp_sub: &Path) -> bool {
    let Ok(status) = Command::new("ffmpeg")
        .stdin(Stdio::null())
        .args([
            "-nostdin",
            "-y",
            "-i",
            &video_path.to_string_lossy(),
            "-map",
            map,
            "-c:s",
            "srt",
            &tmp_sub.to_string_lossy(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    else {
        return false;
    };

    if !status.success() {
        return false;
    }

    std::fs::metadata(tmp_sub).is_ok_and(|meta| meta.len() > EMBEDDED_SUB_MIN_BYTES)
}

/// Extracts an embedded subtitle track from the video container using ffmpeg.
pub fn extract_embedded_subtitle(video_path: &Path) -> Option<PathBuf> {
    let stem = video_path.file_stem().unwrap_or_default().to_string_lossy();
    let tmp_sub = std::env::temp_dir().join(format!("otopod_embedded_{}.srt", stem));
    let _ = std::fs::remove_file(&tmp_sub);

    EMBEDDED_TRACK_MAPS
        .iter()
        .any(|map| try_extract_track(video_path, map, &tmp_sub))
        .then_some(tmp_sub)
}

/// Queries the audio stream duration of a video file using ffprobe.
pub fn get_audio_duration(video_path: &Path) -> Option<f64> {
    let output = Command::new("ffprobe")
        .stdin(Stdio::null())
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            &video_path.to_string_lossy(),
        ])
        .output()
        .ok()?;

    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}
