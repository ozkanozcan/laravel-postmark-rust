use ::laravel::config::mail::MailerConfig;
use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::{PostmarkMailer, PostmarkSettings};
use crate::integration::transport::PostmarkTransport;

/// The mail driver name, as in PHP Laravel's `'transport' => 'postmark'`.
const DRIVER: &str = "postmark";

/// Registers the `postmark` config section, a `postmark` mailer and the `postmark` mail driver.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_postmark::PostmarkServiceProvider);
/// })
/// ```
///
/// Then set `MAIL_MAILER=postmark` and `POSTMARK_API_KEY`, or pick it per send with `mail::mailer("postmark")`.
/// The provider only adds the `postmark` mailer when the application has not defined one itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct PostmarkServiceProvider;

impl ServiceProvider for PostmarkServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);

        if !config.mail.mailers.contains_key(DRIVER) {
            config.mail.add_mailer(DRIVER, MailerConfig::custom(DRIVER));
        }
    }

    fn register(&self, app: &mut Registrar) {
        app.mail().extend(DRIVER, async |app, definition| {
            let mut settings = app.config().section::<PostmarkSettings>().client_config();
            if let Ok(mailer) = definition.settings::<PostmarkMailer>() {
                if let Some(token) = &mailer.token {
                    settings.token.clone_from(token);
                }
                if let Some(stream) = &mailer.message_stream_id {
                    settings.message_stream_id = Some(stream.clone());
                }
            }

            Ok(PostmarkTransport::from_config(&settings))
        });
    }
}
