use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders};

pub const COLOR_ACCENT: Color = Color::Cyan;
pub const COLOR_HIGHLIGHT: Color = Color::Yellow;
pub const COLOR_SUCCESS: Color = Color::LightGreen;
pub const COLOR_WARNING: Color = Color::LightYellow;
pub const COLOR_ERROR: Color = Color::LightRed;
pub const COLOR_MUTED: Color = Color::DarkGray;
pub const COLOR_TEXT: Color = Color::White;
pub const COLOR_BG_HIGHLIGHT: Color = Color::Rgb(35, 45, 60);
pub const COLOR_BG_DISABLED_HIGHLIGHT: Color = Color::Rgb(28, 30, 38);

/// Builds a standard rounded panel block.
pub fn default_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_MUTED))
        .title(format!(" {} ", title))
        .title_style(
            Style::default()
                .fg(COLOR_ACCENT)
                .add_modifier(Modifier::BOLD),
        )
}

/// Builds a highlighted rounded panel block for the focused input.
pub fn active_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_ACCENT))
        .title(format!(" {} ", title))
        .title_style(
            Style::default()
                .fg(COLOR_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        )
}

/// Style for a focused selectable list row.
pub fn style_selected() -> Style {
    Style::default()
        .fg(COLOR_HIGHLIGHT)
        .bg(COLOR_BG_HIGHLIGHT)
        .add_modifier(Modifier::BOLD)
}

/// Style for a standard selectable list row.
pub fn style_normal() -> Style {
    Style::default().fg(COLOR_TEXT)
}

/// Faded style for an unselectable row without subtitles.
pub fn style_disabled() -> Style {
    Style::default().fg(COLOR_MUTED).add_modifier(Modifier::DIM)
}

/// Faded style for a focused but unselectable row.
pub fn style_disabled_selected() -> Style {
    Style::default()
        .fg(COLOR_MUTED)
        .bg(COLOR_BG_DISABLED_HIGHLIGHT)
        .add_modifier(Modifier::DIM)
}
