pub mod app;
pub mod dialogs;
pub mod render;
pub mod theme;
pub mod views;

use crate::infra::condenser::{condense_video_with_phase, CondenseOptions};
use crate::infra::scanner::VideoDiscovery;
use crate::infra::subtitles::{spawn_subtitle_probe_worker, SubtitleAvailability};
use anyhow::Result;
use app::{App, AppAction, CondenseEvent, CondenseTarget};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::stdout;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

const POLL_INTERVAL_MS: u64 = 60;

/// RAII terminal guard restoring raw mode and alternate screen on exit or panic.
pub struct TerminalGuard;

impl TerminalGuard {
    pub fn new() -> Result<Self> {
        enable_raw_mode()?;
        let mut out = stdout();
        execute!(out, EnterAlternateScreen)?;

        let default_panic = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let _ = execute!(stdout(), LeaveAlternateScreen);
            default_panic(info);
        }));

        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen);
    }
}

/// Runs the interactive multi-select TUI for discovering and condensing anime audio.
pub fn run_tui(catalog: VideoDiscovery, output_dir: PathBuf, force: bool) -> Result<()> {
    let _guard = TerminalGuard::new()?;
    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut app = App::new(catalog.files, catalog.displays, output_dir.clone());
    app.force = force;
    let probe_cancel = Arc::new(AtomicBool::new(false));
    let probe_rx = start_probe_for_checking(&app, Arc::clone(&probe_cancel));
    let mut condense_rx: Option<mpsc::Receiver<CondenseEvent>> = None;

    while !app.should_quit {
        drain_probe_updates(&mut app, &probe_rx);
        drain_condense_updates(&mut app, &mut condense_rx);

        terminal.draw(|f| render::render(f, &mut app))?;
        poll_next_event(&mut app, &mut condense_rx, &output_dir)?;
    }

    probe_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

fn poll_next_event(
    app: &mut App,
    condense_rx: &mut Option<mpsc::Receiver<CondenseEvent>>,
    output_dir: &Path,
) -> Result<()> {
    if !event::poll(Duration::from_millis(POLL_INTERVAL_MS))? {
        app.spinner_tick = app.spinner_tick.wrapping_add(1);
        return Ok(());
    }
    let Event::Key(key) = event::read()? else {
        return Ok(());
    };
    if key.kind != KeyEventKind::Press {
        return Ok(());
    }
    if let Some(AppAction::StartCondense(targets)) = app.handle_key(key) {
        *condense_rx = Some(spawn_condense_worker(targets, output_dir.to_path_buf()));
    }
    Ok(())
}

fn start_probe_for_checking(
    app: &App,
    cancel: Arc<AtomicBool>,
) -> mpsc::Receiver<(usize, SubtitleAvailability)> {
    let targets: Vec<(usize, PathBuf)> = app
        .subtitles
        .iter()
        .enumerate()
        .filter(|(_, state)| state.is_checking())
        .map(|(idx, _)| (idx, app.videos[idx].clone()))
        .collect();
    spawn_subtitle_probe_worker(targets, cancel)
}

fn drain_probe_updates(app: &mut App, rx: &mpsc::Receiver<(usize, SubtitleAvailability)>) {
    while let Ok((idx, state)) = rx.try_recv() {
        app.apply_subtitle_probe(idx, state);
    }
}

fn drain_condense_updates(app: &mut App, rx_slot: &mut Option<mpsc::Receiver<CondenseEvent>>) {
    let Some(ref rx) = rx_slot else {
        return;
    };
    let mut finished = false;
    while let Ok(evt) = rx.try_recv() {
        if matches!(evt, CondenseEvent::AllDone) {
            finished = true;
        }
        app.apply_condense_event(evt);
    }
    if finished {
        *rx_slot = None;
    }
}

fn spawn_condense_worker(
    targets: Vec<CondenseTarget>,
    output_dir: PathBuf,
) -> mpsc::Receiver<CondenseEvent> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (index, target) in targets.into_iter().enumerate() {
            let options = CondenseOptions {
                explicit_sub: target.explicit_sub.as_deref(),
                output_dir: &output_dir,
                force: target.force,
            };
            let result = condense_video_with_phase(&target.video_path, &options, |phase| {
                let _ = tx.send(CondenseEvent::Phase {
                    index,
                    message: phase.to_string(),
                });
            })
            .map_err(|err| (target.display.clone(), err.to_string()));

            if tx.send(CondenseEvent::FileDone(result)).is_err() {
                return;
            }
        }
        let _ = tx.send(CondenseEvent::AllDone);
    });
    rx
}
