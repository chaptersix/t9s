//! Each main screen as text, so a change to the UI shows up as a readable diff.
//!
//! After an intended change: `INSTA_UPDATE=always cargo test snapshots`, then
//! review the diff like any other.

use chrono::Duration;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;
use ratatui::Terminal;
use serde_json::json;

use crate::action::Action;
use crate::app::{App, LoadState, View};
use crate::clock::now;
use crate::domain::*;
use crate::kinds::KindId;
use crate::theme::{self, Theme};

fn workflow(id: &str, kind: &str, status: WorkflowStatus, minutes: i64) -> WorkflowSummary {
    let start_time = now() - Duration::minutes(minutes);
    WorkflowSummary {
        workflow_id: id.to_string(),
        run_id: "0198c0de-7f3a-7bd7-a50d-a31f4326490f".to_string(),
        workflow_type: kind.to_string(),
        close_time: (status != WorkflowStatus::Running)
            .then(|| start_time + Duration::milliseconds(2400)),
        status,
        start_time,
        task_queue: "checkout".to_string(),
    }
}

fn activity(id: &str, status: ActivityExecutionStatus) -> ActivityExecutionSummary {
    ActivityExecutionSummary {
        activity_id: id.to_string(),
        run_id: "0198c0de-178c-77b8-9c70-512885e7dcf3".to_string(),
        activity_type: "RenderThumbnail".to_string(),
        status,
        schedule_time: Some(now() - Duration::minutes(5)),
        close_time: None,
        task_queue: "media".to_string(),
    }
}

fn event(event_id: i64, event_type: &str, details: serde_json::Value) -> HistoryEvent {
    HistoryEvent {
        event_id,
        event_type: event_type.to_string(),
        timestamp: now() - Duration::minutes(4) + Duration::milliseconds(event_id * 210),
        details,
    }
}

/// Lists loaded, and a failed workflow, a schedule and an activity ready to open.
fn app() -> App {
    use WorkflowStatus::*;
    let mut app = App::new("default".to_string());
    app.activities_supported = true;
    app.update(Action::WorkflowsLoaded(
        vec![
            workflow("checkout-4403", "CheckoutOrder", Running, 1),
            workflow("checkout-4402", "CheckoutOrder", Failed, 4),
            workflow("checkout-4401", "CheckoutOrder", Completed, 9),
            workflow("refund-1009", "RefundPayment", TimedOut, 75),
            workflow("payment-88211", "ProcessPayment", Terminated, 300),
            workflow(
                "sched-greeting-2026-01-13T12:00:00Z",
                "GreetingSample",
                Canceled,
                2880,
            ),
            workflow("subscription-7", "Subscription", ContinuedAsNew, 20_000),
        ],
        vec![],
    ));
    app.update(Action::WorkflowCountLoaded(7));
    app.update(Action::NamespacesLoaded(
        ["default", "staging"]
            .map(|name| Namespace {
                name: name.to_string(),
                state: "Registered".to_string(),
                description: String::new(),
                owner_email: String::new(),
                retention: None,
            })
            .to_vec(),
    ));
    app.update(Action::SchedulesLoaded(
        [
            ("nightly-reconcile", ScheduleState::Active),
            ("hourly-saga", ScheduleState::Paused),
        ]
        .map(|(id, state)| Schedule {
            schedule_id: id.to_string(),
            workflow_type: "ReconcileLedger".to_string(),
            state,
            spec_description: "0 3 * * *".to_string(),
            next_run: Some(now() + Duration::hours(15)),
            recent_action_count: 3,
            notes: "Owned by payments".to_string(),
        })
        .to_vec(),
    ));
    app.update(Action::ActivityExecutionsLoaded(
        vec![
            activity("thumbnail-1", ActivityExecutionStatus::Running),
            activity("thumbnail-2", ActivityExecutionStatus::Failed),
        ],
        vec![],
    ));
    app
}

/// The failed workflow, opened from the list with everything loaded.
fn app_with_workflow(tab: usize) -> App {
    let mut app = app();
    app.update(Action::NavigateDown);
    app.update(Action::Select);
    let summary = workflow("checkout-4402", "CheckoutOrder", WorkflowStatus::Failed, 4);
    app.update(Action::WorkflowDetailLoaded(Box::new(WorkflowDetail {
        summary: summary.clone(),
        input: None,
        output: None,
        failure: None,
        history_length: 0,
        memo: Default::default(),
        search_attributes: Default::default(),
        pending_activities: vec![PendingActivity {
            activity_id: "7".to_string(),
            activity_type: "ChargeCard".to_string(),
            state: PendingActivityState::Started,
            attempt: 3,
            scheduled_time: Some(now() - Duration::minutes(3)),
            last_started_time: Some(now() - Duration::seconds(20)),
            last_heartbeat_time: None,
            last_failure_message: Some("gateway timeout".to_string()),
        }],
    })));
    app.update(Action::HistoryLoaded {
        workflow_id: summary.workflow_id,
        run_id: Some(summary.run_id),
        events: vec![
            event(
                1,
                "WorkflowExecutionStarted",
                json!({"input": {"order": 4402, "express": true}}),
            ),
            event(2, "WorkflowTaskScheduled", json!({})),
            event(
                5,
                "ActivityTaskScheduled",
                json!({"activity_type": "ChargeCard"}),
            ),
            event(
                9,
                "ActivityTaskFailed",
                json!({"failure": {"message": "card declined"}}),
            ),
            event(
                11,
                "WorkflowExecutionFailed",
                json!({"failure": {"message": "card declined", "source": "GoSDK"}}),
            ),
        ],
    });
    app.update(Action::TaskQueueDetailLoaded(Box::new(TaskQueueInfo {
        name: "checkout".to_string(),
        pollers: vec![Poller {
            identity: "4121@worker-7".to_string(),
            last_access_time: Some(now() - Duration::seconds(12)),
            rate_per_second: 100_000.0,
        }],
    })));
    app.workflow_detail_tab = tab;
    app
}

fn buffer(app: &mut App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| super::render(app, frame)).unwrap();
    terminal.backend().buffer().clone()
}

fn grid(buffer: &Buffer, cell: impl Fn(&ratatui::buffer::Cell) -> String) -> String {
    buffer
        .content
        .chunks(buffer.area.width as usize)
        .map(|row| {
            row.iter()
                .map(&cell)
                .collect::<String>()
                .trim_end()
                .to_string()
                + "\n"
        })
        .collect()
}

fn text(app: &mut App, width: u16, height: u16) -> String {
    grid(&buffer(app, width, height), |cell| {
        cell.symbol().to_string()
    })
}

/// Name each colour by its role, so the picture doesn't change with the shade.
/// `?` is anything else, mostly the dimmed screen behind a modal.
fn role(color: Color, theme: &Theme) -> char {
    let roles = [
        (theme.chrome, '~'),
        (theme.surface, ' '),
        (theme.raised, '^'),
        (theme.selection, '='),
        (theme.accent, 'A'),
        (theme.accent_text, 'a'),
        (theme.text, 'T'),
        (theme.text_dim, 'd'),
        (theme.text_muted, 'm'),
        (theme.line, '-'),
        (theme.edge, '-'),
        (theme.green, 'G'),
        (theme.blue, 'B'),
        (theme.red, 'R'),
        (theme.yellow, 'Y'),
        (theme.orange, 'O'),
        (theme.violet, 'V'),
        (theme.on(theme.accent), 'o'),
        (theme.on(theme.red), 'o'),
    ];
    roles
        .iter()
        .find(|(known, _)| *known == color)
        .map_or('?', |(_, name)| *name)
}

/// Foreground roles where there's text, background roles elsewhere.
fn colours(app: &mut App, width: u16, height: u16) -> String {
    let theme = theme::current();
    grid(&buffer(app, width, height), |cell| {
        let color = if cell.symbol().trim().is_empty() {
            cell.bg
        } else {
            cell.fg
        };
        role(color, &theme).to_string()
    })
}

macro_rules! snapshot {
    ($name:literal, $value:expr) => {
        insta::with_settings!({ prepend_module_to_snapshot => false, omit_expression => true }, {
            insta::assert_snapshot!($name, $value);
        });
    };
}

#[test]
fn lists() {
    let mut app = app();
    snapshot!("workflows", text(&mut app, 110, 18));
    snapshot!("workflows_narrow_split", text(&mut app, 40, 18));
    snapshot!("workflows_short_split", text(&mut app, 80, 7));
    snapshot!("workflows_colours", colours(&mut app, 110, 18));

    app.view = View::Collection(KindId::Schedule);
    snapshot!("schedules", text(&mut app, 110, 12));
    app.view = View::Collection(KindId::ActivityExecution);
    snapshot!("activities", text(&mut app, 110, 12));

    let mut empty = App::new("default".to_string());
    snapshot!("workflows_loading", text(&mut empty, 80, 12));
    empty.update(Action::WorkflowsLoaded(vec![], vec![]));
    snapshot!("workflows_empty", text(&mut empty, 80, 12));
}

#[test]
fn workflow_detail() {
    for (tab, name) in ["summary", "io", "history", "pending", "task_queue"]
        .into_iter()
        .enumerate()
    {
        let screen = text(&mut app_with_workflow(tab), 110, 26);
        insta::with_settings!({ prepend_module_to_snapshot => false, omit_expression => true }, {
            insta::assert_snapshot!(format!("workflow_{name}"), screen);
        });
    }
    let mut app = app_with_workflow(0);
    snapshot!("workflow_summary_narrow_split", text(&mut app, 40, 26));
    snapshot!("workflow_summary_short_split", text(&mut app, 150, 12));
    snapshot!("workflow_summary_colours", colours(&mut app, 110, 26));
}

#[test]
fn other_details() {
    let mut app = app();
    app.view = View::Collection(KindId::Schedule);
    app.update(Action::Select);
    let schedule = app.schedules.data().unwrap()[0].clone();
    app.update(Action::ScheduleDetailLoaded(Box::new(schedule)));
    snapshot!("schedule_summary", text(&mut app, 110, 18));

    app.view = View::Collection(KindId::ActivityExecution);
    app.update(Action::Select);
    app.activity_execution_detail = LoadState::Loaded(ActivityExecutionDetail {
        summary: activity("thumbnail-1", ActivityExecutionStatus::Running),
        attempt: 2,
        retry_state: "InProgress".to_string(),
        last_heartbeat_time: None,
        last_started_time: Some(now() - Duration::seconds(30)),
        last_failure_message: Some("bucket unavailable".to_string()),
        schedule_to_close_timeout: None,
        start_to_close_timeout: Some(std::time::Duration::from_secs(600)),
        heartbeat_timeout: None,
        input: Some(json!({"image": "hero.png"})),
        output: None,
        failure: None,
        deployment_info: None,
    });
    snapshot!("activity_summary", text(&mut app, 110, 28));
}

#[test]
fn overlays() {
    let run = |command: &str| {
        let mut app = app();
        app.update(Action::SubmitCommandInput(format!("{command} ")));
        app
    };
    snapshot!("help", text(&mut run("help"), 110, 26));
    snapshot!("namespaces", text(&mut run("ns"), 110, 20));
    snapshot!("theme_picker", text(&mut run("theme"), 110, 26));
    snapshot!("theme_picker_narrow_split", text(&mut run("theme"), 50, 26));

    let mut palette = app();
    palette.update(Action::OpenCommandInput);
    snapshot!("palette", text(&mut palette, 110, 24));
    snapshot!("palette_colours", colours(&mut palette, 110, 24));
    palette.update(Action::UpdateInputBuffer("sch".to_string()));
    snapshot!("palette_filtered", text(&mut palette, 110, 24));

    let mut search = app();
    search.update(Action::OpenSearch);
    snapshot!("search", text(&mut search, 110, 20));

    let mut confirm = app();
    super::tests::press(&mut confirm, crossterm::event::KeyCode::Char('t'));
    snapshot!("confirm_terminate", text(&mut confirm, 110, 18));

    let mut failed = app();
    failed.update(Action::Error(
        "failed to load workflows: timeout".to_string(),
    ));
    snapshot!("error", text(&mut failed, 110, 18));
}

/// The colours derived from every bundled theme.
#[test]
fn themes() {
    let hex = |color| match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        other => format!("{other:?}"),
    };
    let mut themes = vec![("Temporal".to_string(), theme::TEMPORAL)];
    themes.extend(
        theme::ghostty::available()
            .into_iter()
            .map(|(name, palette)| (name, Theme::from_palette(&palette))),
    );
    let table: String = themes
        .iter()
        .map(|(name, t)| {
            let rows = [
                ("chrome surface raised", vec![t.chrome, t.surface, t.raised]),
                ("line edge scrim", vec![t.line, t.edge, t.scrim]),
                ("text dim muted", vec![t.text, t.text_dim, t.text_muted]),
                (
                    "accent text selection",
                    vec![t.accent, t.accent_text, t.selection],
                ),
                ("green blue red", vec![t.green, t.blue, t.red]),
                ("yellow orange violet", vec![t.yellow, t.orange, t.violet]),
            ];
            let rows: String = rows
                .into_iter()
                .map(|(label, colors)| {
                    let colors: Vec<String> = colors.into_iter().map(hex).collect();
                    format!("  {label:<22} {}\n", colors.join(" "))
                })
                .collect();
            format!("{name}\n{rows}")
        })
        .collect();
    snapshot!("theme_colours", table);
}
