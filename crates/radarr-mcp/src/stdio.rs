//! The MCP session over the process's stdin and stdout, on a single-threaded
//! runtime.

use std::error::Error;
use std::io;

use rmcp::ServiceExt;
use rmcp::service::QuitReason;

use crate::tools::AppTools;

/// Serves `tools` over stdio until the client disconnects.
///
/// # Errors
///
/// Returns the runtime, transport or initialization failure that ended the
/// session, or the panic of one of its tasks.
pub(crate) fn serve(tools: AppTools) -> Result<(), Box<dyn Error>> {
    block_on(async {
        let service = tools.serve(rmcp::transport::io::stdio()).await?;
        ended(service.waiting().await?)
    })?
}

/// Runs `future` to its end on a current-thread runtime, without waiting for
/// blocking work it leaves behind, such as a pending read of stdin.
fn block_on<F: Future>(future: F) -> io::Result<F::Output> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let output = runtime.block_on(future);
    // Dropping the runtime waits for its blocking threads.
    runtime.shutdown_background();
    Ok(output)
}

/// Whether a session that quit for `reason` ended normally: closed by the
/// client or cancelled.
fn ended(reason: QuitReason) -> Result<(), Box<dyn Error>> {
    match reason {
        QuitReason::Closed | QuitReason::Cancelled => Ok(()),
        QuitReason::JoinError(error) => Err(error.into()),
        other => Err(format!("the session ended unexpectedly: {other:?}").into()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use rmcp::service::QuitReason;

    use super::{block_on, ended};

    #[test]
    fn a_closed_or_cancelled_session_ends_normally() {
        for reason in [QuitReason::Closed, QuitReason::Cancelled] {
            let shown = format!("{reason:?}");
            assert_eq!(
                ended(reason).map_err(|error| error.to_string()),
                Ok(()),
                "{shown}"
            );
        }
    }

    #[tokio::test]
    async fn a_session_ended_by_a_panicking_task_is_an_error() {
        let panicked = tokio::spawn(async { panic!("the task broke") })
            .await
            .expect_err("the task panics");
        let error = ended(QuitReason::JoinError(panicked)).expect_err("the session failed");
        assert!(error.to_string().contains("the task broke"), "{error}");
    }

    #[test]
    fn an_ended_session_does_not_wait_for_a_pending_read() {
        let begun = Instant::now();
        let left_behind = block_on(async {
            let (entered, running) = mpsc::channel();
            tokio::task::spawn_blocking(move || {
                entered.send(()).unwrap();
                thread::sleep(Duration::from_secs(10));
            });
            running.recv()
        });
        assert_eq!(left_behind.unwrap(), Ok(()));
        let elapsed = begun.elapsed();
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    }
}
