//! Postmark mail transport for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`PostmarkClient`], [`SendEmail`], [`Error`]) is a small typed client for Postmark's
//!   `POST /email`. It does not depend on any framework and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: the `postmark` config
//!   section, the [`PostmarkServiceProvider`] and the `postmark` mail `Transport`.
//!
//! The server token is never logged, never part of an error and redacted from `Debug` output.

mod client;
mod error;
mod message;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{ClientConfig, DEFAULT_BASE_URL, PostmarkClient};
pub use error::{ApiError, Error, ErrorCode, Result};
pub use message::{Attachment, Header, SendEmail, SendResponse, TrackLinks, format_address};

#[cfg(feature = "laravel")]
#[allow(deprecated)]
pub use integration::PostmarkSettings;
#[cfg(feature = "laravel")]
pub use integration::{PostmarkConfig, PostmarkMailer, PostmarkServiceProvider, PostmarkTransport, options};
