use chrono::Duration;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use serde_json::json;

use crate::action::Action;
use crate::app::{App, ConfirmAction, Effect, OperationConfirm, OperationTarget};
use crate::app::{InputMode, LoadState, Overlay, View};
use crate::clock::now;
use crate::domain::*;
use crate::kinds::{registry, KindId, OperationId};
use crate::runtime::handle_key;
use crate::theme;

fn workflow(id: &str, status: WorkflowStatus) -> WorkflowSummary {
    WorkflowSummary {
        workflow_id: id.to_string(),
        run_id: "0198c0de-run".to_string(),
        workflow_type: "ProcessPayment".to_string(),
        status,
        start_time: now() - Duration::minutes(5),
        close_time: None,
        task_queue: "payments".to_string(),
    }
}

fn detail(id: &str) -> WorkflowDetail {
    WorkflowDetail {
        summary: workflow(id, WorkflowStatus::Failed),
        input: Some(json!({"customer": "日本語", "amount": 12900, "nested": [1, null]})),
        output: None,
        failure: Some(FailureInfo {
            message: "card declined".to_string(),
            failure_type: "GoSDK".to_string(),
            stack_trace: Some("main.Pay\n\tpay.go:12".to_string()),
            cause: None,
        }),
        history_length: 1,
        memo: Default::default(),
        search_attributes: Default::default(),
        pending_activities: vec![PendingActivity {
            activity_id: "7".to_string(),
            activity_type: "ChargeCard".to_string(),
            state: PendingActivityState::Started,
            attempt: 3,
            scheduled_time: None,
            last_started_time: None,
            last_heartbeat_time: None,
            last_failure_message: Some("gateway timeout".to_string()),
        }],
    }
}

fn app() -> App {
    let mut app = App::new("default".to_string());
    app.activities_supported = true;
    let long_id = "order-".repeat(20);
    app.update(Action::WorkflowsLoaded(
        vec![
            workflow("payment-1", WorkflowStatus::Running),
            workflow(&long_id, WorkflowStatus::TimedOut),
        ],
        vec![],
    ));
    app.selected_workflow = Some(detail(&long_id));
    app.workflow_history = LoadState::Loaded(
        (1..=30)
            .map(|event_id| HistoryEvent {
                event_id,
                event_type: "ActivityTaskScheduled".to_string(),
                timestamp: now(),
                details: json!({"input": {"a": "b"}, "note": "x".repeat(300)}),
            })
            .collect(),
    );
    app
}

fn draw(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| super::render(app, frame)).unwrap();
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(width as usize)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
        .collect()
}

pub(super) fn press(app: &mut App, code: KeyCode) -> Vec<Effect> {
    let key = KeyEvent::new(code, KeyModifiers::NONE);
    handle_key(app, key)
}

/// Every view and overlay has to survive any terminal size, including absurd ones.
#[test]
fn renders_at_any_size() {
    let confirm = Overlay::Confirm(ConfirmAction::Operation(OperationConfirm {
        kind: KindId::WorkflowExecution,
        op: OperationId::TerminateWorkflow,
        target: OperationTarget::Workflow {
            workflow_id: "payment-1".to_string(),
            run_id: Some("run".to_string()),
        },
    }));
    let mut app = app();
    app.update(Action::Error("deadline exceeded ".repeat(30)));

    for width in (1..=160).step_by(9) {
        for height in [1, 2, 3, 5, 8, 13, 24, 50] {
            for spec in registry() {
                app.overlay = Overlay::None;
                app.view = View::Collection(spec.id);
                draw(&mut app, width, height);
                app.view = View::Detail(spec.id);
                for tab in 0..5 {
                    app.workflow_detail_tab = tab;
                    app.activity_detail_tab = tab;
                    draw(&mut app, width, height);
                }
                for overlay in [Overlay::Help, Overlay::NamespaceSelector, confirm.clone()] {
                    app.overlay = overlay;
                    draw(&mut app, width, height);
                }
                app.overlay = Overlay::None;
                app.update(Action::SubmitCommandInput("theme ".to_string()));
                draw(&mut app, width, height);
                app.update(Action::CloseOverlay);
                for mode in [InputMode::Command, InputMode::Search] {
                    app.input_mode = mode;
                    draw(&mut app, width, height);
                }
                app.input_mode = InputMode::Normal;
            }
        }
    }
}

#[test]
fn list_drops_columns_and_truncates_when_narrow() {
    let mut app = app();
    let wide = draw(&mut app, 140, 20);
    assert!(wide.contains("Task queue") && wide.contains("Duration"));
    let narrow = draw(&mut app, 50, 20);
    assert!(narrow.contains("Workflow ID") && !narrow.contains("Task queue"));
    assert!(narrow.contains('…'));
}

#[test]
fn empty_list_says_whether_a_filter_is_the_cause() {
    let mut app = App::new("default".to_string());
    app.update(Action::WorkflowsLoaded(vec![], vec![]));
    assert!(draw(&mut app, 100, 20).contains("No workflows in default"));
    app.search_queries
        .insert(KindId::WorkflowExecution, "x = 1".to_string());
    assert!(draw(&mut app, 100, 20).contains("No workflows match this filter"));
}

#[test]
fn detail_scroll_stops_at_the_last_line() {
    let mut app = app();
    app.view = View::Detail(KindId::WorkflowExecution);
    app.workflow_detail_tab = 2;
    draw(&mut app, 100, 20);

    press(&mut app, KeyCode::Char('G'));
    let bottom = app.detail_scroll;
    assert!(bottom > 0);
    assert!(draw(&mut app, 100, 20).contains("xxx"));

    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.detail_scroll, bottom);
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.detail_scroll, bottom - 1);
}

#[test]
fn g_chord_always_returns_to_normal_mode() {
    for view in [
        View::Collection(KindId::WorkflowExecution),
        View::Detail(KindId::WorkflowExecution),
    ] {
        for second in ['g', 'x'] {
            let mut app = app();
            app.view = view.clone();
            press(&mut app, KeyCode::Char('g'));
            assert_eq!(app.input_mode, InputMode::PendingG);
            press(&mut app, KeyCode::Char(second));
            assert_eq!(app.input_mode, InputMode::Normal);
            assert_eq!(app.view, view);
        }
    }
}

#[test]
fn palette_runs_the_highlighted_command() {
    let mut app = app();
    press(&mut app, KeyCode::Char(':'));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.view, View::Collection(KindId::Schedule));

    // Commands that need arguments wait for them
    press(&mut app, KeyCode::Char(':'));
    for c in "sig".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.input_mode, InputMode::Command);
    assert_eq!(app.input_buffer, "signal ");
}

#[test]
fn number_keys_switch_views() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(app.view, View::Collection(KindId::Schedule));
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(app.view, View::Collection(KindId::ActivityExecution));
    app.activities_supported = false;
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(app.view, View::Collection(KindId::WorkflowExecution));
}

#[test]
fn opening_a_workflow_forgets_the_previous_one() {
    let mut app = app();
    press(&mut app, KeyCode::Enter);
    let mut next = detail("payment-1");
    next.input = None;
    app.update(Action::WorkflowDetailLoaded(Box::new(next)));
    assert!(app.selected_workflow.unwrap().input.is_none());
}

#[test]
fn narrow_splits_keep_the_essentials() {
    let mut app = app();
    let list = draw(&mut app, 36, 14);
    // Active view, namespace, status glyph and ID all survive; borders don't
    for expected in ["Workflows", "default", "●", "payment-1"] {
        assert!(list.contains(expected), "missing {expected:?} in\n{list}");
    }
    assert!(!list.contains('╭') && !list.contains("Running"));

    app.view = View::Detail(KindId::WorkflowExecution);
    app.selected_workflow = Some(detail("payment-1"));
    let detail = draw(&mut app, 36, 20);
    assert!(detail.contains("0198c0de-run"), "{detail}");
}

#[test]
fn short_wide_splits_put_side_panels_in_a_row() {
    let mut app = app();
    app.view = View::Detail(KindId::WorkflowExecution);
    let screen = draw(&mut app, 150, 12);
    let titles = screen.lines().find(|l| l.contains("Summary")).unwrap();
    assert!(titles.contains("Input") && titles.contains("Failure"));
}

#[test]
fn paging_follows_the_pane_height() {
    let mut app = app();
    app.view = View::Detail(KindId::WorkflowExecution);
    app.workflow_detail_tab = 2;
    draw(&mut app, 100, 12);
    app.update(Action::PageDown);
    let visible = app.viewport_height.get();
    assert!(visible < 12);
    assert_eq!(app.detail_scroll, visible - 1);
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn theme_picker_previews_then_keeps_or_reverts() {
    let mut app = app();
    theme::set(theme::TEMPORAL);
    let nord = theme::resolve("Nord", None).unwrap();

    type_text(&mut app, ":theme");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.overlay, Overlay::ThemePicker);
    assert_eq!(theme::current(), theme::TEMPORAL, "opening changes nothing");

    type_text(&mut app, "nord");
    assert_eq!(theme::current(), nord, "highlighting previews");
    let screen = draw(&mut app, 120, 24);
    assert!(screen.contains("Nord") && screen.contains("payment-1"));

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, Overlay::None);
    assert_eq!(theme::current(), theme::TEMPORAL, "Esc reverts");
    assert!(app.input_buffer.is_empty());

    type_text(&mut app, ":theme");
    press(&mut app, KeyCode::Enter);
    type_text(&mut app, "nord");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::SaveTheme(name)] if name == "Nord"));
    assert_eq!(theme::current(), nord);
    assert_eq!(app.theme_setting, "Nord");
}

#[test]
fn theme_picker_without_matches_shows_the_old_theme_and_stays_open() {
    let mut app = app();
    theme::set(theme::TEMPORAL);
    app.update(Action::SubmitCommandInput("theme ".to_string()));
    type_text(&mut app, "zzz");
    assert_eq!(theme::current(), theme::TEMPORAL);
    assert!(draw(&mut app, 120, 24).contains("No matching themes"));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert_eq!(app.overlay, Overlay::ThemePicker);
}

#[test]
fn theme_command_takes_a_name_in_any_case() {
    let mut app = app();
    let effects = app.update(Action::SubmitCommandInput("theme rose pine".to_string()));
    assert!(matches!(&effects[..], [Effect::SaveTheme(name)] if name == "Rose Pine"));
    let before = theme::current();
    assert!(app
        .update(Action::SubmitCommandInput("theme nope".to_string()))
        .is_empty());
    assert_eq!(theme::current(), before);
    assert!(app.last_error.is_some());
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(100))]

    /// Any keys, in panes of any size, with answers arriving at any moment.
    #[test]
    fn random_input_never_panics(
        steps in proptest::collection::vec((0..KEYS.len() + 5, 1..140u16, 1..36u16), 1..40),
    ) {
        let mut app = app();
        for (step, width, height) in steps {
            match step.checked_sub(KEYS.len()) {
                None => {
                    handle_key(&mut app, KEYS[step]);
                }
                Some(0) => {
                    app.update(Action::WorkflowsLoaded(vec![], vec![]));
                }
                Some(1) => {
                    let page = vec![workflow("payment-1", WorkflowStatus::Running); 60];
                    app.update(Action::WorkflowsLoaded(page, vec![1]));
                }
                Some(2) => {
                    app.update(Action::WorkflowDetailLoaded(Box::new(detail("payment-1"))));
                }
                // Typing this one at random would take forever
                Some(3) => {
                    app.update(Action::SubmitCommandInput("theme ".to_string()));
                }
                Some(_) => {
                    app.update(Action::Error("boom".to_string()));
                }
            }
            draw(&mut app, width, height);
        }
    }
}

const fn key(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
}

const fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

const fn special(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[rustfmt::skip]
/// Every key with a meaning somewhere, plus some without.
const KEYS: &[KeyEvent] = &[
    key('j'), key('k'), key('g'), key('G'), key('h'), key('l'), key('1'), key('2'), key('3'),
    key('c'), key('t'), key('T'), key('d'), key('p'), key('w'), key('a'), key('y'), key('n'),
    key(':'), key('/'), key('?'), key('q'), key(' '), key('s'), key('é'), key('日'),
    ctrl('c'), ctrl('d'), ctrl('u'), ctrl('n'), ctrl('p'), ctrl('r'),
    special(KeyCode::Enter), special(KeyCode::Esc), special(KeyCode::Tab),
    special(KeyCode::BackTab), special(KeyCode::Up), special(KeyCode::Down),
    special(KeyCode::Backspace), special(KeyCode::Home),
];
