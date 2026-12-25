#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

pub mod config;
pub mod document;
pub mod error;
#[allow(
    clippy::disallowed_methods,
    reason = "the one place that looks at files, up to where they leave the repository"
)]
pub mod fs;
pub mod language;
pub mod output;

pub use error::{AgentskillError, Result};
