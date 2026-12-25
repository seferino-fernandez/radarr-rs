# radarr-catalog

Internal operation catalog crate shared by `radarr-cli` and `radarr-mcp`. This
crate is published as an implementation detail of the CLI and MCP binaries and
is not intended as a stable standalone public API; depend on `radarr-core` for
programmatic access to the Radarr API.

Each Radarr operation is described once, as a type implementing [`Operation`]:

- its [`Spec`]: a unique name, a sentence-case title, help text, its safety
  [`Policy`], its CLI command (group and name), its MCP tool (name and
  description) and its default table [`View`];
- its typed `Params`, built from `radarr-core`'s validated ids and query
  types;
- `target`, for a destructive operation: what a call is about to do with its
  parameters, which [`question`] asks a person to confirm;
- `check`, which refuses parameters `call` would refuse without sending a
  request, so that nobody is asked to confirm a call that cannot run;
- `call`, which runs the parameters through a `RadarrClient` resource
  handle, and `handle`, which returns the result as JSON.

[`visit`] walks the whole catalogue in CLI help order. The adapters build their
command tree and tool list from it, so both surfaces cover the same
operations.
[`names`] lists every operation's name and [`OPERATION_COUNT`] pins how many
there are.

Some nouns come in kinds: the five provider kinds ([`ops::providers`]) and the
eight server configuration sections ([`ops::settings`]). Their operations are
declared once, generic over the core kind or section type. The CLI exposes
them per kind (`radarr indexers list`) or per section
(`radarr settings naming get`), and MCP through merged operations with one
tool per verb keyed by `kind` or `section` (`radarr_list_providers`,
`radarr_get_config`). A CLI face can sit one level down, under a section
([`Spec::cli_section`]), and can add a top-level shortcut ([`Spec::shortcut`],
as `radarr status` does).

```rust
use radarr_catalog::{Operation, Visitor, visit};

struct Tools(Vec<&'static str>);

impl Visitor for Tools {
    fn operation<O: Operation>(&mut self) {
        if let Some(mcp) = O::SPEC.mcp {
            self.0.push(mcp.tool);
        }
    }
}

let mut tools = Tools(Vec::new());
visit(&mut tools);
assert!(tools.0.contains(&"radarr_list_movies"));
```

## Policies

[`Policy`] presets are the only source of an MCP tool's annotations and of the
destructive confirmation; [`Policy::needs_confirmation`] is true exactly when
the preset is destructive. Both adapters confirm with [`question`], which says
what a call will do from its parameters.

| Preset                        | Read-only | Destructive | Idempotent | Open world | Used for                                        |
| ----------------------------- | --------- | ----------- | ---------- | ---------- | ----------------------------------------------- |
| `READ`                        | yes       | no          | yes        | no         | reads of Radarr's own state                     |
| `SEARCH`                      | yes       | no          | yes        | yes        | TMDB, indexers, import-list previews, updates   |
| `CLOSED_CREATE`               | no        | no          | no         | no         | creates inside Radarr                           |
| `CLOSED_UPDATE`               | no        | no          | yes        | no         | replacements inside Radarr                      |
| `EXTERNAL_CREATE`             | no        | no          | no         | yes        | adds that reach TMDB, provider creates          |
| `EXTERNAL_UPDATE`             | no        | no          | yes        | yes        | provider replacements Radarr validates          |
| `EXTERNAL_ACTION`             | no        | no          | no         | yes        | grabs, retries, provider tests, queued commands |
| `DESTRUCTIVE_UPDATE`          | no        | yes         | yes        | no         | replacements that can lose data, restores       |
| `DESTRUCTIVE_EXTERNAL_ACTION` | no        | yes         | no         | yes        | queued commands that can lose data              |
| `DELETE`                      | no        | yes         | yes        | no         | deletes                                         |
| `EXTERNAL_DELETE`             | no        | yes         | yes        | yes        | queue removals that reach the download client   |
| `PROCESS_ACTION`              | no        | yes         | no         | no         | restarting or shutting down Radarr              |

## Features

- `cli`: each operation's `cli::CliOperation` face: clap arguments, with
  `--page` and `--page-size` (50 by default, at most 1000) on paged lists and
  JSON bodies read from a file or stdin. Paging is optional for `movies list`,
  `history list --movie-id` and `blocklist list --movie-id`, which otherwise
  return every record.
- `mcp`: each operation's `mcp::McpOperation` face: closed JSON parameters
  with validated ids, `page` and `page_size` (25 by default, at most 100) on
  paged lists, and a tool result with an output schema. Paged lists are
  Radarr's page object (`ShownPage`), other lists `Items { items, count }`.
  Operations with a `verbose` argument return compact views
  (`views::MovieSummary` and the like), whose fields hold what Radarr sent,
  unless it is true. The bulk edit of
  providers always does, and the schema of one `implementation` never does; other
  lists hold whole records.

Without either feature the crate depends on neither clap nor schemars.

## Adding an operation

1. Add the operation type, its `Spec`, its `call` and its `cli!`/`mcp!` faces
   to its group's module under `src/ops/`, and register it in `visit`. When it
   is destructive, add its `target` too, and test the question in
   `tests/it/question.rs`. When it needs a confirmation and `call` can refuse
   parameters without sending a request, add a `check` that refuses them, and its
   cases to `tests/it/check.rs`.
2. Add its row to the request table in `tests/it/request_table.rs`: run
   `handle` against an in-memory Radarr and list every request it sends
   (method, path, query pairs in order and JSON body). The table test fails
   for an operation without a row, and for one that changes what Radarr sent;
   `composes_its_output` there names those that build their own output.
3. When its parameters choose between routes, add the other choices to a
   `send_all!` block in `tests/it/request_table.rs`: `any_provider` for a
   provider operation, `any_section` for a settings one, else `any_source`.
4. Add the routes it sends to `ROUTES` in `tests/it/route_coverage.rs` (a
   request-table row fails when it sends a route whose row does not name its
   operation), update the pinned route count, and bump `OPERATION_COUNT`.

[`Operation`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/trait.Operation.html
[`Spec`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/struct.Spec.html
[`Policy`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/struct.Policy.html
[`View`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/view/enum.View.html
[`visit`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/fn.visit.html
[`names`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/fn.names.html
[`OPERATION_COUNT`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/constant.OPERATION_COUNT.html
[`ops::providers`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/ops/providers/index.html
[`ops::settings`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/ops/settings/index.html
[`Spec::cli_section`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/struct.Spec.html#method.cli_section
[`Spec::shortcut`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/struct.Spec.html#method.shortcut
[`question`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/fn.question.html
[`Policy::needs_confirmation`]: https://docs.rs/radarr-catalog/latest/radarr_catalog/struct.Policy.html#method.needs_confirmation
