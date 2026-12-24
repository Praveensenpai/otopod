use super::app::{App, AppStep};
use super::dialogs::{render_completed, render_condensing};
use super::theme::{
    default_block, COLOR_ACCENT, COLOR_HIGHLIGHT, COLOR_MUTED, COLOR_SUCCESS, COLOR_TEXT,
};
use super::views::render_select_videos;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

const MIN_WIDTH: u16 = 50;
const MIN_HEIGHT: u16 = 14;

/// Draws the entire TUI frame for the active application step.
pub fn render(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(area);

    render_header(frame, main_layout[0], app);

    match app.step {
        AppStep::SelectVideos => render_select_videos(frame, main_layout[1], app),
        AppStep::Condensing => render_condensing(frame, main_layout[1], app),
        AppStep::Completed => render_completed(frame, main_layout[1], app),
    }

    render_footer(frame, main_layout[2], app);
}

fn render_too_small(frame: &mut Frame<'_>, area: Rect) {
    let msg = format!(
        "Terminal too small ({}x{}). Resize to at least {}x{}.",
        area.width, area.height, MIN_WIDTH, MIN_HEIGHT
    );
    let block = default_block("otopod");
    frame.render_widget(Paragraph::new(msg).block(block), area);
}

fn render_header(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let steps = [
        ("1. Select Videos", AppStep::SelectVideos),
        ("2. Condense", AppStep::Condensing),
        ("3. Done", AppStep::Completed),
    ];

    let mut spans = vec![Span::styled(
        " 🎧 O T O P O D   ",
        Style::default()
            .fg(COLOR_ACCENT)
            .add_modifier(Modifier::BOLD),
    )];

    for (i, (name, step)) in steps.iter().enumerate() {
        let style = if app.step == *step {
            Style::default()
                .fg(COLOR_HIGHLIGHT)
                .add_modifier(Modifier::BOLD)
        } else if step_order(app.step) > step_order(*step) {
            Style::default().fg(COLOR_SUCCESS)
        } else {
            Style::default().fg(COLOR_MUTED)
        };

        spans.push(Span::styled(format!("[{}]", name), style));
        if i + 1 < steps.len() {
            spans.push(Span::styled(" ──► ", Style::default().fg(COLOR_MUTED)));
        }
    }

    let header = Paragraph::new(Line::from(spans)).block(default_block("Audio Condenser"));
    frame.render_widget(header, area);
}

fn step_order(step: AppStep) -> usize {
    match step {
        AppStep::SelectVideos => 1,
        AppStep::Condensing => 2,
        AppStep::Completed => 3,
    }
}

fn select_footer_text(app: &App) -> String {
    let hide = if app.hide_unavailable { "ON" } else { "OFF" };
    let force = if app.force { "ON" } else { "OFF" };
    format!(
        "[↑/↓] Move • [Space] Toggle • [Ctrl+A] All • [Ctrl+F] Force: {} • [Tab] Hide No-Sub: {} • [Enter] Condense • [Esc] Quit",
        force, hide
    )
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let owned_help;
    let help_text = match app.step {
        AppStep::SelectVideos => {
            owned_help = select_footer_text(app);
            owned_help.as_str()
        }
        AppStep::Condensing => "Condensing selected dialogue segments with FFmpeg (Opus 64k)...",
        AppStep::Completed => "[Enter / b] Select More  •  [q / Esc] Exit",
    };

    let line = Line::from(vec![
        Span::styled(
            " Hotkeys: ",
            Style::default()
                .fg(COLOR_ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(help_text, Style::default().fg(COLOR_TEXT)),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(COLOR_MUTED));
    frame.render_widget(Paragraph::new(line).block(block), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::subtitles::SubtitleAvailability;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use std::path::PathBuf;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn test_render_select_videos_and_small_terminal_guard() {
        let videos = vec![
            PathBuf::from("/anime/K-ON! - E07.mkv"),
            PathBuf::from("/anime/K-ON! - E08.mkv"),
        ];
        let displays = vec!["K-ON! - E07.mkv".into(), "K-ON! - E08.mkv".into()];
        let mut app = App::new(videos, displays, PathBuf::from("/out"));
        app.subtitles = vec![
            SubtitleAvailability::External(PathBuf::from("/anime/K-ON! - E07.ja.srt")),
            SubtitleAvailability::Unavailable,
        ];
        app.selected_flags[0] = true;
        app.cached_flags[0] = true;
        app.filter_videos();

        let backend = TestBackend::new(110, 26);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal.draw(|f| render(f, &mut app)).expect("draw");
        let screen = buffer_text(&terminal);

        assert!(screen.contains("[✓]"));
        assert!(screen.contains("[EXT]"));
        assert!(screen.contains("[DONE]"));
        assert!(screen.contains("[×]"));
        assert!(screen.contains("[NO SUB]"));
        assert!(screen.contains("Force: OFF"));
        assert!(screen.contains("K-ON! - E07.mkv"));
        assert!(screen.contains("K-ON! - E08.mkv"));

        let small_backend = TestBackend::new(40, 10);
        let mut small_term = Terminal::new(small_backend).expect("small terminal");
        small_term
            .draw(|f| render(f, &mut app))
            .expect("draw small");
        let small_screen = buffer_text(&small_term);
        assert!(small_screen.contains("Terminal too small"));
    }
}
