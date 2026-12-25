//! Ghostty theme files: `key = value` lines, as shipped with Ghostty and by
//! most theme projects.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ratatui::style::Color;

use super::Palette;

/// Popular themes, for terminals whose own themes aren't on disk. From
/// github.com/mbadolato/iTerm2-Color-Schemes, see `bundled/LICENSE`.
const BUNDLED: &[(&str, &str)] = &[
    ("Catppuccin Latte", include_str!("bundled/Catppuccin Latte")),
    ("Catppuccin Mocha", include_str!("bundled/Catppuccin Mocha")),
    ("Dracula", include_str!("bundled/Dracula")),
    (
        "Ghostty Default Style Dark",
        include_str!("bundled/Ghostty Default Style Dark"),
    ),
    (
        "GitHub Dark Default",
        include_str!("bundled/GitHub Dark Default"),
    ),
    (
        "GitHub Light Default",
        include_str!("bundled/GitHub Light Default"),
    ),
    ("Gruvbox Dark", include_str!("bundled/Gruvbox Dark")),
    ("Gruvbox Light", include_str!("bundled/Gruvbox Light")),
    (
        "iTerm2 Solarized Dark",
        include_str!("bundled/iTerm2 Solarized Dark"),
    ),
    (
        "iTerm2 Solarized Light",
        include_str!("bundled/iTerm2 Solarized Light"),
    ),
    ("Nord", include_str!("bundled/Nord")),
    ("Rose Pine", include_str!("bundled/Rose Pine")),
    ("Rose Pine Dawn", include_str!("bundled/Rose Pine Dawn")),
    ("TokyoNight", include_str!("bundled/TokyoNight")),
];

/// Load a theme by name, or by path when `theme` contains a separator.
pub fn load(theme: &str) -> Result<Palette, String> {
    let path = if theme.contains(std::path::is_separator) {
        PathBuf::from(theme)
    } else {
        let dirs = theme_dirs();
        let on_disk = dirs
            .iter()
            .map(|dir| dir.join(theme))
            .find(|path| path.is_file());
        match on_disk {
            Some(path) => path,
            None => {
                return bundled(theme).ok_or_else(|| {
                    let searched: String = dirs
                        .iter()
                        .map(|dir| format!("\n  {}", dir.display()))
                        .collect();
                    format!("theme \"{theme}\" not found. Looked in:{searched}")
                })
            }
        }
    };
    let source = std::fs::read_to_string(&path)
        .map_err(|err| format!("can't read theme {}: {err}", path.display()))?;
    parse(&source).ok_or_else(|| {
        format!(
            "{} isn't a Ghostty theme: it needs a background and a foreground colour",
            path.display()
        )
    })
}

fn bundled(name: &str) -> Option<Palette> {
    let (_, source) = BUNDLED.iter().find(|(theme, _)| *theme == name)?;
    parse(source)
}

/// Every theme that can be loaded by name, in alphabetical order.
pub fn available() -> Vec<(String, Palette)> {
    let bundled = BUNDLED
        .iter()
        .filter_map(|(name, source)| Some((name.to_string(), parse(source)?)));
    // Not in unit tests, whose snapshots shouldn't depend on the machine
    let dirs = if cfg!(test) { vec![] } else { theme_dirs() };
    // Later entries replace earlier ones, so go from lowest to highest priority
    let on_disk = dirs.into_iter().rev().flat_map(|dir| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|file| {
                let name = file.file_name().into_string().ok()?;
                let source = std::fs::read_to_string(file.path()).ok()?;
                Some((name, parse(&source)?))
            })
    });
    bundled
        .chain(on_disk)
        .map(|(name, palette)| (name.to_lowercase(), (name, palette)))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

/// The user's themes first, then the ones bundled with Ghostty: the order Ghostty uses.
fn theme_dirs() -> Vec<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")));
    let resources = std::env::var_os("GHOSTTY_RESOURCES_DIR").map(PathBuf::from);

    let mut dirs: Vec<PathBuf> = config
        .map(|path| path.join("ghostty/themes"))
        .into_iter()
        .chain(resources.map(|path| path.join("themes")))
        .collect();
    dirs.extend(
        [
            "/Applications/Ghostty.app/Contents/Resources/ghostty/themes",
            "/usr/local/share/ghostty/themes",
            "/usr/share/ghostty/themes",
        ]
        .map(|path| Path::new(path).to_path_buf()),
    );
    dirs
}

pub fn parse(source: &str) -> Option<Palette> {
    let mut background = None;
    let mut foreground = None;
    let mut ansi = [None; 16];
    for line in source.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        match key.trim() {
            "background" => background = parse_hex(value).or(background),
            "foreground" => foreground = parse_hex(value).or(foreground),
            "palette" => {
                let Some((index, color)) = value.split_once('=') else {
                    continue;
                };
                let slot = index
                    .trim()
                    .parse()
                    .ok()
                    .and_then(|i: usize| ansi.get_mut(i));
                if let (Some(slot), Some(color)) = (slot, parse_hex(color.trim())) {
                    *slot = Some(color);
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

fn parse_hex(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Color::Rgb(channel(0)?, channel(2)?, channel(4)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_theme_files() {
        let palette = parse(
            "# comment\npalette = 0=#45475a\npalette=15=a6adc8\npalette = 200=#ffffff\n\
             background = #1e1e2e\nforeground = cdd6f4\ncursor-color = #f5e0dc\n",
        )
        .unwrap();
        assert_eq!(palette.background, Color::Rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(palette.foreground, Color::Rgb(0xcd, 0xd6, 0xf4));
        assert_eq!(palette.ansi[0], Some(Color::Rgb(0x45, 0x47, 0x5a)));
        assert_eq!(palette.ansi[15], Some(Color::Rgb(0xa6, 0xad, 0xc8)));
        assert_eq!(palette.ansi[1], None);
    }

    #[test]
    fn every_bundled_theme_loads() {
        for (name, source) in BUNDLED {
            let palette = parse(source).unwrap_or_else(|| panic!("{name} doesn't parse"));
            assert!(palette.ansi.iter().all(Option::is_some), "{name}");
        }
    }

    #[test]
    fn rejects_files_without_base_colours() {
        assert_eq!(parse("font-size = 14\nbackground = #000000"), None);
        assert!(load("no-such-theme").unwrap_err().contains("Looked in"));
    }

    proptest::proptest! {
        #[test]
        fn parsing_never_panics(
            source in ".*",
            key in "(palette|background|foreground)",
            value in "[ =#0-9a-fé\"]*",
        ) {
            let _ = parse(&source);
            let _ = parse(&format!("{key} = {value}\nbackground=#000000\nforeground=#ffffff"));
        }
    }
}
