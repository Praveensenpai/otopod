use console::style;
use indicatif::{ProgressBar, ProgressStyle};
use inquire::ui::{Attributes, Color, RenderConfig, StyleSheet, Styled};
use std::borrow::Cow;
use std::time::Duration;

/// Prints the terminal application banner.
pub fn print_banner() {
    println!();
    println!(
        "{}",
        style("┌───────────────────────────────────────────────────────────────┐").magenta()
    );
    println!(
        "│  {}  │",
        style("    🎧  O T O P O D  ──  Anime Immersion Audio Condenser     ")
            .cyan()
            .bold()
    );
    println!(
        "{}",
        style("└───────────────────────────────────────────────────────────────┘").magenta()
    );
    println!();
}

/// Builds the custom Inquire prompt styling.
pub fn custom_render_config() -> RenderConfig<'static> {
    RenderConfig {
        prompt_prefix: Styled::new("✦ ")
            .with_fg(Color::LightCyan)
            .with_attr(Attributes::BOLD),
        highlighted_option_prefix: Styled::new("❯ ")
            .with_fg(Color::LightMagenta)
            .with_attr(Attributes::BOLD),
        scroll_up_prefix: Styled::new("▲").with_fg(Color::DarkGrey),
        scroll_down_prefix: Styled::new("▼").with_fg(Color::DarkGrey),
        selected_option: Some(
            StyleSheet::new()
                .with_fg(Color::LightMagenta)
                .with_attr(Attributes::BOLD),
        ),
        ..RenderConfig::default()
    }
}

/// Creates a ticking spinner with the given status message.
pub fn create_spinner(msg: impl Into<Cow<'static, str>>) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    let style = ProgressStyle::with_template("{spinner:.magenta} {msg:.cyan}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏");
    pb.set_style(style);
    pb.set_message(msg);
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}

pub fn print_step(step: usize, total: usize, title: &str) {
    println!();
    println!(
        "{} {}",
        style(format!("── Step [{}/{}] ──", step, total))
            .magenta()
            .bold(),
        style(title).cyan().bold()
    );
}

pub fn print_success(msg: &str) {
    println!(" {} {}", style("✔").green().bold(), style(msg).bold());
}

pub fn print_info(msg: &str) {
    println!(" {} {}", style("ℹ").cyan().bold(), style(msg).dim());
}

pub fn print_warning(msg: &str) {
    println!(" {} {}", style("⚠").yellow().bold(), style(msg));
}

pub fn print_error(msg: &str) {
    println!(" {} {}", style("✖").red().bold(), style(msg).red());
}
