//! The framework-independent Postmark email client.

use std::fmt;
use std::sync::Once;
use std::time::Duration;

use reqwest::header::{ACCEPT, HeaderValue};

use crate::error::{ApiError, Error, ErrorCode, Result};
use crate::message::{SendEmail, SendResponse};

/// Postmark's API origin.
pub const DEFAULT_BASE_URL: &str = "https://api.postmarkapp.com";

const TOKEN_HEADER: &str = "X-Postmark-Server-Token";

/// Settings for [`PostmarkClient`].
#[derive(Clone)]
pub struct ClientConfig {
    /// The server token (`X-Postmark-Server-Token`). Never shown by `Debug`.
    pub token: String,
    /// Message stream for emails that do not set one. `None` lets Postmark use `outbound`.
    pub message_stream_id: Option<String>,
    /// API origin without a trailing path, for proxies and tests.
    pub base_url: String,
    /// Whole request timeout.
    pub timeout: Duration,
    /// Connect timeout.
    pub connect_timeout: Duration,
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field("token", &if self.token.is_empty() { "<unset>" } else { "<redacted>" })
            .field("message_stream_id", &self.message_stream_id)
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            token: String::new(),
            message_stream_id: None,
            base_url: DEFAULT_BASE_URL.to_owned(),
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
        }
    }
}

impl ClientConfig {
    /// A configuration with the given server token and defaults for everything else.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            ..Self::default()
        }
    }

    /// Set the default message stream.
    #[must_use]
    pub fn message_stream_id(mut self, stream: impl Into<String>) -> Self {
        self.message_stream_id = Some(stream.into());
        self
    }

    /// Set the API origin.
    #[must_use]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Set the request timeout.
    #[must_use]
    pub const fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// A client for Postmark's `POST /email`.
#[derive(Clone)]
pub struct PostmarkClient {
    config: ClientConfig,
    client: reqwest::Client,
}

impl fmt::Debug for PostmarkClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PostmarkClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl PostmarkClient {
    /// Build a client.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the HTTP client cannot be built.
    pub fn new(mut config: ClientConfig) -> Result<Self> {
        install_tls_provider();

        config.base_url = config.base_url.trim_end_matches('/').to_owned();
        let client = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout)
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { config, client })
    }

    /// The settings this client was built with.
    #[must_use]
    pub const fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Send one email with `POST /email`.
    ///
    /// The configured message stream is used when the email sets none.
    ///
    /// # Errors
    ///
    /// [`Error::MissingToken`] without a token (no request is made), [`Error::Api`] when Postmark rejects the
    /// email, [`Error::Http`] when no answer arrives.
    pub async fn send(&self, email: &SendEmail) -> Result<SendResponse> {
        if self.config.token.is_empty() {
            return Err(Error::MissingToken);
        }
        let mut token = HeaderValue::from_str(&self.config.token)
            .map_err(|_| Error::Config("the server token contains characters that are invalid in a header".into()))?;
        token.set_sensitive(true);

        let mut request = self
            .client
            .post(format!("{}/email", self.config.base_url))
            .header(TOKEN_HEADER, token)
            .header(ACCEPT, "application/json");
        request = match (&email.message_stream, &self.config.message_stream_id) {
            (None, Some(stream)) => {
                let mut email = email.clone();
                email.message_stream = Some(stream.clone());
                request.json(&email)
            }
            _ => request.json(email),
        };

        let response = request.send().await?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(ApiError::from_response(status.as_u16(), &body).into());
        }
        let sent: SendResponse = serde_json::from_str(&body)
            .map_err(|error| Error::Config(format!("unreadable Postmark response: {error}")))?;
        if sent.error_code != 0 {
            return Err(ApiError::new(status.as_u16(), ErrorCode::from_code(sent.error_code), sent.message).into());
        }

        Ok(sent)
    }
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one...
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}
