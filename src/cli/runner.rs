use crate::domain::subtitle::format_duration;
use crate::infra::condenser::{condense_video_with_phase, CondenseOutcome};
use crate::infra::{config::Config, ffmpeg, scanner};
use crate::{tui, ui};
use anyhow::Result;
use inquire::{Select, Text};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum CliAction {
    ShowHelp,
    ShowVersion,
    RunTui,
    RunCli(Option<String>),
}

/// Parses raw CLI arguments into a structured action.
pub fn parse_args(args: &[String]) -> CliAction {
    match args {
        [flag] if matches!(flag.as_str(), "-h" | "--help") => CliAction::ShowHelp,
        [flag] if matches!(flag.as_str(), "-v" | "-V" | "--version") => CliAction::ShowVersion,
        [flag] if flag == "--cli" => CliAction::RunCli(None),
        [flag, path, ..] if flag == "--cli" => CliAction::RunCli(Some(path.clone())),
        [path, ..] => CliAction::RunCli(Some(path.clone())),
        [] => CliAction::RunTui,
    }
}

/// Executes the CLI application entrypoint.
pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        CliAction::ShowHelp => {
            print_help();
            Ok(())
        }
        CliAction::ShowVersion => {
            println!("otopod {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        CliAction::RunTui => run_tui_mode(),
        CliAction::RunCli(arg) => run_cli_mode(arg.as_deref()),
    }
}

fn run_tui_mode() -> Result<()> {
    let cfg = Config::load()?;
    let output_dir = cfg.resolved_output_dir();
    if !std::io::stdout().is_terminal() {
        return run_cli_mode(None);
    }

    let catalog = scanner::discover_video_catalog();
    if catalog.files.is_empty() {
        return run_cli_mode(None);
    }

    tui::run_tui(catalog, output_dir)
}

fn run_cli_mode(video_arg: Option<&str>) -> Result<()> {
    inquire::set_global_render_config(ui::custom_render_config());
    ui::print_banner();

    let cfg = Config::load()?;
    ui::print_info(&format!(
        "Output dir: {}",
        cfg.resolved_output_dir().display()
    ));

    ui::print_step(1, 3, "Select Raw Anime Video File");
    let video_path = scanner::select_video_file(video_arg)?;
    ui::print_success(&format!("Selected: {}", display_name(&video_path, "video")));

    ui::print_step(2, 3, "Locate Synced Subtitle File");
    let Some(sub_path) = resolve_subtitle(&video_path)? else {
        return Ok(());
    };

    ui::print_step(3, 3, "Condensing Audio (Single-Pass)");
    let spinner = ui::create_spinner("Condensing dialogue segments...");
    let outcome = condense_video_with_phase(
        &video_path,
        Some(&sub_path),
        &cfg.resolved_output_dir(),
        |phase| spinner.set_message(phase.to_string()),
    );
    spinner.finish_and_clear();

    let outcome = outcome?;
    report_completion(&outcome);
    Ok(())
}

fn print_help() {
    println!(
        "otopod {}\n\nUsage: otopod [OPTION | VIDEO_FILE]\n\nOptions:\n  --cli              Run legacy line-prompt mode instead of TUI\n  -h, --help         Show this help message\n  -v, -V, --version  Show version",
        env!("CARGO_PKG_VERSION")
    );
}

fn display_name(path: &Path, fallback: &str) -> String {
    path.file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback.to_string())
}

fn resolve_subtitle(video_path: &Path) -> Result<Option<PathBuf>> {
    if let Some(external) = ffmpeg::find_subtitle(video_path) {
        ui::print_success(&format!(
            "Found external subtitle: {}",
            display_name(&external, "subtitle")
        ));
        return Ok(Some(external));
    }

    let spinner = ui::create_spinner("Checking for embedded subtitle track in video container...");
    let embedded = ffmpeg::extract_embedded_subtitle(video_path);
    spinner.finish_and_clear();

    if let Some(path) = embedded {
        ui::print_success("Found and extracted embedded subtitle stream from container!");
        return Ok(Some(path));
    }

    prompt_missing_subtitle(video_path)
}

fn prompt_missing_subtitle(video_path: &Path) -> Result<Option<PathBuf>> {
    let stem = video_path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| "video".into());
    ui::print_warning("No external or embedded subtitle found alongside video.");
    ui::print_info(&format!(
        "Run `subsink` first to download and sync {}.ja.srt file.",
        stem
    ));

    let options = vec!["Exit to run subsink", "Enter subtitle file path manually"];
    let choice = Select::new("What would you like to do?", options).prompt()?;
    if choice.starts_with("Exit") {
        println!();
        return Ok(None);
    }

    let custom = Text::new("Enter subtitle file path:").prompt()?;
    Ok(Some(PathBuf::from(custom)))
}

fn report_completion(outcome: &CondenseOutcome) {
    ui::print_success(&format!(
        "Parsed {} lines → merged into {} audio segments ({})",
        outcome.line_count, outcome.segment_count, outcome.subtitle_source
    ));
    ui::print_success(&format!(
        "Done! Condensed audio: {}  ({})",
        format_duration(outcome.condensed_secs),
        outcome.output_path.display()
    ));

    if let Some(full_dur) = outcome.total_secs {
        if full_dur > 0.0 {
            let pct = (outcome.condensed_secs / full_dur) * 100.0;
            ui::print_info(&format!(
                "Retained {:.1}% of full episode audio ({} dialogue / {} total)",
                pct,
                format_duration(outcome.condensed_secs),
                format_duration(full_dur),
            ));
        }
    }

    println!();
    ui::print_info("Add to MPD playlist:  mpc update && mpc add");
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_args_flags_and_video() {
        assert_eq!(parse_args(&["-h".into()]), CliAction::ShowHelp);
        assert_eq!(parse_args(&["--help".into()]), CliAction::ShowHelp);
        assert_eq!(parse_args(&["-v".into()]), CliAction::ShowVersion);
        assert_eq!(parse_args(&["--version".into()]), CliAction::ShowVersion);
        assert_eq!(parse_args(&["--cli".into()]), CliAction::RunCli(None));
        assert_eq!(
            parse_args(&["ep01.mkv".into()]),
            CliAction::RunCli(Some("ep01.mkv".into()))
        );
        assert_eq!(parse_args(&[]), CliAction::RunTui);
    }
}
