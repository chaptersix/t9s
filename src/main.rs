use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use color_eyre::eyre::Result;
use crossterm::execute;
use crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use tokio::sync::mpsc;

use t9s::action::Action;
use t9s::app::App;
use t9s::client::GrpcTemporalClient;
use t9s::config::Cli;
use t9s::event::{AppEvent, RawEventHandler};
use t9s::runtime;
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

async fn run_tui(mut cli: Cli) -> Result<()> {
    // An empty T9S_THEME means unset
    cli.theme = cli.theme.filter(|name| !name.is_empty());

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
                        let effects = runtime::handle_key(&mut app, key);
                        runtime::dispatch(effects, &cli_handle, &mut app);
                    }
                    AppEvent::Resize => {} // The next loop iteration redraws
                    AppEvent::Tick => {
                        let effects = app.update(Action::Tick);
                        runtime::dispatch(effects, &cli_handle, &mut app);
                    }
                }
            }
            Some(action) = action_rx.recv() => {
                let effects = app.update(action);
                runtime::dispatch(effects, &cli_handle, &mut app);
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
