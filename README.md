# laravel-postmark

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Postmark mail transport for [Laravel Rust](https://laravel.com/rust), with a standalone Postmark email API client you
can use without the framework. It is the counterpart of the `postmark` mailer that PHP Laravel ships through
[`symfony/postmark-mailer`](https://github.com/symfony/postmark-mailer).

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is pre-1.0 and its API may change. All framework code in this
> crate lives in the `integration` module behind the `laravel` feature, so a framework change only touches that
> layer. The core client does not depend on the framework.

## Installation

```shell
cargo add laravel-postmark
```

Use only the client, without Laravel Rust:

```shell
cargo add laravel-postmark --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_postmark::PostmarkServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(PostmarkServiceProvider);
})
```

The provider registers the `postmark` config section, a mailer named `postmark` (unless you define one yourself) and
the `postmark` mail driver. Select it like in PHP Laravel:

```dotenv
MAIL_MAILER=postmark
POSTMARK_API_KEY=your-server-token
MAIL_FROM_ADDRESS=hello@your-domain.com
```

Or pick it for a single send with `mail::mailer("postmark")`. It also works inside a `failover` mailer.

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `POSTMARK_API_KEY` | empty | Postmark server token. Current Laravel skeletons use this name (`services.postmark.key`). |
| `POSTMARK_TOKEN` | empty | Older name (`services.postmark.token`), used when `POSTMARK_API_KEY` is not set. |
| `POSTMARK_MESSAGE_STREAM_ID` | none | Message stream for every email. Postmark uses `outbound` when unset. |
| `POSTMARK_API_URL` | `https://api.postmarkapp.com` | API origin, for proxies and tests. |
| `POSTMARK_TIMEOUT` | `30` | Request timeout in seconds. |

A second Postmark server or stream can get its own mailer:

```rust
use laravel::config::mail::MailerConfig;
use laravel_postmark::PostmarkMailer;

config.mail.add_mailer(
    "postmark-broadcasts",
    MailerConfig::custom("postmark").settings(PostmarkMailer::new().message_stream_id("broadcast")),
);
```

The server token is never logged, never part of an error and redacted from `Debug` output.

## Sending

```rust
use laravel::mail::{self, Attachment, Message};
use laravel_postmark::options::{MessageStream, TrackLinks, TrackOpens};

mail::to(("taylor@example.com", "Taylor"))
    .cc("team@example.com")
    .send(
        Message::new()
            .subject("Welcome")
            .html(r#"<p>Hello <img src="cid:logo"></p>"#)
            .text("Hello")
            .header("X-Entity-Ref-ID", "42")
            .tag("tag", "welcome")        // Postmark's single Tag
            .tag("campaign", "launch")    // every other tag becomes Metadata
            .attach(Attachment::from_path("storage/app/terms.pdf"))
            .embed("logo", Attachment::from_path("public/logo.png"))
            .with(MessageStream("outbound".into()))
            .with(TrackOpens(true))
            .with(TrackLinks(laravel_postmark::TrackLinks::HtmlAndText)),
    )
    .await?;
```

The provider message id is returned in `SentMessage::id()`.

| Framework `Email` | Postmark field |
| --- | --- |
| from, to, cc, bcc, reply-to (with display names) | `From`, `To`, `Cc`, `Bcc`, `ReplyTo` |
| subject, text, html | `Subject`, `TextBody`, `HtmlBody` |
| headers | `Headers` |
| tag named `tag` (or the `Tag` option) | `Tag` |
| other tags | `Metadata` |
| attachments | `Attachments` |
| inline attachments (`embed`) | `Attachments` with `ContentID: cid:<id>` |
| `MessageStream`, `TrackOpens`, `TrackLinks` options | `MessageStream`, `TrackOpens`, `TrackLinks` |

## Errors and retries

Postmark's `ErrorCode` values become the typed `ErrorCode` enum (`InvalidEmailRequest` for 300, `InactiveRecipient`
for 406, `InvalidApiToken` for 10, and so on). A 4xx answer other than 408, 409 and 429 carries the HTTP response in
its error chain, so Laravel Rust fails a queued email at once instead of retrying it. Timeouts, rate limits and 5xx
answers are retried by the queue. Find the typed error in the chain:

```rust
let api = error.chain().find_map(|source| source.downcast_ref::<laravel_postmark::ApiError>());
```

## Without Laravel

```rust
use laravel_postmark::{PostmarkClient, ClientConfig, SendEmail};

let client = PostmarkClient::new(ClientConfig::new("server-token"))?;
let sent = client
    .send(&SendEmail::new("sender@example.com", "receiver@example.com").subject("Hi").text_body("Hello"))
    .await?;
println!("{}", sent.message_id);
```

## Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `laravel` | yes | Config section, service provider, `PostmarkTransport`, per-message options. |

## Testing

Tests run against a local `wiremock` server and never reach Postmark: `cargo test` and
`cargo test --no-default-features`. In your application, `laravel::mail::fake()` records email without sending it, and
`laravel::http::client::fake()` answers the transport's requests (it sends through the framework's HTTP client).

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-postmark-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE).
