//! Ask the terminal which colours it is using.
//!
//! OSC 10, 11 and 4 report the foreground, background and palette. Terminals
//! that don't know them stay silent, so the query ends with a request every
//! terminal answers (DA1): once that reply arrives, nothing else is coming.

use ratatui::style::Color;

use super::Palette;

/// The terminal's palette, or `None` if it doesn't say.
///
/// Reads replies from stdin, so call it before anything else starts reading keys.
#[cfg(unix)]
pub fn query() -> Option<Palette> {
    use std::io::{IsTerminal, Write};
    use std::time::{Duration, Instant};

    const TIMEOUT: Duration = Duration::from_millis(1500);

    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return None;
    }

    let mut request = String::from("\x1b]10;?\x1b\\\x1b]11;?\x1b\\");
    for index in 0..16 {
        request.push_str(&format!("\x1b]4;{index};?\x1b\\"));
    }
    request.push_str("\x1b[c");

    let _mode = TimedReads::enable()?;
    let mut stdout = std::io::stdout();
    stdout.write_all(request.as_bytes()).ok()?;
    stdout.flush().ok()?;

    let deadline = Instant::now() + TIMEOUT;
    let mut reply = Vec::new();
    let mut chunk = [0u8; 1024];
    while !is_complete(&reply) && Instant::now() < deadline {
        // SAFETY: the pointer and length describe `chunk`, which outlives the call
        let n = unsafe { libc::read(libc::STDIN_FILENO, chunk.as_mut_ptr().cast(), chunk.len()) };
        match n {
            1.. => reply.extend_from_slice(&chunk[..n as usize]),
            0 => {} // Nothing within the read timeout
            _ => break,
        }
    }
    parse(&reply)
}

#[cfg(not(unix))]
pub fn query() -> Option<Palette> {
    None
}

/// Raw input where reads give up after 100ms, until dropped.
///
/// A termios timeout rather than `poll`, which macOS doesn't support on terminals.
#[cfg(unix)]
struct TimedReads(libc::termios);

#[cfg(unix)]
impl TimedReads {
    fn enable() -> Option<Self> {
        // SAFETY: termios is plain data that tcgetattr fills in; it is only used on success
        let original = unsafe {
            let mut termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut termios) != 0 {
                return None;
            }
            termios
        };
        let mut timed = original;
        timed.c_lflag &= !(libc::ICANON | libc::ECHO);
        timed.c_cc[libc::VMIN] = 0;
        timed.c_cc[libc::VTIME] = 1;
        // SAFETY: `timed` is a valid termios derived from the current one
        let ok = unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &timed) } == 0;
        ok.then_some(Self(original))
    }
}

#[cfg(unix)]
impl Drop for TimedReads {
    fn drop(&mut self) {
        // SAFETY: restores the settings read in `enable`
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.0) };
    }
}

/// Whether the DA1 reply, `ESC [ ? ... c`, has arrived.
#[cfg(any(unix, test))]
fn is_complete(reply: &[u8]) -> bool {
    reply
        .windows(3)
        .enumerate()
        .filter(|(_, window)| window == b"\x1b[?")
        .any(|(i, _)| {
            reply[i + 3..]
                .iter()
                .find(|b| !b.is_ascii_digit() && **b != b';')
                == Some(&b'c')
        })
}

#[cfg(any(unix, test))]
fn parse(reply: &[u8]) -> Option<Palette> {
    let reply = String::from_utf8_lossy(reply);
    let mut background = None;
    let mut foreground = None;
    let mut ansi = [None; 16];
    for osc in reply.split("\x1b]").skip(1) {
        let body = osc.split(['\x07', '\x1b']).next().unwrap_or("");
        let Some((command, value)) = body.split_once(';') else {
            continue;
        };
        match command {
            "10" => foreground = parse_rgb(value),
            "11" => background = parse_rgb(value),
            "4" => {
                if let Some((index, color)) = value.split_once(';') {
                    let slot = index.parse().ok().and_then(|i: usize| ansi.get_mut(i));
                    if let Some(slot) = slot {
                        *slot = parse_rgb(color);
                    }
                }
            }
            _ => {}
        }
    }
    Some(Palette {
        background: background?,
        foreground: foreground?,
        ansi,
    })
}

/// `rgb:RRRR/GGGG/BBBB`, with one to four hex digits per channel.
#[cfg(any(unix, test))]
fn parse_rgb(value: &str) -> Option<Color> {
    let (_, channels) = value.split_once(':')?;
    let mut channels = channels.split('/').map(|digits| {
        if !(1..=4).contains(&digits.len()) {
            return None;
        }
        let max = (1u32 << (4 * digits.len())) - 1;
        let value = u32::from_str_radix(digits, 16).ok()?;
        Some((value * 255 / max) as u8)
    });
    // A fourth channel would be alpha, which doesn't matter here
    Some(Color::Rgb(
        channels.next()??,
        channels.next()??,
        channels.next()??,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_replies_with_either_terminator() {
        let palette = parse(
            b"\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b]11;rgb:1e/1e/2e\x07\
              \x1b]4;4;rgb:8989/b4b4/fafa\x1b\\\x1b[?62;22;52c",
        )
        .unwrap();
        assert_eq!(palette.foreground, Color::Rgb(0xcd, 0xd6, 0xf4));
        assert_eq!(palette.background, Color::Rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(palette.ansi[4], Some(Color::Rgb(0x89, 0xb4, 0xfa)));
        assert_eq!(palette.ansi[5], None);
    }

    #[test]
    fn silent_terminals_have_no_palette() {
        assert_eq!(parse(b"\x1b[?62;22c"), None);
        assert_eq!(parse(b""), None);
    }

    #[test]
    fn waits_for_the_whole_final_reply() {
        assert!(!is_complete(b"\x1b]11;rgb:cc/cc/cc\x07"));
        assert!(!is_complete(b"\x1b[?62;2"));
        assert!(is_complete(b"\x1b]11;rgb:1/2/3\x07\x1b[?62;22c"));
    }

    proptest::proptest! {
        #[test]
        fn garbage_never_panics(
            bytes: Vec<u8>,
            osc in "(10|11|4;[0-9]{0,30});(rgba?)?:?[0-9a-fé/]*",
        ) {
            let mut reply = format!("\x1b]{osc}\x07").into_bytes();
            reply.extend(bytes);
            let _ = is_complete(&reply);
            let _ = parse(&reply);
        }
    }
}
