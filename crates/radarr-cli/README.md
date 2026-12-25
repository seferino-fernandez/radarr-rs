# radarr-cli

Terminal CLI for the Radarr API, built on [radarr-core](https://docs.rs/radarr-core).

## Installation

```bash
brew install seferino-fernandez/tools/radarr   # macOS and Linux
cargo binstall radarr-cli                      # prebuilt binary
cargo install radarr-cli                       # from source
```

## Build

```shell
cargo build --release -p radarr-cli
```

The binary is written to `target/release/radarr`. Add it to your `PATH` or invoke it directly.

## Commands

The command tree is generated from the operation catalogue (`radarr-catalog`), so
the CLI and the MCP server expose the same operations. Commands are noun-verb:
a plural kebab-case group, then a verb.

```shell
radarr movies list
radarr movies get 5
radarr settings naming get
radarr indexers test-all
```

- **Standard verbs:** `list`, `get`, `create`, `update`, `delete`, `bulk-edit`,
  `bulk-delete`, `test`, `test-all`, `schema`.
- **Domain verbs** name actions that are none of those, such as `lookup`,
  `search`, `grab`, `restore`, `cancel`, `retry`, `reorder`, `rename-preview`,
  `set-monitored` and the queued commands (`commands search-movies`,
  `refresh`, `rescan`, `rename`, `rss-sync`, `run`).
- **IDs:** the primary id is positional (`movies delete 5`); other ids are
  `--<noun>-id` flags (`--movie-id`, `--quality-profile-id`), and many ids are a
  comma-separated `--ids 5,9`.
- **Groups need a verb:** `radarr backups` alone prints usage and exits 2.
- **Settings:** Radarr's server configuration lives under `settings <section>
  get|set` (`naming`, `media-management`, `indexer`, `download-client`,
  `import-list`, `metadata`, `host`, `ui`), plus `settings naming examples`.
  `config` is reserved for the client's own configuration.
- **Shortcut:** `radarr status` runs `radarr system status`.
- **Paging:** `movies list`, `history list --movie-id` and `blocklist list --movie-id`
  show every record unless you pass `--page` or `--page-size`. Other paged lists
  default to page 1 and size 50. The maximum page size is 1000. With `-o json`
  or `-o csv`, a non-empty page writes a note to stderr when more records follow.
- **JSON bodies:** `create`, `update`, `set` and the bulk writes that take a body
  read it with `--file <PATH>`, or `--file -` for stdin. The body is read and
  checked before any configuration is loaded or request sent, and an unusable
  body exits 2 without quoting it. `update` and `set` replace the whole
  resource: fetch it with `-o json`, edit it, send it back.

```shell
radarr movies lookup 'The Matrix'
radarr movies create --tmdb-id 603 --quality-profile-id 1 --root-folder-path /movies --monitored
radarr -o json settings naming get > naming.json
radarr settings naming set --file naming.json
```

To create a provider, save the template of its implementation, fill it in and
send it. `schema --implementation <X>` shows that one template; without the flag
`schema` lists every template. A name Radarr does not know exits 1 and lists the
known ones.

```shell
radarr -o json indexers schema --implementation Newznab > indexer.json
# set the name, the address and the API key in indexer.json
radarr indexers create --file indexer.json
```

Output shows what Radarr returned, secrets included. Radarr returns `********`
in place of a provider's stored password or API key. A create that still holds
`********` is refused before any request. To update a provider, leave
`********` in place to keep the stored value.

`radarr <group> <verb> --help` documents every flag; the main commands end
their long help with examples.

## Global options

| Option                     | Meaning                                                                      |
| -------------------------- | ---------------------------------------------------------------------------- |
| `-o/--output table\|json\|csv` | Output format, `table` by default; piping does not change it.            |
| `--config <PATH>`          | Config file (`RADARR_CONFIG`).                                               |
| `--base-url <URL>`         | Radarr base URL (`RADARR_BASE_URL`).                                         |
| `--api-key <KEY>`          | API key (`RADARR_API_KEY`); prefer the variable or `RADARR_API_KEY_FILE`.    |
| `-v/-q`                    | Log level; see [Logging](https://github.com/seferino-fernandez/radarr-rs/blob/main/README.md#logging). |
| `-y/--yes`                 | Run destructive commands without asking.                                     |

Global options are accepted before or after the subcommand.

## Destructive commands

Commands whose catalogue policy is destructive (deletes, `movies bulk-edit`,
`backups restore`, `settings host set`, `system restart`/`shutdown`,
`commands run`, `manual-import commit`, ...) pass a confirmation gate before
any request:

- with `-y/--yes`, they run;
- with a terminal on stdin, they ask on stderr, such as
  `Delete movie 5 and its files? [y/N] `; anything but `y` or `yes` aborts
  with exit 1 and sends nothing;
- without a terminal, they refuse with exit 2 and a message naming `--yes`.

## Output formats

Every result is written as its catalogue view says: a table
of columns, a card of fields (`Field | Value`), a receipt, plain text, or JSON.
Tables show booleans as `Yes`/`No`, never print JSON in a cell, are drawn at
full width when stdout is not a terminal and cut to one line per row (`…`)
inside one. CSV uses the wire keys as headers and keeps `true`/`false`. A view
with no tabular form (`auto-tagging schema`, `custom-formats schema`,
`quality-profiles schema`, `filesystem browse`, `parse title`) prints JSON;
asking it for `-o table` or `-o csv` explicitly exits 2 before any request.
`logs file`
prints the log text as is, or JSON with `-o json`; it has no CSV form.
With `-o json`, a result is the JSON Radarr sent, except for a receipt, a `ping` and
the result of a provider `test`, which are made here. A list shown whole is an array.
A page is an object with `records`, `page`, `pageSize` and `totalRecords`. Radarr
returns `movies list`, `history list --movie-id` and `blocklist list --movie-id`
only whole, so their pages are cut out here and have those keys and no others.
`test-all` adds each provider's name to its result.
On a terminal, a control character in a table shows as its escape, such as
`\u{1b}`.
`backups restore` and `backups upload-restore` write a reminder to restart
Radarr to stderr after the result.

```shell
radarr -o json movies list | jq '.[] | {id, title}'
radarr -o csv movies list > movies.csv
```

Writes that Radarr answers with no resource print a receipt:
`{"operation", "<noun>Ids", "count"}` in JSON, and the headers `Operation`,
`<Noun> ID`, `Count` with one row per id in a table or CSV. A write that queues a
command prints the command and exits 4; a provider `test`/`test-all` that fails,
or `system health` with an error, exits 3 after printing its result. `system ping`
exits 1 after printing its result unless the status is `ok`.

## Exit codes

`radarr` exits 0 on success (output cut short by a closed pipe included), 1 on
a runtime error, 2 on a usage error, 3 when a check it reports failed and 4
when Radarr only queued the work. The [exit codes](https://github.com/seferino-fernandez/radarr-rs/blob/main/README.md#exit-codes)
table in the repository README says which failures fall under each code.

## Configuration

Config file default location: `~/.config/radarr/config.toml`
(override with `--config <PATH>` or `RADARR_CONFIG`). The default file may be
missing; a file you name must exist and be readable.

Resolution precedence (highest first): CLI flag, then `RADARR_*` env, then `RADARR_*_FILE` env, then `config.toml`, then built-in defaults.

| Flag / Env                      | Description                                           |
| ------------------------------- | ----------------------------------------------------- |
| `--base-url` / `RADARR_BASE_URL` | Upstream API base URL.                                |
| `--api-key` / `RADARR_API_KEY`   | API key sent as the `X-Api-Key` header.               |
| `RADARR_API_KEY_FILE`            | Path to a file containing the API key.                |
| `--config` / `RADARR_CONFIG`     | Path to `config.toml`.                                |
| `RADARR_LOG_LEVEL`               | Log level without `-v`/`-q`: `trace`, `debug`, `info`, `warn`, `error`, `off`. |

Prefer `RADARR_API_KEY` or config over `--api-key` to avoid exposing the key in
process listings (e.g. `ps`).

See [config.toml.example](https://github.com/seferino-fernandez/radarr-rs/blob/main/config.toml.example) for all fields and defaults.
