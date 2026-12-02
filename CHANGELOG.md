# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.1] - 2026-12-02

### Changed

- README states that this is a community package, not an official Laravel package, and links to the full list of OzSuite packages.

## [0.1.0] - 2026-12-02

First release.

### Added

- `PostmarkClient`, a framework-independent client for Postmark's `POST /email` (`From`, `To`, `Cc`, `Bcc`,
  `Subject`, `TextBody`, `HtmlBody`, `ReplyTo`, `Headers`, `Tag`, `Metadata`, `MessageStream`, `TrackOpens`,
  `TrackLinks`, `Attachments` with `ContentID` for inline files) authenticated with `X-Postmark-Server-Token`.
- Typed errors: `ApiError` with the HTTP status and a typed `ErrorCode` (300 invalid email, 406 inactive recipient,
  10 invalid token and the other documented sending codes), `Error::is_permanent()` for retry decisions.
- `laravel` feature (default): the `postmark` mail driver (`PostmarkTransport`), the `PostmarkSettings` config section
  (`POSTMARK_API_KEY`, `POSTMARK_TOKEN`, `POSTMARK_MESSAGE_STREAM_ID`, `POSTMARK_API_URL`, `POSTMARK_TIMEOUT`), the
  `PostmarkServiceProvider` that also defines the `postmark` mailer, per-mailer settings (`PostmarkMailer`) and
  per-message options (`MessageStream`, `Tag`, `TrackOpens`, `TrackLinks`).
- A 4xx answer other than 408, 409 and 429 fails a queued email without retries.
