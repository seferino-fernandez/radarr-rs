# radarr-core

Async Rust client library for the [Radarr](https://radarr.video) API (v3).

It powers the `radarr-cli` terminal app and the `radarr-mcp` Model Context
Protocol server.

Choose [`RadarrClient`] for common operations with one crate-level [`Error`]
type. Build one with [`RadarrClient::builder`], or with
[`RadarrClient::from_config`] from a [`Config`] loaded from a file and the
environment. Build a raw [`Request`] with [`RadarrClient::request`] when an
endpoint has no typed method; request and response schemas live in
[`models`]. [`prelude`] re-exports the names most programs need.

## Installation

```toml
[dependencies]
radarr-core = "0.1"
```

## Quick start

```rust
use radarr_core::{Method, RadarrClient, SecretString};

let client = RadarrClient::builder()
    .base_url("http://localhost:7878")
    .api_key(SecretString::from("test-key"))
    .build()?;

let _request = client.request(Method::GET, ["api", "v3", "movie"]);
# Ok::<(), radarr_core::Error>(())
```

A caller that already has a `reqwest::Client` passes it with
[`RadarrClientBuilder::http_client`]; it must not follow redirects.

## Errors and cancellation

**Errors.** Every fallible [`RadarrClient`] operation returns [`Result`].

- [`Error::Http`]: the request could not be sent or its body could not be
  read, for example because of a refused connection or a TLS or DNS failure.
  The request URL is removed and the cause is kept as its source.
- [`Error::Timeout`]: a time limit ran out; its [`TimeoutKind`] says whether
  that was opening the connection, an ordinary request or a transfer (a
  download, an upload or a log-file read).
- [`Error::Redirected`]: a 3xx response, which is never followed so the API
  key stays with the configured origin. Carries the `Location` target without
  its userinfo, query string or fragment; point `base_url` at the final URL.
- [`Error::Authentication`]: HTTP 401; check the API key.
- [`Error::Forbidden`]: HTTP 403.
- [`Error::NotFound`]: a typed by-id request returned HTTP 404, naming the
  resource kind and requested id.
- [`Error::Api`]: any other non-success HTTP status, carrying its response.
- [`Error::RateLimited`]: HTTP 429, with a `Duration` in `retry_after`, read from
  `Retry-After` as delta-seconds or an HTTP date (a past date gives zero),
  falling back to 60 seconds when the header is missing or unreadable.
- [`Error::Deserialization`]: a response body could not be decoded into the
  expected type. Names the typed method's route (`"raw request"` for [`RadarrClient::request`])
  and keeps a [`DeserializationError`] as its source: serde's category,
  position and expected type, never a value from the body.
- [`Error::Refused`]: a provider create held `********`, which Radarr returns
  in place of a stored secret. Names the fields; nothing was sent.
- [`Error::InvalidInput`]: input rejected locally before the request it
  guards is sent, naming the field; some methods read the current resource
  before rejecting the input.
- [`Error::Cancelled`]: the token given to
  [`RadarrClient::with_cancellation`] was cancelled before the request was sent.
- [`Error::Unmatched`]: Radarr answered without the one item that was asked for.
  No method of this crate returns it; it is for callers that need one item from
  an answer.

[`Error::response`] is the unsuccessful response behind any of these, an
[`ApiError`]: `status()` and `message()` return its status and its body as
Radarr sent them, with bytes that are not UTF-8 replaced. A body can echo submitted secrets, and a redirect's its
whole target.

Method-specific errors, such as [`Error::PartialBulkDelete`], are documented
on the method. [`RadarrClientBuilder::build`] documents
[`Error::MissingApiKey`] and [`Error::Config`] (a [`ConfigError`]) from
client construction.

A variant's `Display` either includes its inner error or exposes it as
`source()`, never both, so a cause chain prints each cause once.
[`Error::public_message`] is the text to show a user or an MCP client: it
names a transport failure's cause when it is a known one ("connection
refused", "connection closed early") and never holds the request URL or serde
text. For an [`Error::Api`] it holds Radarr's own message, or the whole body
when that has none; the other errors with a response keep it as their
`source()`. [`Error::outcome_unknown`] is true when a failed request
may still have reached Radarr (a request or transfer timeout, or a transport
failure after connecting).

**Cancellation.** Every async method is cancel-safe in the same way:
dropping its future abandons local response handling. A read can be
retried. A mutating request may already have been applied by Radarr, so read
the resource back before retrying.

[`RadarrClient::with_cancellation`] stops without abandoning a request: once its
token is cancelled, a request already sent runs to its end and no further one is
sent. A method that reads before it writes stops between them with
[`Error::Cancelled`]. A bulk delete of movie files that already deleted some
returns [`Error::PartialBulkDelete`] instead, with `Error::Cancelled` as its
source.

## Modules

- [`client`] provides the ergonomic [`RadarrClient`], its query and result
  types, and I/O-free log-viewing helpers.
- [`config`] defines the connection settings and, with the `config` feature,
  their layered loader; [`env`] supplies the environment it reads.
- [`error`] defines [`Error`] and the types its variants carry.
- [`models`] contains request and response data structures.
- [`prelude`] re-exports [`RadarrClient`], [`Method`], [`Result`], [`Error`],
  [`models`] and [`SecretString`] for a glob import.
- [`providers`] provides typed operations shared by the five provider kinds,
  reached through [`RadarrClient::providers`].
- [`SecretString`] (from `secrecy`) keeps the API key out of debug output and
  zeroes it on drop.
- `testing`, with the `test-util` feature, provides `InMemory`, a transport
  that records each request and answers from canned responses keyed by method
  and route template, for tests without a server. Build a client on it with
  `RadarrClient::builder().transport(..)`.

## Structure

- **`RadarrClient`** is the only request path.
  - Every operation goes through a borrowed handle, one per domain in
    `src/client/<domain>.rs`: `client.movies()`, `movie_files()`,
    `collections()`, `queue()`, `history()`, `blocklist()`, `wanted()`,
    `calendar()`, `releases()`, `parse()`, `manual_import()`, `tags()`,
    `auto_tagging()`, `quality_profiles()`, `quality_definitions()`,
    `custom_formats()`, `delay_profiles()`, `release_profiles()`,
    `languages()`, `indexer_flags()`, `root_folders()`,
    `remote_path_mappings()`, `exclusions()`, `import_list_movies()`,
    `config()`, `filesystem()`, `system()`, `commands()`, `backups()` and
    `logs()`. For example, `client.movies().get(MovieId::try_from(7)?).await?`
    reads one movie. Ids are the `models` id newtypes and flags are enums such
    as `DeleteFiles` and `ForceSave`.
  - Plain CRUD sets (tags, auto-tagging rules, quality, delay and release
    profiles, custom formats, root folders, remote path mappings and
    exclusions) share the generic `Resources<R>` handle
    (`client.resources::<R>()`); root folders have no `update`.
  - The configuration singletons share one handle keyed by section type:
    `client.config().get::<Naming>()` and `client.config().set::<Naming>(cfg)`,
    with the sections in `radarr_core::client::config`.
  - Provider operations go through `client.providers::<K>()` in
    `src/providers.rs`, with `K` from
    `radarr_core::providers::{Indexer, DownloadClient, ImportList, Notification, Metadata}`.
    For example, `client.providers::<Indexer>().list().await?` lists indexers.
    Bulk edit and delete are available only for indexers, download clients and
    import lists.
  - Every method builds a request description (method, route template such
    as `/api/v3/movie/{id}`, path segments, query pairs in order and JSON
    body) without any I/O, then sends it through one private transport
    (`src/client/transport.rs`),
    which owns the API key (`X-Api-Key`), User-Agent, the validated
    [`BaseUrl`], timeouts, rate limiting (HTTP 429 and `Retry-After`, as
    seconds or an HTTP date), error mapping and decoding. Each send runs in a
    `radarr_request` tracing span carrying the method and route, with one
    debug event giving the status or error and `elapsed_ms`; the URL, query
    and body are never logged.
  - An endpoint without a typed method is reached through a raw `Request`:
    `client.request(Method::GET, ["api", "v3", "movie"])`, then `.segment()`,
    `.query()`, `.json()` and `.send()`, or `.write_to(writer)` to stream a
    download. Each path segment is percent-encoded, so `"a/b"` is one segment.
    It shares all of the transport's behaviour; a path segment that is empty,
    `.` or `..`, or that holds a tab or line break, is `Error::InvalidInput`.
- **`Received`**: what a method returns for a resource Radarr sent. It derefs to
  the model; `into_inner()` takes the model out, to change it and send it back,
  and `json()` is the text the resource came from, which it also serializes as.
  A list is a `Vec` of them, a page one `Received<Page<T>>`.
- **`models`**: request and response types, re-exported as
  `radarr_core::models`. Every model keeps fields it doesn't know in a flattened
  `extra` map, so a GET-then-PUT round trip doesn't drop them.
- **`Config`**: layered loading, in order: CLI flag, then `RADARR_*` env,
  then `RADARR_*_FILE` secret files, then `config.toml`, then defaults. A config
  file named by an override or `RADARR_CONFIG` must be readable; the default one
  may be missing. Loading sits behind
  the default `config` feature, which pulls in `toml` and `dirs`; without it a
  `Config` is built by hand. The API key is a `secrecy::SecretString`.
- **`Error`**: one non-exhaustive crate-level error type covering transport
  failures and timeouts, 401/403, other API failures, typed by-id `NotFound`,
  `Refused` for a provider create holding `********`, `Deserialization` naming the
  route without body values, rate limiting (HTTP 429) with a `Duration`,
  typed `Config` errors, and `InvalidInput` naming the field.

## Example

```rust,no_run
use radarr_core::{Config, ConfigOverrides, RadarrClient};

# async fn run() -> radarr_core::Result<()> {
let config = Config::load(ConfigOverrides::default())?;
let client = RadarrClient::from_config(&config)?;

let status = client.system().status().await?;
println!("{:?}", status.version);

for movie in client.movies().list(Default::default()).await? {
    println!("{:?}", movie.title);
}
# Ok(())
# }
```

Set the API key via `RADARR_API_KEY`, `RADARR_API_KEY_FILE`, or `api_key` in
`config.toml`.

## License

[MIT](https://github.com/seferino-fernandez/radarr-rs/blob/main/LICENSE)

[`RadarrClient`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html
[`Error`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html
[`RadarrClient::builder`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html#method.builder
[`RadarrClient::from_config`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html#method.from_config
[`Config`]: https://docs.rs/radarr-core/latest/radarr_core/config/struct.Config.html
[`Request`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.Request.html
[`RadarrClient::request`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html#method.request
[`models`]: https://docs.rs/radarr-core/latest/radarr_core/models/index.html
[`prelude`]: https://docs.rs/radarr-core/latest/radarr_core/prelude/index.html
[`RadarrClientBuilder::http_client`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClientBuilder.html#method.http_client
[`Result`]: https://docs.rs/radarr-core/latest/radarr_core/error/type.Result.html
[`Error::Http`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Http
[`Error::Timeout`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Timeout
[`TimeoutKind`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.TimeoutKind.html
[`Error::Redirected`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Redirected
[`Error::Authentication`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Authentication
[`Error::Forbidden`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Forbidden
[`Error::NotFound`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.NotFound
[`Error::Api`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Api
[`ApiError`]: https://docs.rs/radarr-core/latest/radarr_core/error/struct.ApiError.html
[`Error::RateLimited`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.RateLimited
[`Error::Deserialization`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Deserialization
[`DeserializationError`]: https://docs.rs/radarr-core/latest/radarr_core/error/struct.DeserializationError.html
[`Error::Refused`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Refused
[`Error::InvalidInput`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.InvalidInput
[`Error::Cancelled`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Cancelled
[`RadarrClient::with_cancellation`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html#method.with_cancellation
[`Error::Unmatched`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Unmatched
[`Error::PartialBulkDelete`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.PartialBulkDelete
[`RadarrClientBuilder::build`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClientBuilder.html#method.build
[`Error::MissingApiKey`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.MissingApiKey
[`Error::Config`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#variant.Config
[`ConfigError`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.ConfigError.html
[`Error::response`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#method.response
[`Error::public_message`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#method.public_message
[`Error::outcome_unknown`]: https://docs.rs/radarr-core/latest/radarr_core/error/enum.Error.html#method.outcome_unknown
[`client`]: https://docs.rs/radarr-core/latest/radarr_core/client/index.html
[`config`]: https://docs.rs/radarr-core/latest/radarr_core/config/index.html
[`env`]: https://docs.rs/radarr-core/latest/radarr_core/env/index.html
[`error`]: https://docs.rs/radarr-core/latest/radarr_core/error/index.html
[`Method`]: https://docs.rs/radarr-core/latest/radarr_core/struct.Method.html
[`SecretString`]: https://docs.rs/radarr-core/latest/radarr_core/type.SecretString.html
[`providers`]: https://docs.rs/radarr-core/latest/radarr_core/providers/index.html
[`RadarrClient::providers`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.RadarrClient.html#method.providers
[`BaseUrl`]: https://docs.rs/radarr-core/latest/radarr_core/client/struct.BaseUrl.html
