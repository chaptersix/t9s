//! Drives the app the way the event loop in `main` does: keys become effects,
//! effects become requests to the worker, and its answers come back as actions.

use std::sync::Arc;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tokio::sync::mpsc;

use t9s::action::Action;
use t9s::app::{App, Effect};
use t9s::client::TemporalClient;
use t9s::runtime;
use t9s::widgets;
use t9s::worker::{CliHandle, CliWorker};

pub struct Harness {
    pub app: App,
    worker: CliHandle,
    actions: mpsc::UnboundedReceiver<Action>,
    /// Requests sent but not answered yet. The worker answers each exactly once.
    outstanding: usize,
}

#[allow(dead_code)] // Each test binary uses its own subset
impl Harness {
    /// An app that has loaded its first screen.
    pub async fn start(client: Arc<dyn TemporalClient>) -> Self {
        let (action_tx, actions) = mpsc::unbounded_channel();
        let (worker, handle) = CliWorker::new(client, action_tx);
        tokio::spawn(worker.run());
        let mut harness = Self {
            app: App::new("default".to_string()),
            worker: handle,
            actions,
            outstanding: 0,
        };
        harness.dispatch(vec![
            Effect::LoadNamespaces,
            Effect::LoadWorkflows,
            Effect::LoadWorkflowCount,
            Effect::CheckActivitySupport {
                namespace: "default".to_string(),
            },
        ]);
        harness.settle().await;
        harness
    }

    /// Press a key without waiting for the server.
    pub fn press_only(&mut self, code: KeyCode) {
        let key = KeyEvent::new(code, KeyModifiers::NONE);
        let effects = runtime::handle_key(&mut self.app, key);
        self.dispatch(effects);
        self.screen(); // The event loop draws after every event
    }

    pub async fn press(&mut self, code: KeyCode) {
        self.press_only(code);
        self.settle().await;
    }

    pub async fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.press(KeyCode::Char(c)).await;
        }
    }

    /// Run a palette command, as typed after `:`.
    pub async fn command(&mut self, command: &str) {
        self.type_text(&format!(":{command}")).await;
        self.press(KeyCode::Enter).await;
    }

    /// Replace the filter on the current list.
    pub async fn filter(&mut self, query: &str) {
        self.press(KeyCode::Char('/')).await;
        // It opens with the active filter filled in
        self.update(Action::UpdateInputBuffer(String::new())).await;
        self.type_text(query).await;
        self.press(KeyCode::Enter).await;
    }

    pub fn update_only(&mut self, action: Action) {
        let effects = self.app.update(action);
        self.dispatch(effects);
    }

    pub async fn update(&mut self, action: Action) {
        self.update_only(action);
        self.settle().await;
    }

    /// Apply the next answer from the server, and nothing after it.
    pub async fn receive_one(&mut self) {
        let action = tokio::time::timeout(Duration::from_secs(20), self.actions.recv())
            .await
            .expect("the worker didn't answer a request")
            .expect("the worker stopped");
        self.outstanding -= 1;
        let effects = self.app.update(action);
        self.dispatch(effects);
    }

    /// Wait until every request, and every request those lead to, is answered.
    pub async fn settle(&mut self) {
        while self.outstanding > 0 {
            self.receive_one().await;
        }
    }

    pub fn screen(&mut self) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| widgets::render(&mut self.app, frame))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(120)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>() + "\n")
            .collect()
    }

    fn dispatch(&mut self, effects: Vec<Effect>) {
        // Quitting and saving a theme are the only effects that don't reach the server
        self.outstanding += effects
            .iter()
            .filter(|effect| !matches!(effect, Effect::Quit | Effect::SaveTheme(_)))
            .count();
        runtime::dispatch(effects, &self.worker, &mut self.app);
    }
}
