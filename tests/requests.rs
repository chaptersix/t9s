//! Which requests key presses lead to, and how the app handles the answers,
//! against a fake server that records every call.

mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::Utc;
use crossterm::event::KeyCode;
use serde_json::json;

use common::Harness;
use t9s::action::Action;
use t9s::app::{ConnectionStatus, LoadState, Overlay, View};
use t9s::client::{ClientError, ClientResult, TemporalClient};
use t9s::domain::*;
use t9s::kinds::KindId;

const PAGE: usize = 50;

#[derive(Default)]
struct Fake {
    /// Every call as `name arg arg`, without the namespace unless it isn't "default".
    calls: Mutex<Vec<String>>,
    /// The next calls to these methods fail.
    failing: Mutex<Vec<&'static str>>,
    workflow_count: usize,
}

impl Fake {
    fn with_workflows(workflow_count: usize) -> Arc<Self> {
        Arc::new(Self {
            workflow_count,
            ..Self::default()
        })
    }

    fn call(&self, name: &'static str, namespace: &str, args: &str) -> ClientResult<()> {
        let namespace = match namespace {
            "default" => String::new(),
            other => format!(" [{other}]"),
        };
        let call = format!("{name}{namespace} {args}").trim().to_string();
        self.calls.lock().unwrap().push(call);
        let mut failing = self.failing.lock().unwrap();
        match failing.iter().position(|f| *f == name) {
            Some(index) => {
                failing.remove(index);
                Err(ClientError::RequestFailed("boom".to_string()))
            }
            None => Ok(()),
        }
    }

    fn fail_next(&self, name: &'static str) {
        self.failing.lock().unwrap().push(name);
    }

    /// The calls since the last time this was asked.
    fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }
}

fn workflow(id: &str) -> WorkflowSummary {
    WorkflowSummary {
        workflow_id: id.to_string(),
        run_id: format!("run-of-{id}"),
        workflow_type: "ProcessPayment".to_string(),
        status: WorkflowStatus::Running,
        start_time: Utc::now(),
        close_time: None,
        task_queue: "payments".to_string(),
    }
}

fn schedule(id: &str) -> Schedule {
    Schedule {
        schedule_id: id.to_string(),
        workflow_type: "Reconcile".to_string(),
        state: ScheduleState::Active,
        spec_description: String::new(),
        next_run: None,
        recent_action_count: 0,
        notes: String::new(),
    }
}

fn activity(id: &str) -> ActivityExecutionSummary {
    ActivityExecutionSummary {
        activity_id: id.to_string(),
        run_id: format!("run-of-{id}"),
        activity_type: "Resize".to_string(),
        status: ActivityExecutionStatus::Running,
        schedule_time: None,
        close_time: None,
        task_queue: "media".to_string(),
    }
}

#[async_trait]
impl TemporalClient for Fake {
    async fn list_namespaces(&self) -> ClientResult<Vec<Namespace>> {
        self.call("list_namespaces", "default", "")?;
        Ok(["default", "staging"]
            .map(|name| Namespace {
                name: name.to_string(),
                state: "Registered".to_string(),
                description: String::new(),
                owner_email: String::new(),
                retention: None,
            })
            .to_vec())
    }

    async fn list_workflows(
        &self,
        namespace: &str,
        query: Option<&str>,
        page_size: i32,
        token: Vec<u8>,
    ) -> ClientResult<(Vec<WorkflowSummary>, Vec<u8>)> {
        // The token is the number of workflows already sent
        let start: usize = match token.is_empty() {
            true => 0,
            false => String::from_utf8(token).unwrap().parse().unwrap(),
        };
        let query = query.unwrap_or("");
        self.call(
            "list_workflows",
            namespace,
            &format!("from={start} {query}"),
        )?;
        let end = (start + page_size as usize).min(self.workflow_count);
        let page = (start..end).map(|i| workflow(&format!("wf-{i}"))).collect();
        let next = match end < self.workflow_count {
            true => end.to_string().into_bytes(),
            false => vec![],
        };
        Ok((page, next))
    }

    async fn describe_workflow(
        &self,
        namespace: &str,
        workflow_id: &str,
        run_id: Option<&str>,
    ) -> ClientResult<WorkflowDetail> {
        let run = run_id.unwrap_or("-");
        self.call(
            "describe_workflow",
            namespace,
            &format!("{workflow_id} {run}"),
        )?;
        Ok(WorkflowDetail {
            summary: workflow(workflow_id),
            input: None,
            output: None,
            failure: None,
            history_length: 0,
            memo: Default::default(),
            search_attributes: Default::default(),
            pending_activities: vec![],
        })
    }

    async fn get_history(
        &self,
        namespace: &str,
        workflow_id: &str,
        run_id: Option<&str>,
    ) -> ClientResult<Vec<HistoryEvent>> {
        let run = run_id.unwrap_or("-");
        self.call("get_history", namespace, &format!("{workflow_id} {run}"))?;
        Ok(vec![HistoryEvent {
            event_id: 1,
            event_type: "WorkflowExecutionStarted".to_string(),
            timestamp: Utc::now(),
            details: json!({"input": format!("input-of-{workflow_id}")}),
        }])
    }

    async fn count_workflows(&self, namespace: &str, query: Option<&str>) -> ClientResult<u64> {
        self.call("count_workflows", namespace, query.unwrap_or(""))?;
        Ok(self.workflow_count as u64)
    }

    async fn cancel_workflow(
        &self,
        namespace: &str,
        workflow_id: &str,
        run_id: Option<&str>,
    ) -> ClientResult<()> {
        let run = run_id.unwrap_or("-");
        self.call(
            "cancel_workflow",
            namespace,
            &format!("{workflow_id} {run}"),
        )
    }

    async fn terminate_workflow(
        &self,
        namespace: &str,
        workflow_id: &str,
        run_id: Option<&str>,
        _reason: &str,
    ) -> ClientResult<()> {
        let run = run_id.unwrap_or("-");
        self.call(
            "terminate_workflow",
            namespace,
            &format!("{workflow_id} {run}"),
        )
    }

    async fn signal_workflow(
        &self,
        namespace: &str,
        workflow_id: &str,
        run_id: Option<&str>,
        signal: &str,
        input: Option<&str>,
    ) -> ClientResult<()> {
        let (run, input) = (run_id.unwrap_or("-"), input.unwrap_or("-"));
        let args = format!("{workflow_id} {run} {signal} {input}");
        self.call("signal_workflow", namespace, &args)
    }

    async fn list_schedules(
        &self,
        namespace: &str,
        query: Option<&str>,
    ) -> ClientResult<Vec<Schedule>> {
        self.call("list_schedules", namespace, query.unwrap_or(""))?;
        Ok(vec![schedule("nightly"), schedule("hourly")])
    }

    async fn describe_schedule(&self, namespace: &str, id: &str) -> ClientResult<Schedule> {
        self.call("describe_schedule", namespace, id)?;
        Ok(schedule(id))
    }

    async fn patch_schedule(&self, namespace: &str, id: &str, pause: bool) -> ClientResult<()> {
        self.call("patch_schedule", namespace, &format!("{id} pause={pause}"))
    }

    async fn trigger_schedule(&self, namespace: &str, id: &str) -> ClientResult<()> {
        self.call("trigger_schedule", namespace, id)
    }

    async fn delete_schedule(&self, namespace: &str, id: &str) -> ClientResult<()> {
        self.call("delete_schedule", namespace, id)
    }

    async fn describe_task_queue(
        &self,
        namespace: &str,
        task_queue: &str,
    ) -> ClientResult<TaskQueueInfo> {
        self.call("describe_task_queue", namespace, task_queue)?;
        Ok(TaskQueueInfo {
            name: task_queue.to_string(),
            pollers: vec![],
        })
    }

    async fn list_activity_executions(
        &self,
        namespace: &str,
        query: Option<&str>,
        _page_size: i32,
        _token: Vec<u8>,
    ) -> ClientResult<(Vec<ActivityExecutionSummary>, Vec<u8>)> {
        self.call("list_activities", namespace, query.unwrap_or(""))?;
        Ok((vec![activity("resize"), activity("crop")], vec![]))
    }

    async fn describe_activity_execution(
        &self,
        namespace: &str,
        activity_id: &str,
        run_id: &str,
    ) -> ClientResult<ActivityExecutionDetail> {
        self.call(
            "describe_activity",
            namespace,
            &format!("{activity_id} {run_id}"),
        )?;
        Ok(ActivityExecutionDetail {
            summary: activity(activity_id),
            attempt: 1,
            retry_state: String::new(),
            last_heartbeat_time: None,
            last_started_time: None,
            last_failure_message: None,
            schedule_to_close_timeout: None,
            start_to_close_timeout: None,
            heartbeat_timeout: None,
            input: None,
            output: None,
            failure: None,
            deployment_info: None,
        })
    }

    async fn count_activity_executions(
        &self,
        namespace: &str,
        query: Option<&str>,
    ) -> ClientResult<u64> {
        self.call("count_activities", namespace, query.unwrap_or(""))?;
        Ok(2)
    }

    async fn request_cancel_activity_execution(
        &self,
        namespace: &str,
        activity_id: &str,
        run_id: &str,
    ) -> ClientResult<()> {
        self.call(
            "cancel_activity",
            namespace,
            &format!("{activity_id} {run_id}"),
        )
    }

    async fn terminate_activity_execution(
        &self,
        namespace: &str,
        activity_id: &str,
        run_id: &str,
        _reason: &str,
    ) -> ClientResult<()> {
        self.call(
            "terminate_activity",
            namespace,
            &format!("{activity_id} {run_id}"),
        )
    }

    async fn delete_activity_execution(
        &self,
        namespace: &str,
        activity_id: &str,
        run_id: &str,
    ) -> ClientResult<()> {
        self.call(
            "delete_activity",
            namespace,
            &format!("{activity_id} {run_id}"),
        )
    }

    async fn check_activity_support(&self, namespace: &str) -> ClientResult<bool> {
        self.call("check_activity_support", namespace, "")?;
        Ok(true)
    }
}

async fn start(workflow_count: usize) -> (Harness, Arc<Fake>) {
    let fake = Fake::with_workflows(workflow_count);
    let harness = Harness::start(fake.clone()).await;
    fake.take_calls();
    (harness, fake)
}

/// The calls that change something on the server.
fn writes(fake: &Fake) -> Vec<String> {
    const READS: [&str; 4] = ["list_", "describe_", "count_", "get_"];
    let mut calls = fake.take_calls();
    calls.retain(|call| !READS.iter().any(|read| call.starts_with(read)));
    calls
}

// ---------------------------------------------------------- changing the server

#[tokio::test]
async fn destructive_keys_act_on_the_selected_row_once_confirmed() {
    let cases = [
        ("workflows", 'c', "cancel_workflow wf-1 run-of-wf-1"),
        ("workflows", 't', "terminate_workflow wf-1 run-of-wf-1"),
        ("schedules", 'T', "trigger_schedule hourly"),
        ("schedules", 'd', "delete_schedule hourly"),
        ("activities", 'c', "cancel_activity crop run-of-crop"),
        ("activities", 't', "terminate_activity crop run-of-crop"),
        ("activities", 'd', "delete_activity crop run-of-crop"),
    ];
    for (view, key, request) in cases {
        for detail in [false, true] {
            let context = format!("{key} in {view}, detail: {detail}");
            let (mut t9s, fake) = start(3).await;
            t9s.command(view).await;
            t9s.press(KeyCode::Char('j')).await;
            if detail {
                t9s.press(KeyCode::Enter).await;
            }

            t9s.press(KeyCode::Char(key)).await;
            assert!(matches!(t9s.app.overlay, Overlay::Confirm(_)), "{context}");
            assert_eq!(writes(&fake), [""; 0], "{context}: sent before confirming");

            // Anything but yes sends nothing
            for (other, open) in [('x', true), ('j', true), ('n', false)] {
                t9s.press(KeyCode::Char(other)).await;
                let is_open = matches!(t9s.app.overlay, Overlay::Confirm(_));
                assert_eq!(is_open, open, "{context}, then {other}");
            }
            t9s.press(KeyCode::Char(key)).await;
            t9s.press(KeyCode::Esc).await;
            assert_eq!(t9s.app.overlay, Overlay::None, "{context}");
            assert_eq!(writes(&fake), [""; 0], "{context}: sent after declining");

            t9s.press(KeyCode::Char(key)).await;
            t9s.press(KeyCode::Enter).await;
            assert_eq!(writes(&fake), [request], "{context}");
            assert_eq!(t9s.app.overlay, Overlay::None, "{context}");
        }
    }
}

#[tokio::test]
async fn pausing_needs_no_confirmation() {
    let (mut t9s, fake) = start(1).await;
    t9s.command("schedules").await;
    t9s.press(KeyCode::Char('p')).await;
    assert_eq!(writes(&fake), ["patch_schedule nightly pause=true"]);
}

#[tokio::test]
async fn signals_carry_their_payload_untouched() {
    let (mut t9s, fake) = start(2).await;
    t9s.command(r#"signal approve {"note": "a b", "ok": true}"#)
        .await;
    t9s.command("signal nudge").await;
    assert_eq!(
        writes(&fake),
        [
            r#"signal_workflow wf-0 run-of-wf-0 approve {"note": "a b", "ok": true}"#,
            "signal_workflow wf-0 run-of-wf-0 nudge -",
        ]
    );
}

#[tokio::test]
async fn an_open_confirmation_keeps_its_target_when_the_list_changes() {
    let (mut t9s, fake) = start(3).await;
    t9s.press(KeyCode::Char('t')).await;
    let reordered = vec![workflow("newcomer"), workflow("wf-0")];
    t9s.update(Action::WorkflowsLoaded(reordered, vec![])).await;
    t9s.press(KeyCode::Char('y')).await;
    assert_eq!(writes(&fake), ["terminate_workflow wf-0 run-of-wf-0"]);
}

#[tokio::test]
async fn a_failed_action_is_reported() {
    let (mut t9s, fake) = start(1).await;
    fake.fail_next("terminate_workflow");
    t9s.press(KeyCode::Char('t')).await;
    t9s.press(KeyCode::Char('y')).await;
    assert!(t9s.screen().contains("failed to terminate workflow"));
}

// ----------------------------------------------------------- opening a resource

#[tokio::test]
async fn opening_a_workflow_loads_that_run() {
    let (mut t9s, fake) = start(3).await;
    t9s.press(KeyCode::Char('j')).await;
    t9s.press(KeyCode::Enter).await;
    assert_eq!(
        fake.take_calls(),
        [
            "describe_workflow wf-1 run-of-wf-1",
            "get_history wf-1 run-of-wf-1"
        ]
    );
    assert!(t9s.screen().contains("input-of-wf-1"));
}

/// Opening a second resource before the first has answered must never show, or
/// act on, the first.
#[tokio::test]
async fn late_answers_for_another_resource_are_ignored() {
    for (view, first, second) in [
        ("workflows", "wf-0", "wf-1"),
        ("schedules", "nightly", "hourly"),
        ("activities", "resize", "crop"),
    ] {
        let (mut t9s, fake) = start(2).await;
        t9s.command(view).await;
        t9s.press_only(KeyCode::Enter);
        t9s.press_only(KeyCode::Esc);
        t9s.press_only(KeyCode::Char('j'));
        t9s.press_only(KeyCode::Enter);

        t9s.receive_one().await;
        assert!(
            !t9s.screen().contains(first),
            "{view}: showing {first} after opening {second}"
        );

        t9s.settle().await;
        assert!(t9s.screen().contains(second), "{view}");
        assert!(!t9s.screen().contains(first), "{view}");
        fake.take_calls();
        let key = if view == "schedules" { 'd' } else { 't' };
        t9s.press(KeyCode::Char(key)).await;
        t9s.press(KeyCode::Char('y')).await;
        assert!(writes(&fake)[0].contains(second), "{view}");
    }
}

#[tokio::test]
async fn a_late_answer_after_leaving_does_not_leak_into_the_next_workflow() {
    let (mut t9s, fake) = start(2).await;
    t9s.press_only(KeyCode::Enter);
    t9s.press_only(KeyCode::Esc);
    t9s.settle().await;
    fake.fail_next("get_history");
    t9s.press(KeyCode::Char('j')).await;
    t9s.press(KeyCode::Enter).await;
    assert!(!t9s.screen().contains("input-of-wf-0"));
}

#[tokio::test]
async fn late_history_is_not_shown_for_another_workflow() {
    let (mut t9s, _fake) = start(2).await;
    t9s.press_only(KeyCode::Enter);
    t9s.press_only(KeyCode::Esc);
    t9s.press_only(KeyCode::Char('j'));
    t9s.press_only(KeyCode::Enter);
    t9s.receive_one().await; // Details of the first
    t9s.receive_one().await; // History of the first
    assert!(matches!(t9s.app.workflow_history, LoadState::Loading));
    t9s.settle().await;
    assert!(t9s.screen().contains("input-of-wf-1"));
}

#[tokio::test]
async fn deep_links_work_without_a_run() {
    for suffix in ["", "?run_id="] {
        let (mut t9s, _fake) = start(2).await;
        t9s.command(&format!(
            "open temporal://tui/namespaces/default/workflows/wf-1{suffix}"
        ))
        .await;
        let screen = t9s.screen();
        for expected in ["run-of-wf-1", "input-of-wf-1"] {
            assert!(screen.contains(expected), "{suffix}: {screen}");
        }
    }
}

#[tokio::test]
async fn a_deep_link_replaces_the_open_workflow() {
    let (mut t9s, fake) = start(2).await;
    t9s.press(KeyCode::Enter).await;
    fake.fail_next("describe_workflow");
    fake.fail_next("get_history");
    t9s.command("open temporal://tui/namespaces/default/workflows/wf-1")
        .await;
    let screen = t9s.screen();
    assert!(!screen.contains("input-of-wf-0"), "{screen}");
    fake.take_calls();
    t9s.press(KeyCode::Char('t')).await;
    t9s.press(KeyCode::Char('y')).await;
    assert_eq!(writes(&fake), [""; 0], "terminated the previous workflow");
}

// ------------------------------------------------------- lists, pages and errors

fn loaded(t9s: &Harness) -> usize {
    t9s.app.workflows.data().map_or(0, Vec::len)
}

#[tokio::test]
async fn reaching_the_end_loads_each_page_once() {
    let (mut t9s, fake) = start(PAGE * 2 + 10).await;
    assert_eq!(loaded(&t9s), PAGE);
    t9s.press_only(KeyCode::Char('G'));
    t9s.press_only(KeyCode::Char('k'));
    t9s.press_only(KeyCode::Char('j'));
    t9s.settle().await;
    assert_eq!(fake.take_calls(), ["list_workflows from=50"]);
    assert_eq!(loaded(&t9s), PAGE * 2);

    t9s.press(KeyCode::Char('G')).await;
    t9s.press(KeyCode::Char('G')).await;
    assert_eq!(fake.take_calls(), ["list_workflows from=100"]);
    assert_eq!(loaded(&t9s), PAGE * 2 + 10);
}

#[tokio::test]
async fn a_failed_page_can_be_retried() {
    let (mut t9s, fake) = start(PAGE * 2).await;
    fake.fail_next("list_workflows");
    t9s.press(KeyCode::Char('G')).await;
    assert_eq!(loaded(&t9s), PAGE);
    t9s.press(KeyCode::Char('j')).await;
    assert_eq!(loaded(&t9s), PAGE * 2);
}

/// The list on screen can change, or the page be asked for twice, before it arrives.
#[tokio::test]
async fn a_page_is_added_only_to_the_list_it_continues() {
    let (mut t9s, fake) = start(PAGE * 3).await;
    // An unrelated failure while a page is on its way
    t9s.press_only(KeyCode::Char('G'));
    t9s.update_only(Action::Error("unrelated".to_string()));
    t9s.press_only(KeyCode::Char('j'));
    t9s.settle().await;
    assert_eq!(fake.take_calls().len(), 2, "both requests were sent");
    let ids: Vec<_> = t9s.app.workflows.data().unwrap().iter().collect();
    let unique: std::collections::HashSet<_> = ids.iter().map(|wf| &wf.workflow_id).collect();
    assert_eq!((ids.len(), unique.len()), (PAGE * 2, PAGE * 2));

    // Another list, loaded while a page of the previous one is on its way
    t9s.press_only(KeyCode::Char('G'));
    let other = Action::WorkflowsLoaded(vec![workflow("other")], vec![]);
    t9s.update_only(other);
    t9s.settle().await;
    assert_eq!(loaded(&t9s), 1);
}

#[tokio::test]
async fn refreshing_keeps_the_pages_already_loaded() {
    let (mut t9s, _fake) = start(PAGE * 3).await;
    t9s.press(KeyCode::Char('G')).await;
    t9s.press(KeyCode::Char('G')).await;
    let selected = t9s.app.workflow_table_state.selected();
    assert!(selected.unwrap() >= PAGE);
    t9s.update(Action::Refresh).await;
    assert!(loaded(&t9s) >= PAGE * 2);
    assert_eq!(t9s.app.workflow_table_state.selected(), selected);
}

#[tokio::test]
async fn filters_apply_to_the_list_and_the_count() {
    let (mut t9s, fake) = start(3).await;
    t9s.filter("WorkflowType = 'X'").await;
    assert_eq!(
        fake.take_calls(),
        [
            "list_workflows from=0 WorkflowType = 'X'",
            "count_workflows WorkflowType = 'X'"
        ]
    );
}

#[tokio::test]
async fn errors_slow_polling_until_the_server_recovers() {
    let (mut t9s, fake) = start(1).await;
    let normal = t9s.app.polling_interval;
    fake.fail_next("list_workflows");
    t9s.update(Action::Refresh).await;
    assert!(t9s.app.polling_interval > normal);
    assert!(matches!(
        t9s.app.connection_status,
        ConnectionStatus::Error(_)
    ));
    assert_eq!(loaded(&t9s), 1, "an error must not empty the list");

    t9s.update(Action::Refresh).await;
    assert_eq!(t9s.app.polling_interval, normal);
    assert_eq!(t9s.app.connection_status, ConnectionStatus::Connected);
}

#[tokio::test]
async fn switching_namespace_sends_later_requests_there() {
    let (mut t9s, fake) = start(2).await;
    t9s.command("ns").await;
    fake.take_calls();
    t9s.press(KeyCode::Char('j')).await;
    t9s.press(KeyCode::Enter).await;
    assert_eq!(t9s.app.view, View::Collection(KindId::WorkflowExecution));
    t9s.press(KeyCode::Char('t')).await;
    t9s.press(KeyCode::Char('y')).await;
    let calls = fake.take_calls();
    assert!(
        calls.iter().all(|call| call.contains("[staging]")),
        "{calls:?}"
    );
    assert!(calls.contains(&"terminate_workflow [staging] wf-0 run-of-wf-0".to_string()));
}
