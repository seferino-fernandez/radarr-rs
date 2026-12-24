# Radarr MCP server

Rules for every tool; each tool's description covers the rest.

- Arguments are checked before anything is sent: an unknown key, a mistyped value or out-of-range paging is an `invalid_arguments` error. IDs start at 1.
- Lists are paged: `page` starts at 1 and `page_size` defaults to 25, at most 100. Results carry `items`, `count`, `page`, `page_size` and `total_records`; read the next page while `page * page_size < total_records`.
- Lists return compact summaries. Pass `verbose: true` for whole records, or use the matching get tool.
- `response_too_large` means the result did not fit the response budget. Narrow the call with a smaller `page_size`, a filter, a get tool or `verbose: false`.
- Results are what Radarr returns, secrets included. Radarr shows some stored secrets, such as a provider's password or API key, as `********`; an update may send that back unchanged to keep the stored value, while a provider create refuses it.
- Destructive tools may ask for confirmation through form elicitation; each confirmation is good for one call with the same arguments. Depending on the server's `confirm_destructive` setting, a client without form elicitation either runs them unasked or is refused with `confirmation_required`.
- In read-only mode only reading tools are listed, and any other tool is refused with `read_only`.
- Background commands are asynchronous. A receipt with `queued: true` means Radarr queued the command, not that it finished; follow it by its command id until its status is final.
- `not_found` names the list tool that finds valid IDs.
- Tool annotations state each tool's policy: read-only, destructive, idempotent, and whether it may reach services outside Radarr.
