//! The JSON request and response of Postmark's `POST /email`.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// Format an email address with an optional display name the way Postmark expects it:
/// `Full Name <user@example.com>`, quoting the name when it has special characters.
#[must_use]
pub fn format_address(email: &str, name: Option<&str>) -> String {
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return email.to_owned();
    };

    let plain = name
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || "!#$%&'*+-/=?^_`{|}~".contains(c));
    if plain {
        format!("{name} <{email}>")
    } else {
        let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\" <{email}>")
    }
}

/// Postmark's `TrackLinks` option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackLinks {
    /// Do not track links.
    None,
    /// Track links in the HTML and the text body.
    HtmlAndText,
    /// Track links in the HTML body only.
    HtmlOnly,
    /// Track links in the text body only.
    TextOnly,
}

/// A custom header (`Headers` array entry).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Header {
    /// Header name.
    pub name: String,
    /// Header value.
    pub value: String,
}

impl Header {
    /// Create a header.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// An attachment (`Attachments` array entry). Set `content_id` to embed the file inline.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// File name.
    #[serde(rename = "Name")]
    pub name: String,
    /// Base64 encoded content.
    #[serde(rename = "Content")]
    pub content: String,
    /// MIME type.
    #[serde(rename = "ContentType")]
    pub content_type: String,
    /// `cid:` reference for an inline image, such as `cid:logo`.
    #[serde(rename = "ContentID", default, skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
}

impl std::fmt::Debug for Attachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Attachment")
            .field("name", &self.name)
            .field("content_type", &self.content_type)
            .field("content_id", &self.content_id)
            .field("content_len", &self.content.len())
            .finish()
    }
}

impl Attachment {
    /// An attachment from raw bytes, which this method base64 encodes.
    #[must_use]
    pub fn from_bytes(name: impl Into<String>, content_type: impl Into<String>, bytes: &[u8]) -> Self {
        Self {
            name: name.into(),
            content: STANDARD.encode(bytes),
            content_type: content_type.into(),
            content_id: None,
        }
    }

    /// Embed the attachment inline. Postmark wants a `cid:` prefix, which this method adds when missing, so
    /// `HTML` can reference it as `<img src="cid:logo">`.
    #[must_use]
    pub fn inline(mut self, content_id: impl AsRef<str>) -> Self {
        let id = content_id.as_ref();
        self.content_id = Some(if id.starts_with("cid:") {
            id.to_owned()
        } else {
            format!("cid:{id}")
        });
        self
    }
}

/// The body of `POST /email`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SendEmail {
    /// Sender, `Name <address>` or a bare address.
    pub from: String,
    /// Recipients, comma separated.
    pub to: String,
    /// Cc recipients, comma separated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<String>,
    /// Bcc recipients, comma separated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<String>,
    /// Subject line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Reply-to addresses, comma separated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// HTML body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html_body: Option<String>,
    /// Plain text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_body: Option<String>,
    /// The single Postmark tag used to categorise the email in statistics.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Custom headers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    /// Open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Link tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_links: Option<TrackLinks>,
    /// Custom metadata key/value pairs.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
    /// Attachments, including inline images.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    /// The message stream; Postmark uses `outbound` when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_stream: Option<String>,
}

impl SendEmail {
    /// A request from a sender and the comma separated recipients.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            ..Self::default()
        }
    }

    /// Set the subject.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Set the HTML body.
    #[must_use]
    pub fn html_body(mut self, html: impl Into<String>) -> Self {
        self.html_body = Some(html.into());
        self
    }

    /// Set the plain text body.
    #[must_use]
    pub fn text_body(mut self, text: impl Into<String>) -> Self {
        self.text_body = Some(text.into());
        self
    }

    /// Set the Cc recipients.
    #[must_use]
    pub fn cc(mut self, cc: impl Into<String>) -> Self {
        self.cc = Some(cc.into());
        self
    }

    /// Set the Bcc recipients.
    #[must_use]
    pub fn bcc(mut self, bcc: impl Into<String>) -> Self {
        self.bcc = Some(bcc.into());
        self
    }

    /// Set the reply-to addresses.
    #[must_use]
    pub fn reply_to(mut self, reply_to: impl Into<String>) -> Self {
        self.reply_to = Some(reply_to.into());
        self
    }

    /// Set the Postmark tag.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Add a custom header.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(Header::new(name, value));
        self
    }

    /// Add a metadata entry.
    #[must_use]
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Turn open tracking on or off.
    #[must_use]
    pub const fn track_opens(mut self, track: bool) -> Self {
        self.track_opens = Some(track);
        self
    }

    /// Set link tracking.
    #[must_use]
    pub const fn track_links(mut self, track: TrackLinks) -> Self {
        self.track_links = Some(track);
        self
    }

    /// Add an attachment.
    #[must_use]
    pub fn attach(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Choose the message stream.
    #[must_use]
    pub fn message_stream(mut self, stream: impl Into<String>) -> Self {
        self.message_stream = Some(stream.into());
        self
    }
}

/// The success answer of `POST /email`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SendResponse {
    /// The first recipient.
    #[serde(rename = "To", default)]
    pub to: Option<String>,
    /// When Postmark accepted the email.
    #[serde(rename = "SubmittedAt", default)]
    pub submitted_at: Option<String>,
    /// Postmark's message id.
    #[serde(rename = "MessageID", default)]
    pub message_id: String,
    /// `0` on success.
    #[serde(rename = "ErrorCode", default)]
    pub error_code: i64,
    /// `OK` on success.
    #[serde(rename = "Message", default)]
    pub message: String,
}
