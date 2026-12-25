//! What happens between a key press and a request to the server. Kept out of
//! `main` so tests can drive the app exactly as the event loop does.

use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent};

use crate::action::Action;
use crate::app::{App, ConfirmAction, Effect, Overlay};
use crate::event::key_to_action;
use crate::kinds::{operation_effect_spec, KindId};
use crate::theme;
use crate::worker::{CliHandle, CliRequest};

/// Apply a key press and return what it asks for.
pub fn handle_key(app: &mut App, key: KeyEvent) -> Vec<Effect> {
    match &app.overlay {
        Overlay::Confirm(ConfirmAction::Operation(confirm))
            if matches!(key.code, KeyCode::Char('y') | KeyCode::Enter) =>
        {
            let confirm = confirm.clone();
            app.overlay = Overlay::None;
            return operation_effect_spec(confirm.op, confirm.kind)
                .map(|spec| (spec.to_effects)(&confirm.target, app))
                .unwrap_or_default();
        }
        // Navigation needs the namespace list, which `key_to_action` doesn't see
        Overlay::NamespaceSelector => {
            let state = &mut app.namespace_selector_state;
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => state.select_next(),
                KeyCode::Char('k') | KeyCode::Up => state.select_previous(),
                KeyCode::Char('g') => state.select_first(),
                KeyCode::Char('G') => state.select_last(),
                KeyCode::Enter => {
                    let name = state
                        .selected()
                        .and_then(|index| app.namespaces.get(index))
                        .map(|namespace| namespace.name.clone());
                    if let Some(name) = name {
                        return app.update(Action::SwitchNamespace(name));
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }

    key_to_action(
        key,
        &app.view,
        &app.input_mode,
        &app.overlay,
        &app.input_buffer,
    )
    .map(|action| app.update(action))
    .unwrap_or_default()
}

/// Turn effects into requests for the worker.
pub fn dispatch(effects: Vec<Effect>, cli_handle: &CliHandle, app: &mut App) {
    for effect in effects {
        match effect {
            Effect::LoadWorkflows => {
                cli_handle.send(CliRequest::LoadWorkflows {
                    namespace: app.namespace.clone(),
                    query: app.search_query_for_kind(KindId::WorkflowExecution),
                    page_size: app.workflow_refresh_size(),
                    next_page_token: vec![],
                });
            }
            Effect::LoadMoreWorkflows => {
                cli_handle.send(CliRequest::LoadMoreWorkflows {
                    namespace: app.namespace.clone(),
                    query: app.search_query_for_kind(KindId::WorkflowExecution),
                    page_size: app.page_size,
                    next_page_token: app.next_page_token.clone(),
                });
            }
            Effect::LoadWorkflowDetail(wf_id, run_id) => {
                cli_handle.send(CliRequest::LoadWorkflowDetail {
                    namespace: app.namespace.clone(),
                    workflow_id: wf_id,
                    run_id,
                });
            }
            Effect::LoadHistory(wf_id, run_id) => {
                cli_handle.send(CliRequest::LoadHistory {
                    namespace: app.namespace.clone(),
                    workflow_id: wf_id,
                    run_id,
                });
            }
            Effect::LoadNamespaces => {
                cli_handle.send(CliRequest::LoadNamespaces);
            }
            Effect::LoadSchedules => {
                cli_handle.send(CliRequest::LoadSchedules {
                    namespace: app.namespace.clone(),
                    query: app.search_query_for_kind(KindId::Schedule),
                });
            }
            Effect::LoadScheduleDetail(schedule_id) => {
                cli_handle.send(CliRequest::LoadScheduleDetail {
                    namespace: app.namespace.clone(),
                    schedule_id,
                });
            }
            Effect::LoadWorkflowCount => {
                cli_handle.send(CliRequest::LoadWorkflowCount {
                    namespace: app.namespace.clone(),
                    query: app.search_query_for_kind(KindId::WorkflowExecution),
                });
            }
            Effect::CancelWorkflow(wf_id, run_id) => {
                cli_handle.send(CliRequest::CancelWorkflow {
                    namespace: app.namespace.clone(),
                    workflow_id: wf_id,
                    run_id,
                });
            }
            Effect::TerminateWorkflow(wf_id, run_id) => {
                cli_handle.send(CliRequest::TerminateWorkflow {
                    namespace: app.namespace.clone(),
                    workflow_id: wf_id,
                    run_id,
                });
            }
            Effect::PauseSchedule(schedule_id, pause) => {
                cli_handle.send(CliRequest::PauseSchedule {
                    namespace: app.namespace.clone(),
                    schedule_id,
                    pause,
                });
            }
            Effect::TriggerSchedule(schedule_id) => {
                cli_handle.send(CliRequest::TriggerSchedule {
                    namespace: app.namespace.clone(),
                    schedule_id,
                });
            }
            Effect::DeleteSchedule(schedule_id) => {
                cli_handle.send(CliRequest::DeleteSchedule {
                    namespace: app.namespace.clone(),
                    schedule_id,
                });
            }
            Effect::LoadTaskQueueDetail(task_queue) => {
                cli_handle.send(CliRequest::DescribeTaskQueue {
                    namespace: app.namespace.clone(),
                    task_queue,
                });
            }
            Effect::LoadActivityExecutions {
                namespace,
                query,
                page_size,
                next_page_token,
            } => {
                cli_handle.send(CliRequest::LoadActivityExecutions {
                    namespace,
                    query,
                    page_size,
                    next_page_token,
                });
            }
            Effect::LoadMoreActivityExecutions {
                namespace,
                query,
                page_size,
                next_page_token,
            } => {
                cli_handle.send(CliRequest::LoadMoreActivityExecutions {
                    namespace,
                    query,
                    page_size,
                    next_page_token,
                });
            }
            Effect::LoadActivityExecutionDetail {
                namespace,
                activity_id,
                run_id,
            } => {
                cli_handle.send(CliRequest::DescribeActivityExecution {
                    namespace,
                    activity_id,
                    run_id,
                });
            }
            Effect::CountActivityExecutions { namespace, query } => {
                cli_handle.send(CliRequest::CountActivityExecutions { namespace, query });
            }
            Effect::RequestCancelActivityExecution(activity_id, run_id) => {
                cli_handle.send(CliRequest::RequestCancelActivityExecution {
                    namespace: app.namespace.clone(),
                    activity_id,
                    run_id,
                });
            }
            Effect::TerminateActivityExecution(activity_id, run_id) => {
                cli_handle.send(CliRequest::TerminateActivityExecution {
                    namespace: app.namespace.clone(),
                    activity_id,
                    run_id,
                    reason: "terminated via t9s".to_string(),
                });
            }
            Effect::DeleteActivityExecution(activity_id, run_id) => {
                cli_handle.send(CliRequest::DeleteActivityExecution {
                    namespace: app.namespace.clone(),
                    activity_id,
                    run_id,
                });
            }
            Effect::CheckActivitySupport { namespace } => {
                cli_handle.send(CliRequest::CheckActivitySupport { namespace });
            }
            Effect::SignalWorkflow(wf_id, run_id, signal_name, input) => {
                cli_handle.send(CliRequest::SignalWorkflow {
                    namespace: app.namespace.clone(),
                    workflow_id: wf_id,
                    run_id,
                    signal_name,
                    input,
                });
            }
            Effect::SaveTheme(setting) => {
                if let Err(err) = theme::save(&setting) {
                    app.last_error = Some((
                        format!("theme applied, but not saved for next time: {err}"),
                        Instant::now(),
                    ));
                }
            }
            Effect::Quit => {}
        }
    }
}
