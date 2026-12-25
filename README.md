# radarr-rs

[![crates.io](https://img.shields.io/crates/v/radarr-cli.svg)](https://crates.io/crates/radarr-cli)
[![docs.rs](https://img.shields.io/docsrs/radarr-core)](https://docs.rs/radarr-core)
[![CI](https://github.com/seferino-fernandez/radarr-rs/actions/workflows/pr-check.yml/badge.svg?branch=main)](https://github.com/seferino-fernandez/radarr-rs/actions/workflows/pr-check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A command-line tool and MCP server for people who run
[Radarr](https://radarr.video). Manage your movie library from the terminal,
with table, JSON or CSV output you can pipe into scripts, or let an LLM client
such as Claude work with it through an MCP server that can be locked to
read-only and asks for confirmation before destructive tools when the client
supports it. Use it where you would otherwise click through the web UI or
hand-write `curl` against the API. Both ship as prebuilt binaries for macOS,
Linux and Windows. Underneath is `radarr-core`, a typed async Rust client you
can use on its own.

![radarr looking up, adding and listing movies, then piping JSON into jq](assets/demo.gif)

**Scope.** Speaks Radarr's v3 API. The MCP server speaks stdio only. The CLI
and MCP server cover a curated set of operations, not every endpoint; the
library's raw request reaches the rest.

radarr-rs is an unofficial project, not affiliated with or endorsed by the
Radarr team.

## Installation

Install prebuilt binaries with Homebrew (macOS and Linux):

```bash
brew install seferino-fernandez/tools/radarr
brew install seferino-fernandez/tools/radarr-mcp
```

Or with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall radarr-cli
cargo binstall radarr-mcp
```

Or build from [crates.io](https://crates.io/):

```bash
cargo install radarr-cli
cargo install radarr-mcp
```

The `radarr-cli` crate installs the `radarr` binary. To use the library, add
`radarr-core = "0.1"` to `[dependencies]`. From a checkout, `just install`
builds and installs both binaries.

## Quick start

Point the CLI at your Radarr and check that it answers:

```shell
export RADARR_BASE_URL=http://localhost:7878
export RADARR_API_KEY=your-api-key   # Radarr: Settings > General > API Key
radarr status
radarr movies list
```

To give Claude Code access to the same server, save the API key to a file and
register `radarr-mcp` with both variables set, read-only to start with:

```shell
claude mcp add radarr \
  -e RADARR_BASE_URL=http://localhost:7878 \
  -e RADARR_API_KEY_FILE=/path/to/radarr-api-key \
  -e RADARR_MCP_READ_ONLY=true \
  -- radarr-mcp
```

Without an API key the server exits at startup. Drop `RADARR_MCP_READ_ONLY` to
allow writes. [MCP server](#mcp-server) covers other clients.

On a system without CA certificates, such as a minimal container, both binaries
fail with `HTTP transport error: TLS handshake failed`, even for an `http://`
URL. Set `SSL_CERT_FILE` to the path of a CA bundle to fix it.

From a checkout, build and test with `just build` and `just test`, and run the
CLI with `cargo run -p radarr-cli -- status`.

## Crates

| Crate            | Description                                                              |
| ---------------- | ------------------------------------------------------------------------ |
| `radarr-core`    | Async Radarr API client library                                          |
| `radarr-catalog` | Internal operation catalogue shared by `radarr-cli` and `radarr-mcp`     |
| `radarr-cli`     | Terminal CLI (`radarr`)                                                  |
| `radarr-mcp`     | MCP server (`radarr-mcp`) for LLM clients                                |

The CLI and the MCP server both depend on the core library, so request, auth,
config, and error handling live in one place, and on the catalogue, so each
operation is declared once and exposed by both:

```text
        radarr-core
          ├── models/  (request and response schemas)
          └── RadarrClient + Config + Error  (typed methods, and a raw request for endpoints without one)
                   |
             radarr-catalog
             (one Operation behind each CLI command and MCP tool)
              /        \
       radarr-cli     radarr-mcp
       (clap CLI)   (rmcp: stdio)
```

## API client

```rust
use radarr_core::prelude::*;

let client = RadarrClient::builder()
    .base_url("http://localhost:7878")
    .api_key(SecretString::from("your-api-key"))
    .build()?;
let status = client.system().status().await?;
let tags: serde_json::Value = client
    .request(Method::GET, ["api", "v3", "tag"])
    .send()
    .await?;
```

`RadarrClient::from_config(&Config::load(ConfigOverrides::default())?)` builds
the client from the same files and `RADARR_*` variables as the CLI.

Every operation is on a borrowed handle such as `client.movies()`,
`client.system()` or `client.commands()`, each in
`crates/radarr-core/src/client/<domain>.rs`; they take the `models` id
newtypes and flag enums such as `DeleteFiles` and `ForceSave`. The
configuration singletons share `client.config()`, keyed by section
(`client.config().get::<Naming>()`), and provider-kind CRUD goes through
`client.providers::<K>()` in `crates/radarr-core/src/providers.rs`.
Everything sends over the private transport in `client/transport.rs`.
`RadarrClient::request` reaches endpoints with no typed method. Models live
under `crates/radarr-core/src/models/` and are hand-maintained code.

## CLI

The `radarr` binary is a noun-verb CLI generated from the operation catalogue:
`radarr <group> <verb>`, such as `radarr movies list` or `radarr settings naming get`.
`radarr --help` lists every group; the [`radarr-cli` README](crates/radarr-cli/README.md)
covers every flag.

- **Verbs:** `list`, `get`, `create`, `update`, `delete`, `bulk-edit`, `bulk-delete`,
  `test`, `test-all`, `schema`, plus domain verbs such as `lookup`, `search`, `grab`,
  `restore`, `cancel`, `retry`, `reorder` and `rename-preview`. The primary id is
  positional (`movies delete 5`); other ids are `--<noun>-id` flags. A group alone
  (`radarr backups`) prints usage and exits 2. `radarr status` is short for
  `radarr system status`.
- **Settings:** Radarr's server configuration is `settings <section> get|set`;
  `config` is reserved for the client's own configuration.
- **Paging:** `movies list`, `history list --movie-id` and `blocklist list --movie-id`
  show every record unless you pass `--page` or `--page-size`. Other paged lists
  default to page 1 and size 50. The maximum page size is 1000. With `-o json`
  or `-o csv`, a non-empty page writes a note to stderr when more records follow.
- **Global options** (before or after the subcommand): `-o/--output table|json|csv`
  (default `table`, piping does not change it), `--config` (`RADARR_CONFIG`),
  `--base-url` (`RADARR_BASE_URL`), `--api-key` (`RADARR_API_KEY`), `-v/-q`, and
  `-y/--yes`.
- **Confirmation:** a destructive command (any delete, `backups restore`,
  `settings host set`, `system restart`, ...) runs with `-y`; otherwise it asks
  `[y/N]` on stderr when stdin is a terminal, aborting with exit 1 on anything but
  `y`/`yes`, and refuses with exit 2 when stdin is not a terminal. Nothing is sent
  until it is confirmed.

### Exit codes

| Code | Meaning                                                                                                |
| ---- | ------------------------------------------------------------------------------------------------------ |
| 0    | Success, including output cut short by a closed pipe (`\| head`)                                       |
| 1    | Runtime error: configuration, network, or an error from Radarr; `system ping` without an ok answer; a declined confirmation |
| 2    | Usage error: an unknown command, flag or argument, an unreadable JSON body, an unsupported `--output`, or a destructive command without `--yes` and without a terminal |
| 3    | A check the command reports failed: a provider `test`/`test-all` with an invalid result, `system health` with errors |
| 4    | Radarr queued the work as a command (`commands rss-sync`, `manual-import commit`, ...); poll it with `commands get <id>` |

An error prints `radarr: <message>`, then each cause once on its own line as
`  caused by: <cause>`. Messages never carry the request URL. For an error
response the message or its cause shows what Radarr said: its own message or, when
it gives none, the whole response body.

### Queued commands

A write that queues a command prints the command as Radarr answered it, then says
how to follow it on stderr and exits 4:

```shell
$ radarr commands rss-sync
+----+---------+--------+---------+---------+----------------------+-------+---------+
| ID | Name    | Status | Result  | Trigger | Queued               | Ended | Message |
+====================================================================================+
| 8  | RssSync | queued | unknown | manual  | 2026-01-14T04:35:00Z |       |         |
+----+---------+--------+---------+---------+----------------------+-------+---------+
radarr: RssSync is queued as command 8; follow it with `radarr commands get 8`
```

### Receipts

A write that Radarr answers with no resource, such as a delete, prints a receipt. In
JSON it is `{"operation": "<subcommand>", "<noun>Ids": [...], "count": <n>}`; table and
CSV use the headers `Operation`, `<Noun> ID`, `Count` with one row per id. A receipt
with no ids (`blocklist clear`) drops the id key and column.

### Shell completions

The `radarr` CLI supports static completions for bash, elvish, fish, nushell,
powershell, and zsh, plus dynamic completions for every shell except nushell.

**Static** - generate a script once and install it where your shell looks for it:

```shell
radarr completions zsh     > ~/.zsh/completions/_radarr
```

```shell
radarr completions bash    | sudo tee /usr/share/bash-completion/completions/radarr
```

```shell
radarr completions fish    > ~/.config/fish/completions/radarr.fish
```

```shell
radarr completions nushell > ~/.config/nushell/completions/radarr.nu
```

**Dynamic** - let the binary drive completions at runtime via the `COMPLETE`
environment variable. Add one line to your shell startup file:

```shell
echo 'source <(COMPLETE=zsh radarr)'  >> ~/.zshrc
```

```shell
echo 'source <(COMPLETE=bash radarr)' >> ~/.bashrc
```

```shell
echo 'COMPLETE=fish radarr | source'  >> ~/.config/fish/completions/radarr.fish
```

### Man pages

The `radarr` CLI generates ROFF man pages for itself and every subcommand into a
directory (created if missing):

```bash
radarr man ~/.local/share/man/man1
```

## MCP server

`radarr-mcp` implements MCP **2026-07-28** (`rmcp 3.x`) and exposes the
operation catalogue as Radarr tools to local LLM clients, such as Claude
Desktop and Claude Code, over stdio. Older clients still negotiate down: the
server accepts every protocol version rmcp knows.

The server exposes 149 tools. Tools that differ only by a noun are merged along
it: provider tools take `kind` (`radarr_list_providers`,
`radarr_bulk_edit_providers`, ...), configuration tools take `section`
(`radarr_get_config`, `radarr_set_config`), history and blocklist lists take an
optional `movie_id`, queue grabs and removals take `ids`, and log files take
`source`. `radarr_add_movie` adds a movie by `tmdb_id`; find the id with
`radarr_lookup_movie`. Use `radarr_browse_filesystem` to find a path on the
Radarr host before adding a root folder, mapping a remote path, or listing
manual imports.

Every tool has a title, a closed input schema (`additionalProperties: false`)
and an output schema. Paged lists take `page` (from 1) and `page_size` (1 to 100,
default 25) and return Radarr's page object, whose items are its `records`. Tools
with a `verbose` argument return compact summaries, a choice of fields as Radarr
sent them, unless it is true. `radarr_bulk_edit_providers` always does, and
`radarr_get_provider_schema` with an `implementation` returns the whole template;
other lists return whole records. Tool results are capped to a configurable byte
budget. The [`radarr-mcp` README](crates/radarr-mcp/README.md#tools) lists every
tool.

Register it with your client as a stdio server. For Claude Desktop
(`claude_desktop_config.json`) or a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "radarr": {
      "command": "radarr-mcp",
      "env": {
        "RADARR_BASE_URL": "http://localhost:7878",
        "RADARR_API_KEY_FILE": "/path/to/radarr-api-key"
      }
    }
  }
}
```

For Claude Code, pass the same variables with `-e`, as in
[Quick start](#quick-start). Prefer `RADARR_API_KEY_FILE` or `config.toml` to
an API key in the client's config.

**Read-only mode**: `radarr-mcp --read-only`, `RADARR_MCP_READ_ONLY=true` or
`[mcp] read_only = true` lists and allows only read-only tools. Any other tool
is refused before its arguments are checked or a request is sent.

**Confirmation**: destructive tools ask the user to confirm through form
elicitation when the client supports it (MCP 2026-07-28 and 2025-06-18
clients). With the default `[mcp] confirm_destructive = "auto"`, clients
without that capability run them directly; `"require"` refuses them instead and
`"off"` never asks.

## Secrets in output

The CLI and the MCP server mask nothing Radarr returns. That includes
secrets: `radarr settings host get` and the `radarr_get_config` tool show
Radarr's API key, its proxy and certificate passwords and its login password
hash. An MCP client sees them too, so connect only clients you would trust with
them.

Radarr itself hides some stored secrets, such as a provider's password or API
key, and returns `********` in their place. Send that back on an update to keep
the stored value.

JSON output, MCP results included, holds the values Radarr sent in the order it sent
them, with its nulls and its `0` ids. Only their spelling can differ: the white space,
an escape in a string (`\u0027` becomes `'`) and a number written in an unusual way
(`8.50` becomes `8.5`, and a whole number past 64 bits loses digits). Of a key that
is there twice, the last one stays.

Neither binary logs the API key it connects with. The MCP server also keeps
request and result payloads out of its log unless `RUST_LOG` asks for them; see
[Logging](#logging).

## Configuration

Both binaries read the same settings. Each one is resolved separately, highest
precedence first: CLI flag, then the `RADARR_*` environment variable, then the
`RADARR_*_FILE` variable (API key only), then `config.toml`, then the built-in
default. Radarr receives the API key as the `X-Api-Key` header.

The config file is the path given by `--config`, else `RADARR_CONFIG`, else
`config.toml` in the platform config directory (`~/.config/radarr/config.toml`
on Linux). A path given with `--config` or `RADARR_CONFIG` must exist and be
readable; only the default file may be missing. See
[`config.toml.example`](config.toml.example) for an annotated copy.

| TOML key                       | Environment variable                | Default                                   |
| ------------------------------ | ----------------------------------- | ----------------------------------------- |
| `base_url`                     | `RADARR_BASE_URL`                   | `http://localhost:7878`                   |
| `api_key`                      | `RADARR_API_KEY`                    | none (required)                           |
| `api_key_file`                 | `RADARR_API_KEY_FILE`               | none                                      |
| `[log] level`                  | `RADARR_LOG_LEVEL`                  | `error` (`radarr`), `info` (`radarr-mcp`) |
| `[http] timeout_secs`          | `RADARR_HTTP_TIMEOUT_SECS`          | `30`                                      |
| `[http] transfer_timeout_secs` | `RADARR_HTTP_TRANSFER_TIMEOUT_SECS` | `300`                                     |
| `[mcp] read_only`              | `RADARR_MCP_READ_ONLY`              | `false`                                   |
| `[mcp] max_response_bytes`     | `RADARR_MCP_MAX_RESPONSE_BYTES`     | `65536` (64 KiB)                          |
| `[mcp] confirm_destructive`    | `RADARR_MCP_CONFIRM_DESTRUCTIVE`    | `auto`                                    |

`api_key` and `api_key_file` are mutually exclusive; the file holds only the key
and is trimmed on read. A layer that is set but blank is an error rather than a
fall-through to a lower layer. `base_url` must be an `http` or `https` URL
without a username or password; a path prefix such as `/radarr` is kept.
`timeout_secs` limits an ordinary request and `transfer_timeout_secs` a
download, an upload or a log-file read; opening a connection is limited to 10
seconds. A key outside this table, or a variable set to an unusable value such
as `RADARR_HTTP_TIMEOUT_SECS=abc`, is an error naming the key or variable.
`confirm_destructive` is `auto` (confirm when the client can, otherwise run),
`require` (confirm, and refuse clients that cannot) or `off`. A `localhost` or
loopback `base_url` bypasses `HTTP_PROXY` and `HTTPS_PROXY`. `[log] level`
applies to both binaries, each with its own default (see [Logging](#logging));
the `[mcp]` keys apply only to the MCP server, and `--read-only` sets
`read_only` from the command line.

## Logging

Both binaries log to stderr and take `-v`/`--verbose` and `-q`/`--quiet`.
`-q` silences logging; each `-v` logs one level more than the binary's default:

| Binary       | Default | `-v`  | `-vv` | `-vvv` | `-vvvv` |
| ------------ | ------- | ----- | ----- | ------ | ------- |
| `radarr`     | error   | warn  | info  | debug  | trace   |
| `radarr-mcp` | info    | debug | trace | trace  | trace   |

Without a flag, the level comes from `RADARR_LOG_LEVEL` or `[log] level`; with
neither, the default applies. An invalid configured level prints one warning
and falls back to that default. Log lines are in colour only when stderr is a
terminal and `NO_COLOR` is unset or empty.

At these levels `radarr` logs `radarr_core` and `radarr_cli` events, and
`radarr-mcp` those of `radarr_core`, `radarr_mcp` and `rmcp`. Setting
`RUST_LOG` overrides all of this (e.g.
`RUST_LOG=radarr_core=trace,reqwest=debug`); a blank value is ignored, and so is
one that does not parse, with a warning. Only
`RUST_LOG` can set the MCP protocol library, `rmcp`, to trace, which logs whole
requests and results, secrets included.

## License

[MIT](LICENSE)