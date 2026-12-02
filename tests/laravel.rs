//! The Laravel Rust integration: sends through the framework's mailer against a local wiremock server.
#![cfg(feature = "laravel")]

use laravel::foundation::ApplicationBuilder;
use laravel::mail::{self, Attachment, Message, SentMessage, Transport};
use laravel::testing::prelude::*;
use laravel_postmark::options::{MessageStream, Tag, TrackLinks, TrackOpens};
use laravel_postmark::{PostmarkConfig, PostmarkMailer, PostmarkServiceProvider, PostmarkTransport};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "server-token-123";

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PostmarkServiceProvider);
        })
        .with_envs([
            ("MAIL_MAILER", "postmark"),
            ("MAIL_FROM_ADDRESS", "sender@example.com"),
            ("MAIL_FROM_NAME", "Acme"),
            ("POSTMARK_API_KEY", TOKEN),
        ])
}

fn mocked(server: &MockServer) -> ApplicationBuilder {
    configure().with_env("POSTMARK_API_URL", server.uri())
}

fn accepted(id: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "To": "receiver@example.com",
        "SubmittedAt": "2026-12-02T07:25:01Z",
        "MessageID": id,
        "ErrorCode": 0,
        "Message": "OK"
    }))
}

async fn bodies(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(|request| serde_json::from_slice(&request.body).ok())
        .collect()
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = configure()
        .with_envs([
            ("POSTMARK_MESSAGE_STREAM_ID", "broadcast"),
            ("POSTMARK_API_URL", "https://proxy.example"),
            ("POSTMARK_TIMEOUT", "5"),
        ])
        .create();

    let section = app.config().section::<PostmarkConfig>().clone();
    let client = section.client_config();

    assert_eq!(section.token, TOKEN);
    assert_eq!(client.message_stream_id.as_deref(), Some("broadcast"));
    assert_eq!(client.base_url, "https://proxy.example");
    assert_eq!(client.timeout.as_secs(), 5);
    assert!(!format!("{section:?}").contains(TOKEN));
}

#[laravel::test]
async fn the_legacy_token_variable_is_a_fallback() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PostmarkServiceProvider);
        })
        .with_env("POSTMARK_TOKEN", "legacy-token")
        .create();

    assert_eq!(app.config().section::<PostmarkConfig>().token, "legacy-token");
}

#[laravel::test]
async fn the_provider_defines_the_postmark_mailer() {
    let app = configure().create();

    assert_eq!(app.config().mail.default, "postmark");
    assert_eq!(app.config().mail.mailers["postmark"].driver(), "postmark");
}

#[laravel::test]
async fn a_send_posts_the_email_to_postmark() -> laravel::Result<()> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/email"))
        .and(header("X-Postmark-Server-Token", TOKEN))
        .and(header("Accept", "application/json"))
        .and(body_json(json!({
            "From": "Acme <sender@example.com>",
            "To": "second@example.com, Taylor <taylor@example.com>",
            "Cc": "cc@example.com",
            "Bcc": "bcc@example.com",
            "Subject": "Welcome",
            "ReplyTo": "reply@example.com",
            "HtmlBody": "<p>Hello <img src=\"cid:logo\"></p>",
            "TextBody": "Hello",
            "Tag": "welcome",
            "Headers": [{ "Name": "X-Entity-Ref-ID", "Value": "42" }],
            "TrackOpens": true,
            "TrackLinks": "HtmlOnly",
            "Metadata": { "campaign": "launch" },
            "Attachments": [
                { "Name": "notes.txt", "Content": "aGVsbG8=", "ContentType": "text/plain" },
                { "Name": "logo.png", "Content": "cG5n", "ContentType": "image/png", "ContentID": "cid:logo" }
            ],
            "MessageStream": "broadcast"
        })))
        .respond_with(accepted("msg-1"))
        .expect(1)
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let sent = app
        .scope(async || {
            mail::to(("taylor@example.com", "Taylor"))
                .cc("cc@example.com")
                .bcc("bcc@example.com")
                .send(
                    Message::new()
                        .subject("Welcome")
                        .reply_to("reply@example.com")
                        .html("<p>Hello <img src=\"cid:logo\"></p>")
                        .text("Hello")
                        .to("second@example.com")
                        .header("X-Entity-Ref-ID", "42")
                        .tag("tag", "welcome")
                        .tag("campaign", "launch")
                        .attach(Attachment::from_bytes("hello", "notes.txt"))
                        .embed("logo", Attachment::from_bytes("png", "logo.png"))
                        .with(MessageStream("broadcast".into()))
                        .with(TrackOpens(true))
                        .with(TrackLinks(laravel_postmark::TrackLinks::HtmlOnly)),
                )
                .await
        })
        .await?;

    assert_eq!(sent.id(), Some("msg-1"));

    Ok(())
}

#[laravel::test]
async fn the_configured_stream_and_the_tag_option_apply() -> laravel::Result<()> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(accepted("msg-2"))
        .mount(&server)
        .await;

    let app = mocked(&server)
        .with_env("POSTMARK_MESSAGE_STREAM_ID", "configured")
        .create();
    app.scope(async || {
        mail::to("a@example.com")
            .send(
                Message::new()
                    .subject("One")
                    .text("1")
                    .tag("tag", "ignored")
                    .with(Tag("explicit".into())),
            )
            .await?;
        mail::to("a@example.com")
            .send(
                Message::new()
                    .subject("Two")
                    .text("2")
                    .with(MessageStream("own".into())),
            )
            .await
            .map(drop)
    })
    .await?;

    let bodies = bodies(&server).await;
    assert_eq!(bodies[0]["MessageStream"], "configured");
    assert_eq!(bodies[0]["Tag"], "explicit");
    assert_eq!(bodies[1]["MessageStream"], "own");

    Ok(())
}

#[laravel::test]
async fn a_named_mailer_can_use_its_own_token_and_stream() -> laravel::Result<()> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("X-Postmark-Server-Token", "other-token"))
        .respond_with(accepted("msg-3"))
        .expect(1)
        .mount(&server)
        .await;

    let url = server.uri();
    let app = configure()
        .with_env("POSTMARK_API_URL", url)
        .with_config(|config, _| {
            config.mail.add_mailer(
                "broadcasts",
                laravel::config::mail::MailerConfig::custom("postmark").settings(
                    PostmarkMailer::new()
                        .token("other-token")
                        .message_stream_id("broadcast"),
                ),
            );
        })
        .create();
    app.scope(async || {
        mail::mailer("broadcasts")
            .to("a@example.com")
            .send(Message::new().subject("Hi").text("Hi"))
            .await
            .map(drop)
    })
    .await?;

    assert_eq!(bodies(&server).await[0]["MessageStream"], "broadcast");

    Ok(())
}

async fn failing_send(status: u16, code: i64) -> (laravel::Error, usize) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "ErrorCode": code, "Message": "no" })))
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let error = app
        .scope(async || {
            mail::to("a@example.com")
                .send(Message::new().subject("Hi").text("Hi"))
                .await
                .map(drop)
        })
        .await
        .unwrap_err();

    (error, server.received_requests().await.unwrap_or_default().len())
}

#[laravel::test]
async fn a_4xx_rejection_carries_the_typed_api_error_and_the_response() {
    let (error, requests) = failing_send(422, 406).await;

    assert_eq!(requests, 1);
    assert!(error.to_string().contains("406"));
    let response = error
        .chain()
        .find_map(|source| source.downcast_ref::<laravel::http::client::Error>())
        .and_then(laravel::http::client::Error::response);
    assert_eq!(response.map(|response| response.status().as_u16()), Some(422));
    assert!(!format!("{error:?}").contains(TOKEN));
}

#[laravel::test]
async fn retryable_statuses_carry_no_permanent_response() {
    for status in [429, 500, 503] {
        let (error, _) = failing_send(status, 0).await;
        let permanent = error
            .chain()
            .filter_map(|source| source.downcast_ref::<laravel::http::client::Error>())
            .any(|source| {
                source
                    .response()
                    .is_some_and(|response| laravel::http::client::is_permanent_status(response.status().as_u16()))
            });

        assert!(!permanent, "status {status} must stay retryable");
    }
}

#[laravel::test]
async fn a_missing_token_fails_without_calling_postmark() {
    let server = MockServer::start().await;
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PostmarkServiceProvider);
        })
        .with_envs([("MAIL_MAILER", "postmark"), ("POSTMARK_API_URL", &server.uri())])
        .create();

    let error = app
        .scope(async || {
            mail::to("a@example.com")
                .send(Message::new().subject("Hi").text("Hi"))
                .await
                .map(drop)
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("POSTMARK_API_KEY"));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[laravel::test]
async fn the_transport_can_be_used_on_its_own() -> laravel::Result<()> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(accepted("msg-4"))
        .mount(&server)
        .await;

    let transport = PostmarkTransport::new(TOKEN)
        .base_url(server.uri())
        .message_stream_id("alt");
    let app = configure().create();
    let sent: SentMessage = app
        .scope(async || {
            let email = mail::render(Message::new().subject("Hi").text("Hi").to("a@example.com"))?;

            transport.send(&email).await
        })
        .await?;

    assert_eq!(sent.id(), Some("msg-4"));
    assert!(!format!("{transport:?}").contains(TOKEN));
    assert_eq!(bodies(&server).await[0]["MessageStream"], "alt");

    Ok(())
}

#[test]
#[allow(deprecated)]
fn the_old_settings_name_is_an_alias_of_the_config_section() {
    let _: Option<laravel_postmark::PostmarkSettings> = None::<PostmarkConfig>;
}
