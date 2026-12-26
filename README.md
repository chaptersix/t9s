# t9s

> WARNING: This project is in an experimentation phase and is extremely unstable. As stable as a three-legged stool on a trampoline.

A terminal UI for [Temporal](https://temporal.io) -- like [k9s](https://k9scli.io) for Kubernetes.

Connects directly to the Temporal frontend gRPC service (no UI Server dependency).

## Features

- **Workflow Management** - Browse, filter, search, cancel, terminate, signal workflows
- **Schedule Management** - View, pause/unpause, trigger, delete scheduled workflows
- **Task Queue Info** - View pollers and worker info in workflow detail
- **Deep Links** - Navigate via `temporal://` URIs with namespace + filters
- **List Filters** - Visibility queries for workflows and schedules
- **Vim-style Navigation** - j/k, gg/G, Ctrl+D/U, and more
- **Real-time Updates** - Automatic polling with smart refresh
- **Namespace Switching** - Easily switch between Temporal namespaces
- **Cloud + Local** - Supports Temporal Cloud (API key + TLS), mTLS, and local dev server

## Prerequisites

- Rust toolchain (cargo)
- Temporal server running (local or Cloud)

## Build

```bash
git submodule update --init
cargo build --release
```

## Usage

```bash
# Local Temporal dev server (default: localhost:7233)
t9s

# Custom address and namespace
t9s --address localhost:7233 --namespace production

# Temporal Cloud
TEMPORAL_API_KEY=<key> t9s --address <ns>.tmprl.cloud:7233 --namespace <ns>

# mTLS
t9s --address temporal.example.com:7233 --tls-cert client.pem --tls-key client-key.pem
```

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `TEMPORAL_ADDRESS` | Temporal server host:port | `localhost:7233` |
| `TEMPORAL_NAMESPACE` | Default namespace | `default` |
| `TEMPORAL_API_KEY` | API key for Temporal Cloud | |
| `TEMPORAL_TLS_CERT` | Path to TLS client certificate | |
| `TEMPORAL_TLS_KEY` | Path to TLS client key | |
| `T9S_THEME` | Colours, see [Themes](#themes) | last `:theme` choice, or `auto` |
| `T9S_LOG_FILE` | Path to log file | |

## Themes

By default t9s matches your terminal: it asks for the active palette at startup, so it
follows whichever theme you use in Ghostty, Rex, or any other terminal that reports its
colours (OSC 4/10/11). Restart t9s after switching themes.

`:theme` opens a picker that previews each theme on the running app as you move or type;
`Enter` keeps it, `Esc` puts the old one back. It lists a few popular themes that come with
t9s, plus any Ghostty themes on your machine. The choice is remembered in `theme` in t9s's
config directory (`~/.config/t9s` on Linux, `~/Library/Application Support/t9s` on macOS);
choose "Match terminal" to go back to the default.

`:theme <name>`, `--theme` and `T9S_THEME` choose one directly. The last two win over the
remembered choice:

```bash
t9s --theme "Catppuccin Mocha"        # a theme by name, as listed by :theme
t9s --theme ./my-theme                # a Ghostty theme file
t9s --theme temporal                  # Temporal's brand colours
```

If the terminal doesn't report its colours, t9s uses `temporal`. It doesn't ask on Windows, so
that's the default there.

## Splits

The layout adapts to the pane. Narrow panes shrink statuses to their symbol and hide
less important columns; short, wide ones place input and output beside the summary; very small ones
drop borders and key hints to leave room for data.

## Keybindings

### Navigation
| Key | Action |
|-----|--------|
| `j` / Down | Move down |
| `k` / Up | Move up |
| `gg` | Go to top |
| `G` | Go to bottom |
| `Ctrl+D` | Page down |
| `Ctrl+U` | Page up |
| `Enter` | Select / Open |
| `Esc` | Back / Cancel |

### Views
| Key | Action |
|-----|--------|
| `1` | Workflows |
| `2` | Schedules |
| `3` | Activities (if the server supports them) |
| `:` | Command palette (`Up`/`Down` to select, `Tab` to complete) |
| `/` | Filter |
| `?` | Help |
| `q` | Quit |

### Commands
| Command | Action |
|---------|--------|
| `:wf` | Switch to workflows |
| `:sch` | Switch to schedules |
| `:ns <name>` | Switch namespace |
| `:theme` | Pick a theme, previewed as you go (`:theme <name>` to set one directly) |
| `:signal <name> [json]` | Signal selected workflow |
| `:open <uri>` | Open a deep link URI |
| `:q` | Quit |

### Workflow Actions
| Key | Action |
|-----|--------|
| `c` | Cancel workflow |
| `t` | Terminate workflow |
| `h` / `l` | Switch detail tabs |
| `a` | Pending activities |
| `Ctrl+R` | Refresh |

### Schedule Actions
| Key | Action |
|-----|--------|
| `p` | Pause/unpause schedule |
| `T` | Trigger schedule |
| `d` | Delete schedule |
| `w` | Schedule workflows |

### Workflow Detail
| Key | Action |
|-----|--------|
| `h` / `l` | Switch tabs |
| `Tab` / `Shift+Tab` | Switch tabs |

## Tests

```bash
cargo test                                      # everything that needs no server
cargo test --test e2e -- --ignored              # against a Temporal dev server the tests start
INSTA_UPDATE=always cargo test snapshots        # accept an intended UI change, then review the diff
```

| Where | What it covers |
|-------|----------------|
| `src/widgets/snapshots.rs` | The main screens as text, colour roles, and the colours derived from each bundled theme |
| `tests/requests.rs` | Which requests keys lead to, late answers, paging and errors, against a fake server |
| `tests/e2e/server.rs` | Listing, opening, signalling, cancelling, terminating, on a real server |
| `tests/e2e/terminal.rs` | The binary in a terminal: theme detection, resizing, restoring the screen on exit |
| `proptest!` blocks | Random keys, pane sizes, deep links, theme files and terminal replies |

The end-to-end tests need the [Temporal CLI](https://docs.temporal.io/cli) on `PATH`, or its path in `TEMPORAL_CLI`.

## Architecture

Elm architecture (App/Action/Update/Effect) with Ratatui + Crossterm + Tonic gRPC.
UI is Kind-driven (collection/detail/operations) with deep-link navigation.

See:
- `ARCHITECTURE.md`
- `docs/kind-generator.md`

```
src/
├── main.rs            # Entry point, render loop, effect dispatch
├── app.rs             # App state, View/InputMode/Overlay enums, update()
├── action.rs          # Action enum
├── event.rs           # Terminal event handling, key-to-action mapping
├── worker.rs          # Async gRPC dispatch via channels
├── config.rs          # CLI args, env vars, TOML config
├── tui.rs             # Terminal setup/teardown
├── client/            # Temporal gRPC client
│   ├── traits.rs      # TemporalClient trait
│   └── grpc.rs        # tonic-based implementation
├── domain/            # Domain types (Workflow, Schedule, Namespace, etc.)
├── kinds/             # Kind registry and capability specs
├── nav/               # Deep-link location parsing/formatting
├── theme.rs           # Colours, derived from the active theme
├── theme/             # Theme sources: terminal query, Ghostty files, picker
├── widgets/           # Ratatui widgets (top bar, panels, overlays)
│   ├── ui.rs          # Shared building blocks: panels, modals, fields, time
│   ├── collection.rs  # Generic collection view
│   ├── detail.rs      # Layout shared by the detail views
├── input/             # Command definitions and parsing
└── proto/             # Generated protobuf code
```
