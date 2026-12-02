//! Per-message Postmark options, attached with `Message::with(..)` and ignored by other transports.
//!
//! ```ignore
//! use laravel::mail::Message;
//! use laravel_postmark::options::{MessageStream, TrackLinks, TrackOpens};
//!
//! let message = Message::new()
//!     .subject("Hello")
//!     .with(MessageStream("broadcast".into()))
//!     .with(TrackOpens(true))
//!     .with(TrackLinks(laravel_postmark::TrackLinks::HtmlAndText));
//! ```

use ::laravel::mail::TransportOption;
use serde::{Deserialize, Serialize};

/// The Postmark message stream for this email (`MessageStream`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageStream(pub String);

impl TransportOption for MessageStream {
    const NAME: &'static str = "postmark.message_stream";
}

/// The Postmark tag for this email (`Tag`), which overrides a tag named `tag`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag(pub String);

impl TransportOption for Tag {
    const NAME: &'static str = "postmark.tag";
}

/// Open tracking for this email (`TrackOpens`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackOpens(pub bool);

impl TransportOption for TrackOpens {
    const NAME: &'static str = "postmark.track_opens";
}

/// Link tracking for this email (`TrackLinks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackLinks(pub crate::TrackLinks);

impl TransportOption for TrackLinks {
    const NAME: &'static str = "postmark.track_links";
}
