use anyhow::Result;
use regex::Regex;
use std::cmp::Ordering;

/// A single subtitle dialogue interval in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleInterval {
    pub start_secs: f64,
    pub end_secs: f64,
}

/// Parses an SRT ("00:01:23,456") or ASS ("0:01:23.45") timestamp into seconds.
fn parse_timestamp(raw: &str) -> Option<f64> {
    let normalized = raw.replace(',', ".");
    let mut parts = normalized.split(':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

fn collect_matches(re: &Regex, content: &str) -> Vec<SubtitleInterval> {
    re.captures_iter(content)
        .filter_map(|cap| {
            let start = parse_timestamp(&cap[1])?;
            let end = parse_timestamp(&cap[2])?;
            (end > start).then_some(SubtitleInterval {
                start_secs: start,
                end_secs: end,
            })
        })
        .collect()
}

/// Parses all valid subtitle intervals from SRT or ASS text content.
pub fn parse_subtitle_str(content: &str) -> Result<Vec<SubtitleInterval>> {
    let re_srt =
        Regex::new(r"(\d{2}:\d{2}:\d{2}[,\.]\d{3})\s*-->\s*(\d{2}:\d{2}:\d{2}[,\.]\d{3})")?;
    let srt_intervals = collect_matches(&re_srt, content);
    if !srt_intervals.is_empty() {
        return Ok(srt_intervals);
    }

    let re_ass = Regex::new(
        r"(?i)Dialogue:\s*\d+,\s*(\d{1,2}:\d{2}:\d{2}[\.\,]\d{2,3}),\s*(\d{1,2}:\d{2}:\d{2}[\.\,]\d{2,3})",
    )?;
    Ok(collect_matches(&re_ass, content))
}

/// Merges overlapping or adjacent intervals after applying symmetric padding.
pub fn merge_intervals(intervals: &[SubtitleInterval], padding: f64) -> Vec<SubtitleInterval> {
    if intervals.is_empty() {
        return Vec::new();
    }

    let mut sorted = intervals.to_vec();
    sorted.sort_by(|a, b| {
        a.start_secs
            .partial_cmp(&b.start_secs)
            .unwrap_or(Ordering::Equal)
    });

    let mut merged: Vec<SubtitleInterval> = Vec::new();
    let mut current = SubtitleInterval {
        start_secs: (sorted[0].start_secs - padding).max(0.0),
        end_secs: sorted[0].end_secs + padding,
    };

    for interval in &sorted[1..] {
        let padded_start = (interval.start_secs - padding).max(0.0);
        let padded_end = interval.end_secs + padding;

        if padded_start <= current.end_secs {
            current.end_secs = current.end_secs.max(padded_end);
        } else {
            merged.push(current);
            current = SubtitleInterval {
                start_secs: padded_start,
                end_secs: padded_end,
            };
        }
    }
    merged.push(current);
    merged
}

fn build_expr_tree(items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    if items.len() == 1 {
        return items[0].clone();
    }
    let mid = items.len() / 2;
    let left = build_expr_tree(&items[..mid]);
    let right = build_expr_tree(&items[mid..]);
    format!("({}+{})", left, right)
}

/// Builds the ffmpeg `aselect` filter expression for all intervals.
pub fn build_select_filter(intervals: &[SubtitleInterval]) -> String {
    let parts: Vec<String> = intervals
        .iter()
        .map(|iv| format!("between(t,{:.3},{:.3})", iv.start_secs, iv.end_secs))
        .collect();
    let expr = build_expr_tree(&parts);
    format!("aselect='{}',asetpts=N/SR/TB", expr)
}

/// Formats seconds as `mm:ss`.
pub fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let minutes = total / 60;
    let seconds = total % 60;
    format!("{:02}:{:02}", minutes, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_srt_and_ass_subtitles() {
        let srt = "1\n00:00:01,500 --> 00:00:03,000\nこんにちは\n";
        let srt_parsed = parse_subtitle_str(srt).expect("valid srt");
        assert_eq!(
            srt_parsed,
            vec![SubtitleInterval {
                start_secs: 1.5,
                end_secs: 3.0
            }]
        );

        let ass = "Dialogue: 0,0:01:02.50,0:01:05.00,Default,,0,0,0,,テスト\n";
        let ass_parsed = parse_subtitle_str(ass).expect("valid ass");
        assert_eq!(
            ass_parsed,
            vec![SubtitleInterval {
                start_secs: 62.5,
                end_secs: 65.0
            }]
        );
    }

    #[test]
    fn test_merge_intervals_combines_overlapping_padded_ranges() {
        let input = vec![
            SubtitleInterval {
                start_secs: 1.0,
                end_secs: 2.0,
            },
            SubtitleInterval {
                start_secs: 2.4,
                end_secs: 3.5,
            },
            SubtitleInterval {
                start_secs: 10.0,
                end_secs: 11.0,
            },
        ];
        let merged = merge_intervals(&input, 0.3);
        assert_eq!(merged.len(), 2);
        assert!((merged[0].start_secs - 0.7).abs() < 1e-6);
        assert!((merged[0].end_secs - 3.8).abs() < 1e-6);
        assert!((merged[1].start_secs - 9.7).abs() < 1e-6);
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(125.0), "02:05");
        assert_eq!(format_duration(-1.0), "00:00");
    }
}
