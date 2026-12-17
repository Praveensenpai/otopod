use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt"];
const PREFERRED_LANGS: &[&str] = &["ja", "jpn", "jp"];
const TEXT_SUBTITLE_CODECS: &[&str] =
    &["subrip", "srt", "ass", "ssa", "mov_text", "webvtt", "text"];

/// Availability state of a subtitle source for a discovered video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubtitleAvailability {
    Checking,
    External(PathBuf),
    Embedded(Option<String>),
    Unavailable,
}

impl SubtitleAvailability {
    /// Returns true if a usable external or embedded subtitle is available.
    pub fn is_available(&self) -> bool {
        matches!(self, Self::External(_) | Self::Embedded(_))
    }

    /// Returns true while embedded streams are still being probed.
    pub fn is_checking(&self) -> bool {
        matches!(self, Self::Checking)
    }

    /// Returns the compact badge label for list rendering.
    pub fn badge(&self) -> &'static str {
        match self {
            Self::External(_) => "[EXT]",
            Self::Embedded(_) => "[EMB]",
            Self::Checking => "[...]",
            Self::Unavailable => "[NO SUB]",
        }
    }
}

/// Returns true if the extension is a supported text subtitle format.
pub fn is_subtitle_extension(ext: &str) -> bool {
    SUBTITLE_EXTENSIONS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(ext))
}

/// Returns true if an ffprobe codec name is a text subtitle format convertible to SRT.
pub fn is_text_subtitle_codec(codec: &str) -> bool {
    TEXT_SUBTITLE_CODECS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(codec.trim()))
}

fn matches_prefix_boundary(sub_stem: &str, base: &str) -> bool {
    sub_stem == base
        || sub_stem
            .strip_prefix(base)
            .is_some_and(|rest| rest.starts_with('.'))
}

fn score_external_candidate(candidate: &str, video_stem: &str, video_name: &str) -> Option<u8> {
    let (sub_stem, ext) = candidate.rsplit_once('.')?;
    if !is_subtitle_extension(ext) {
        return None;
    }

    let suffix = if matches_prefix_boundary(sub_stem, video_stem) {
        &sub_stem[video_stem.len()..]
    } else if !video_name.is_empty() && matches_prefix_boundary(sub_stem, video_name) {
        &sub_stem[video_name.len()..]
    } else {
        return None;
    };

    let lang_tag = suffix.trim_start_matches('.').to_ascii_lowercase();
    let lang_rank = if PREFERRED_LANGS.contains(&lang_tag.as_str()) {
        0
    } else if lang_tag.is_empty() {
        1
    } else {
        2
    };
    let ext_rank = match ext.to_ascii_lowercase().as_str() {
        "srt" => 0,
        "ass" => 1,
        "ssa" => 2,
        _ => 3,
    };
    Some(lang_rank * 4 + ext_rank)
}

fn collect_dir_filenames(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            file_type
                .is_file()
                .then(|| entry.file_name().into_string().ok())?
        })
        .collect();
    names.sort();
    names
}

fn best_external_match(video_path: &Path, dir_files: &[String]) -> Option<PathBuf> {
    let parent = video_path.parent()?;
    let video_stem = video_path.file_stem()?.to_str()?;
    let video_name = video_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    dir_files
        .iter()
        .filter_map(|name| {
            let score = score_external_candidate(name, video_stem, video_name)?;
            Some((score, name))
        })
        .min_by(|(a_score, a_name), (b_score, b_name)| {
            a_score.cmp(b_score).then_with(|| a_name.cmp(b_name))
        })
        .map(|(_, name)| parent.join(name))
}

/// Finds the best matching external sidecar subtitle alongside a single video.
pub fn find_external_subtitle(video_path: &Path) -> Option<PathBuf> {
    let parent = video_path.parent()?;
    let files = collect_dir_filenames(parent);
    best_external_match(video_path, &files)
}

/// Detects initial subtitle availability using fast cached directory reads.
pub fn detect_initial_availability(videos: &[PathBuf]) -> Vec<SubtitleAvailability> {
    let mut dir_cache: HashMap<PathBuf, Vec<String>> = HashMap::new();
    videos
        .iter()
        .map(|video| {
            let Some(parent) = video.parent() else {
                return SubtitleAvailability::Unavailable;
            };
            let files = dir_cache
                .entry(parent.to_path_buf())
                .or_insert_with(|| collect_dir_filenames(parent));
            match best_external_match(video, files) {
                Some(sub_path) => SubtitleAvailability::External(sub_path),
                None if video.is_file() => SubtitleAvailability::Checking,
                None => SubtitleAvailability::Unavailable,
            }
        })
        .collect()
}

/// Parses `ffprobe` CSV lines (`codec,lang` or `codec`) into a human-readable track label.
pub fn parse_embedded_probe_output(stdout: &str) -> Option<String> {
    let mut best: Option<(u8, String)> = None;
    let mut seen = HashSet::new();

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, ',');
        let codec = parts.next().unwrap_or("").trim();
        let lang = parts.next().unwrap_or("").trim();
        if !is_text_subtitle_codec(codec) {
            continue;
        }

        let rank = if PREFERRED_LANGS.iter().any(|l| l.eq_ignore_ascii_case(lang)) {
            0
        } else {
            1
        };
        let label = if lang.is_empty() {
            codec.to_string()
        } else {
            format!("{} / {}", lang, codec)
        };
        if seen.insert(label.clone()) && best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, label));
        }
    }

    best.map(|(_, label)| label)
}

/// Spawns a background worker to probe embedded subtitle tracks via `ffprobe`.
pub fn spawn_subtitle_probe_worker(
    targets: Vec<(usize, PathBuf)>,
    cancel: Arc<AtomicBool>,
) -> mpsc::Receiver<(usize, SubtitleAvailability)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (idx, path) in targets {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let status = match crate::infra::ffmpeg::probe_embedded_subtitle(&path) {
                Some(label) => SubtitleAvailability::Embedded(Some(label)),
                None => SubtitleAvailability::Unavailable,
            };
            if tx.send((idx, status)).is_err() {
                break;
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;

    #[test]
    fn test_detect_initial_availability_prefers_ja_and_avoids_prefix_collisions() {
        let dir = tempdir().expect("create tempdir");
        let ep1 = dir.path().join("K-ON! - E01 [1080p].mkv");
        let ep7 = dir.path().join("K-ON! - E07 [1080p].mkv");
        let ep10 = dir.path().join("K-ON! - E010 [1080p].mkv");

        File::create(&ep1).expect("ep1");
        File::create(&ep7).expect("ep7");
        File::create(&ep10).expect("ep10");

        let ep1_en = dir.path().join("K-ON! - E01 [1080p].en.srt");
        let ep1_ja = dir.path().join("K-ON! - E01 [1080p].ja.srt");
        let ep7_ass = dir.path().join("K-ON! - E07 [1080p].ass");
        File::create(&ep1_en).expect("ep1 en");
        File::create(&ep1_ja).expect("ep1 ja");
        File::create(&ep7_ass).expect("ep7 ass");

        let states = detect_initial_availability(&[ep1, ep7, ep10]);
        assert_eq!(states[0], SubtitleAvailability::External(ep1_ja));
        assert_eq!(states[1], SubtitleAvailability::External(ep7_ass));
        assert_eq!(states[2], SubtitleAvailability::Checking);
    }

    #[test]
    fn test_parse_embedded_probe_output_filters_bitmap_codecs() {
        assert_eq!(parse_embedded_probe_output("hdmv_pgs_subtitle,eng\n"), None);
        assert_eq!(
            parse_embedded_probe_output("subrip,eng\nass,jpn\n"),
            Some("jpn / ass".to_string())
        );
        assert_eq!(
            parse_embedded_probe_output("ass\n"),
            Some("ass".to_string())
        );
    }
}
