//! Sends one email through the `postmark` mailer.
//!
//! ```shell
//! POSTMARK_API_KEY=... MAIL_FROM_ADDRESS=you@your-domain.com cargo run --example mail -- someone@example.com
//! ```
//!
//! In a real application the provider is registered in `src/app.rs` and mail is sent from handlers or jobs; this
//! example boots a minimal application with `MAIL_MAILER=postmark` and sends one email directly.

use laravel::Application;
use laravel::mail::{self, Message};
use laravel_postmark::PostmarkServiceProvider;
use laravel_postmark::options::{MessageStream, TrackOpens};

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let recipient = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "someone@example.com".to_owned());

    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(PostmarkServiceProvider);
        })
        .with_env("MAIL_MAILER", "postmark")
        .create();

    app.scope(async || {
        mail::to(recipient.as_str())
            .send(
                Message::new()
                    .subject("Hello from Postmark")
                    .html("<p>Sent with <b>laravel-postmark</b>.</p>")
                    .text("Sent with laravel-postmark.")
                    .tag("tag", "welcome")
                    .tag("campaign", "launch")
                    .with(MessageStream("outbound".into()))
                    .with(TrackOpens(true)),
            )
            .await
    })
    .await?;

    println!("Email sent.");

    Ok(())
}
