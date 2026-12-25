//! The log level and colour of a run, whose log lines an in-process run
//! writes to its error output.

use crate::common::{Invocation, radarr};

/// `radarr` with a key and no other configuration, pointed at a closed port.
fn keyed() -> Invocation {
    let mut command = radarr();
    command.env("RADARR_API_KEY", "test-key");
    command
}

fn stderr(command: &mut Invocation) -> String {
    String::from_utf8_lossy(&command.output().stderr).into_owned()
}

#[test]
fn the_configured_level_logs_core_debug_events_without_colour_when_captured() {
    let err = stderr(keyed().env("RADARR_LOG_LEVEL", "debug").arg("status"));

    assert!(err.contains("request failed"), "{err}");
    assert!(err.contains("DEBUG"), "{err}");
    assert!(!err.contains('\u{1b}'), "{err}");
}

#[test]
fn log_lines_precede_the_error_report() {
    let err = stderr(keyed().env("RADARR_LOG_LEVEL", "debug").arg("status"));

    let logged = err.find("request failed").unwrap_or(usize::MAX);
    let reported = err.find("radarr: HTTP transport error").unwrap_or(0);
    assert!(logged < reported, "{err}");
}

#[test]
fn without_a_level_only_errors_are_logged() {
    let err = stderr(keyed().arg("status"));

    assert!(!err.contains("request failed"), "{err}");
    assert!(err.starts_with("radarr: "), "{err}");
}

#[test]
fn a_flag_wins_over_the_configured_level() {
    let err = stderr(
        keyed()
            .env("RADARR_LOG_LEVEL", "debug")
            .args(["-q", "status"]),
    );

    assert!(!err.contains("request failed"), "{err}");
}

#[test]
fn rust_log_in_the_environment_wins_over_the_resolved_level() {
    let err = stderr(
        keyed()
            .env("RUST_LOG", "radarr_core=debug")
            .args(["-q", "status"]),
    );

    assert!(err.contains("request failed"), "{err}");
}

#[test]
fn a_blank_rust_log_leaves_the_resolved_level_in_place() {
    for blank in ["", "  "] {
        let err = stderr(keyed().env("RUST_LOG", blank).args(["-vvv", "status"]));

        assert!(err.contains("request failed"), "{blank:?}: {err}");
    }
}

#[test]
fn an_unparsable_rust_log_warns_once_and_leaves_the_resolved_level_in_place() {
    let err = stderr(keyed().env("RUST_LOG", "=[bad").args(["-vvv", "status"]));

    assert_eq!(
        err.matches("radarr: warning: RUST_LOG does not parse")
            .count(),
        1,
        "{err}"
    );
    assert!(err.contains("request failed"), "{err}");
}

#[test]
fn an_invalid_configured_level_warns_once_and_logs_errors_only() {
    let err = stderr(keyed().env("RADARR_LOG_LEVEL", "loud").arg("status"));

    assert_eq!(err.matches("invalid log level").count(), 1, "{err}");
    assert!(!err.contains("request failed"), "{err}");
}

/// The level comes from `-v` alone, through the in-process runner with a
/// ready client. Nothing listens on the discard port, so the request fails
/// and its debug event says so.
#[test]
fn verbose_flag_logs_requests_to_stderr() {
    let err = stderr(keyed().args(["-vvv", "tags", "list"]));

    assert!(err.contains("request failed"), "{err}");
    assert!(err.contains("\"/api/v3/tag\""), "{err}");
}
