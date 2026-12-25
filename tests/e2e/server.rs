//! The app and its gRPC client, driven by keys, against a real server.

use std::time::{Duration, Instant};

use crossterm::event::KeyCode;
use serde_json::json;

use t9s::action::Action;

use crate::common::Harness;
use crate::dev_server::{unique, DevServer};

/// Refresh until the screen satisfies `done`: the server indexes with a delay.
async fn refresh_until(t9s: &mut Harness, what: &str, done: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        t9s.update(Action::Refresh).await;
        let screen = t9s.screen();
        if done(&screen) {
            return;
        }
        assert!(Instant::now() < deadline, "never saw {what}:\n{screen}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Show only `id` in the list of `view` and wait for it to have `status`.
async fn find(t9s: &mut Harness, view: &str, field: &str, id: &str, status: &str) {
    t9s.command(view).await;
    t9s.filter(&format!("{field} = '{id}'")).await;
    refresh_until(t9s, &format!("{id} {status}"), |screen| {
        screen.contains("1 of 1") && screen.contains(status)
    })
    .await;
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn signals_and_terminates_a_running_workflow() {
    let server = DevServer::shared();
    let (id, bystander) = (unique("signalled"), unique("bystander"));
    server
        .start_workflow(&id, json!({"order": 7, "note": "été"}))
        .await;
    server.start_workflow(&bystander, json!(null)).await;

    let mut t9s = Harness::start(server.client().await).await;
    find(&mut t9s, "workflows", "WorkflowId", &id, "Running").await;
    t9s.press(KeyCode::Enter).await;
    let screen = t9s.screen();
    for expected in ["TestWorkflow", r#""order": 7"#, r#""note": "été""#] {
        assert!(screen.contains(expected), "no {expected}:\n{screen}");
    }

    t9s.command(r#"signal approve {"ok": true}"#).await;
    t9s.press(KeyCode::Char('l')).await;
    t9s.press(KeyCode::Char('l')).await;
    let screen = t9s.screen();
    assert!(screen.contains("Workflow Execution Signaled"), "{screen}");
    assert!(screen.contains("approve"), "{screen}");

    t9s.press(KeyCode::Char('t')).await;
    t9s.press(KeyCode::Enter).await;
    refresh_until(&mut t9s, "Terminated", |screen| {
        screen.contains("Terminated")
    })
    .await;

    t9s.press(KeyCode::Esc).await;
    find(&mut t9s, "workflows", "WorkflowId", &bystander, "Running").await;
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn shows_results_and_failures() {
    let server = DevServer::shared();
    let (completed, failed) = (unique("completed"), unique("failed"));
    for id in [&completed, &failed] {
        server.start_workflow(id, json!("in")).await;
    }
    server
        .complete_workflow(&completed, json!({"total": 4200}))
        .await;
    server.fail_workflow(&failed, "card declined").await;

    let mut t9s = Harness::start(server.client().await).await;
    find(&mut t9s, "workflows", "WorkflowId", &completed, "Completed").await;
    t9s.press(KeyCode::Enter).await;
    assert!(
        t9s.screen().contains(r#""total": 4200"#),
        "{}",
        t9s.screen()
    );

    t9s.press(KeyCode::Esc).await;
    find(&mut t9s, "workflows", "WorkflowId", &failed, "Failed").await;
    t9s.press(KeyCode::Enter).await;
    let screen = t9s.screen();
    assert!(
        screen.contains("Failure") && screen.contains("card declined"),
        "{screen}"
    );
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn cancelling_is_a_request_the_workflow_sees() {
    let server = DevServer::shared();
    let id = unique("cancelled");
    server.start_workflow(&id, json!(null)).await;
    let mut t9s = Harness::start(server.client().await).await;
    find(&mut t9s, "workflows", "WorkflowId", &id, "Running").await;
    t9s.press(KeyCode::Enter).await;
    t9s.press(KeyCode::Char('c')).await;
    t9s.press(KeyCode::Enter).await;
    for _ in 0..2 {
        t9s.press(KeyCode::Char('l')).await;
    }
    let screen = t9s.screen();
    assert!(screen.contains("Cancel Requested"), "{screen}");
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn pauses_triggers_and_deletes_a_schedule() {
    let server = DevServer::shared();
    let id = unique("schedule");
    server.create_schedule(&id);
    let mut t9s = Harness::start(server.client().await).await;
    t9s.command(&format!(
        "open temporal://tui/namespaces/default/schedules/{id}"
    ))
    .await;
    assert!(t9s.screen().contains("Active"), "{}", t9s.screen());

    t9s.press(KeyCode::Char('p')).await;
    refresh_until(&mut t9s, "Paused", |screen| screen.contains("Paused")).await;
    t9s.press(KeyCode::Char('p')).await;
    refresh_until(&mut t9s, "Active", |screen| screen.contains("Active")).await;

    t9s.press(KeyCode::Char('T')).await;
    t9s.press(KeyCode::Enter).await;
    t9s.press(KeyCode::Char('w')).await;
    refresh_until(&mut t9s, "the triggered workflow", |screen| {
        screen.contains("1 of 1")
    })
    .await;

    t9s.command(&format!(
        "open temporal://tui/namespaces/default/schedules/{id}"
    ))
    .await;
    t9s.press(KeyCode::Char('d')).await;
    t9s.press(KeyCode::Enter).await;
    t9s.command("schedules").await;
    refresh_until(&mut t9s, "the schedule gone", |screen| {
        !screen.contains(&id)
    })
    .await;
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn opens_and_terminates_a_standalone_activity() {
    let server = DevServer::shared();
    let id = unique("activity");
    server
        .start_activity(&id, json!({"image": "hero.png"}))
        .await;
    let mut t9s = Harness::start(server.client().await).await;
    find(&mut t9s, "activities", "ActivityId", &id, "Running").await;
    t9s.press(KeyCode::Enter).await;
    assert!(
        t9s.screen().contains(r#""image": "hero.png""#),
        "{}",
        t9s.screen()
    );
    t9s.press(KeyCode::Char('t')).await;
    t9s.press(KeyCode::Enter).await;
    refresh_until(&mut t9s, "Terminated", |screen| {
        screen.contains("Terminated")
    })
    .await;
}

#[tokio::test]
#[ignore = "needs the Temporal CLI"]
async fn a_bad_query_is_reported() {
    let server = DevServer::shared();
    let mut t9s = Harness::start(server.client().await).await;
    t9s.filter("NoSuchField = 1").await;
    let (error, _) = t9s.app.last_error.as_ref().expect("an error is shown");
    assert!(error.contains("NoSuchField"), "{error}");
}
