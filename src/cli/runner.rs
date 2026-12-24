use crate::domain::subtitle::format_duration;
use crate::infra::condenser::{condense_video_with_phase, CondenseOptions, CondenseOutcome};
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
    RunTui { force: bool },
    RunCli { video: Option<String>, force: bool },
}

/// Parses raw CLI arguments into a structured action.
pub fn parse_args(args: &[String]) -> CliAction {
    let mut force = false;
    let mut cli_mode = false;
    let mut video: Option<String> = None;

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => return CliAction::ShowHelp,
            "-v" | "-V" | "--version" => return CliAction::ShowVersion,
            "-f" | "--force" => force = true,
            "--cli" => cli_mode = true,
            value if video.is_none() => video = Some(value.to_string()),
            _ => {}
        }
    }

    if cli_mode || video.is_some() {
        CliAction::RunCli { video, force }
    } else {
        CliAction::RunTui { force }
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
        CliAction::RunTui { force } => run_tui_mode(force),
        CliAction::RunCli { video, force } => run_cli_mode(video.as_deref(), force),
    }
}

fn run_tui_mode(force: bool) -> Result<()> {
    let cfg = Config::load()?;
    let output_dir = cfg.resolved_output_dir();
    if !std::io::stdout().is_terminal() {
        return run_cli_mode(None, force);
    }

    let catalog = scanner::discover_video_catalog();
    if catalog.files.is_empty() {
        return run_cli_mode(None, force);
    }

    tui::run_tui(catalog, output_dir, force)
}

fn run_cli_mode(video_arg: Option<&str>, force: bool) -> Result<()> {
    inquire::set_global_render_config(ui::custom_render_config());
    ui::print_banner();

    let cfg = Config::load()?;
    let output_dir = cfg.resolved_output_dir();
    ui::print_info(&format!("Output dir: {}", output_dir.display()));

    ui::print_step(1, 3, "Select Raw Anime Video File");
    let video_path = scanner::select_video_file(video_arg)?;
    ui::print_success(&format!("Selected: {}", display_name(&video_path, "video")));

    ui::print_step(2, 3, "Locate Synced Subtitle File");
    let Some(sub_path) = resolve_subtitle(&video_path)? else {
        return Ok(());
    };

    ui::print_step(3, 3, "Condensing Audio (Single-Pass)");
    let spinner = ui::create_spinner("Condensing dialogue segments...");
    let options = CondenseOptions {
        explicit_sub: Some(&sub_path),
        output_dir: &output_dir,
        force,
    };
    let outcome = condense_video_with_phase(&video_path, &options, |phase| {
        spinner.set_message(phase.to_string())
    });
    spinner.finish_and_clear();

    let outcome = outcome?;
    report_completion(&outcome);
    Ok(())
}

fn print_help() {
    println!(
        "otopod {}\n\nUsage: otopod [OPTION | VIDEO_FILE]\n\nOptions:\n  --cli              Run legacy line-prompt mode instead of TUI\n  -f, --force        Re-condense even if a valid cached .opus exists\n  -h, --help         Show this help message\n  -v, -V, --version  Show version",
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
    if outcome.skipped {
        ui::print_info(&format!(
            "Skipped (already condensed & verified): {}  ({})",
            format_duration(outcome.condensed_secs),
            outcome.output_path.display()
        ));
        ui::print_info("Use --force to re-condense this video.");
        println!();
        return;
    }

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
        assert_eq!(
            parse_args(&["--cli".into()]),
            CliAction::RunCli {
                video: None,
                force: false
            }
        );
        assert_eq!(
            parse_args(&["--force".into(), "ep01.mkv".into()]),
            CliAction::RunCli {
                video: Some("ep01.mkv".into()),
                force: true
            }
        );
        assert_eq!(
            parse_args(&["-f".into()]),
            CliAction::RunTui { force: true }
        );
        assert_eq!(
            parse_args(&["ep01.mkv".into()]),
            CliAction::RunCli {
                video: Some("ep01.mkv".into()),
                force: false
            }
        );
        assert_eq!(parse_args(&[]), CliAction::RunTui { force: false });
    }
}
