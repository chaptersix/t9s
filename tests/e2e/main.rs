//! End-to-end tests against a real Temporal dev server, which they start
//! themselves. They need the `temporal` CLI (or `TEMPORAL_CLI=/path/to/it`):
//!
//! ```bash
//! cargo test --test e2e -- --ignored
//! ```

#[path = "../common/mod.rs"]
mod common;
mod dev_server;
mod server;
#[cfg(unix)]
mod terminal;
