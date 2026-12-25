# radarr-mcp

MCP server exposing the Radarr API as tools for LLM clients.

Built on [rmcp](https://docs.rs/rmcp) 3.x and [radarr-core](https://docs.rs/radarr-core).

Implements the MCP [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28)
specification, and negotiates down to every earlier version `rmcp` supports.

## Installation

```bash
brew install seferino-fernandez/tools/radarr-mcp   # macOS and Linux
cargo binstall radarr-mcp                          # prebuilt binary
cargo install radarr-mcp                           # from source
```

## Transport

`radarr-mcp` speaks MCP over stdio. An MCP client such as Claude Desktop or
Claude Code launches it as a subprocess and exchanges JSON-RPC messages on its
stdin and stdout; logs go to stderr.

### Destructive-tool confirmation

MCP 2026-07-28 and 2025-06-18 clients advertising form elicitation receive an
interactive confirmation before destructive tools run. For 2026-07-28 clients,
confirmations use a stateless sealed multi-round-trip state bound to the tool
and its arguments, expiring after 300 seconds and usable once (a declined
prompt can still be confirmed); for 2025-06-18 clients, the server sends a
synchronous `elicitation/create` request with a 300-second timeout.
`[mcp] confirm_destructive` (or `RADARR_MCP_CONFIRM_DESTRUCTIVE`) chooses what
happens:

| Value             | Client can confirm | Client cannot confirm                              |
| ----------------- | ------------------ | -------------------------------------------------- |
| `auto` (default)  | asks first         | runs the tool                                      |
| `require`         | asks first         | refuses with a `confirmation_required` tool error  |
| `off`             | runs the tool      | runs the tool                                      |

The form asks what the call is about to do: the ids it acts on and what its
arguments will do, the ones left out included. A blank line follows, then the
tool name and the arguments the client sent, as one line of JSON in the order
sent, with no value changed or shortened:

```text
Remove queue item 5 and delete its download from the download client?

radarr_remove_queue_items {"ids":[5]}
```

The arguments can hold secrets the agent submitted. The message goes to the
client only and is not logged, except by `RUST_LOG=rmcp=trace` (see
[Logging verbosity](#logging-verbosity)). A confirmation that could not be asked
is logged as a warning with its cause.

Every call is checked in the same order before anything runs: the read-only
gate, unknown argument keys, argument decoding, then what the tool itself
refuses, such as a manual import without files. A call that fails a check never
prompts and never spends a confirmation. An argument it cannot use is an
`invalid_arguments` tool error naming the field and, where it is known, what was
expected, never the value sent.

A call the client cancels sends nothing more: not its first request, even if the
open form is accepted afterwards, nor the change after a lookup, nor the deletes
left when files of several movies are deleted. A request already sent runs to
its end. A cancelled call gets no reply, so list to see what it changed.

### Errors and large results

A failed call is a tool error with the error's public message and, for an error
response from Radarr, what Radarr said: `field: reason` for each field it
refused, else its `message`, `detail`, `error` or `title` text, else the whole
response body. A failed connection names its cause. It never carries a whole
cause chain. A 404 on a tool that takes an id
starts with `not_found:` and names the tool that lists valid ids, if there is
one.

A result larger than `max_response_bytes` (default 65536, measured over the whole
result) becomes a tool error that fits the limit:

- A read becomes `response_too_large` with both sizes, and names the arguments
  that narrow it, if the tool takes any: a smaller `page_size` or `tail`,
  `all: false`, `verbose: false`, fewer ids or files, or a filter such as
  `movie_id`.
- A change that succeeded becomes `response_too_large` and says that the change
  was applied and must not be repeated, with both sizes and the tool that shows
  the result, if there is one. A provider test says instead that the test ran.
- An error keeps the start of its text and ends with `[cut]`.

A very small limit gets a shorter message, and one near the smallest possible
result, a 53-byte error without content, gets no message.

A configuration error at startup prints one `radarr-mcp: <message>` line to
stderr and exits with status 1.

### Read-only mode

Enable `--read-only`, `RADARR_MCP_READ_ONLY=true`, or `[mcp] read_only = true`
to expose only explicitly read-only tools and refuse calls to tools that modify
Radarr before confirmation or upstream requests. The flag overrides the env var,
which overrides the config file; the default is `false`.

## Quick start

```shell
RADARR_BASE_URL=http://localhost:7878 RADARR_API_KEY=your-api-key radarr-mcp
```

Register it with an MCP client by command, for example:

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

Use `radarr_browse_filesystem` to find a path on the Radarr host before adding a root folder, mapping a remote path, or listing manual imports.

## Tools

Every tool comes from the shared operation catalogue. Titles are sentence case,
annotations come from each operation's safety policy, and every tool advertises
an output schema. Tools with a `verbose` argument return compact summaries, a
choice of fields as Radarr sent them, unless it is true. `radarr_bulk_edit_providers` always does, and
`radarr_get_provider_schema` with an `implementation` returns the whole template;
other lists return whole records. Paged lists take `page` (from 1) and `page_size`
(1 to 100, default 25), and return Radarr's page object: `records`, `page`,
`pageSize`, `totalRecords` and whatever else it sends. `radarr_list_exclusions`
with `all: true` returns `records` and `totalRecords`. Any other list is
`{"items": [...], "count": n}`.

### Movies

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_movies` | List the movies in the library |  |
| `radarr_get_movie` | Show one movie |  |
| `radarr_lookup_movie` | Look movies up on TMDB to find one to add |  |
| `radarr_add_movie` | Add a movie to the library by its TMDB id |  |
| `radarr_update_movie` | Replace a movie with a JSON body |  |
| `radarr_set_movie_monitored` | Set whether a movie is monitored |  |
| `radarr_delete_movie` | Remove a movie from the library, optionally with its files | yes |
| `radarr_bulk_edit_movies` | Change monitoring, quality profile, root folder or tags of many movies | yes |
| `radarr_bulk_delete_movies` | Remove many movies from the library, optionally with their files | yes |
| `radarr_preview_movie_rename` | Preview the file renames Radarr would apply to movies |  |
| `radarr_list_movie_alternative_titles` | List the alternative titles of one movie, or of every movie |  |
| `radarr_list_movie_extra_files` | List a movie's extra files, such as subtitles |  |
| `radarr_list_movie_credits` | List the cast and crew of one movie, or of every movie |  |
| `radarr_import_movies` | Add movies whose files are already on disk |  |

### Movie files

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_movie_files` | List the files of some movies, or files by id |  |
| `radarr_get_movie_file` | Show one movie file |  |
| `radarr_update_movie_file` | Replace a movie file's details with a JSON body |  |
| `radarr_bulk_edit_movie_files` | Replace the details of many movie files with a JSON array |  |
| `radarr_delete_movie_file` | Delete a movie file from disk | yes |
| `radarr_bulk_delete_movie_files` | Delete many movie files from disk | yes |

### Collections

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_collections` | List the TMDB collections of library movies |  |
| `radarr_get_collection` | Show one TMDB collection |  |
| `radarr_update_collection` | Replace a TMDB collection with a JSON body |  |
| `radarr_bulk_edit_collections` | Change monitoring and how movies are added for many collections |  |

### Queue

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_queue` | List the download queue |  |
| `radarr_get_queue_status` | Show how many downloads are queued and whether any have errors or warnings |  |
| `radarr_remove_queue_items` | Remove downloads from the queue, optionally blocklisting them | yes |
| `radarr_grab_queue_items` | Send pending or delayed queue items to the download client now |  |

### History

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_history` | List grab, import and delete history, newest first |  |
| `radarr_retry_history_item` | Mark a grab failed so Radarr searches for another release |  |

### Blocklist

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_blocklist` | List blocklisted releases, newest first |  |
| `radarr_remove_blocklist_item` | Remove one release from the blocklist, so it can be grabbed again | yes |
| `radarr_clear_blocklist` | Remove every release from the blocklist | yes |

### Wanted

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_wanted_missing` | List monitored movies without a file, or unmonitored ones on request |  |
| `radarr_list_wanted_cutoff` | List monitored movies whose file is below the quality cutoff, or unmonitored ones on request |  |

### Calendar

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_calendar` | List movies with a cinema, digital or physical release between two days |  |

### Releases

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_search_releases` | Search the indexers for a movie's releases |  |
| `radarr_grab_release` | Send a release from a search to the download client |  |

### Parse

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_parse_title` | Parse a release title into its movie, quality and languages |  |

### Manual import

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_manual_import` | List the files a folder, download or movie's own folder would import, with Radarr's match for each |  |
| `radarr_reprocess_manual_import` | Re-evaluate candidates after editing their movie, quality or languages |  |
| `radarr_commit_manual_import` | Queue the import of manual-import candidates, moving or copying their files | yes |

### Tags

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_tags` | List every tag |  |
| `radarr_get_tag` | Show one tag |  |
| `radarr_create_tag` | Create a tag with a label |  |
| `radarr_update_tag` | Relabel a tag |  |
| `radarr_delete_tag` | Delete a tag nothing uses | yes |
| `radarr_list_tag_details` | List every tag with the ids of the movies, profiles and providers that use it |  |
| `radarr_get_tag_details` | Show one tag with the ids of the movies, profiles and providers that use it |  |

### Auto tagging

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_auto_tagging` | List every auto-tagging rule |  |
| `radarr_get_auto_tagging` | Show one auto-tagging rule |  |
| `radarr_create_auto_tagging` | Create an auto-tagging rule from a JSON body |  |
| `radarr_update_auto_tagging` | Replace an auto-tagging rule with a JSON body |  |
| `radarr_delete_auto_tagging` | Delete an auto-tagging rule | yes |
| `radarr_get_auto_tagging_schema` | List the specification templates an auto-tagging rule is built from |  |

### Quality profiles

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_quality_profiles` | List every quality profile |  |
| `radarr_get_quality_profile` | Show one quality profile |  |
| `radarr_create_quality_profile` | Create a quality profile from a JSON body |  |
| `radarr_update_quality_profile` | Replace a quality profile with a JSON body |  |
| `radarr_delete_quality_profile` | Delete a quality profile | yes |
| `radarr_get_quality_profile_schema` | Show the blank template a new quality profile is authored from |  |

### Custom formats

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_custom_formats` | List every custom format |  |
| `radarr_get_custom_format` | Show one custom format |  |
| `radarr_create_custom_format` | Create a custom format from a JSON body |  |
| `radarr_update_custom_format` | Replace a custom format with a JSON body |  |
| `radarr_delete_custom_format` | Delete a custom format | yes |
| `radarr_get_custom_format_schema` | List the specification templates a custom format is built from |  |
| `radarr_bulk_edit_custom_formats` | Set whether several custom formats are added to renamed file names |  |
| `radarr_bulk_delete_custom_formats` | Delete several custom formats | yes |

### Delay profiles

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_delay_profiles` | List every delay profile in priority order |  |
| `radarr_get_delay_profile` | Show one delay profile |  |
| `radarr_create_delay_profile` | Create a delay profile from a JSON body |  |
| `radarr_update_delay_profile` | Replace a delay profile with a JSON body |  |
| `radarr_delete_delay_profile` | Delete a delay profile | yes |
| `radarr_reorder_delay_profile` | Move a delay profile directly after another, or to the top |  |

### Release profiles

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_release_profiles` | List every release profile |  |
| `radarr_get_release_profile` | Show one release profile |  |
| `radarr_create_release_profile` | Create a release profile from a JSON body |  |
| `radarr_update_release_profile` | Replace a release profile with a JSON body |  |
| `radarr_delete_release_profile` | Delete a release profile | yes |

### Quality definitions

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_quality_definitions` | List every quality definition with its size limits |  |
| `radarr_get_quality_definition` | Show one quality definition |  |
| `radarr_get_quality_definition_limits` | Show the bounds a quality definition's sizes must stay within |  |
| `radarr_update_quality_definition` | Replace one quality definition with a JSON body |  |
| `radarr_bulk_update_quality_definitions` | Replace many quality definitions from a JSON array |  |

### Languages

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_languages` | List the languages Radarr recognizes |  |

### Indexer flags

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_indexer_flags` | List the flags an indexer can set on a release |  |

### Providers

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_providers` | List the configured providers of one kind |  |
| `radarr_get_provider` | Show one provider |  |
| `radarr_get_provider_schema` | List the templates a provider of one kind is created from |  |
| `radarr_create_provider` | Create a provider from a JSON body |  |
| `radarr_update_provider` | Replace a provider with a JSON body |  |
| `radarr_delete_provider` | Delete a provider | yes |
| `radarr_test_provider` | Test a saved provider's connection |  |
| `radarr_test_all_providers` | Test every saved provider of one kind |  |
| `radarr_bulk_edit_providers` | Change settings or tags of many providers of one kind |  |
| `radarr_bulk_delete_providers` | Delete many providers of one kind | yes |

### Settings

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_get_naming_config_examples` | Render sample file and folder names from a naming configuration |  |
| `radarr_set_host_config` | Replace the host settings with a JSON body | yes |
| `radarr_get_config` | Show one configuration section |  |
| `radarr_set_config` | Replace one configuration section with a JSON body |  |

### Exclusions

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_exclusions` | List the movies import lists never add, one page at a time or all at once |  |
| `radarr_get_exclusion` | Show one import-list exclusion |  |
| `radarr_create_exclusion` | Exclude a movie from import lists, from a JSON body |  |
| `radarr_update_exclusion` | Replace an import-list exclusion with a JSON body |  |
| `radarr_delete_exclusion` | Delete an import-list exclusion, so import lists may add the movie again | yes |
| `radarr_bulk_create_exclusions` | Exclude many movies from import lists, from a JSON array |  |
| `radarr_bulk_delete_exclusions` | Delete many import-list exclusions | yes |

### Import list movies

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_import_list_movies` | Preview the movies the configured import lists discover |  |
| `radarr_create_import_list_movies` | Add movies discovered from import lists to the library, from a JSON array |  |

### Root folders

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_root_folders` | List every root folder with its free space |  |
| `radarr_get_root_folder` | Show one root folder |  |
| `radarr_create_root_folder` | Register a folder on the Radarr host as a root folder |  |
| `radarr_delete_root_folder` | Remove a root folder; the folder and its movies stay on disk | yes |

### Remote path mappings

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_remote_path_mappings` | List every download-client remote path mapping |  |
| `radarr_get_remote_path_mapping` | Show one remote path mapping |  |
| `radarr_create_remote_path_mapping` | Map a download client's path to the path the Radarr host sees |  |
| `radarr_update_remote_path_mapping` | Replace a remote path mapping's host and paths |  |
| `radarr_delete_remote_path_mapping` | Delete a remote path mapping | yes |

### Filesystem

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_browse_filesystem` | List the directories, and optionally files, at a path on the Radarr host |  |
| `radarr_get_filesystem_type` | Tell whether a path on the Radarr host is a file or a folder |  |
| `radarr_list_filesystem_media_files` | List the media files at a path on the Radarr host |  |

### System

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_get_system_status` | Show the server's version, OS and runtime |  |
| `radarr_list_health_checks` | List the active health-check warnings |  |
| `radarr_list_disk_space` | List free and total space per mount on the Radarr host |  |
| `radarr_ping_server` | Check whether Radarr answers, without reading the answer's body |  |
| `radarr_get_api_info` | Show the current and deprecated API versions |  |
| `radarr_list_tasks` | List the scheduled tasks with their intervals and last and next runs |  |
| `radarr_get_task` | Show one scheduled task |  |
| `radarr_restart_server` | Restart Radarr; it answers before restarting | yes |
| `radarr_shutdown_server` | Shut Radarr down; it answers before stopping | yes |
| `radarr_list_updates` | List the available application updates |  |

### Commands

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_commands` | List active and recently finished commands |  |
| `radarr_get_command` | Show one command with its status and result |  |
| `radarr_cancel_command` | Cancel a queued command that has not started |  |
| `radarr_search_movie` | Queue an indexer search for the given movies |  |
| `radarr_search_missing` | Queue a search for every missing monitored movie |  |
| `radarr_search_cutoff_unmet` | Queue a search for every monitored movie below its quality cutoff |  |
| `radarr_refresh_movie` | Queue a metadata refresh of one movie, or of every movie |  |
| `radarr_rescan_movie` | Queue a rescan of the files on disk of one movie, or of every movie |  |
| `radarr_rename_files` | Queue a rename of one movie's files to the naming settings |  |
| `radarr_sync_rss` | Queue an RSS sync across every indexer |  |
| `radarr_run_command` | Queue any Radarr command by name, with its fields as a JSON object | yes |

### Backups

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_backups` | List the backups Radarr keeps |  |
| `radarr_delete_backup` | Delete one backup | yes |
| `radarr_restore_backup` | Restore one backup; Radarr loads it only after a restart | yes |

### Logs

| Tool | Description | Destructive |
| ---- | ----------- | ----------- |
| `radarr_list_logs` | List one page of application log entries |  |
| `radarr_list_log_files` | List the application or update log files |  |
| `radarr_get_log_file` | Read an application or update log file, optionally only its last lines |  |

### Providers in detail

The provider tools take a `kind`: `indexer`, `download_client`, `import_list`,
`notification` or `metadata` (the bulk tools take only the first three).

Results mask nothing Radarr returns, and a whole record is the JSON it sent, with
its nulls, `0` ids and key order. A test of every provider adds each one's `name`.
Radarr returns `********` in place of a stored
value in the fields it marks `password` or `apiKey`. It returns other
secrets in full, such as OAuth tokens and Discord, Slack and Webhook notification
URLs. `radarr_get_config` with `section: host` returns Radarr's API key and
passwords.

`radarr_create_provider` and `radarr_update_provider` take the whole object in
`resource`. To create, fetch the full template with `radarr_get_provider_schema`
and `implementation`, fill in the fields (including real secret values), and pass
it without an id. To update, fetch the current object with `radarr_get_provider`,
edit it, and pass it back whole with its `id`. A field
left `********` on update keeps its stored value; on create it is rejected before
anything is sent. Radarr tests the connection with the stored value, so an update
that changes a provider's address sends its stored secret to the new address.
`force_save` saves despite validation warnings or a failing connection test.

A `CustomScript` notification makes Radarr run the executable at its
`path` on the Radarr host whenever a selected event fires, so
`radarr_create_provider` and `radarr_update_provider` with `kind: notification`
can configure host-side execution.

## Logging verbosity

The server logs at `info` by default. `-v`/`--verbose` logs at debug, `-vv` or
more at trace, and `-q`/`--quiet` silences the log. Level precedence, highest first:

`RUST_LOG` (unless it is blank or does not parse), then `-v`/`-q` (when passed), then `RADARR_LOG_LEVEL` / config `log.level`, then the default (`info`)

At any of these levels the MCP protocol library, `rmcp`, logs at debug or quieter,
because its trace events hold whole requests and results, secrets included. Only
`RUST_LOG` can turn those on, for example `RUST_LOG=rmcp=trace`.

So `radarr-mcp -q` quiets a run without touching config, while
config / `RADARR_LOG_LEVEL` still apply when no flag is given.

Log lines are in colour only when stderr is a terminal and `NO_COLOR` is unset
or empty.

## Shell completions

`radarr-mcp` supports static completions for bash, elvish, fish, nushell,
powershell, and zsh, plus dynamic completions for every shell except nushell.

Static: generate a script and install it where your shell looks for it

```shell
radarr-mcp completions zsh > ~/.zsh/completions/_radarr-mcp
```

```shell
radarr-mcp completions nushell > ~/.config/nushell/completions/radarr-mcp.nu
```

Dynamic: let the binary drive completions at runtime (re-source after upgrades)

```shell
echo 'source <(COMPLETE=zsh radarr-mcp)' >> ~/.zshrc
```

Running `radarr-mcp` with no subcommand still starts the server as usual.

## Man pages

Generate ROFF man pages for the server and every subcommand into a directory,
created when missing:

```shell
radarr-mcp man ./man
man -l ./man/radarr-mcp.1
```

## Configuration

Config file default: `~/.config/radarr/config.toml` (or `--config` / `RADARR_CONFIG`).
The default file may be missing; a file you name must exist and be readable.

| Variable                            | Description                          |
| ----------------------------------- | ------------------------------------ |
| `RADARR_BASE_URL`                    | Upstream API base URL                |
| `RADARR_API_KEY`                     | API key sent as `X-Api-Key`          |
| `RADARR_MCP_MAX_RESPONSE_BYTES`      | Tool-result size cap in bytes (default: 65536) |
| `RADARR_MCP_READ_ONLY`               | Only expose and execute read-only tools (default: false) |
| `RADARR_MCP_CONFIRM_DESTRUCTIVE`      | Confirm destructive tools: `auto`, `require` or `off` (default: `auto`) |

See [config.toml.example](https://github.com/seferino-fernandez/radarr-rs/blob/main/config.toml.example) for all available fields.

## Query filters and naming previews

List filters accept arrays where Radarr does and forward every value.
`radarr_list_queue` takes `movie_ids`, `status`, `protocol` and
`include_unknown_movie_items`. `radarr_list_history` takes `movie_id` (one
movie's history), `event_type` and `download_id`; `radarr_list_blocklist` takes
`movie_id`. Enum values use Radarr's camelCase spelling.

`radarr_list_calendar` accepts `start`, `end`, `unmonitored` and `tags` (labels).
`radarr_list_movies` accepts `tmdb_id` and `language_id` alongside its
client-side paging. `radarr_delete_movie` accepts `delete_files` and
`add_import_exclusion`. `radarr_list_movie_files` takes either
`movie_ids` or `movie_file_ids`. `radarr_list_movie_alternative_titles` and
`radarr_list_movie_credits` accept `movie_id` and `movie_metadata_id`; without
either they answer for every movie in the library.

`radarr_remove_queue_items` accepts `change_category`. Radarr applies it only
when `remove_from_client` is false.

`radarr_get_naming_config_examples` accepts `rename_movies`,
`replace_illegal_characters`, `colon_replacement_format` (for example `spaceDash`),
`standard_movie_format`, `movie_folder_format`, `id` and `resource_name`.
Radarr ignores all format fields unless `id` is non-zero: absent or zero id
renders the saved config. Omitted fields bind to empty defaults, so start from
`radarr_get_config` with `section: naming` and send the whole candidate. The
client never fills in `id`.
