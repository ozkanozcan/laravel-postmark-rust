//! Typed errors for the Postmark API.

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// A Postmark API `ErrorCode`, from the
/// [API error codes](https://postmarkapp.com/developer/api/overview#error-codes) table.
///
/// Only the codes a send request can produce get their own variant; everything else is
/// [`ErrorCode::Other`] with the raw number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// `10`: the server token is missing, invalid, or of the wrong type.
    InvalidApiToken,
    /// `11`: several errors occurred; the response has an `Errors` property.
    MultipleErrors,
    /// `14`: the endpoint needs approval from Postmark support.
    ApprovalRequired,
    /// `100`: the Postmark API is offline for maintenance.
    Maintenance,
    /// `101`: an unexpected error on Postmark's side.
    InternalError,
    /// `300`: the email failed validation: no recipients, an invalid email address, a missing body, or a
    /// recipient, metadata, attachment or header limit exceeded.
    InvalidEmailRequest,
    /// `402`: the request body is not valid JSON.
    InvalidJson,
    /// `403`: one or more request fields are invalid.
    InvalidFields,
    /// `406`: a recipient is inactive (hard bounce, spam complaint or manual suppression).
    InactiveRecipient,
    /// `410`: more than 500 messages in one batch request.
    TooManyBatchMessages,
    /// `411`: an attachment's file type is not allowed.
    AttachmentTypeNotAllowed,
    /// `412`: the account is pending approval, so every recipient must share the sender's domain.
    PendingApprovalDomainMismatch,
    /// `413`: the account is not approved to send email.
    AccountNotApproved,
    /// `422`: invalid server or account.
    InvalidServer,
    /// `1235`: the message stream does not exist on this server.
    StreamNotFound,
    /// `1236`: sending is not supported for this message stream type.
    StreamNotSupported,
    /// `1480`: sending from the current IP address is not allowed.
    IpNotAllowed,
    /// Any other code.
    Other(i64),
}

impl ErrorCode {
    /// Map Postmark's numeric `ErrorCode` to a variant.
    #[must_use]
    pub const fn from_code(code: i64) -> Self {
        match code {
            10 => Self::InvalidApiToken,
            11 => Self::MultipleErrors,
            14 => Self::ApprovalRequired,
            100 => Self::Maintenance,
            101 => Self::InternalError,
            300 => Self::InvalidEmailRequest,
            402 => Self::InvalidJson,
            403 => Self::InvalidFields,
            406 => Self::InactiveRecipient,
            410 => Self::TooManyBatchMessages,
            411 => Self::AttachmentTypeNotAllowed,
            412 => Self::PendingApprovalDomainMismatch,
            413 => Self::AccountNotApproved,
            422 => Self::InvalidServer,
            1235 => Self::StreamNotFound,
            1236 => Self::StreamNotSupported,
            1480 => Self::IpNotAllowed,
            other => Self::Other(other),
        }
    }

    /// The numeric code Postmark uses.
    #[must_use]
    pub const fn code(self) -> i64 {
        match self {
            Self::InvalidApiToken => 10,
            Self::MultipleErrors => 11,
            Self::ApprovalRequired => 14,
            Self::Maintenance => 100,
            Self::InternalError => 101,
            Self::InvalidEmailRequest => 300,
            Self::InvalidJson => 402,
            Self::InvalidFields => 403,
            Self::InactiveRecipient => 406,
            Self::TooManyBatchMessages => 410,
            Self::AttachmentTypeNotAllowed => 411,
            Self::PendingApprovalDomainMismatch => 412,
            Self::AccountNotApproved => 413,
            Self::InvalidServer => 422,
            Self::StreamNotFound => 1235,
            Self::StreamNotSupported => 1236,
            Self::IpNotAllowed => 1480,
            Self::Other(code) => code,
        }
    }
}

/// An error answered by the Postmark API: an HTTP status and the body's `ErrorCode` and `Message`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Postmark API error [HTTP {status}, code {}]: {message}", code.code())]
pub struct ApiError {
    status: u16,
    code: ErrorCode,
    message: String,
}

impl ApiError {
    /// Create an API error.
    #[must_use]
    pub fn new(status: u16, code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    /// Build the error from a failed response's status and raw body.
    ///
    /// Reads Postmark's JSON `ErrorCode` and `Message`; a body that is not that JSON becomes
    /// [`ErrorCode::Other`] with code `0` and the status text.
    #[must_use]
    pub fn from_response(status: u16, body: &str) -> Self {
        #[derive(serde::Deserialize)]
        struct Body {
            #[serde(rename = "ErrorCode", default)]
            error_code: i64,
            #[serde(rename = "Message", default)]
            message: String,
        }

        match serde_json::from_str::<Body>(body) {
            Ok(parsed) => Self::new(status, ErrorCode::from_code(parsed.error_code), parsed.message),
            Err(_) => Self::new(status, ErrorCode::Other(0), "unexpected response"),
        }
    }

    /// The HTTP status of the response.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// The typed `ErrorCode`.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.code
    }

    /// Postmark's human readable `Message`.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Whether sending the same email again cannot succeed: a 4xx status other than 408, 409 and 429.
    #[must_use]
    pub const fn is_permanent(&self) -> bool {
        matches!(self.status, 400..=499) && !matches!(self.status, 408 | 409 | 429)
    }

    /// Whether the account is being rate limited (HTTP 429).
    #[must_use]
    pub const fn is_rate_limit(&self) -> bool {
        self.status == 429
    }
}

/// Everything that can go wrong while talking to Postmark.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Postmark answered with an error status or a non-zero `ErrorCode`.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// No server token is configured.
    #[error("no Postmark server token is configured; set `POSTMARK_API_KEY`")]
    MissingToken,
    /// The request never produced a Postmark answer (connection, timeout, TLS, unreadable body).
    #[error("Postmark request failed: {0}")]
    Http(#[source] reqwest::Error),
    /// The HTTP client could not be built, or the request could not be assembled.
    #[error("Invalid Postmark client configuration: {0}")]
    Config(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}

impl Error {
    /// The Postmark error code when this is an [`ApiError`].
    #[must_use]
    pub const fn error_code(&self) -> Option<ErrorCode> {
        match self {
            Self::Api(error) => Some(error.code()),
            _ => None,
        }
    }

    /// Whether sending the same email again cannot succeed.
    ///
    /// True for a missing token and for [`ApiError::is_permanent`] errors. Connection failures, timeouts, 5xx
    /// answers and rate limits are worth retrying.
    #[must_use]
    pub const fn is_permanent(&self) -> bool {
        match self {
            Self::Api(error) => error.is_permanent(),
            Self::MissingToken | Self::Config(_) => true,
            Self::Http(_) => false,
        }
    }
}
