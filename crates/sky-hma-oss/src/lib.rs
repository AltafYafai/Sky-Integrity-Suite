//! HMA-OSS management: read and edit the bundled HMA-OSS module's JSON
//! configuration (`hide_my_applist_*/config.json`), which its service
//! reloads live on every write. The manager app is not required.
mod backup;
mod cli;
mod config;
mod diagnostics;
mod hooks_catalog;
mod model;
mod presets;
mod service;
mod templates;
mod view;

pub use cli::{Command, FEATURE};
use thiserror::Error;

#[derive(Debug, Error)]
#[error("{message}")]
struct HmaError {
    code: &'static str,
    message: String,
}
fn fail(code: &'static str, message: impl Into<String>) -> anyhow::Error {
    HmaError {
        code,
        message: message.into(),
    }
    .into()
}
fn code_of(error: &anyhow::Error) -> &'static str {
    error
        .downcast_ref::<HmaError>()
        .map_or("hma_oss_error", |error| error.code)
}
#[cfg(test)]
mod tests;
