//! The t9s binary in a terminal: what only shows up when it really runs.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

use crate::dev_server::DevServer;

const BACKGROUND: vt100::Color = vt100::Color::Rgb(0x28, 0x2a, 0x36);
const NORD_BACKGROUND: vt100::Color = vt100::Color::Rgb(0x2e, 0x34, 0x40);
const TEMPORAL_BACKGROUND: vt100::Color = vt100::Color::Rgb(0x14, 0x14, 0x14);

struct Terminal {
    pty: Box<dyn MasterPty + Send>,
    process: Box<dyn Child + Send + Sync>,
    input: Arc<Mutex<Box<dyn Write + Send>>>,
    screen: Arc<Mutex<vt100::Parser>>,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

impl Terminal {
    /// Run t9s in a terminal that says it has a Dracula-like palette, or that
    /// stays silent about it when `reports_colours` is false.
    fn run(server: &DevServer, config: &Path, args: &[&str], reports_colours: bool) -> Self {
        let pair = native_pty_system().openpty(size(100, 30)).unwrap();
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_t9s"));
        command.args(["--address", &server.address]);
        command.args(["--namespace", "default"]);
        command.args(args);
        for name in ["TEMPORAL_API_KEY", "TEMPORAL_TLS_CERT", "TEMPORAL_TLS_KEY"] {
            command.env_remove(name);
        }
        command.env("TERM", "xterm-256color");
        // Empty means unset
        command.env("T9S_THEME", "");
        // Where the remembered theme goes, on Linux and on macOS
        command.env("XDG_CONFIG_HOME", config);
        command.env("HOME", config);
        let process = pair.slave.spawn_command(command).unwrap();

        let input = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
        let screen = Arc::new(Mutex::new(vt100::Parser::new(30, 100, 0)));
        let mut output = pair.master.try_clone_reader().unwrap();
        let (reply_to, parser) = (input.clone(), screen.clone());
        std::thread::spawn(move || {
            let mut chunk = [0; 4096];
            let mut tail = Vec::new();
            while let Ok(n @ 1..) = output.read(&mut chunk) {
                parser.lock().unwrap().process(&chunk[..n]);
                // The query can arrive in pieces, and ends with this request
                tail.extend_from_slice(&chunk[..n]);
                if let Some(end) = find(&tail, b"\x1b[c") {
                    let reply = if reports_colours {
                        palette_reply()
                    } else {
                        vec![]
                    };
                    let mut terminal = reply_to.lock().unwrap();
                    let _ = terminal.write_all(&[&reply[..], b"\x1b[?62;22c"].concat());
                    let _ = terminal.flush();
                    tail.drain(..end + 3);
                }
                let excess = tail.len().saturating_sub(4096);
                tail.drain(..excess);
            }
        });
        Self {
            pty: pair.master,
            process,
            input,
            screen,
        }
    }

    fn send(&self, keys: &str) {
        let mut input = self.input.lock().unwrap();
        input.write_all(keys.as_bytes()).unwrap();
        input.flush().unwrap();
    }

    fn wait_for(&self, what: &str, done: impl Fn(&vt100::Screen) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let parser = self.screen.lock().unwrap();
            if done(parser.screen()) {
                return;
            }
            let contents = parser.screen().contents();
            drop(parser);
            assert!(Instant::now() < deadline, "never saw {what}:\n{contents}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_for_background(&self, color: vt100::Color) {
        // A cell inside the list, away from text, selection and modals
        self.wait_for(&format!("background {color:?}"), |screen| {
            screen.contents().contains("Workflows")
                && screen
                    .cell(25, 4)
                    .is_some_and(|cell| cell.bgcolor() == color)
        });
    }

    fn resize(&self, width: u16, height: u16) {
        self.screen.lock().unwrap().set_size(height, width);
        self.pty.resize(size(width, height)).unwrap();
    }

    fn quit(mut self) {
        self.send("q");
        let deadline = Instant::now() + Duration::from_secs(10);
        let status = loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "t9s didn't quit");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(status.success(), "{status:?}");
        self.wait_for("the original screen", |screen| {
            !screen.alternate_screen()
                && !screen.hide_cursor()
                && screen.mouse_protocol_mode() == vt100::MouseProtocolMode::None
        });
    }
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        ..Default::default()
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn palette_reply() -> Vec<u8> {
    let mut reply =
        String::from("\x1b]10;rgb:f8f8/f8f8/f2f2\x1b\\\x1b]11;rgb:2828/2a2a/3636\x1b\\");
    for index in 0..16 {
        reply.push_str(&format!("\x1b]4;{index};rgb:bdbd/9393/f9f9\x1b\\"));
    }
    reply.into_bytes()
}

#[test]
#[ignore = "needs the Temporal CLI"]
fn wears_the_terminals_theme_and_leaves_it_as_it_was() {
    let server = DevServer::shared();
    let config = tempfile::tempdir().unwrap();
    let t9s = Terminal::run(&server, config.path(), &[], true);
    t9s.wait_for_background(BACKGROUND);
    t9s.quit();
}

#[test]
#[ignore = "needs the Temporal CLI"]
fn uses_temporals_colours_when_the_terminal_reports_none() {
    let server = DevServer::shared();
    let config = tempfile::tempdir().unwrap();
    let t9s = Terminal::run(&server, config.path(), &[], false);
    t9s.wait_for_background(TEMPORAL_BACKGROUND);
    t9s.quit();
}

#[test]
#[ignore = "needs the Temporal CLI"]
fn remembers_the_picked_theme_unless_told_otherwise() {
    let server = DevServer::shared();
    let config = tempfile::tempdir().unwrap();
    let t9s = Terminal::run(&server, config.path(), &[], true);
    t9s.wait_for_background(BACKGROUND);
    t9s.send(":theme\r");
    t9s.wait_for("the picker", |s| s.contents().contains("Find a theme"));
    t9s.send("nord");
    t9s.wait_for_background(NORD_BACKGROUND);
    t9s.send("\r");
    t9s.wait_for("the picker closed", |s| !s.contents().contains("Cancel"));
    t9s.quit();

    let again = Terminal::run(&server, config.path(), &[], true);
    again.wait_for_background(NORD_BACKGROUND);
    again.quit();

    let overridden = Terminal::run(&server, config.path(), &["--theme", "temporal"], true);
    overridden.wait_for_background(TEMPORAL_BACKGROUND);
    overridden.quit();
}

#[test]
#[ignore = "needs the Temporal CLI"]
fn redraws_for_the_new_size() {
    let server = DevServer::shared();
    let config = tempfile::tempdir().unwrap();
    let t9s = Terminal::run(&server, config.path(), &[], true);
    t9s.wait_for_background(BACKGROUND);
    for (width, height) in [(44, 30), (150, 12), (36, 8), (100, 30)] {
        t9s.resize(width, height);
        // The namespace is right-aligned, so it ends one column before the edge
        t9s.wait_for(&format!("{width}x{height}"), |screen| {
            let top = screen.contents_between(0, 0, 0, width);
            top.trim_end().ends_with("default")
                && screen
                    .cell(0, width - 2)
                    .is_some_and(|c| c.contents() == "t")
        });
    }
    t9s.quit();
}

#[test]
#[ignore = "needs the Temporal CLI"]
fn a_bad_theme_is_explained_without_touching_the_screen() {
    let server = DevServer::shared();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_t9s"))
        .args(["--address", &server.address, "--theme", "nope"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("theme \"nope\" not found"), "{message}");
}
