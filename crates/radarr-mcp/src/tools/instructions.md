# Radarr MCP server

Rules for every tool; each tool's description covers the rest.

- Arguments are checked before anything is sent or confirmed: an unknown key, a mistyped or missing value or out-of-range paging is an `invalid_arguments` error naming the field. IDs start at 1.
- Lists that take `page` are paged: it starts at 1 and `page_size` defaults to 25, at most 100. Results carry `items`, `count`, `page`, `page_size` and `total_records`; read the next page while `page * page_size < total_records`.
- Tools that take `verbose` return compact summaries unless it is `true`. A provider bulk edit always does, a provider schema with an `implementation` never; other lists return whole records. The matching get tool returns one whole record.
- `response_too_large` means the result did not fit the response budget. Narrow a read as the error suggests. When it says a change was applied, do not repeat the call. An error ending in `[cut]` was shortened to fit.
- Results mask nothing Radarr returns, secrets included, but leave out null fields and ids of 0. Radarr shows some stored secrets as `********`; an update may send that back to keep the stored value, while a provider create refuses it.
- Destructive tools may ask for confirmation through form elicitation. The form says what will happen and shows the arguments as sent; each confirmation is good for one call with the same arguments. Depending on the server's `confirm_destructive` setting, a client without form elicitation either runs them unasked or is refused with `confirmation_required`.
- In read-only mode only reading tools are listed, and any other tool is refused with `read_only`.
- Background commands are asynchronous. A receipt with `queued: true` means Radarr queued the command, not that it finished; follow it by its command id until its status is final.
- `not_found` names the list tool that finds valid IDs, if there is one.
- Tool annotations state each tool's policy: read-only, destructive, idempotent, and whether it may reach services outside Radarr.
