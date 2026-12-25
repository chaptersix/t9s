use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use color_eyre::eyre::Result;
use crossterm::execute;
use crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use tokio::sync::mpsc;

use t9s::action::Action;
use t9s::app::{App, ConfirmAction, Effect, Overlay};
use t9s::client::GrpcTemporalClient;
use t9s::config::Cli;
use t9s::event::{key_to_action, AppEvent, RawEventHandler};
use t9s::kinds::operation_effect_spec;
use t9s::kinds::KindId;
use t9s::theme::{self, Theme};
use t9s::widgets;
use t9s::worker::{CliRequest, CliWorker};

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;
    dotenvy::dotenv().ok();

    let cli = Cli::parse();

    // Set up logging
    if let Some(ref log_file) = cli.log_file {
        let file = std::fs::File::create(log_file)?;
        tracing_subscriber::fmt()
            .with_writer(file)
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .init();
    }

    run_tui(cli).await
}

async fn run_tui(cli: Cli) -> Result<()> {
    // Report a bad --theme before connecting or touching the screen
    if let Some(Err(err)) = cli.theme.as_deref().map(|name| theme::resolve(name, None)) {
        eprintln!("{err}");
        std::process::exit(1);
    }

    // Connect to Temporal
    let client = GrpcTemporalClient::connect(
        &cli.address,
        cli.namespace.clone(),
        cli.api_key.clone(),
        cli.tls_cert.clone(),
        cli.tls_key.clone(),
    )
    .await;

    let client: Arc<dyn t9s::client::TemporalClient> = match client {
        Ok(c) => Arc::new(c),
        Err(e) => {
            eprintln!("Failed to connect to Temporal at {}: {}", cli.address, e);
            eprintln!();
            eprintln!("Make sure Temporal is running and accessible.");
            eprintln!("  TEMPORAL_ADDRESS={}", cli.address);
            eprintln!("  TEMPORAL_NAMESPACE={}", cli.namespace);
            if cli.api_key.is_some() {
                eprintln!("  TEMPORAL_API_KEY=<set>");
            }
            std::process::exit(1);
        }
    };

    // Initialize app state
    let mut app = App::new(cli.namespace.clone());
    app.polling_interval = Duration::from_secs(cli.poll_interval);
    app.base_polling_interval = Duration::from_secs(cli.poll_interval);
    app.connection_status = t9s::app::ConnectionStatus::Connected;

    // Set up channels
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<Action>();

    // Create worker
    let (worker, cli_handle) = CliWorker::new(client, action_tx.clone());
    tokio::spawn(worker.run());

    // Initial data load
    cli_handle.send(CliRequest::LoadNamespaces);
    cli_handle.send(CliRequest::LoadWorkflows {
        namespace: cli.namespace.clone(),
        query: None,
        page_size: app.page_size,
        next_page_token: vec![],
    });
    cli_handle.send(CliRequest::LoadWorkflowCount {
        namespace: cli.namespace.clone(),
        query: None,
    });
    cli_handle.send(CliRequest::CheckActivitySupport {
        namespace: cli.namespace.clone(),
    });

    // Set up terminal
    let mut terminal = t9s::tui::init()?;

    // The terminal answers on stdin, so ask before the event handler starts reading it.
    // Needed even with a named theme, for the picker's "Match terminal".
    app.terminal_theme = theme::terminal::query().map(|palette| Theme::from_palette(&palette));
    app.theme_setting = cli
        .theme
        .or_else(theme::load_saved)
        .unwrap_or_else(|| "auto".to_string());
    let active = theme::resolve(&app.theme_setting, app.terminal_theme).or_else(|_| {
        // A saved theme can disappear, which shouldn't stop t9s from starting
        app.theme_setting = "auto".to_string();
        theme::resolve("auto", app.terminal_theme)
    });
    theme::set(active.unwrap_or(theme::TEMPORAL));

    // Set up event handler
    let mut events = RawEventHandler::new(Duration::from_secs(1));

    // Main loop
    loop {
        // Render
        // Synchronized, so a pane being resized never shows a half-drawn frame
        execute!(std::io::stdout(), BeginSynchronizedUpdate)?;
        let drawn = terminal
            .draw(|frame| widgets::render(&mut app, frame))
            .map(|_| ());
        execute!(std::io::stdout(), EndSynchronizedUpdate)?;
        drawn?;

        // Handle events
        tokio::select! {
            Some(event) = events.next() => {
                match event {
                    AppEvent::Key(key) => {
                        // Special handling for confirm modal
                        if let Overlay::Confirm(ref confirm_action) = app.overlay {
                            match key.code {
                                crossterm::event::KeyCode::Char('y') | crossterm::event::KeyCode::Enter => {
                                    let effects = match confirm_action.clone() {
                                        ConfirmAction::Operation(confirm) => operation_effect_spec(
                                            confirm.op,
                                            confirm.kind,
                                        )
                                        .map(|spec| (spec.to_effects)(&confirm.target, &app))
                                        .unwrap_or_default(),
                                    };
                                    app.overlay = Overlay::None;
                                    handle_effects(effects, &cli_handle, &mut app);
                                    continue;
                                }
                                crossterm::event::KeyCode::Char('n') | crossterm::event::KeyCode::Esc => {
                                    app.overlay = Overlay::None;
                                    continue;
                                }
                                _ => continue,
                            }
                        }

                        // Handle namespace selector keys (needs app state)
                        if matches!(app.overlay, Overlay::NamespaceSelector) {
                            match key.code {
                                crossterm::event::KeyCode::Char('j') | crossterm::event::KeyCode::Down => {
                                    app.namespace_selector_state.select_next();
                                    continue;
                                }
                                crossterm::event::KeyCode::Char('k') | crossterm::event::KeyCode::Up => {
                                    app.namespace_selector_state.select_previous();
                                    continue;
                                }
                                crossterm::event::KeyCode::Enter => {
                                    if let Some(idx) = app.namespace_selector_state.selected() {
                                        if let Some(ns) = app.namespaces.get(idx) {
                                            let ns_name = ns.name.clone();
                                            let effects = app.update(Action::SwitchNamespace(ns_name));
                                            handle_effects(effects, &cli_handle, &mut app);
                                        }
                                    }
                                    continue;
                                }
                                crossterm::event::KeyCode::Char('g') => {
                                    app.namespace_selector_state.select_first();
                                    continue;
                                }
                                crossterm::event::KeyCode::Char('G') => {
                                    app.namespace_selector_state.select_last();
                                    continue;
                                }
                                _ => {} // Fall through to key_to_action for Esc etc
                            }
                        }

                        if let Some(action) = key_to_action(
                            key,
                            &app.view,
                            &app.input_mode,
                            &app.overlay,
                            &app.input_buffer,
                        ) {
                            let effects = app.update(action);
                            handle_effects(effects, &cli_handle, &mut app);
                        }
                    }
                    AppEvent::Resize => {} // The next loop iteration redraws
                    AppEvent::Tick => {
                        let effects = app.update(Action::Tick);
                        handle_effects(effects, &cli_handle, &mut app);
                    }
                }
            }
            Some(action) = action_rx.recv() => {
                let effects = app.update(action);
                handle_effects(effects, &cli_handle, &mut app);
            }
        }

        if app.should_quit {
            break;
        }
    }

    // Restore terminal
    t9s::tui::restore()?;

    Ok(())
}

fn handle_effects(effects: Vec<Effect>, cli_handle: &t9s::worker::CliHandle, app: &mut App) {
    for effect in effects {
        match effect {
            Effect::LoadWorkflows => {
                cli_handle.send(CliRequest::LoadWorkflows {
                    namespace: app.namespace.clone(),
                    query: app.search_query_for_kind(KindId::WorkflowExecution),
                    page_size: app.page_size,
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
