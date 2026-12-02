//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::PostmarkClient`], [`crate::SendEmail`]) never depends on it.

mod config;
pub mod options;
mod provider;
mod transport;

#[allow(deprecated)]
pub use config::PostmarkSettings;
pub use config::{PostmarkConfig, PostmarkMailer};
pub use provider::PostmarkServiceProvider;
pub use transport::{PostmarkTransport, build_request};
