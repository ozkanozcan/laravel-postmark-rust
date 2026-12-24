# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.2.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.2.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.2.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.2.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.2.0] - 2026-12-02

### Changed

- The config section is now `PostmarkConfig`, like the `<X>Config` section of the other OzSuite crates.
  `PostmarkSettings` stays as a `#[deprecated]` type alias.
- **Breaking (core):** the framework-independent client settings type, formerly `PostmarkConfig`, is now `ClientConfig`
  (the name the other OzSuite crates use), because `PostmarkConfig` now names the config section. Replace
  `PostmarkConfig::new(token)` with `ClientConfig::new(token)` in code that builds a `PostmarkClient` by hand.
  This release should be versioned 0.2.0.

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
