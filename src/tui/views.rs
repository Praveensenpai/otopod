use super::app::App;
use super::theme::{
    active_block, default_block, style_disabled, style_disabled_selected, style_normal,
    style_selected, COLOR_ACCENT, COLOR_ERROR, COLOR_HIGHLIGHT, COLOR_MUTED, COLOR_SUCCESS,
    COLOR_WARNING,
};
use crate::infra::subtitles::SubtitleAvailability;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

/// Renders the split-pane video multi-selector and details inspector.
pub fn render_select_videos(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(area);

    render_video_picker(frame, chunks[0], app);

    let right_lines = build_video_details(app);
    let details = Paragraph::new(right_lines)
        .block(default_block("Video Details"))
        .wrap(Wrap { trim: false });
    frame.render_widget(details, chunks[1]);
}

fn render_video_picker(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    let search_bar = Paragraph::new(format!("❯ {}", app.video_filter))
        .block(active_block("Filter Video Files (Type to search)"))
        .style(Style::default().fg(COLOR_HIGHLIGHT));
    frame.render_widget(search_bar, chunks[0]);

    let items: Vec<ListItem<'static>> = if app.filtered_indices.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "  No matching video files found.",
            style_disabled(),
        )))]
    } else {
        app.filtered_indices
            .iter()
            .enumerate()
            .map(|(display_idx, &real_idx)| build_video_list_item(app, display_idx, real_idx))
            .collect()
    };

    let title = list_panel_title(app);
    let list = List::new(items).block(default_block(&title));
    frame.render_stateful_widget(list, chunks[1], &mut app.list_state);
}

fn list_panel_title(app: &App) -> String {
    let visible = app.filtered_indices.len();
    let selected = app.selected_count();
    let available = app.available_count();
    let checking = app.subtitles.iter().filter(|s| s.is_checking()).count();

    if checking > 0 {
        format!(
            "Videos ({} shown • {} selected • probing {})",
            visible, selected, checking
        )
    } else if app.hide_unavailable {
        format!(
            "Videos ({} subbed • {} selected • no-sub hidden)",
            visible, selected
        )
    } else {
        format!(
            "Videos ({} shown • {} subbed • {} selected)",
            visible, available, selected
        )
    }
}

fn build_video_list_item(app: &App, display_idx: usize, real_idx: usize) -> ListItem<'static> {
    let sub_state = &app.subtitles[real_idx];
    let is_avail = sub_state.is_available();
    let is_checked = is_avail && app.selected_flags[real_idx];
    let is_cursor = display_idx == app.cursor_idx;

    let row_style = resolve_row_style(is_avail, is_cursor);
    let prefix = if is_cursor { " ❯ " } else { "   " };
    let (checkbox, check_style) = resolve_checkbox(is_avail, is_checked, row_style);
    let badge_style = resolve_badge_style(sub_state, row_style);

    let mut spans = vec![
        Span::styled(prefix, row_style),
        Span::styled(checkbox, check_style),
        Span::styled(format!("{} ", sub_state.badge()), badge_style),
    ];
    if app.cached_flags.get(real_idx).copied().unwrap_or(false) {
        spans.push(Span::styled(
            "[DONE] ",
            row_style.fg(COLOR_MUTED).add_modifier(Modifier::BOLD),
        ));
    }
    spans.push(Span::styled(app.displays[real_idx].clone(), row_style));
    ListItem::new(Line::from(spans)).style(row_style)
}

fn resolve_row_style(is_avail: bool, is_cursor: bool) -> Style {
    match (is_avail, is_cursor) {
        (true, true) => style_selected(),
        (true, false) => style_normal(),
        (false, true) => style_disabled_selected(),
        (false, false) => style_disabled(),
    }
}

fn resolve_checkbox(is_avail: bool, is_checked: bool, row_style: Style) -> (&'static str, Style) {
    if !is_avail {
        return ("[×] ", row_style);
    }
    if is_checked {
        return (
            "[✓] ",
            row_style.fg(COLOR_SUCCESS).add_modifier(Modifier::BOLD),
        );
    }
    ("[ ] ", row_style)
}

fn resolve_badge_style(sub_state: &SubtitleAvailability, row_style: Style) -> Style {
    match sub_state {
        SubtitleAvailability::External(_) => {
            row_style.fg(COLOR_SUCCESS).add_modifier(Modifier::BOLD)
        }
        SubtitleAvailability::Embedded(_) => {
            row_style.fg(COLOR_ACCENT).add_modifier(Modifier::BOLD)
        }
        SubtitleAvailability::Checking | SubtitleAvailability::Unavailable => row_style,
    }
}

fn labeled_line(label: &str, value: Span<'static>, color: Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            label.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        value,
    ])
}

fn build_video_details(app: &App) -> Vec<Line<'static>> {
    let Some(&real_idx) = app.filtered_indices.get(app.cursor_idx) else {
        return vec![
            Line::from(""),
            Line::from(Span::styled(
                "No video highlighted.",
                Style::default().fg(COLOR_MUTED),
            )),
        ];
    };

    let path = &app.videos[real_idx];
    let file_name = path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("video")
        .to_string();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
    let size_str = std::fs::metadata(path)
        .map(|m| format!("{:.1} MB", m.len() as f64 / 1_048_576.0))
        .unwrap_or_else(|_| "Unknown".into());

    let is_cached = app.cached_flags.get(real_idx).copied().unwrap_or(false);
    let mut lines = vec![
        labeled_line("File: ", Span::raw(file_name), COLOR_ACCENT),
        labeled_line("Size: ", Span::raw(size_str), COLOR_ACCENT),
        labeled_line(
            "Output: ",
            Span::raw(format!("{}.opus", stem)),
            COLOR_HIGHLIGHT,
        ),
        subtitle_detail_line(&app.subtitles[real_idx]),
        cache_detail_line(is_cached, app.force),
        Line::from(vec![
            Span::styled("Path: ", Style::default().fg(COLOR_MUTED)),
            Span::styled(path.display().to_string(), Style::default().fg(COLOR_MUTED)),
        ]),
    ];

    append_queue_summary(app, &mut lines);
    lines
}

fn cache_detail_line(is_cached: bool, force: bool) -> Line<'static> {
    let span = match (is_cached, force) {
        (true, true) => Span::styled(
            "Cached — will re-condense (--force)",
            Style::default().fg(COLOR_WARNING),
        ),
        (true, false) => Span::styled(
            "Cached — verified .opus exists (will skip)",
            Style::default().fg(COLOR_SUCCESS),
        ),
        (false, _) => Span::styled("Not cached yet", Style::default().fg(COLOR_MUTED)),
    };
    labeled_line("Cache: ", span, COLOR_ACCENT)
}

fn subtitle_detail_line(sub_state: &SubtitleAvailability) -> Line<'static> {
    let span = match sub_state {
        SubtitleAvailability::External(path) => {
            let name = path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("external");
            Span::styled(
                format!("External ({})", name),
                Style::default().fg(COLOR_SUCCESS),
            )
        }
        SubtitleAvailability::Embedded(Some(track)) => Span::styled(
            format!("Embedded ({})", track),
            Style::default().fg(COLOR_ACCENT),
        ),
        SubtitleAvailability::Embedded(None) => Span::styled(
            "Embedded track detected".to_string(),
            Style::default().fg(COLOR_ACCENT),
        ),
        SubtitleAvailability::Checking => Span::styled(
            "Checking embedded tracks...".to_string(),
            Style::default().fg(COLOR_MUTED),
        ),
        SubtitleAvailability::Unavailable => Span::styled(
            "Missing — run subsink first (unselectable)".to_string(),
            Style::default().fg(COLOR_ERROR),
        ),
    };
    labeled_line("Subtitle: ", span, COLOR_ACCENT)
}

fn append_queue_summary(app: &App, lines: &mut Vec<Line<'static>>) {
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "── Batch Queue ─────────────────────────",
        Style::default().fg(COLOR_MUTED),
    )));
    lines.push(labeled_line(
        "Selected: ",
        Span::styled(
            format!("{} episode(s)", app.selected_count()),
            Style::default()
                .fg(COLOR_SUCCESS)
                .add_modifier(Modifier::BOLD),
        ),
        COLOR_ACCENT,
    ));
    lines.push(labeled_line(
        "Output Dir: ",
        Span::styled(
            app.output_dir.display().to_string(),
            Style::default().fg(COLOR_MUTED),
        ),
        COLOR_ACCENT,
    ));

    if let Some(ref notice) = app.status_notice {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("⚠ {}", notice),
            Style::default()
                .fg(COLOR_WARNING)
                .add_modifier(Modifier::BOLD),
        )));
    }
}
