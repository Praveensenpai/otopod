use std::cmp::Ordering;
use std::path::Path;

pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "avi", "webm", "m4v", "mov", "ts", "flv", "wmv",
];

/// Returns true if the extension matches a supported video container format.
pub fn is_video_extension(ext: &str) -> bool {
    VIDEO_EXTENSIONS
        .iter()
        .any(|&candidate| candidate.eq_ignore_ascii_case(ext))
}

/// Compares two filesystem paths using case-insensitive natural ordering.
pub fn natural_path_cmp(left: &Path, right: &Path) -> Ordering {
    natural_cmp(&left.to_string_lossy(), &right.to_string_lossy())
}

fn advance_digit_run(bytes: &[u8], start: usize) -> usize {
    let mut idx = start;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    idx
}

fn strip_leading_zeros(digits: &[u8]) -> &[u8] {
    let first_nonzero = digits
        .iter()
        .position(|digit| *digit != b'0')
        .unwrap_or(digits.len().saturating_sub(1));
    &digits[first_nonzero..]
}

fn compare_digit_runs(left: &[u8], right: &[u8]) -> Ordering {
    let left_sig = strip_leading_zeros(left);
    let right_sig = strip_leading_zeros(right);
    left_sig
        .len()
        .cmp(&right_sig.len())
        .then_with(|| left_sig.cmp(right_sig))
}

/// Compares two strings using case-insensitive natural numeric ordering.
pub fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    let (mut li, mut ri) = (0, 0);

    while li < left_bytes.len() && ri < right_bytes.len() {
        if left_bytes[li].is_ascii_digit() && right_bytes[ri].is_ascii_digit() {
            let le = advance_digit_run(left_bytes, li);
            let re = advance_digit_run(right_bytes, ri);
            let ord = compare_digit_runs(&left_bytes[li..le], &right_bytes[ri..re]);
            if ord != Ordering::Equal {
                return ord;
            }
            li = le;
            ri = re;
            continue;
        }

        let ord = left_bytes[li]
            .to_ascii_lowercase()
            .cmp(&right_bytes[ri].to_ascii_lowercase());
        if ord != Ordering::Equal {
            return ord;
        }
        li += 1;
        ri += 1;
    }

    left_bytes.len().cmp(&right_bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_video_extension() {
        assert!(is_video_extension("mkv"));
        assert!(is_video_extension("MKV"));
        assert!(is_video_extension("mp4"));
        assert!(is_video_extension("mov"));
        assert!(is_video_extension("ts"));
        assert!(!is_video_extension("koto"));
        assert!(!is_video_extension("srt"));
        assert!(!is_video_extension("txt"));
    }

    #[test]
    fn test_sorts_episode_numbers_naturally() {
        let mut episodes = vec!["episode 10.mkv", "episode 02.mkv", "episode 3.mkv"];
        episodes.sort_by(|left, right| natural_cmp(left, right));
        assert_eq!(
            episodes,
            vec!["episode 02.mkv", "episode 3.mkv", "episode 10.mkv"]
        );
    }
}
