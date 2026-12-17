use crate::domain::natural::{is_video_extension, natural_path_cmp};
use anyhow::Result;
use inquire::{Select, Text};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const SCAN_MAX_DEPTH: usize = 8;

/// Returns true if the given path points to a supported video file.
pub fn is_video_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(is_video_extension)
}

/// Recursively collects non-hidden video files under `base_dir` up to `max_depth`.
pub fn scan_video_files(base_dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    let walker = WalkDir::new(base_dir)
        .max_depth(max_depth)
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || entry
                    .file_name()
                    .to_str()
                    .is_none_or(|name| !name.starts_with('.'))
        });

    walker
        .flatten()
        .filter(|entry| is_video_file(entry.path()))
        .map(|entry| entry.path().to_path_buf())
        .collect()
}

/// Formats a video path for display relative to `cwd` or `videos_dir`.
pub fn format_video_display(
    path: &Path,
    videos_dir: &Path,
    cwd: &Path,
    cwd_is_home: bool,
) -> String {
    if !cwd_is_home {
        if let Some(rel) = relative_display(path, cwd) {
            return rel;
        }
    }
    if let Some(rel) = relative_display(path, videos_dir) {
        return rel;
    }

    let file_name = path
        .file_name()
        .map(|f| f.to_string_lossy())
        .unwrap_or_default();
    let parent = path
        .parent()
        .and_then(|par| par.file_name())
        .map(|f| f.to_string_lossy())
        .unwrap_or_default();

    if parent.is_empty() {
        file_name.to_string()
    } else {
        format!("{}/{}", parent, file_name)
    }
}

fn relative_display(path: &Path, base: &Path) -> Option<String> {
    let rel = path.strip_prefix(base).ok()?;
    let text = rel.to_string_lossy();
    (!text.is_empty()).then(|| text.to_string())
}

fn collect_unique_videos(dir: &Path, seen: &mut HashSet<PathBuf>, files: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    for path in scan_video_files(dir, SCAN_MAX_DEPTH) {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        if seen.insert(canonical) {
            files.push(path);
        }
    }
}

/// Discovers deduplicated video files in `videos_dir` and `cwd`.
pub fn discover_video_files(
    videos_dir: &Path,
    cwd: &Path,
    home_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut files = Vec::new();

    collect_unique_videos(videos_dir, &mut seen, &mut files);

    let canonical_videos = videos_dir.canonicalize().ok();
    let canonical_home = home_dir.and_then(|h| h.canonicalize().ok());
    let canonical_cwd = cwd.canonicalize().ok();

    let is_home = canonical_home.is_some() && canonical_home == canonical_cwd;
    let is_same_as_videos = canonical_videos.is_some() && canonical_videos == canonical_cwd;
    if !is_home && !is_same_as_videos {
        collect_unique_videos(cwd, &mut seen, &mut files);
    }

    sort_video_files(&mut files, cwd, is_home);
    files
}

/// Sorts discovered video files with CWD proximity priority and natural ordering.
pub fn sort_video_files(files: &mut [PathBuf], cwd: &Path, cwd_is_home: bool) {
    let canonical_cwd = cwd.canonicalize().ok();
    let mut annotated: Vec<(bool, PathBuf)> = files
        .iter()
        .map(|path| {
            let in_cwd = !cwd_is_home
                && canonical_cwd
                    .as_ref()
                    .is_some_and(|c| path.canonicalize().is_ok_and(|can| can.starts_with(c)));
            (in_cwd, path.clone())
        })
        .collect();

    annotated.sort_by(|(left_cwd, left_path), (right_cwd, right_path)| {
        match (left_cwd, right_cwd) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => natural_path_cmp(left_path, right_path),
        }
    });

    for (idx, (_, path)) in annotated.into_iter().enumerate() {
        files[idx] = path;
    }
}

/// Discovered video files alongside formatted relative display strings.
pub struct VideoDiscovery {
    pub files: Vec<PathBuf>,
    pub displays: Vec<String>,
    pub cwd_is_home: bool,
}

/// Discovers video files in `~/Videos` and CWD with formatted relative display labels.
pub fn discover_video_catalog() -> VideoDiscovery {
    let videos_dir = dirs::video_dir().unwrap_or_else(|| PathBuf::from("./"));
    let home_dir = dirs::home_dir();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let files = discover_video_files(&videos_dir, &cwd, home_dir.as_deref());

    let cwd_is_home = home_dir
        .and_then(|h| h.canonicalize().ok())
        .zip(cwd.canonicalize().ok())
        .is_some_and(|(h, c)| h == c);

    let displays = files
        .iter()
        .map(|p| format_video_display(p, &videos_dir, &cwd, cwd_is_home))
        .collect();

    VideoDiscovery {
        files,
        displays,
        cwd_is_home,
    }
}

/// Resolves a user-supplied video path or opens an interactive file selector.
pub fn select_video_file(explicit_arg: Option<&str>) -> Result<PathBuf> {
    if let Some(arg) = explicit_arg {
        return resolve_cli_video_arg(arg);
    }

    let catalog = discover_video_catalog();
    if catalog.files.is_empty() {
        let custom = Text::new("No video files found. Enter video file path:").prompt()?;
        return Ok(PathBuf::from(custom));
    }

    let prompt_msg = if catalog.cwd_is_home {
        "Select video file from ~/Videos:"
    } else {
        "Select anime video file:"
    };

    let choice = Select::new(prompt_msg, catalog.displays.clone()).prompt()?;
    let idx = catalog
        .displays
        .iter()
        .position(|d| d == &choice)
        .unwrap_or(0);
    Ok(catalog.files[idx].clone())
}

fn resolve_cli_video_arg(arg: &str) -> Result<PathBuf> {
    let direct = PathBuf::from(arg);
    if direct.exists() {
        return Ok(direct);
    }
    let cwd_path = std::env::current_dir()?.join(arg);
    if cwd_path.exists() {
        return Ok(cwd_path);
    }
    anyhow::bail!("File not found: {}", arg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, File};
    use tempfile::tempdir;

    #[test]
    fn test_format_video_display_relative() {
        let base = Path::new("/home/user/Videos");
        let cwd = Path::new("/home/user");
        let video = Path::new("/home/user/Videos/Anime/Non Non Biyori/Season 01/E01.mkv");
        let display = format_video_display(video, base, cwd, true);
        assert_eq!(display, "Anime/Non Non Biyori/Season 01/E01.mkv");

        let cwd_sub = Path::new("/home/user/Videos/Anime/Non Non Biyori/Season 01");
        let display_in_cwd = format_video_display(video, base, cwd_sub, false);
        assert_eq!(display_in_cwd, "E01.mkv");
    }

    #[test]
    fn test_discover_video_files_deduplicates_and_finds_cwd() {
        let root = tempdir().unwrap();
        let videos = root.path().join("Videos");
        let custom_dir = root.path().join("External");
        let deep_videos = videos.join("Anime").join("Show").join("Season 01");
        create_dir_all(&deep_videos).unwrap();
        create_dir_all(&custom_dir).unwrap();

        let ep1 = deep_videos.join("ep01.mkv");
        let ep_custom = custom_dir.join("movie.mp4");
        File::create(&ep1).unwrap();
        File::create(&ep_custom).unwrap();

        let files = discover_video_files(&videos, &custom_dir, None);
        assert_eq!(files.len(), 2);
        assert!(files.contains(&ep1));
        assert!(files.contains(&ep_custom));

        let files_inside = discover_video_files(&videos, &deep_videos, None);
        assert_eq!(files_inside.len(), 1);
        assert_eq!(files_inside[0], ep1);
    }

    #[test]
    fn test_sort_video_files_prioritizes_cwd() {
        let root = tempdir().unwrap();
        let current_anime = root.path().join("Anime").join("TargetShow");
        let other_anime = root.path().join("Anime").join("OtherShow");
        create_dir_all(&current_anime).unwrap();
        create_dir_all(&other_anime).unwrap();

        let other_ep1 = other_anime.join("ep01.mkv");
        let target_ep1 = current_anime.join("ep01.mkv");
        File::create(&other_ep1).unwrap();
        File::create(&target_ep1).unwrap();

        let mut files = vec![other_ep1.clone(), target_ep1.clone()];
        sort_video_files(&mut files, &current_anime, false);

        assert_eq!(files[0], target_ep1);
        assert_eq!(files[1], other_ep1);
    }
}
