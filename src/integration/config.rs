use std::fmt;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::client::ClientConfig;

/// The `postmark` configuration section, read from the environment.
///
/// It plays the role of `services.postmark` (`key`) and the `postmark` entry of `config/mail.php`
/// (`message_stream_id`) in a PHP Laravel application. Override single fields in `src/app.rs` with
/// `config.section_mut::<PostmarkConfig>().message_stream_id = Some("broadcast".into())`.
#[derive(Clone, Section)]
pub struct PostmarkConfig {
    /// Postmark server token. `POSTMARK_API_KEY` is what current Laravel skeletons use, `POSTMARK_TOKEN` is the
    /// name older Laravel versions and the Symfony bridge documented.
    #[env("POSTMARK_API_KEY", "POSTMARK_TOKEN")]
    pub token: String,
    /// Message stream for every email that does not choose one. Postmark's default is `outbound`.
    #[env("POSTMARK_MESSAGE_STREAM_ID")]
    pub message_stream_id: Option<String>,
    /// API origin, for proxies and tests.
    #[env("POSTMARK_API_URL", default = "https://api.postmarkapp.com")]
    pub api_url: String,
    /// Request timeout.
    #[env("POSTMARK_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
}

impl fmt::Debug for PostmarkConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostmarkConfig")
            .field("token", &if self.token.is_empty() { "<unset>" } else { "<redacted>" })
            .field("message_stream_id", &self.message_stream_id)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

impl PostmarkConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn client_config(&self) -> ClientConfig {
        ClientConfig {
            token: self.token.clone(),
            message_stream_id: self.message_stream_id.clone().filter(|stream| !stream.is_empty()),
            base_url: self.api_url.clone(),
            timeout: self.timeout.into(),
            ..ClientConfig::default()
        }
    }
}

/// The former name of [`PostmarkConfig`], kept so existing code compiles.
#[deprecated(since = "0.2.0", note = "renamed to `PostmarkConfig`")]
pub type PostmarkSettings = PostmarkConfig;

/// Settings of one named mailer that uses the `postmark` driver, overriding [`PostmarkConfig`].
///
/// ```ignore
/// use laravel::config::mail::MailerConfig;
///
/// config.mail.add_mailer(
///     "postmark-broadcasts",
///     MailerConfig::custom("postmark").settings(PostmarkMailer::new().message_stream_id("broadcast")),
/// );
/// ```
#[derive(Clone, Default)]
pub struct PostmarkMailer {
    /// Server token for this mailer.
    pub token: Option<String>,
    /// Message stream for this mailer.
    pub message_stream_id: Option<String>,
}

impl PostmarkMailer {
    /// Settings that override nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Use another server token (another Postmark server) for this mailer.
    #[must_use]
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Use another message stream for this mailer.
    #[must_use]
    pub fn message_stream_id(mut self, stream: impl Into<String>) -> Self {
        self.message_stream_id = Some(stream.into());
        self
    }
}

impl fmt::Debug for PostmarkMailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostmarkMailer")
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("message_stream_id", &self.message_stream_id)
            .finish()
    }
}
