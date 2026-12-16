use crate::domain::subtitle::{format_duration, merge_intervals};
use crate::infra::{config::Config, ffmpeg, scanner};
use crate::ui;
use anyhow::Result;
use inquire::{Select, Text};
use std::path::{Path, PathBuf};

const DIALOGUE_PADDING_SECS: f64 = 0.3;

#[derive(Debug, PartialEq)]
pub enum CliAction {
    ShowHelp,
    ShowVersion,
    Run(Option<String>),
}

/// Parses raw CLI arguments into a structured action.
pub fn parse_args(args: &[String]) -> CliAction {
    match args {
        [flag] if matches!(flag.as_str(), "-h" | "--help") => CliAction::ShowHelp,
        [flag] if matches!(flag.as_str(), "-v" | "-V" | "--version") => CliAction::ShowVersion,
        [path, ..] => CliAction::Run(Some(path.clone())),
        [] => CliAction::Run(None),
    }
}

/// Executes the CLI application entrypoint.
pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let video_arg = match parse_args(&args) {
        CliAction::ShowHelp => {
            print_help();
            return Ok(());
        }
        CliAction::ShowVersion => {
            println!("otopod {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        CliAction::Run(arg) => arg,
    };

    inquire::set_global_render_config(ui::custom_render_config());
    ui::print_banner();

    let cfg = Config::load()?;
    ui::print_info(&format!(
        "Output dir: {}",
        cfg.resolved_output_dir().display()
    ));

    ui::print_step(1, 3, "Select Raw Anime Video File");
    let video_path = scanner::select_video_file(video_arg.as_deref())?;
    ui::print_success(&format!("Selected: {}", display_name(&video_path, "video")));

    ui::print_step(2, 3, "Locate Synced Subtitle File");
    let Some(sub_path) = resolve_subtitle(&video_path)? else {
        return Ok(());
    };

    ui::print_step(3, 3, "Condensing Audio (Single-Pass)");
    condense_and_report(&video_path, &sub_path, &cfg)
}

fn print_help() {
    println!(
        "otopod {}\n\nUsage: otopod [OPTION | VIDEO_FILE]\n\nOptions:\n  -h, --help       Show this help message\n  -v, -V, --version  Show version",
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

fn condense_and_report(video_path: &Path, sub_path: &Path, cfg: &Config) -> Result<()> {
    let parse_spinner = ui::create_spinner("Parsing subtitle timestamps...");
    let raw_intervals = ffmpeg::parse_subtitle(sub_path)?;
    parse_spinner.finish_and_clear();
    ui::print_success(&format!("Parsed {} subtitle lines", raw_intervals.len()));

    if raw_intervals.is_empty() {
        ui::print_error("No valid subtitle intervals found. Aborting.");
        return Ok(());
    }

    let merged = merge_intervals(&raw_intervals, DIALOGUE_PADDING_SECS);
    ui::print_info(&format!("Merged into {} audio segments", merged.len()));

    let stem = video_path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| "audio".into());
    let output_path = cfg.resolved_output_dir().join(format!("{}.opus", stem));

    let msg = format!(
        "Condensing {} segments → {} ...",
        merged.len(),
        display_name(&output_path, "audio.opus")
    );
    let condense_spinner = ui::create_spinner(msg);
    let total_secs = ffmpeg::condense_audio(video_path, &merged, &output_path)?;
    condense_spinner.finish_and_clear();

    report_completion(video_path, &output_path, total_secs);
    Ok(())
}

fn report_completion(video_path: &Path, output_path: &Path, total_secs: f64) {
    ui::print_success(&format!(
        "Done! Condensed audio: {}  ({})",
        format_duration(total_secs),
        output_path.display()
    ));

    if let Some(full_dur) = ffmpeg::get_audio_duration(video_path) {
        if full_dur > 0.0 {
            let pct = (total_secs / full_dur) * 100.0;
            ui::print_info(&format!(
                "Retained {:.1}% of full episode audio ({} dialogue / {} total)",
                pct,
                format_duration(total_secs),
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
            parse_args(&["ep01.mkv".into()]),
            CliAction::Run(Some("ep01.mkv".into()))
        );
        assert_eq!(parse_args(&[]), CliAction::Run(None));
    }
}
