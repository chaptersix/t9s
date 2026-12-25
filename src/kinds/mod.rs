use ratatui::layout::Constraint;
use ratatui::text::{Line, Span};

use crate::domain::{ActivityExecutionStatus, ScheduleState, WorkflowStatus};
use crate::theme;
use crate::widgets::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KindId {
    WorkflowExecution,
    Schedule,
    ActivityExecution,
}

impl KindId {
    pub fn label(&self) -> &'static str {
        match self {
            Self::WorkflowExecution => "Workflows",
            Self::Schedule => "Schedules",
            Self::ActivityExecution => "Activities",
        }
    }
}

#[derive(Debug, Clone)]
pub struct KindSpec {
    pub id: KindId,
    pub label: &'static str,
    pub collection: &'static CollectionSpec,
    pub detail: Option<&'static DetailSpec>,
    pub operations: &'static [OperationSpec],
}

#[derive(Debug, Clone, Copy)]
pub struct CollectionSpec {
    pub columns: &'static [Column],
    /// One cell per entry in `columns`, or `None` until the data has loaded.
    pub rows: fn(&crate::app::App) -> Option<Vec<Vec<Line<'static>>>>,
    pub table_state: fn(&mut crate::app::App) -> &mut ratatui::widgets::TableState,
}

#[derive(Debug, Clone, Copy)]
pub struct Column {
    pub label: &'static str,
    pub width: Constraint,
    /// Hide the column when the list is narrower than this.
    pub min_width: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct DetailSpec {
    pub render: fn(&crate::app::App, &mut ratatui::Frame, ratatui::layout::Rect),
}

pub struct OperationEffectSpec {
    pub op: OperationId,
    pub kind: KindId,
    pub to_effects: fn(&crate::app::OperationTarget, &crate::app::App) -> Vec<crate::app::Effect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationId {
    CancelWorkflow,
    TerminateWorkflow,
    PauseSchedule,
    TriggerSchedule,
    DeleteSchedule,
    CancelActivityExecution,
    TerminateActivityExecution,
    DeleteActivityExecution,
}

#[derive(Debug, Clone, Copy)]
pub struct OperationSpec {
    pub id: OperationId,
    pub label: &'static str,
    pub key: char,
    pub requires_confirm: bool,
}

static KIND_SPECS: &[KindSpec] = &[
    KindSpec {
        id: KindId::WorkflowExecution,
        label: "Workflows",
        collection: &WORKFLOW_COLLECTION,
        detail: Some(&WORKFLOW_DETAIL),
        operations: WORKFLOW_OPS,
    },
    KindSpec {
        id: KindId::Schedule,
        label: "Schedules",
        collection: &SCHEDULE_COLLECTION,
        detail: Some(&SCHEDULE_DETAIL),
        operations: SCHEDULE_OPS,
    },
    KindSpec {
        id: KindId::ActivityExecution,
        label: "Activities",
        collection: &ACTIVITY_COLLECTION,
        detail: Some(&ACTIVITY_DETAIL),
        operations: ACTIVITY_OPS,
    },
];

pub fn registry() -> &'static [KindSpec] {
    KIND_SPECS
}

pub fn kind_spec(kind: KindId) -> &'static KindSpec {
    KIND_SPECS
        .iter()
        .find(|spec| spec.id == kind)
        .expect("KindSpec missing")
}

pub fn collection_spec(kind: KindId) -> &'static CollectionSpec {
    kind_spec(kind).collection
}

pub fn detail_spec(kind: KindId) -> Option<&'static DetailSpec> {
    kind_spec(kind).detail
}

pub fn operation_effect_spec(
    op: OperationId,
    kind: KindId,
) -> Option<&'static OperationEffectSpec> {
    OPERATION_EFFECTS
        .iter()
        .find(|spec| spec.op == op && spec.kind == kind)
}

pub fn operation_for_key(kind: KindId, key: char) -> Option<OperationId> {
    kind_spec(kind)
        .operations
        .iter()
        .find(|op| op.key == key)
        .map(|op| op.id)
}

pub fn operation_spec(kind: KindId, op_id: OperationId) -> Option<&'static OperationSpec> {
    kind_spec(kind).operations.iter().find(|op| op.id == op_id)
}

pub fn detail_tabs_for_kind(kind: KindId) -> Option<&'static [&'static str]> {
    match kind {
        KindId::WorkflowExecution => Some(WORKFLOW_DETAIL_TABS),
        KindId::Schedule => None,
        KindId::ActivityExecution => Some(ACTIVITY_DETAIL_TABS),
    }
}

pub fn detail_tab_count(kind: KindId) -> usize {
    detail_tabs_for_kind(kind)
        .map(|tabs| tabs.len())
        .unwrap_or(0)
}

static WORKFLOW_OPS: &[OperationSpec] = &[
    OperationSpec {
        id: OperationId::CancelWorkflow,
        label: "Cancel workflow",
        key: 'c',
        requires_confirm: true,
    },
    OperationSpec {
        id: OperationId::TerminateWorkflow,
        label: "Terminate workflow",
        key: 't',
        requires_confirm: true,
    },
];

static SCHEDULE_OPS: &[OperationSpec] = &[
    OperationSpec {
        id: OperationId::PauseSchedule,
        label: "Pause/unpause schedule",
        key: 'p',
        requires_confirm: false,
    },
    OperationSpec {
        id: OperationId::TriggerSchedule,
        label: "Trigger schedule",
        key: 'T',
        requires_confirm: true,
    },
    OperationSpec {
        id: OperationId::DeleteSchedule,
        label: "Delete schedule",
        key: 'd',
        requires_confirm: true,
    },
];

static ACTIVITY_OPS: &[OperationSpec] = &[
    OperationSpec {
        id: OperationId::CancelActivityExecution,
        label: "Cancel activity",
        key: 'c',
        requires_confirm: true,
    },
    OperationSpec {
        id: OperationId::TerminateActivityExecution,
        label: "Terminate activity",
        key: 't',
        requires_confirm: true,
    },
    OperationSpec {
        id: OperationId::DeleteActivityExecution,
        label: "Delete activity",
        key: 'd',
        requires_confirm: true,
    },
];

static WORKFLOW_DETAIL_TABS: &[&str] = &[
    "Summary",
    "Input/Output",
    "History",
    "Pending",
    "Task queue",
];

static ACTIVITY_DETAIL_TABS: &[&str] = &["Summary", "Input/Output", "Task queue"];

static OPERATION_EFFECTS: &[OperationEffectSpec] = &[
    OperationEffectSpec {
        op: OperationId::CancelWorkflow,
        kind: KindId::WorkflowExecution,
        to_effects: workflow_cancel_effects,
    },
    OperationEffectSpec {
        op: OperationId::TerminateWorkflow,
        kind: KindId::WorkflowExecution,
        to_effects: workflow_terminate_effects,
    },
    OperationEffectSpec {
        op: OperationId::TriggerSchedule,
        kind: KindId::Schedule,
        to_effects: schedule_trigger_effects,
    },
    OperationEffectSpec {
        op: OperationId::DeleteSchedule,
        kind: KindId::Schedule,
        to_effects: schedule_delete_effects,
    },
    OperationEffectSpec {
        op: OperationId::PauseSchedule,
        kind: KindId::Schedule,
        to_effects: schedule_pause_effects,
    },
    OperationEffectSpec {
        op: OperationId::CancelActivityExecution,
        kind: KindId::ActivityExecution,
        to_effects: activity_cancel_effects,
    },
    OperationEffectSpec {
        op: OperationId::TerminateActivityExecution,
        kind: KindId::ActivityExecution,
        to_effects: activity_terminate_effects,
    },
    OperationEffectSpec {
        op: OperationId::DeleteActivityExecution,
        kind: KindId::ActivityExecution,
        to_effects: activity_delete_effects,
    },
];

static WORKFLOW_DETAIL: DetailSpec = DetailSpec {
    render: crate::widgets::workflow_detail::render,
};

static SCHEDULE_DETAIL: DetailSpec = DetailSpec {
    render: crate::widgets::schedule_detail::render,
};

static ACTIVITY_DETAIL: DetailSpec = DetailSpec {
    render: crate::widgets::activity_execution_detail::render,
};

const fn column(label: &'static str, width: Constraint, min_width: u16) -> Column {
    Column {
        label,
        width,
        min_width,
    }
}

static WORKFLOW_COLLECTION: CollectionSpec = CollectionSpec {
    columns: &[
        column("Status", Constraint::Length(12), 0),
        column("Workflow ID", Constraint::Fill(4), 0),
        column("Type", Constraint::Fill(3), 56),
        column("Task queue", Constraint::Fill(2), 92),
        column("Started", Constraint::Length(9), 32),
        column("Duration", Constraint::Length(9), 76),
    ],
    rows: workflow_rows,
    table_state: workflow_table_state,
};

static SCHEDULE_COLLECTION: CollectionSpec = CollectionSpec {
    columns: &[
        column("Status", Constraint::Length(9), 0),
        column("Schedule ID", Constraint::Fill(4), 0),
        column("Workflow type", Constraint::Fill(3), 56),
        column("Next run", Constraint::Length(9), 32),
        column("Recent runs", Constraint::Length(11), 76),
    ],
    rows: schedule_rows,
    table_state: schedule_table_state,
};

static ACTIVITY_COLLECTION: CollectionSpec = CollectionSpec {
    columns: &[
        column("Status", Constraint::Length(12), 0),
        column("Activity ID", Constraint::Fill(4), 0),
        column("Type", Constraint::Fill(3), 56),
        column("Task queue", Constraint::Fill(2), 92),
        column("Scheduled", Constraint::Length(9), 32),
        column("Closed", Constraint::Length(9), 76),
    ],
    rows: activity_rows,
    table_state: activity_table_state,
};

fn workflow_rows(app: &crate::app::App) -> Option<Vec<Vec<Line<'static>>>> {
    let rows = app.workflows.data()?.iter().map(|wf| {
        vec![
            Line::from(workflow_status(&wf.status)),
            Line::from(ui::text(&wf.workflow_id)),
            Line::from(ui::dim(&wf.workflow_type)),
            Line::from(ui::muted(&wf.task_queue)),
            Line::from(ui::muted(ui::relative(wf.start_time))),
            Line::from(ui::muted(ui::duration(
                wf.close_time.unwrap_or_else(crate::clock::now) - wf.start_time,
            ))),
        ]
    });
    Some(rows.collect())
}

fn schedule_rows(app: &crate::app::App) -> Option<Vec<Vec<Line<'static>>>> {
    let rows = app.schedules.data()?.iter().map(|sch| {
        vec![
            Line::from(schedule_status(&sch.state)),
            Line::from(ui::text(&sch.schedule_id)),
            Line::from(ui::dim(&sch.workflow_type)),
            time_cell(sch.next_run),
            Line::from(ui::muted(sch.recent_action_count.to_string())),
        ]
    });
    Some(rows.collect())
}

fn activity_rows(app: &crate::app::App) -> Option<Vec<Vec<Line<'static>>>> {
    let rows = app.activity_executions.data()?.iter().map(|act| {
        vec![
            Line::from(activity_status(&act.status)),
            Line::from(ui::text(&act.activity_id)),
            Line::from(ui::dim(&act.activity_type)),
            Line::from(ui::muted(&act.task_queue)),
            time_cell(act.schedule_time),
            time_cell(act.close_time),
        ]
    });
    Some(rows.collect())
}

fn time_cell(time: Option<chrono::DateTime<chrono::Utc>>) -> Line<'static> {
    Line::from(ui::muted(
        time.map(ui::relative).unwrap_or_else(|| "–".to_string()),
    ))
}

fn workflow_table_state(app: &mut crate::app::App) -> &mut ratatui::widgets::TableState {
    &mut app.workflow_table_state
}

fn schedule_table_state(app: &mut crate::app::App) -> &mut ratatui::widgets::TableState {
    &mut app.schedule_table_state
}

fn activity_table_state(app: &mut crate::app::App) -> &mut ratatui::widgets::TableState {
    &mut app.activity_execution_table_state
}

pub fn workflow_status(status: &WorkflowStatus) -> Vec<Span<'static>> {
    let (label, color) = match status {
        WorkflowStatus::Running => ("Running", theme::current().blue),
        WorkflowStatus::Completed => ("Completed", theme::current().green),
        WorkflowStatus::Failed => ("Failed", theme::current().red),
        WorkflowStatus::Canceled => ("Canceled", theme::current().yellow),
        WorkflowStatus::Terminated => ("Terminated", theme::current().yellow),
        WorkflowStatus::TimedOut => ("Timed out", theme::current().orange),
        WorkflowStatus::ContinuedAsNew => ("Continued", theme::current().violet),
    };
    ui::status(status.symbol(), label, color)
}

pub fn activity_status(status: &ActivityExecutionStatus) -> Vec<Span<'static>> {
    let (label, color) = match status {
        ActivityExecutionStatus::Running => ("Running", theme::current().blue),
        ActivityExecutionStatus::Completed => ("Completed", theme::current().green),
        ActivityExecutionStatus::Failed => ("Failed", theme::current().red),
        ActivityExecutionStatus::Canceled => ("Canceled", theme::current().yellow),
        ActivityExecutionStatus::Terminated => ("Terminated", theme::current().yellow),
        ActivityExecutionStatus::TimedOut => ("Timed out", theme::current().orange),
    };
    ui::status(status.symbol(), label, color)
}

pub fn schedule_status(state: &ScheduleState) -> Vec<Span<'static>> {
    match state {
        ScheduleState::Active => ui::status("●", "Active", theme::current().green),
        ScheduleState::Paused => ui::status("○", "Paused", theme::current().yellow),
    }
}

fn workflow_cancel_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::Workflow {
            workflow_id,
            run_id,
        } => vec![crate::app::Effect::CancelWorkflow(
            workflow_id.clone(),
            run_id.clone(),
        )],
        _ => vec![],
    }
}

fn workflow_terminate_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::Workflow {
            workflow_id,
            run_id,
        } => vec![crate::app::Effect::TerminateWorkflow(
            workflow_id.clone(),
            run_id.clone(),
        )],
        _ => vec![],
    }
}

fn schedule_trigger_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::Schedule { schedule_id } => {
            vec![crate::app::Effect::TriggerSchedule(schedule_id.clone())]
        }
        _ => vec![],
    }
}

fn schedule_delete_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::Schedule { schedule_id } => {
            vec![crate::app::Effect::DeleteSchedule(schedule_id.clone())]
        }
        _ => vec![],
    }
}

fn schedule_pause_effects(
    target: &crate::app::OperationTarget,
    app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    let crate::app::OperationTarget::Schedule { schedule_id } = target else {
        return vec![];
    };
    let Some(schedule) = app.selected_schedule_summary() else {
        return vec![];
    };
    if schedule.schedule_id != *schedule_id {
        return vec![];
    }
    let pause = schedule.state != crate::domain::ScheduleState::Paused;
    vec![crate::app::Effect::PauseSchedule(
        schedule_id.clone(),
        pause,
    )]
}

fn activity_cancel_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::ActivityExecution {
            activity_id,
            run_id,
        } => vec![crate::app::Effect::RequestCancelActivityExecution(
            activity_id.clone(),
            run_id.clone(),
        )],
        _ => vec![],
    }
}

fn activity_terminate_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::ActivityExecution {
            activity_id,
            run_id,
        } => vec![crate::app::Effect::TerminateActivityExecution(
            activity_id.clone(),
            run_id.clone(),
        )],
        _ => vec![],
    }
}

fn activity_delete_effects(
    target: &crate::app::OperationTarget,
    _app: &crate::app::App,
) -> Vec<crate::app::Effect> {
    match target {
        crate::app::OperationTarget::ActivityExecution {
            activity_id,
            run_id,
        } => vec![crate::app::Effect::DeleteActivityExecution(
            activity_id.clone(),
            run_id.clone(),
        )],
        _ => vec![],
    }
}
