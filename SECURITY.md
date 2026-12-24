# Security policy

## Supported versions

Only the latest release of each crate (`radarr-core`, `radarr-catalog`,
`radarr-cli`, `radarr-mcp`) gets security fixes. Upgrade before reporting
if you can.

## Reporting a vulnerability

Report it privately through GitHub:
[open a private security advisory](https://github.com/seferino-fernandez/radarr-rs/security/advisories/new).
Please don't open a public issue, discussion or pull request for it.

Include:

- the affected crate and version, and the Radarr version if it matters;
- what an attacker can do, and the steps or input that show it;
- any fix you have in mind.

The advisory thread is where the fix is discussed and the disclosure is
coordinated. Reporters are credited in the published advisory unless they ask
not to be.

## In scope

Anything that could write a Radarr API key or another secret to the logs of
`radarr` or `radarr-mcp` without `RUST_LOG` asking for it, let an MCP client run a destructive tool that read-only mode or confirmation
should have blocked, or send requests somewhere other than the configured
Radarr server.

Command output, MCP tool results and Radarr's own error messages hold what
Radarr returned, secrets included. That is intended, and the
[README](README.md#secrets-in-output) describes it.

Vulnerabilities in Radarr itself belong to the
[Radarr project](https://github.com/Radarr/Radarr).
