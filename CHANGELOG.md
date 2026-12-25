# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/seferino-fernandez/radarr-rs/compare/v0.1.1...v0.2.0) - 2026-12-25

### Added

- [**breaking**] return Radarr's response from commands, grabs and compact lists
- [**breaking**] keep Radarr's response on every error it answers with
- [**breaking**] return every response exactly as Radarr sent it
- [**breaking**] keep the key order Radarr sends
- [**breaking**] say what a destructive call does before confirming it
- *(core)* add an error for an answer without the item asked for

### Fixed

- *(core)* keep what arrived of an error body that breaks off
- *(cli)* show control characters in a terminal table as escapes
- *(catalog)* [**breaking**] ask and refuse with what a call really does
- say why a file cannot be read and that RUST_LOG was ignored
- *(catalog)* refuse a missing backup archive before asking
- *(cli)* [**breaking**] exit 1 when a ping gets no ok answer
- *(catalog)* [**breaking**] print the one template an implementation names
- *(catalog)* report missing log files as a runtime error
- *(catalog)* [**breaking**] check bulk edits the same way in the CLI and MCP
- *(catalog)* [**breaking**] correct help that contradicts Radarr
- *(catalog)* [**breaking**] list titles and credits without naming a movie
- *(mcp)* [**breaking**] refuse unusable arguments before asking to confirm
- *(catalog)* [**breaking**] stop calling an unserializable result bad input
- *(core)* [**breaking**] keep a movie's popularity as Radarr sent it
- [**breaking**] fail when a named config file cannot be read
- name why a connection to Radarr failed
- ignore a blank RUST_LOG
- *(cli)* end dynamic completion quietly on a closed pipe
- *(cli)* exit without waiting for a stalled DNS lookup
- *(cli)* draw tables 80 columns wide when the width is unknown
- *(cli)* keep embedded runs plain on a terminal
- [**breaking**] return Radarr's data unmasked ([#5](https://github.com/seferino-fernandez/radarr-rs/pull/5))
- show an error body whole when part of it cannot be read
- keep every digit of a decimal
- *(core)* [**breaking**] keep every field of a failed provider test
- [**breaking**] send nothing more once a tool call is cancelled
- *(core)* return Radarr's message when a provider test is refused
- *(core)* hide a provider field's value when its privacy is absent
- *(core)* keep test-all results when their names cannot be read
- *(core)* [**breaking**] refuse an unknown import mode
- *(core)* allow unknown enum values in output schemas
- *(core)* say when a partial bulk delete's outcome is unknown
- *(core)* let the last body decide a request's timeout
- *(core)* refuse path segments a URL would drop or shorten
- *(core)* report a stalled error body by its request's timeout
- *(core)* keep Radarr's error bodies whole
- *(catalog)* [**breaking**] keep a page's sort and its unknown fields
- *(mcp)* name the cause, the narrowing arguments and the right check
- *(catalog)* mark operations that reach services outside Radarr
- *(mcp)* name provider ids and event types without quoting them
- *(mcp)* warn about RUST_LOG at every level and give advice that helps
- *(mcp)* report help output that cannot be written
- *(mcp)* only suggest a list tool for ids the tool takes
- *(mcp)* never echo a value that holds ", expected "
- *(mcp)* show why Radarr refused a request
- *(mcp)* say that an oversized change was applied
- *(mcp)* log why a confirmation could not be asked
- *(mcp)* drop a call its client cancels before it is sent
- *(mcp)* fail when a session task panics
- *(mcp)* [**breaking**] count -v up from the default info level
- *(mcp)* log without colour codes unless stderr is a terminal
- *(mcp)* report completion output that cannot be written

### Other

- *(cli)* wrap a long line
- say that results are the JSON Radarr sent
- *(cli)* answer the routes the queue delete and grab snapshots call
- say exactly what results leave out and when a cancel stops
- name the refused calls and what was matched instead
- *(cli)* pin that commands over many ids need one
- *(catalog)* say how the all-fields view orders its fields
- *(cli)* name the log level of each verbosity flag in help
- *(catalog)* [**breaking**] pass CLI arguments to operations by value
- *(catalog)* [**breaking**] drop unused spec parts and policy states
- enable only the tokio features each crate uses
- say what error messages show from Radarr's response
- *(cli)* remove the temporary files the tests create
- decode only the requested page of movies ([#6](https://github.com/seferino-fernandez/radarr-rs/pull/6))
- *(core)* [**breaking**] correct five docs and drop an unused config helper
- *(core)* match four method docs to what Radarr does
- *(core)* check every key of three more decoded bodies
- *(core)* show the value when an error is not the expected one
- *(core)* keep one table of the enum wire values
- *(core)* name endpoint tests after what they assert
- *(core)* fail when a model field has a wrong wire name
- *(core)* fail when a request is sent twice
- *(core)* stop racing the clock and freed ports
- *(core)* cover the failing ways out of a request
- *(core)* [**breaking**] type the deleted ids of a partial bulk delete
- *(core)* match the docs to what the client does
- *(core)* say which methods return Error::NotFound
- *(core)* correct units and meanings in the model docs
- *(core)* [**breaking**] give the ids in tag details their own types
- *(core)* name the errors a 401 and a 403 become
- *(core)* split the endpoint tests by resource
- account for every confirmed operation in the check tests
- *(mcp)* say which lists are compact and which are paged
- *(catalog)* fail when a route row is out of date
- *(mcp)* describe confirmations, errors and the byte limit
- *(catalog)* build compact views from owned resources
- *(catalog)* derive Failure with thiserror
- *(catalog)* split the provider operations into modules
- say that results mask nothing rather than hide nothing
- *(mcp)* stop racing for a freed port
- *(mcp)* say how a confirmation orders the arguments

## [0.1.1](https://github.com/seferino-fernandez/radarr-rs/compare/v0.1.0...v0.1.1) - 2026-12-23

### Other

- fix broken links in the crate READMEs ([#2](https://github.com/seferino-fernandez/radarr-rs/pull/2))
