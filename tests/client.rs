//! The framework-independent client. Every request goes to a local wiremock server, never to Postmark.

use std::time::Duration;

use laravel_postmark::{
    ApiError, Attachment, Error, ErrorCode, PostmarkClient, PostmarkConfig, SendEmail, TrackLinks, format_address,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "server-token-123";

fn client(server: &MockServer) -> PostmarkClient {
    PostmarkClient::new(PostmarkConfig::new(TOKEN).base_url(server.uri())).unwrap()
}

fn accepted() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "To": "receiver@example.com",
        "SubmittedAt": "2026-12-02T07:25:01.4178645-05:00",
        "MessageID": "0a129aee-e1cd-480d-b08d-4f48548ff48d",
        "ErrorCode": 0,
        "Message": "OK"
    }))
}

fn rejected(status: u16, code: i64, message: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(json!({ "ErrorCode": code, "Message": message }))
}

fn simple() -> SendEmail {
    SendEmail::new("sender@example.com", "receiver@example.com")
        .subject("Hi")
        .text_body("Hello")
}

async fn failure(server: &MockServer, response: ResponseTemplate) -> Error {
    Mock::given(method("POST"))
        .and(path("/email"))
        .respond_with(response)
        .mount(server)
        .await;

    client(server).send(&simple()).await.unwrap_err()
}

#[tokio::test]
async fn posts_the_exact_json_with_the_token_header() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/email"))
        .and(header("X-Postmark-Server-Token", TOKEN))
        .and(header("Accept", "application/json"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({
            "From": "Sender <sender@example.com>",
            "To": "a@example.com, b@example.com",
            "Cc": "c@example.com",
            "Bcc": "d@example.com",
            "Subject": "Test",
            "ReplyTo": "reply@example.com",
            "HtmlBody": "<b>Hello</b> <img src=\"cid:image.jpg\"/>",
            "TextBody": "Hello",
            "Tag": "Invitation",
            "Headers": [{ "Name": "CUSTOM-HEADER", "Value": "value" }],
            "TrackOpens": true,
            "TrackLinks": "HtmlAndText",
            "Metadata": { "color": "blue", "client-id": "12345" },
            "Attachments": [
                { "Name": "readme.txt", "Content": "dGVzdCBjb250ZW50", "ContentType": "text/plain" },
                { "Name": "image.jpg", "ContentID": "cid:image.jpg", "Content": "dGVzdCBjb250ZW50", "ContentType": "image/jpeg" }
            ],
            "MessageStream": "outbound"
        })))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    let email = SendEmail::new(
        format_address("sender@example.com", Some("Sender")),
        "a@example.com, b@example.com",
    )
    .cc("c@example.com")
    .bcc("d@example.com")
    .subject("Test")
    .reply_to("reply@example.com")
    .html_body("<b>Hello</b> <img src=\"cid:image.jpg\"/>")
    .text_body("Hello")
    .tag("Invitation")
    .header("CUSTOM-HEADER", "value")
    .track_opens(true)
    .track_links(TrackLinks::HtmlAndText)
    .metadata("color", "blue")
    .metadata("client-id", "12345")
    .attach(Attachment::from_bytes("readme.txt", "text/plain", b"test content"))
    .attach(Attachment::from_bytes("image.jpg", "image/jpeg", b"test content").inline("image.jpg"))
    .message_stream("outbound");

    let sent = client(&server).send(&email).await.unwrap();

    assert_eq!(sent.message_id, "0a129aee-e1cd-480d-b08d-4f48548ff48d");
    assert_eq!(sent.to.as_deref(), Some("receiver@example.com"));
}

#[tokio::test]
async fn optional_fields_are_left_out_of_the_body() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/email"))
        .and(body_json(json!({
            "From": "sender@example.com",
            "To": "receiver@example.com",
            "Subject": "Hi",
            "TextBody": "Hello"
        })))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    client(&server).send(&simple()).await.unwrap();
}

#[tokio::test]
async fn the_configured_stream_applies_unless_the_email_chooses_one() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/email"))
        .respond_with(accepted())
        .mount(&server)
        .await;
    let configured = PostmarkClient::new(
        PostmarkConfig::new(TOKEN)
            .base_url(server.uri())
            .message_stream_id("broadcast"),
    )
    .unwrap();

    configured.send(&simple()).await.unwrap();
    configured.send(&simple().message_stream("other")).await.unwrap();

    let streams: Vec<Value> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|request| serde_json::from_slice::<Value>(&request.body).unwrap()["MessageStream"].clone())
        .collect();
    assert_eq!(streams, vec![json!("broadcast"), json!("other")]);
}

#[tokio::test]
async fn a_missing_token_fails_without_calling_postmark() {
    let server = MockServer::start().await;
    let client = PostmarkClient::new(PostmarkConfig::new("").base_url(server.uri())).unwrap();

    let error = client.send(&simple()).await.unwrap_err();

    assert!(matches!(error, Error::MissingToken));
    assert!(error.is_permanent());
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn invalid_email_maps_to_error_code_300() {
    let server = MockServer::start().await;

    let error = failure(&server, rejected(422, 300, "Invalid 'To' address: 'nope'.")).await;

    assert_eq!(error.error_code(), Some(ErrorCode::InvalidEmailRequest));
    assert!(error.is_permanent());
    let Error::Api(api) = error else {
        panic!("expected an API error")
    };
    assert_eq!(api.status(), 422);
    assert_eq!(api.code().code(), 300);
    assert_eq!(api.message(), "Invalid 'To' address: 'nope'.");
}

#[tokio::test]
async fn inactive_recipient_maps_to_error_code_406() {
    let server = MockServer::start().await;

    let error = failure(&server, rejected(422, 406, "Inactive recipient")).await;

    assert_eq!(error.error_code(), Some(ErrorCode::InactiveRecipient));
    assert!(error.is_permanent());
}

#[tokio::test]
async fn a_bad_token_is_a_permanent_401_with_code_10() {
    let server = MockServer::start().await;

    let error = failure(
        &server,
        rejected(401, 10, "No Account or Server API tokens were supplied"),
    )
    .await;

    assert_eq!(error.error_code(), Some(ErrorCode::InvalidApiToken));
    assert!(error.is_permanent());
    assert!(!error.to_string().contains(TOKEN));
}

#[tokio::test]
async fn other_documented_codes_are_typed() {
    for (code, expected) in [
        (11, ErrorCode::MultipleErrors),
        (402, ErrorCode::InvalidJson),
        (403, ErrorCode::InvalidFields),
        (411, ErrorCode::AttachmentTypeNotAllowed),
        (412, ErrorCode::PendingApprovalDomainMismatch),
        (413, ErrorCode::AccountNotApproved),
        (1235, ErrorCode::StreamNotFound),
        (1236, ErrorCode::StreamNotSupported),
        (1480, ErrorCode::IpNotAllowed),
        (9999, ErrorCode::Other(9999)),
    ] {
        assert_eq!(ErrorCode::from_code(code), expected);
        assert_eq!(expected.code(), code);
    }
}

#[tokio::test]
async fn rate_limits_maintenance_and_server_errors_are_worth_retrying() {
    for (status, code) in [(429, 0), (503, 100), (500, 101)] {
        let server = MockServer::start().await;

        let error = failure(&server, rejected(status, code, "later")).await;

        assert!(!error.is_permanent(), "status {status} should be retryable");
        let Error::Api(api) = &error else {
            panic!("expected an API error")
        };
        assert_eq!(api.is_rate_limit(), status == 429);
    }
}

#[tokio::test]
async fn a_non_json_error_body_still_gives_an_api_error() {
    let server = MockServer::start().await;

    let error = failure(&server, ResponseTemplate::new(415).set_body_string("<html>nope</html>")).await;

    let Error::Api(api) = error else {
        panic!("expected an API error")
    };
    assert_eq!(api.status(), 415);
    assert_eq!(api.code(), ErrorCode::Other(0));
}

#[tokio::test]
async fn a_nonzero_error_code_in_a_200_answer_is_an_error() {
    let server = MockServer::start().await;

    let error = failure(&server, rejected(200, 406, "Inactive recipient")).await;

    assert_eq!(error.error_code(), Some(ErrorCode::InactiveRecipient));
}

#[tokio::test]
async fn timeouts_are_http_errors_that_can_be_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(accepted().set_delay(Duration::from_millis(500)))
        .mount(&server)
        .await;
    let client = PostmarkClient::new(
        PostmarkConfig::new(TOKEN)
            .base_url(server.uri())
            .timeout(Duration::from_millis(50)),
    )
    .unwrap();

    let error = client.send(&simple()).await.unwrap_err();

    assert!(matches!(error, Error::Http(_)));
    assert!(!error.is_permanent());
    assert!(!error.to_string().contains(&server.uri()));
}

#[test]
fn the_token_never_appears_in_debug_output() {
    let config = PostmarkConfig::new(TOKEN);
    let client = PostmarkClient::new(config.clone()).unwrap();

    assert!(!format!("{config:?}").contains(TOKEN));
    assert!(!format!("{client:?}").contains(TOKEN));
}

#[test]
fn addresses_are_formatted_for_postmark() {
    assert_eq!(format_address("a@example.com", None), "a@example.com");
    assert_eq!(format_address("a@example.com", Some("")), "a@example.com");
    assert_eq!(
        format_address("a@example.com", Some("Ann Lee")),
        "Ann Lee <a@example.com>"
    );
    assert_eq!(
        format_address("a@example.com", Some("Lee, \"Ann\"")),
        "\"Lee, \\\"Ann\\\"\" <a@example.com>"
    );
}

#[test]
fn api_error_status_rules() {
    assert!(ApiError::new(422, ErrorCode::InvalidEmailRequest, "x").is_permanent());
    assert!(!ApiError::new(408, ErrorCode::Other(0), "x").is_permanent());
    assert!(!ApiError::new(409, ErrorCode::Other(0), "x").is_permanent());
    assert!(!ApiError::new(500, ErrorCode::InternalError, "x").is_permanent());
}
