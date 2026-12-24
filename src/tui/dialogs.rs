use super::app::App;
use super::theme::{
    active_block, COLOR_ACCENT, COLOR_ERROR, COLOR_HIGHLIGHT, COLOR_MUTED, COLOR_SUCCESS,
    COLOR_TEXT, COLOR_WARNING,
};
use crate::domain::subtitle::format_duration;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Gauge, Paragraph, Wrap};
use ratatui::Frame;

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Renders the centered batch condensation progress dialog.
pub fn render_condensing(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let popup_area = centered_rect(76, 55, area);
    frame.render_widget(Clear, popup_area);

    let block = active_block("Condensing Anime Audio");
    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(3),
            Constraint::Min(3),
        ])
        .split(inner);

    render_condense_header(frame, chunks[0], app);
    render_condense_gauge(frame, chunks[1], app);
    render_recent_outcomes(frame, chunks[2], app);
}

fn render_condense_header(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let spinner = SPINNER_FRAMES[app.spinner_tick % SPINNER_FRAMES.len()];
    let total = app.condense_queue.len().max(1);
    let current_num = (app.current_job_idx + 1).min(total);
    let current_name = app
        .condense_queue
        .get(app.current_job_idx)
        .map(|t| t.display.as_str())
        .unwrap_or("...");

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("  {} [{}/{}] ", spinner, current_num, total),
                Style::default()
                    .fg(COLOR_HIGHLIGHT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                current_name,
                Style::default().fg(COLOR_TEXT).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            format!("    {}", app.current_phase),
            Style::default().fg(COLOR_ACCENT),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

fn render_condense_gauge(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let total = app.condense_queue.len().max(1);
    let done = app.outcomes.len().min(total);
    let ratio = done as f64 / total as f64;
    let gauge = Gauge::default()
        .gauge_style(
            Style::default()
                .fg(COLOR_SUCCESS)
                .bg(ratatui::style::Color::DarkGray),
        )
        .ratio(ratio)
        .label(format!("{}/{} completed", done, total));
    let padded = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(area);
    frame.render_widget(gauge, padded[1]);
}

fn render_recent_outcomes(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let max_lines = area.height as usize;
    let skip = app.outcomes.len().saturating_sub(max_lines);
    let lines: Vec<Line<'static>> = app
        .outcomes
        .iter()
        .skip(skip)
        .map(format_outcome_line)
        .collect();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

/// Renders the centered completion summary card.
pub fn render_completed(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let popup_area = centered_rect(78, 70, area);
    frame.render_widget(Clear, popup_area);

    let (ok_count, skip_count, err_count, total_condensed, total_source) = summarize_outcomes(app);
    let mut lines = vec![
        summary_banner_line(ok_count, skip_count, err_count),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  Output Dir:   ",
                Style::default()
                    .fg(COLOR_ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(app.output_dir.display().to_string()),
        ]),
        retention_summary_line(total_condensed, total_source),
        Line::from(""),
    ];

    let max_items = (popup_area.height as usize).saturating_sub(10).max(1);
    for outcome in app.outcomes.iter().take(max_items) {
        lines.push(format_outcome_line(outcome));
    }
    if app.outcomes.len() > max_items {
        lines.push(Line::from(Span::styled(
            format!("  ... and {} more", app.outcomes.len() - max_items),
            Style::default().fg(COLOR_MUTED),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  Tip: mpc update && mpc add",
        Style::default().fg(COLOR_MUTED),
    )));
    lines.push(Line::from(Span::styled(
        "  [Enter / b] Select more  •  [q / Esc] Exit",
        Style::default().fg(COLOR_TEXT).add_modifier(Modifier::BOLD),
    )));

    let block = active_block("Condensation Complete");
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        popup_area,
    );
}

fn summarize_outcomes(app: &App) -> (usize, usize, usize, f64, f64) {
    let mut ok_count = 0usize;
    let mut skip_count = 0usize;
    let mut err_count = 0usize;
    let mut condensed = 0.0_f64;
    let mut source = 0.0_f64;

    for item in &app.outcomes {
        let Ok(out) = item else {
            err_count += 1;
            continue;
        };
        if out.skipped {
            skip_count += 1;
        } else {
            ok_count += 1;
        }
        condensed += out.condensed_secs;
        source += out.total_secs.unwrap_or(0.0);
    }
    (ok_count, skip_count, err_count, condensed, source)
}

fn summary_banner_line(ok_count: usize, skip_count: usize, err_count: usize) -> Line<'static> {
    if err_count > 0 {
        return Line::from(Span::styled(
            format!(
                "  ⚠ Finished: {} condensed, {} skipped, {} failed",
                ok_count, skip_count, err_count
            ),
            Style::default()
                .fg(COLOR_WARNING)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let msg = if skip_count > 0 {
        format!(
            "  ✓ Done: {} condensed, {} skipped (cached)",
            ok_count, skip_count
        )
    } else {
        format!("  ✓ Condensed {} episode(s) successfully!", ok_count)
    };
    Line::from(Span::styled(
        msg,
        Style::default()
            .fg(COLOR_SUCCESS)
            .add_modifier(Modifier::BOLD),
    ))
}

fn retention_summary_line(condensed: f64, source: f64) -> Line<'static> {
    let value = if source > 0.0 {
        format!(
            "{} dialogue / {} total ({:.1}% retained)",
            format_duration(condensed),
            format_duration(source),
            (condensed / source) * 100.0
        )
    } else {
        format!("{} dialogue audio", format_duration(condensed))
    };
    Line::from(vec![
        Span::styled(
            "  Total Audio:  ",
            Style::default()
                .fg(COLOR_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(value),
    ])
}

fn format_outcome_line(
    item: &Result<crate::infra::condenser::CondenseOutcome, (String, String)>,
) -> Line<'static> {
    match item {
        Ok(out) => {
            let name = out
                .output_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("audio.opus")
                .to_string();
            let pct = out
                .total_secs
                .filter(|&d| d > 0.0)
                .map(|d| format!(", {:.1}%", (out.condensed_secs / d) * 100.0))
                .unwrap_or_default();
            let (marker, marker_color, suffix) = if out.skipped {
                ("  • ", COLOR_ACCENT, "cached, skipped")
            } else {
                ("  ✓ ", COLOR_SUCCESS, "")
            };
            let detail = if suffix.is_empty() {
                format!("  ({}{})", format_duration(out.condensed_secs), pct)
            } else {
                format!(
                    "  ({}{}, {})",
                    format_duration(out.condensed_secs),
                    pct,
                    suffix
                )
            };
            Line::from(vec![
                Span::styled(marker, Style::default().fg(marker_color)),
                Span::styled(name, Style::default().fg(COLOR_TEXT)),
                Span::styled(detail, Style::default().fg(COLOR_MUTED)),
            ])
        }
        Err((name, err)) => Line::from(vec![
            Span::styled("  ✖ ", Style::default().fg(COLOR_ERROR)),
            Span::styled(
                format!("{}: {}", name, err),
                Style::default().fg(COLOR_ERROR),
            ),
        ]),
    }
}

/// Computes a centered rectangle by percentage within `area`.
pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vert[1])[1]
}
