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

    app.handle_key(mock_key(KeyCode::Char(' ')));
    assert_eq!(app.selected_flags, vec![true, false, false]);

    app.handle_key(mock_key(KeyCode::Down));
    app.handle_key(mock_key(KeyCode::Char(' ')));
    assert_eq!(app.selected_flags, vec![true, false, false]);
    assert!(app.status_notice.is_some());

    app.selected_flags[0] = false;
    let action = app.handle_key(mock_key(KeyCode::Enter));
    assert!(action.is_none());
    assert_eq!(app.step, AppStep::SelectVideos);

    app.handle_key(mock_ctrl('a'));
    assert_eq!(app.selected_flags, vec![true, false, true]);

    let action = app.handle_key(mock_key(KeyCode::Enter));
    assert!(matches!(action, Some(AppAction::StartCondense(ref t)) if t.len() == 2));
    assert_eq!(app.step, AppStep::Condensing);
}

#[test]
fn test_select_all_skips_cached_unless_force_enabled() {
    let mut app = sample_app();
    app.cached_flags[0] = true;

    app.handle_key(mock_ctrl('a'));
    assert_eq!(app.selected_flags, vec![false, false, true]);

    app.handle_key(mock_ctrl('f'));
    assert!(app.force);
    app.handle_key(mock_ctrl('a'));
    assert_eq!(app.selected_flags, vec![true, false, true]);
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
