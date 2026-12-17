use crate::infra::condenser::CondenseOutcome;
use crate::infra::subtitles::{detect_initial_availability, SubtitleAvailability};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStep {
    SelectVideos,
    Condensing,
    Completed,
}

#[derive(Debug, Clone)]
pub struct CondenseTarget {
    pub video_path: PathBuf,
    pub display: String,
    pub explicit_sub: Option<PathBuf>,
}

pub enum AppAction {
    StartCondense(Vec<CondenseTarget>),
}

pub enum CondenseEvent {
    Phase { index: usize, message: String },
    FileDone(Result<CondenseOutcome, (String, String)>),
    AllDone,
}

pub struct App {
    pub step: AppStep,
    pub videos: Vec<PathBuf>,
    pub displays: Vec<String>,
    pub subtitles: Vec<SubtitleAvailability>,
    pub selected_flags: Vec<bool>,
    pub hide_unavailable: bool,
    pub video_filter: String,
    pub filtered_indices: Vec<usize>,
    pub cursor_idx: usize,
    pub list_state: ListState,
    pub status_notice: Option<String>,
    pub output_dir: PathBuf,
    pub condense_queue: Vec<CondenseTarget>,
    pub current_job_idx: usize,
    pub current_phase: String,
    pub outcomes: Vec<Result<CondenseOutcome, (String, String)>>,
    pub spinner_tick: usize,
    pub should_quit: bool,
}

impl App {
    /// Initializes the TUI application state from discovered video paths.
    pub fn new(videos: Vec<PathBuf>, displays: Vec<String>, output_dir: PathBuf) -> Self {
        let count = videos.len();
        let subtitles = detect_initial_availability(&videos);
        let mut app = Self {
            step: AppStep::SelectVideos,
            videos,
            displays,
            subtitles,
            selected_flags: vec![false; count],
            hide_unavailable: false,
            video_filter: String::new(),
            filtered_indices: (0..count).collect(),
            cursor_idx: 0,
            list_state: ListState::default(),
            status_notice: None,
            output_dir,
            condense_queue: Vec::new(),
            current_job_idx: 0,
            current_phase: String::new(),
            outcomes: Vec::new(),
            spinner_tick: 0,
            should_quit: false,
        };
        app.filter_videos();
        app
    }

    /// Recomputes `filtered_indices` from the query and `hide_unavailable` toggle.
    pub fn filter_videos(&mut self) {
        let query = self.video_filter.trim().to_lowercase();
        self.filtered_indices = (0..self.videos.len())
            .filter(|&i| {
                let is_avail = self.subtitles[i].is_available();
                if self.hide_unavailable && !is_avail {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                self.displays[i].to_lowercase().contains(&query)
            })
            .collect();
        self.cursor_idx = self
            .cursor_idx
            .min(self.filtered_indices.len().saturating_sub(1));
        self.sync_list_state();
    }

    /// Updates a video's subtitle state when background probing completes.
    pub fn apply_subtitle_probe(&mut self, index: usize, availability: SubtitleAvailability) {
        if let Some(slot) = self.subtitles.get_mut(index) {
            *slot = availability;
            if !slot.is_available() {
                self.selected_flags[index] = false;
            }
            if self.hide_unavailable {
                self.filter_videos();
            }
        }
    }

    /// Applies progress events emitted by the condensation worker thread.
    pub fn apply_condense_event(&mut self, event: CondenseEvent) {
        match event {
            CondenseEvent::Phase { index, message } => {
                self.current_job_idx = index;
                self.current_phase = message;
            }
            CondenseEvent::FileDone(result) => {
                self.outcomes.push(result);
            }
            CondenseEvent::AllDone => {
                self.step = AppStep::Completed;
            }
        }
    }

    /// Returns the number of checked videos ready for condensation.
    pub fn selected_count(&self) -> usize {
        self.selected_flags
            .iter()
            .enumerate()
            .filter(|&(i, &checked)| checked && self.subtitles[i].is_available())
            .count()
    }

    /// Returns the number of discovered videos with available subtitles.
    pub fn available_count(&self) -> usize {
        self.subtitles.iter().filter(|s| s.is_available()).count()
    }

    /// Processes a terminal key event and optionally returns an async/worker action.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<AppAction> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return None;
        }

        match self.step {
            AppStep::SelectVideos => self.handle_select_key(key),
            AppStep::Condensing => None,
            AppStep::Completed => self.handle_completed_key(key),
        }
    }

    fn sync_list_state(&mut self) {
        let selected = (!self.filtered_indices.is_empty()).then_some(self.cursor_idx);
        self.list_state.select(selected);
    }

    fn move_cursor(&mut self, delta: isize) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let max_idx = self.filtered_indices.len() - 1;
        let next = (self.cursor_idx as isize + delta).clamp(0, max_idx as isize) as usize;
        self.cursor_idx = next;
        self.status_notice = None;
        self.sync_list_state();
    }

    fn toggle_current_selection(&mut self) {
        let Some(&real_idx) = self.filtered_indices.get(self.cursor_idx) else {
            return;
        };
        if !self.subtitles[real_idx].is_available() {
            self.status_notice = Some(if self.subtitles[real_idx].is_checking() {
                "Still checking embedded subtitle tracks...".to_string()
            } else {
                "Cannot select: no subtitle available for this video".to_string()
            });
            return;
        }
        self.selected_flags[real_idx] = !self.selected_flags[real_idx];
        self.status_notice = None;
    }

    fn toggle_select_all_visible(&mut self) {
        let selectable: Vec<usize> = self
            .filtered_indices
            .iter()
            .copied()
            .filter(|&i| self.subtitles[i].is_available())
            .collect();
        if selectable.is_empty() {
            self.status_notice = Some("No videos with subtitles in current view".to_string());
            return;
        }
        let all_selected = selectable.iter().all(|&i| self.selected_flags[i]);
        for idx in selectable {
            self.selected_flags[idx] = !all_selected;
        }
        self.status_notice = None;
    }

    fn build_condense_targets(&mut self) -> Option<Vec<CondenseTarget>> {
        let mut indices: Vec<usize> = (0..self.videos.len())
            .filter(|&i| self.selected_flags[i] && self.subtitles[i].is_available())
            .collect();

        if indices.is_empty() {
            let &real_idx = self.filtered_indices.get(self.cursor_idx)?;
            if !self.subtitles[real_idx].is_available() {
                self.status_notice = Some(
                    "No subtitle available — select a video marked [EXT] or [EMB].".to_string(),
                );
                return None;
            }
            indices.push(real_idx);
        }

        let targets = indices
            .into_iter()
            .map(|i| {
                let explicit_sub = match &self.subtitles[i] {
                    SubtitleAvailability::External(path) => Some(path.clone()),
                    _ => None,
                };
                CondenseTarget {
                    video_path: self.videos[i].clone(),
                    display: self.displays[i].clone(),
                    explicit_sub,
                }
            })
            .collect();
        Some(targets)
    }

    fn handle_select_key(&mut self, key: KeyEvent) -> Option<AppAction> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.should_quit = true,
            KeyCode::Up => self.move_cursor(-1),
            KeyCode::Down => self.move_cursor(1),
            KeyCode::PageUp => self.move_cursor(-10),
            KeyCode::PageDown => self.move_cursor(10),
            KeyCode::Char('p') if ctrl => self.move_cursor(-1),
            KeyCode::Char('n') if ctrl => self.move_cursor(1),
            KeyCode::Char('a') if ctrl => self.toggle_select_all_visible(),
            KeyCode::Char('u') if ctrl => {
                self.video_filter.clear();
                self.filter_videos();
            }
            KeyCode::Char(' ') => self.toggle_current_selection(),
            KeyCode::Tab => {
                self.hide_unavailable = !self.hide_unavailable;
                self.filter_videos();
            }
            KeyCode::Backspace => {
                self.video_filter.pop();
                self.filter_videos();
            }
            KeyCode::Char(c) if !ctrl => {
                self.video_filter.push(c);
                self.status_notice = None;
                self.filter_videos();
            }
            KeyCode::Enter => {
                if let Some(targets) = self.build_condense_targets() {
                    self.condense_queue = targets.clone();
                    self.current_job_idx = 0;
                    self.current_phase = "Preparing...".to_string();
                    self.outcomes.clear();
                    self.step = AppStep::Condensing;
                    return Some(AppAction::StartCondense(targets));
                }
            }
            _ => {}
        }
        None
    }

    fn handle_completed_key(&mut self, key: KeyEvent) -> Option<AppAction> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Enter | KeyCode::Char('b') => {
                self.selected_flags.fill(false);
                self.condense_queue.clear();
                self.outcomes.clear();
                self.status_notice = None;
                self.step = AppStep::SelectVideos;
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn mock_ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn sample_app() -> App {
        let videos = vec![
            PathBuf::from("/anime/E01.mkv"),
            PathBuf::from("/anime/E02.mkv"),
            PathBuf::from("/anime/E03.mkv"),
        ];
        let displays = vec!["E01.mkv".into(), "E02.mkv".into(), "E03.mkv".into()];
        let mut app = App::new(videos, displays, PathBuf::from("/out"));
        app.subtitles = vec![
            SubtitleAvailability::External(PathBuf::from("/anime/E01.ja.srt")),
            SubtitleAvailability::Unavailable,
            SubtitleAvailability::Embedded(Some("jpn / ass".into())),
        ];
        app.filter_videos();
        app
    }

    #[test]
    fn test_cannot_select_unavailable_video_and_multi_select_skips_it() {
        let mut app = sample_app();

        // Toggle E01 (available)
        app.handle_key(mock_key(KeyCode::Char(' ')));
        assert_eq!(app.selected_flags, vec![true, false, false]);

        // Move to E02 (unavailable) -> Space refuses selection
        app.handle_key(mock_key(KeyCode::Down));
        app.handle_key(mock_key(KeyCode::Char(' ')));
        assert_eq!(app.selected_flags, vec![true, false, false]);
        assert!(app.status_notice.is_some());

        // Enter on E02 when nothing selected should refuse too
        app.selected_flags[0] = false;
        let action = app.handle_key(mock_key(KeyCode::Enter));
        assert!(action.is_none());
        assert_eq!(app.step, AppStep::SelectVideos);

        // Ctrl+A selects only available videos (E01 & E03), skipping E02
        app.handle_key(mock_ctrl('a'));
        assert_eq!(app.selected_flags, vec![true, false, true]);

        let action = app.handle_key(mock_key(KeyCode::Enter));
        assert!(matches!(action, Some(AppAction::StartCondense(ref t)) if t.len() == 2));
        assert_eq!(app.step, AppStep::Condensing);
    }

    #[test]
    fn test_filter_and_hide_unavailable_toggle() {
        let mut app = sample_app();
        assert_eq!(app.filtered_indices, vec![0, 1, 2]);

        app.handle_key(mock_key(KeyCode::Tab));
        assert!(app.hide_unavailable);
        assert_eq!(app.filtered_indices, vec![0, 2]);

        app.handle_key(mock_key(KeyCode::Char('3')));
        assert_eq!(app.filtered_indices, vec![2]);
    }
}
