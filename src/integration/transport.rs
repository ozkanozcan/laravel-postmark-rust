use std::fmt;

use ::laravel::http::client::{self, Error as HttpError};
use ::laravel::mail::{Address, Email, SentMessage, Transport};
use ::laravel::time::ExactDuration;

use crate::client::{DEFAULT_BASE_URL, PostmarkConfig};
use crate::error::ApiError;
use crate::integration::options::{MessageStream, Tag, TrackLinks, TrackOpens};
use crate::message::{Attachment, SendEmail, SendResponse, format_address};

const TOKEN_HEADER: &str = "X-Postmark-Server-Token";

/// The `postmark` mail transport: sends each email with Postmark's `POST /email`.
///
/// The provider registers it, so `MAIL_MAILER=postmark` or `mail::mailer("postmark")` selects it. It sends through
/// the framework's HTTP client, so `laravel::http::client::fake()` can answer its requests in tests.
///
/// When Postmark answers with a 4xx status other than 408, 409 or 429, the returned error carries that response,
/// so a queued email fails at once instead of being retried. Connection errors, timeouts, rate limits and 5xx
/// answers are retried by the queue. The error's source chain holds an [`ApiError`] with Postmark's typed
/// [`ErrorCode`](crate::ErrorCode).
#[derive(Clone)]
pub struct PostmarkTransport {
    token: String,
    message_stream_id: Option<String>,
    base_url: String,
    timeout: ExactDuration,
}

impl fmt::Debug for PostmarkTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostmarkTransport")
            .field("token", &if self.token.is_empty() { "<unset>" } else { "<redacted>" })
            .field("message_stream_id", &self.message_stream_id)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl PostmarkTransport {
    /// A transport with this server token, Postmark's API and a 30 second timeout.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self::from_config(&PostmarkConfig::new(token))
    }

    /// A transport with the settings of a framework-independent [`PostmarkConfig`].
    #[must_use]
    pub fn from_config(config: &PostmarkConfig) -> Self {
        Self {
            token: config.token.clone(),
            message_stream_id: config.message_stream_id.clone(),
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            timeout: ExactDuration::from(config.timeout),
        }
    }

    /// Use another message stream for emails that do not choose one.
    #[must_use]
    pub fn message_stream_id(mut self, stream: impl Into<String>) -> Self {
        self.message_stream_id = Some(stream.into());
        self
    }

    /// Send requests to another origin, such as a proxy or a test server.
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_owned();
        self
    }

    /// The origin requests go to.
    #[must_use]
    pub fn api_url(&self) -> &str {
        if self.base_url.is_empty() {
            DEFAULT_BASE_URL
        } else {
            &self.base_url
        }
    }
}

/// Postmark's refusal of an email. Its source is the HTTP response, which tells the queue whether a retry can help.
#[derive(Debug, thiserror::Error)]
#[error("Postmark rejected the email: {api}")]
struct Rejection {
    api: ApiError,
    #[source]
    response: HttpError,
}

impl Transport for PostmarkTransport {
    async fn send(&self, email: &Email) -> ::laravel::Result<SentMessage> {
        if self.token.is_empty() {
            return Err(::laravel::Error::msg(
                "the Postmark mailer has no server token; set `POSTMARK_API_KEY`",
            ));
        }
        let mut request = build_request(email).await?;
        if request.message_stream.is_none() {
            request.message_stream.clone_from(&self.message_stream_id);
        }

        let response = client::post(format!("{}/email", self.api_url()))
            .header(TOKEN_HEADER, &self.token)
            .accept_json()
            .json(&request)
            .timeout(self.timeout)
            .send()
            .await?;
        let status = response.status().as_u16();
        if !response.successful() {
            let api = ApiError::from_response(status, &response.text());
            let response = HttpError::Status(Box::new(response));

            return Err(::laravel::Error::new(500, Rejection { api, response }));
        }

        let sent: SendResponse = response.json()?;
        if sent.error_code != 0 {
            let api = ApiError::new(status, crate::ErrorCode::from_code(sent.error_code), sent.message);

            return Err(::laravel::Error::new(500, api));
        }

        Ok(SentMessage::new(sent.message_id))
    }
}

fn addresses(list: &[Address]) -> String {
    list.iter()
        .map(|address| format_address(address.email(), address.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn non_empty(list: &[Address]) -> Option<String> {
    (!list.is_empty()).then(|| addresses(list))
}

/// Map a framework [`Email`] to Postmark's request body.
///
/// Headers become `Headers`, a tag named `tag` becomes Postmark's `Tag`, every other tag becomes `Metadata`, and
/// attachments with a content id become inline (`ContentID: cid:...`). The `MessageStream`, `Tag`, `TrackOpens`
/// and `TrackLinks` [options](crate::integration::options) override the corresponding fields.
///
/// # Errors
///
/// Fails when an attachment cannot be read.
pub async fn build_request(email: &Email) -> ::laravel::Result<SendEmail> {
    let from = email.from();
    let mut request = SendEmail::new(format_address(from.email(), from.name()), addresses(email.to()));
    request.cc = non_empty(email.cc());
    request.bcc = non_empty(email.bcc());
    request.reply_to = non_empty(email.reply_to());
    request.subject = Some(email.subject().to_owned()).filter(|subject| !subject.is_empty());
    request.html_body = email.html().map(str::to_owned);
    request.text_body = email.text().map(str::to_owned);

    for (name, value) in email.headers() {
        request = request.header(name, value);
    }
    for (name, value) in email.tags() {
        if name.eq_ignore_ascii_case("tag") {
            request.tag = Some(value.clone());
        } else {
            request.metadata.insert(name.clone(), value.clone());
        }
    }

    for attachment in email.attachments() {
        let bytes = attachment.bytes().await?;
        let mut entry = Attachment::from_bytes(attachment.file_name(), attachment.mime_type(), &bytes);
        if let Some(content_id) = attachment.content_id() {
            entry = entry.inline(content_id);
        }
        request.attachments.push(entry);
    }

    if let Some(MessageStream(stream)) = email.option::<MessageStream>()? {
        request.message_stream = Some(stream);
    }
    if let Some(Tag(tag)) = email.option::<Tag>()? {
        request.tag = Some(tag);
    }
    if let Some(TrackOpens(track)) = email.option::<TrackOpens>()? {
        request.track_opens = Some(track);
    }
    if let Some(TrackLinks(track)) = email.option::<TrackLinks>()? {
        request.track_links = Some(track);
    }

    Ok(request)
}
